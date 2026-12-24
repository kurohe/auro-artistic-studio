impl Arena {
    /// An empty arena.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of live entities.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entities.len()
    }

    /// `true` if no entity is live.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }

    /// Increases on every change (spawn, despawn, mutable access, relation
    /// edit), so "is the document modified" and "is this cache stale" are
    /// one comparison.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision
    }

    fn bump(&mut self) -> u64 {
        self.revision += 1;
        self.revision
    }

    /// Creates an entity named `name` whose base component is `base`.
    pub fn spawn(
        &mut self,
        name: impl Into<String>,
        base: impl Into<ComponentData>,
    ) -> AssetHandle {
        self.insert(Entity::new(name, base))
    }

    /// Puts an entity into the arena. If its id is nil or already taken, it
    /// gets a fresh id (see [`Self::insert_keep_id`] to refuse instead).
    pub fn insert(&mut self, mut entity: Entity) -> AssetHandle {
        if entity.id.is_nil() || self.ids.contains_key(&entity.id) {
            entity.id = EntityId::new();
        }
        self.place(entity)
    }

    /// Puts an entity into the arena under its own id.
    ///
    /// # Errors
    /// [`CoreError::DuplicateId`] if the id is nil or taken.
    pub fn insert_keep_id(&mut self, entity: Entity) -> Result<AssetHandle, CoreError> {
        if entity.id.is_nil() || self.ids.contains_key(&entity.id) {
            return Err(CoreError::DuplicateId(entity.id));
        }
        Ok(self.place(entity))
    }

    fn place(&mut self, entity: Entity) -> AssetHandle {
        self.last += 1;
        self.put(AssetHandle(self.last), entity)
    }

    fn put(&mut self, handle: AssetHandle, mut entity: Entity) -> AssetHandle {
        entity.revision = self.bump();
        self.ids.insert(entity.id, handle);
        self.entities.insert(handle, entity);
        handle
    }

    /// Puts back a despawned entity under its old `handle`, so later edits
    /// that name it still apply (redo). If the handle or the id is taken,
    /// the entity is inserted as a new one.
    pub fn restore(&mut self, handle: AssetHandle, entity: Entity) -> AssetHandle {
        if self.entities.contains_key(&handle) || self.ids.contains_key(&entity.id) {
            return self.insert(entity);
        }
        self.last = self.last.max(handle.0);
        self.put(handle, entity)
    }

    /// Removes an entity and returns it. Every handle to it becomes stale,
    /// and every relation to or from it is dropped (use
    /// [`Self::despawn_with_relations`] to keep them for undo).
    ///
    /// # Errors
    /// [`CoreError::StaleHandle`] if the handle is not live.
    pub fn despawn(&mut self, handle: AssetHandle) -> Result<Entity, CoreError> {
        self.despawn_with_relations(handle)
            .map(|(entity, _)| entity)
    }

    /// Removes an entity and the relations that touch it, returning both.
    ///
    /// # Errors
    /// [`CoreError::StaleHandle`] if the handle is not live.
    pub fn despawn_with_relations(
        &mut self,
        handle: AssetHandle,
    ) -> Result<(Entity, Vec<Relation>), CoreError> {
        let entity = self
            .entities
            .remove(&handle)
            .ok_or(CoreError::StaleHandle(handle))?;
        self.ids.remove(&entity.id);
        let relations = self.relations.remove_involving(entity.id);
        self.bump();
        Ok((entity, relations))
    }

    /// `true` if `handle` refers to a live entity.
    #[must_use]
    pub fn contains(&self, handle: AssetHandle) -> bool {
        self.get(handle).is_ok()
    }

    /// The entity behind `handle`.
    ///
    /// # Errors
    /// [`CoreError::StaleHandle`] if the handle is not live.
    pub fn get(&self, handle: AssetHandle) -> Result<&Entity, CoreError> {
        self.entities
            .get(&handle)
            .ok_or(CoreError::StaleHandle(handle))
    }

    /// The entity behind `handle`, mutably. This marks it changed.
    ///
    /// # Errors
    /// [`CoreError::StaleHandle`] if the handle is not live.
    pub fn get_mut(&mut self, handle: AssetHandle) -> Result<&mut Entity, CoreError> {
        let revision = self.revision + 1;
        let entity = self
            .entities
            .get_mut(&handle)
            .ok_or(CoreError::StaleHandle(handle))?;
        entity.revision = revision;
        self.revision = revision;
        Ok(entity)
    }

    /// The handle of the entity with `id`, if it is live.
    #[must_use]
    pub fn handle_of(&self, id: EntityId) -> Option<AssetHandle> {
        self.ids.get(&id).copied()
    }

    /// The entity with `id`.
    ///
    /// # Errors
    /// [`CoreError::UnknownId`] if no live entity has it.
    pub fn get_by_id(&self, id: EntityId) -> Result<&Entity, CoreError> {
        let handle = self.handle_of(id).ok_or(CoreError::UnknownId(id))?;
        self.get(handle)
    }

    /// The entity with `id`, mutably. This marks it changed.
    ///
    /// # Errors
    /// [`CoreError::UnknownId`] if no live entity has it.
    pub fn get_by_id_mut(&mut self, id: EntityId) -> Result<&mut Entity, CoreError> {
        let handle = self.handle_of(id).ok_or(CoreError::UnknownId(id))?;
        self.get_mut(handle)
    }

    /// The relations between entities.
    #[must_use]
    pub fn relations(&self) -> &RelationStore {
        &self.relations
    }

    /// Adds or updates a relation between two live entities, returning the
    /// edge it replaced.
    ///
    /// # Errors
    /// [`CoreError::UnknownId`] for a missing end, or [`CoreError::Relation`]
    /// if the edge breaks a tree.
    pub fn relate(&mut self, relation: Relation) -> Result<Option<Relation>, CoreError> {
        for id in [relation.from, relation.to] {
            if !self.ids.contains_key(&id) {
                return Err(CoreError::UnknownId(id));
            }
        }
        let previous = self
            .relations
            .get(relation.from, &relation.kind, relation.to);
        self.relations
            .insert(relation)
            .map_err(CoreError::Relation)?;
        self.bump();
        Ok(previous)
    }

    /// Removes a relation, returning it.
    pub fn unrelate(&mut self, from: EntityId, kind: &str, to: EntityId) -> Option<Relation> {
        let removed = self.relations.remove(from, kind, to);
        if removed.is_some() {
            self.bump();
        }
        removed
    }

    /// Registers a tree kind (one parent, no cycles) for this document.
    pub fn add_tree_kind(&mut self, kind: impl Into<String>) {
        self.relations.add_tree_kind(kind);
    }

    /// Checks that `projection` could be attached to `handle` with a component
    /// of `kind`, without changing anything.
    ///
    /// # Errors
    /// The same errors [`Arena::attach_projection`] would return.
    pub fn check_attach(
        &self,
        handle: AssetHandle,
        projection: Projection,
        kind: ComponentKind,
    ) -> Result<(), CoreError> {
        if kind != projection.native_kind() {
            return Err(CoreError::ProjectionMismatch {
                projection,
                found: kind,
            });
        }
        let entity = self.get(handle)?;
        if entity.projections.contains(projection) || entity.components.contains_key(&kind) {
            return Err(CoreError::AlreadyProjected { handle, projection });
        }
        Ok(())
    }

    /// Attaches `projection` by adding `component` next to the existing ones.
    /// Existing buffers are neither copied, moved on the heap, nor mutated.
    /// An entity without a base takes this component as its base.
    ///
    /// # Errors
    /// [`CoreError::ProjectionMismatch`], [`CoreError::AlreadyProjected`] or
    /// [`CoreError::StaleHandle`].
    pub fn attach_projection(
        &mut self,
        handle: AssetHandle,
        projection: Projection,
        component: ComponentData,
    ) -> Result<(), CoreError> {
        let kind = component.kind();
        self.check_attach(handle, projection, kind)?;
        let entity = self.get_mut(handle)?;
        entity.components.insert(kind, component);
        entity.projections.insert(projection);
        if entity.base.is_none() {
            entity.base = Some(kind);
        }
        Ok(())
    }

    /// Detaches `projection` and returns its component, so the change can be
    /// reverted.
    ///
    /// # Errors
    /// [`CoreError::CannotDetachBase`], [`CoreError::NotProjected`] or
    /// [`CoreError::StaleHandle`].
    pub fn detach_projection(
        &mut self,
        handle: AssetHandle,
        projection: Projection,
    ) -> Result<ComponentData, CoreError> {
        let entity = self.get_mut(handle)?;
        let kind = projection.native_kind();
        if Some(kind) == entity.base {
            return Err(CoreError::CannotDetachBase { handle, projection });
        }
        let component = entity
            .components
            .remove(&kind)
            .ok_or(CoreError::NotProjected { handle, projection })?;
        entity.projections.remove(projection);
        Ok(component)
    }

    /// Every live entity with its handle, oldest first.
    pub fn iter(&self) -> impl Iterator<Item = (AssetHandle, &Entity)> {
        self.entities
            .iter()
            .map(|(handle, entity)| (*handle, entity))
    }

    /// Handles of every live entity of `class`.
    pub fn with_class<'a>(&'a self, class: &'a str) -> impl Iterator<Item = AssetHandle> + 'a {
        self.iter()
            .filter(move |(_, entity)| entity.class == class)
            .map(|(handle, _)| handle)
    }

    /// Approximate heap footprint of all component payloads, in bytes.
    #[must_use]
    pub fn heap_bytes(&self) -> usize {
        self.iter().map(|(_, entity)| entity.heap_bytes()).sum()
    }

    /// Writes every live entity (oldest first) and every relation.
    pub fn encode(&self, out: &mut Writer) {
        self.encode_where(out, &|_| true);
    }

    /// Writes the entities `keep` accepts and the relations between them
    /// (an app's own scratch entities stay out of documents).
    pub fn encode_where(&self, out: &mut Writer, keep: &dyn Fn(&Entity) -> bool) {
        self.encode_where_with(out, keep, None);
    }

    /// As [`Self::encode_where`], the rasters by reference into `pixels`,
    /// the pixel store of the file being written.
    pub(crate) fn encode_where_with(
        &self,
        out: &mut Writer,
        keep: &dyn Fn(&Entity) -> bool,
        mut pixels: Option<&mut PixelWriter<'_>>,
    ) {
        let kept: Vec<&Entity> = self
            .iter()
            .map(|(_, entity)| entity)
            .filter(|entity| keep(entity))
            .collect();
        out.len(kept.len());
        for entity in &kept {
            out.nested(|out| entity.encode_with(out, pixels.as_deref_mut()));
        }
        if kept.len() == self.len() {
            self.relations.encode(out);
            return;
        }
        let ids: std::collections::BTreeSet<EntityId> =
            kept.iter().map(|entity| entity.id).collect();
        let mut relations = RelationStore::new();
        for kind in self.relations.tree_kinds() {
            relations.add_tree_kind(kind);
        }
        for relation in self.relations.iter() {
            if ids.contains(&relation.from) && ids.contains(&relation.to) {
                // Valid in the full store, so valid in a subset of it.
                let _ = relations.insert(relation);
            }
        }
        relations.encode(out);
    }

    /// Reads an arena written by [`Self::encode`]. Handles are new; ids are
    /// kept.
    ///
    /// # Errors
    /// If the bytes are malformed or two entities share an id.
    pub fn decode(
        input: &mut Reader<'_>,
        registry: &ComponentRegistry,
    ) -> Result<Self, CodecError> {
        Self::decode_with(input, registry, None)
    }

    /// As [`Self::decode`], reading rasters written by reference from
    /// `pixels`, the pixel store of the file being read.
    pub(crate) fn decode_with(
        input: &mut Reader<'_>,
        registry: &ComponentRegistry,
        pixels: Option<&PixelReader<'_>>,
    ) -> Result<Self, CodecError> {
        let count = input.len(1)?;
        let mut arena = Self::new();
        for _ in 0..count {
            let mut body = input.nested()?;
            let entity = Entity::decode_with(&mut body, registry, pixels)?;
            arena
                .insert_keep_id(entity)
                .map_err(|error| input.error(error.to_string()))?;
        }
        let relations = RelationStore::decode(input)?;
        for relation in relations.iter() {
            if !arena.ids.contains_key(&relation.from) || !arena.ids.contains_key(&relation.to) {
                return Err(input.error("a relation names a missing entity"));
            }
        }
        arena.relations = relations;
        Ok(arena)
    }
}
