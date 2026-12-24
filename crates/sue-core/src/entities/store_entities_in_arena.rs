//! The entity store: a map from handle to entity.

use std::collections::{BTreeMap, HashMap};

use crate::codec::{CodecError, Reader, Writer};
use crate::pixels::{PixelReader, PixelWriter};
use crate::registry::components_equal;
use crate::{
    Component, ComponentData, ComponentKind, ComponentRegistry, ComponentType,
    CoreError, EntityId, Projection, ProjectionMask, Properties, Relation, RelationStore,
    StringBuffer, Value,
};

/// An asset: a stable id, a class that says what it is, an optional base
/// buffer plus projection buffers (at most one per kind), extension
/// components (at most one per type), properties and string metadata.
#[derive(Clone, Debug)]
pub struct Entity {
    id: EntityId,
    name: String,
    class: String,
    base: Option<ComponentKind>,
    projections: ProjectionMask,
    components: BTreeMap<ComponentKind, ComponentData>,
    metadata: BTreeMap<String, String>,
    properties: Properties,
    ext: BTreeMap<String, Box<dyn Component>>,
    revision: u64,
    unread: Unread,
}

/// What a newer Sue wrote into an entity and this build cannot read. It is
/// kept as bytes and written back where it stood (Rule 3).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Unread {
    /// Built-in components whose payload this build does not know (a
    /// raster in a pixel format of a later version), by kind.
    components: BTreeMap<ComponentKind, Vec<u8>>,
    /// The kind among them that the file names as the entity's base.
    base: Option<ComponentKind>,
    /// Bytes after the last field this build knows.
    tail: Vec<u8>,
}

impl PartialEq for Entity {
    /// Equal content; the revision counter is ignored.
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.name == other.name
            && self.class == other.class
            && self.base == other.base
            && self.projections == other.projections
            && self.components == other.components
            && self.metadata == other.metadata
            && self.properties == other.properties
            && self.unread == other.unread
            && self.ext.len() == other.ext.len()
            && self
                .ext
                .iter()
                .zip(&other.ext)
                .all(|((a_name, a), (b_name, b))| {
                    a_name == b_name && components_equal(a.as_ref(), b.as_ref())
                })
    }
}

impl Entity {
    /// An entity named `name` with a fresh id, whose base is `base`. Its
    /// class defaults to the base kind's ([`ComponentKind::default_class`]).
    pub fn new(name: impl Into<String>, base: impl Into<ComponentData>) -> Self {
        let base = base.into();
        let kind = base.kind();
        Self {
            class: kind.default_class().to_owned(),
            base: Some(kind),
            projections: ProjectionMask::EMPTY.with(Projection::of_kind(kind)),
            components: BTreeMap::from([(kind, base)]),
            ..Self::empty(name, "sue.entity")
        }
    }

    /// An entity with no base buffer: a folder, a group, a scene, a table
    /// or anything made only of extension components and relations.
    pub fn empty(name: impl Into<String>, class: impl Into<String>) -> Self {
        Self {
            id: EntityId::new(),
            name: name.into(),
            class: class.into(),
            base: None,
            projections: ProjectionMask::EMPTY,
            components: BTreeMap::new(),
            metadata: BTreeMap::new(),
            properties: Properties::new(),
            ext: BTreeMap::new(),
            revision: 0,
            unread: Unread::default(),
        }
    }

    /// With a given id (loading, or redoing a creation).
    #[must_use]
    pub fn with_id(mut self, id: EntityId) -> Self {
        self.id = id;
        self
    }

    /// With a class, e.g. `sue.document` or `noelle.scene`.
    #[must_use]
    pub fn with_class(mut self, class: impl Into<String>) -> Self {
        self.class = class.into();
        self
    }

    /// With a metadata entry.
    #[must_use]
    pub fn with_meta(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.set_meta(key, value);
        self
    }

    /// With a property.
    #[must_use]
    pub fn with_property(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.properties.set(key, value);
        self
    }

