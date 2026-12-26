//! The undoable world: the open documents and the live rice.
//! Every change to either is a [`ReversibleTransaction`] that stores its
//! inverse delta (backbone rule 2).

use std::collections::BTreeMap;

use sue_core::{Document, EntityId, Layer, ReversibleTransaction, TxnError};
use sue_rice::RiceSchema;

/// Everything an undo tree can change.
#[derive(Debug, Default)]
pub struct World {
    /// The open documents, each named for good.
    pub documents: BTreeMap<EntityId, Document>,
    /// The live rice.
    pub rice: RiceSchema,
    /// The document being worked on.
    pub current: Option<EntityId>,
    /// Stands in while no document is open.
    empty: Document,
    /// Goes up whenever a document may have changed.
    revision: u64,
}

impl World {
    /// Goes up whenever a document was handed out to be changed, so saving
    /// can tell changed work from unchanged.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Replaces every open document (a project was opened); the first one
    /// becomes the current one. Returns their ids in the order given.
    pub fn replace(&mut self, documents: Vec<Document>) -> Vec<EntityId> {
        self.documents.clear();
        let ids: Vec<EntityId> = documents
            .into_iter()
            .map(|document| self.open(document))
            .collect();
        self.current = ids.first().copied();
        ids
    }

    /// The layer `id`, in whichever open document holds it.
    #[must_use]
    pub fn layer(&self, id: EntityId) -> Option<&Layer> {
        self.documents.values().find_map(|document| document.layer(id))
    }

    /// The document being worked on, or an empty one.
    #[must_use]
    pub fn current(&self) -> &Document {
        self.current
            .and_then(|id| self.documents.get(&id))
            .unwrap_or(&self.empty)
    }

    /// The document being worked on, to change it.
    pub fn current_mut(&mut self) -> &mut Document {
        self.revision += 1;
        match self.current.and_then(|id| self.documents.get_mut(&id)) {
            Some(document) => document,
            None => &mut self.empty,
        }
    }

    /// Adds an open document and returns the id it is known by.
    pub fn open(&mut self, document: Document) -> EntityId {
        let id = EntityId::new();
        self.revision += 1;
        self.documents.insert(id, document);
        id
    }

    /// The open document `id`, to change it.
    ///
    /// # Errors
    /// No document with that id is open.
    pub fn document_mut(&mut self, id: EntityId) -> Result<&mut Document, TxnError> {
        self.revision += 1;
        self.documents
            .get_mut(&id)
            .ok_or_else(|| TxnError::new("the document is not open"))
    }
}

/// Lifts a transaction on one document onto the [`World`].
#[derive(Debug)]
pub struct DocumentEdit<X> {
    /// The document it changes.
    pub document: EntityId,
    /// The change.
    pub edit: X,
}

impl<X: ReversibleTransaction<Document>> ReversibleTransaction<World> for DocumentEdit<X> {
    fn label(&self) -> String {
        self.edit.label()
    }

    fn apply(&mut self, world: &mut World) -> Result<(), TxnError> {
        self.edit.apply(world.document_mut(self.document)?)
    }

    fn revert(&mut self, world: &mut World) -> Result<(), TxnError> {
        self.edit.revert(world.document_mut(self.document)?)
    }
}

/// Lifts a rice transaction onto the [`World`].
#[derive(Debug)]
pub struct RiceEdit<X>(pub X);

impl<X: ReversibleTransaction<RiceSchema>> ReversibleTransaction<World> for RiceEdit<X> {
    fn label(&self) -> String {
        self.0.label()
    }

    fn apply(&mut self, world: &mut World) -> Result<(), TxnError> {
        self.0.apply(&mut world.rice)
    }

    fn revert(&mut self, world: &mut World) -> Result<(), TxnError> {
        self.0.revert(&mut world.rice)
    }
}

/// Several world transactions as one undo step (the kernel's generic
/// [`sue_core::txn::Batch`]).
pub type Batch = sue_core::txn::Batch<World>;

#[cfg(test)]
mod tests {
    use super::*;
    use sue_core::txn::Rename;
    use sue_core::{Layer, LayerContent, UndoStack};

    #[test]
    fn a_document_edit_undoes_in_its_own_document() {
        let layer = Layer::new("before", LayerContent::Paper);
        let id = layer.id;
        let mut world = World::default();
        let document = world.open(Document {
            layers: vec![layer],
            ..Document::default()
        });
        let mut history = UndoStack::new();
        history
            .apply(
                &mut world,
                DocumentEdit {
                    document,
                    edit: Rename::new(id, "after"),
                },
            )
            .unwrap();
        history.undo(&mut world).unwrap();
        assert_eq!(world.documents[&document].layer(id).unwrap().name, "before");
    }
}
