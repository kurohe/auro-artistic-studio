//! Sue's own project files. Delete this folder to remove it.

use super::*;

/// Where these handlers stand among the others: lower is asked first.
pub(crate) const ORDER: u8 = 10;

/// Adds these handlers to the registry.
pub(crate) fn register(formats: &mut FormatRegistry, _registry: &mut Option<ComponentRegistry>) {
    formats.register(SueFormat::new(_registry.take().unwrap_or_default()));
}

/// Sue's own project files.
#[derive(Debug, Default)]
pub struct SueFormat {
    registry: ComponentRegistry,
}

impl SueFormat {
    /// Reads components through `registry` (unknown ones stay opaque).
    #[must_use]
    pub fn new(registry: ComponentRegistry) -> Self {
        Self { registry }
    }
}

impl FormatHandler for SueFormat {
    fn info(&self) -> FormatInfo {
        FormatInfo {
            id: "sue",
            name: "Auro Artistic Studio project",
            extensions: &["sue"],
            mime: "application/x-sue",
            category: "Project",
        }
    }

    fn sniff(&self, head: &[u8]) -> bool {
        SueFile::sniff(head)
    }

    fn can_import(&self) -> bool {
        true
    }

    fn import(
        &self,
        bytes: &[u8],
        _name: &str,
        _options: &Properties,
    ) -> Result<Bundle, FormatError> {
        let mut arena = SueFile::from_bytes(bytes)?.arena(&self.registry)?;
        let relations = arena.relations().iter().collect();
        let handles: Vec<_> = arena.iter().map(|(handle, _)| handle).collect();
        // Move the entities out; nothing is copied.
        let entities = handles
            .into_iter()
            .filter_map(|handle| arena.despawn(handle).ok())
            .collect();
        Ok(Bundle {
            entities,
            relations,
        })
    }

    fn can_export(&self, _entity: &Entity) -> bool {
        true
    }

    fn export(
        &self,
        arena: &Arena,
        ids: &[EntityId],
        _options: &Properties,
    ) -> Result<Vec<u8>, FormatError> {
        let bundle = Bundle::copy_from(arena, ids, true)?;
        let mut out = Arena::new();
        for entity in bundle.entities {
            out.insert_keep_id(entity)?;
        }
        for relation in bundle.relations {
            out.relate(relation)?;
        }
        let mut file = SueFile::new();
        file.set_arena(&out);
        Ok(file.to_bytes())
    }
}