    /// With an extension component.
    #[must_use]
    pub fn with_ext(mut self, component: impl Component) -> Self {
        self.set_ext(Box::new(component));
        self
    }

    /// The stable id.
    #[must_use]
    pub fn id(&self) -> EntityId {
        self.id
    }

    /// Gives a detached entity a new id (copies, see `Bundle::renew_ids`).
    pub(crate) fn set_id(&mut self, id: EntityId) {
        self.id = id;
    }

    /// Human-readable name, e.g. a file name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Renames the entity, returning the old name.
    pub fn set_name(&mut self, name: impl Into<String>) -> String {
        std::mem::replace(&mut self.name, name.into())
    }

    /// What the entity is, e.g. `sue.image` or `cad.part`. Features decide
    /// whether they can open an entity by its class first.
    #[must_use]
    pub fn class(&self) -> &str {
        &self.class
    }

    /// The arena revision of the last mutable access: compare with a value
    /// saved earlier to know whether caches (thumbnails, renders) are stale.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The metadata value for `key`.
    #[must_use]
    pub fn meta(&self, key: &str) -> Option<&str> {
        self.metadata.get(key).map(String::as_str)
    }

    /// Sets a metadata value, returning the previous one. Metadata describes an
    /// asset (where it came from, how it was decoded); it is not edit state.
    pub fn set_meta(&mut self, key: impl Into<String>, value: impl Into<String>) -> Option<String> {
        self.metadata.insert(key.into(), value.into())
    }

    /// Removes a metadata value.
    pub fn remove_meta(&mut self, key: &str) -> Option<String> {
        self.metadata.remove(key)
    }

    /// All metadata, ordered by key.
    pub fn metadata(&self) -> impl Iterator<Item = (&str, &str)> {
        self.metadata
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
    }

    /// The properties (edit state any feature can read).
    #[must_use]
    pub fn properties(&self) -> &Properties {
        &self.properties
    }

    /// The properties, mutably. Mutations must come from a transaction.
    pub fn properties_mut(&mut self) -> &mut Properties {
        &mut self.properties
    }

    /// One property.
    #[must_use]
    pub fn property(&self, key: &str) -> Option<&Value> {
        self.properties.get(key)
    }

    /// Kind of the base buffer, if the entity has one.
    #[must_use]
    pub fn base_kind(&self) -> Option<ComponentKind> {
        self.base
    }

    /// Projections currently attached.
    #[must_use]
    pub fn projections(&self) -> ProjectionMask {
        self.projections
    }

    /// The component of `kind`, if attached.
    #[must_use]
    pub fn component(&self, kind: ComponentKind) -> Option<&ComponentData> {
        self.components.get(&kind)
    }

    /// The component of `kind`, mutably. Mutations must come from a
    /// [`ReversibleTransaction`](crate::ReversibleTransaction).
    pub fn component_mut(&mut self, kind: ComponentKind) -> Option<&mut ComponentData> {
        self.components.get_mut(&kind)
    }

    /// All attached components, ordered by kind.
    pub fn components(&self) -> impl Iterator<Item = &ComponentData> {
        self.components.values()
    }

    /// The `StringBuffer` component, if attached.
    #[must_use]
    pub fn string_buffer(&self) -> Option<&StringBuffer> {
        self.component(ComponentKind::StringBuffer)?
            .as_string_buffer()
    }

    /// The `StringBuffer` component, mutably.
    pub fn string_buffer_mut(&mut self) -> Option<&mut StringBuffer> {
        self.component_mut(ComponentKind::StringBuffer)?
            .as_string_buffer_mut()
    }

    /// The extension component of type `T`.
    #[must_use]
    pub fn ext<T: ComponentType>(&self) -> Option<&T> {
        self.ext.get(T::NAME)?.as_any().downcast_ref()
    }

    /// The extension component of type `T`, mutably.
    pub fn ext_mut<T: ComponentType>(&mut self) -> Option<&mut T> {
        self.ext.get_mut(T::NAME)?.as_any_mut().downcast_mut()
    }

    /// Adds or replaces an extension component, returning the old one.
    pub fn set_ext(&mut self, component: Box<dyn Component>) -> Option<Box<dyn Component>> {
        self.ext.insert(component.type_name().to_owned(), component)
    }

    /// Removes the extension component named `name`.
    pub fn remove_ext(&mut self, name: &str) -> Option<Box<dyn Component>> {
        self.ext.remove(name)
    }

    /// Every extension component, ordered by type name.
    pub fn exts(&self) -> impl Iterator<Item = &dyn Component> {
        self.ext.values().map(AsRef::as_ref)
    }

    /// Points every entity link (properties, AST children, extension
    /// components) through `map`.
    pub fn remap_entities(&mut self, map: &mut dyn FnMut(EntityId) -> EntityId) {
        self.properties
            .values_mut()
            .for_each(|value| value.remap_entities(map));
        if let Some(ComponentData::ASTNode(node)) = self.components.get_mut(&ComponentKind::ASTNode)
        {
            node.remap_children(map);
        }
        for component in self.ext.values_mut() {
            component.remap_entities(map);
        }
    }

    /// Approximate heap footprint of every component, in bytes.
    #[must_use]
    pub fn heap_bytes(&self) -> usize {
        self.components
            .values()
            .map(ComponentData::heap_bytes)
            .sum::<usize>()
            + self.ext.values().map(|ext| ext.heap_bytes()).sum::<usize>()
            + self.unread.components.values().map(Vec::len).sum::<usize>()
            + self.unread.tail.len()
    }

    /// `true` if the entity carries anything this build could not read (an
    /// unread component or a tail), which may refer to data elsewhere in
    /// the file that must then be kept too.
    #[must_use]
    pub fn holds_unread(&self) -> bool {
        !self.unread.tail.is_empty()
            || self
                .unread
                .components
                .keys()
                .any(|kind| !self.components.contains_key(kind))
    }

    /// Writes the entity (everything but its revision).
    pub fn encode(&self, out: &mut Writer) {
        self.encode_with(out, None);
    }

    /// As [`Self::encode`], its rasters by reference into `pixels`, the
    /// pixel store of the file being written.
    pub(crate) fn encode_with(&self, out: &mut Writer, mut pixels: Option<&mut PixelWriter<'_>>) {
        // A component attached since the load replaces an unread one of
        // its kind.
        let unread: Vec<(ComponentKind, &[u8])> = self
            .unread
            .components
            .iter()
            .filter(|(kind, _)| !self.components.contains_key(kind))
            .map(|(kind, bytes)| (*kind, bytes.as_slice()))
            .collect();
        let base = self.base.or_else(|| {
            self.unread
                .base
                .filter(|base| unread.iter().any(|(kind, _)| kind == base))
        });
        out.raw(&self.id.to_bytes());
        out.str(&self.name);
        out.str(&self.class);
        out.str(base.map_or("", ComponentKind::name));
        out.len(self.components.len() + unread.len());
        // In the order of the kinds, as one map of both would be written.
        let mut unread = unread.into_iter().peekable();
        for component in self.components.values() {
            while let Some((kind, bytes)) = unread.next_if(|(kind, _)| *kind < component.kind()) {
                out.str(kind.name());
                out.bytes(bytes);
            }
            out.str(component.kind().name());
            out.nested(|out| component.encode_with(out, pixels.as_deref_mut()));
        }
        for (kind, bytes) in unread {
            out.str(kind.name());
            out.bytes(bytes);
        }
        out.len(self.metadata.len());
        for (key, value) in &self.metadata {
            out.str(key);
            out.str(value);
        }
        self.properties.encode(out);
        out.len(self.ext.len());
        for component in self.ext.values() {
            out.str(component.type_name());
            out.varint(u64::from(component.version()));
            out.nested(|out| component.encode(out));
        }
        out.raw(&self.unread.tail);
    }

    /// Reads an entity from a reader of its own (see [`Reader::nested`]),
    /// to the reader's end. Extension components decode through `registry`;
    /// unknown ones are kept opaque. A raster in a pixel format this build
    /// does not know is kept as bytes and is no projection of the entity
    /// ([`Self::unread_component`]). Whatever follows the last field this
    /// build knows is kept as the entity's tail ([`Self::unread_tail`]).
    ///
    /// # Errors
    /// If the bytes are malformed.
    pub fn decode(
        input: &mut Reader<'_>,
        registry: &ComponentRegistry,
    ) -> Result<Self, CodecError> {
        Self::decode_with(input, registry, None)
    }

    /// As [`Self::decode`], reading rasters written by reference from
    /// `pixels`, the pixel store of the file being read. A raster whose
    /// pixels are damaged names the entity in the error.
    pub(crate) fn decode_with(
        input: &mut Reader<'_>,
        registry: &ComponentRegistry,
        pixels: Option<&PixelReader<'_>>,
    ) -> Result<Self, CodecError> {
        let mut id = [0; 16];
        id.copy_from_slice(input.raw(16)?);
        let mut entity = Self::empty(input.str()?, input.str()?).with_id(EntityId::from_bytes(id));
        let base = input.str()?;
        for _ in 0..input.len(2)? {
            let name = input.str()?;
            let kind = ComponentKind::from_name(&name)
                .ok_or_else(|| input.error(format!("unknown built-in component {name}")))?;
            let mut body = input.nested()?;
            let component =
                ComponentData::decode_if_known_with(kind, &mut body, pixels).map_err(|error| {
                    if kind == ComponentKind::RasterTile2D {
                        CodecError::new(
                            format!(
                                "the pixels of \"{}\" cannot be read: {}",
                                entity.name, error.message
                            ),
                            error.offset,
                        )
                    } else {
                        error
                    }
                })?;
            match component {
                Some(component) => {
                    entity.projections.insert(Projection::of_kind(kind));
                    entity.components.insert(kind, component);
                }
                None => {
                    entity.unread.components.insert(kind, body.rest().to_vec());
                }
            }
        }
        if !base.is_empty() {
            let kind = ComponentKind::from_name(&base)
                .filter(|kind| {
                    entity.components.contains_key(kind)
                        || entity.unread.components.contains_key(kind)
                })
                .ok_or_else(|| input.error(format!("missing base component {base}")))?;
            if entity.components.contains_key(&kind) {
                entity.base = Some(kind);
            } else {
                entity.unread.base = Some(kind);
            }
        }
        for _ in 0..input.len(2)? {
            let key = input.str()?;
            entity.metadata.insert(key, input.str()?);
        }
        entity.properties = Properties::decode(input)?;
        for _ in 0..input.len(3)? {
            let name = input.str()?;
            let version =
                u32::try_from(input.varint()?).map_err(|_| input.error("version overflows"))?;
            let bytes = input.bytes()?;
            let component = registry.decode(&name, version, bytes)?;
            entity.ext.insert(name, component);
        }
        entity.unread.tail = input.rest().to_vec();
        Ok(entity)
    }
}

/// Names an entity in one [`Arena`] at runtime. Numbers are never reused,
/// so a removed entity's handle stays dead.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AssetHandle(u64);

impl std::fmt::Display for AssetHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{}", self.0)
    }
}

/// Every [`Entity`] by [`AssetHandle`] (runtime) and [`EntityId`] (for
/// good), plus the [`RelationStore`] that links them.
#[derive(Clone, Debug, Default)]
pub struct Arena {
    entities: BTreeMap<AssetHandle, Entity>,
    ids: HashMap<EntityId, AssetHandle>,
    relations: RelationStore,
    last: u64,
    revision: u64,
}

include!("entity_arena_add_find_and_remove.rs");

#[cfg(test)]
#[path = "entity_arena_check_behavior.rs"]
mod tests;
