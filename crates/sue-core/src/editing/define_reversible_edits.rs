//! Reversible transactions over a [`Document`]. Each stores only its
//! delta and names layers by [`EntityId`].

use std::fmt;

use crate::{
    Absorbed, CoreError, Document, EntityId, Layer, LayerContent, PixelFormat, RasterTile2D,
    ReversibleTransaction, StringBuffer, TxnError, Value,
};

fn layer_mut(document: &mut Document, id: EntityId) -> Result<&mut Layer, CoreError> {
    document.layer_mut(id).ok_or(CoreError::UnknownId(id))
}

fn text_mut(document: &mut Document, id: EntityId) -> Result<&mut StringBuffer, TxnError> {
    match &mut layer_mut(document, id)?.content {
        LayerContent::Text(text) => Ok(text),
        _ => Err(TxnError::new("the layer holds no text")),
    }
}

/// Inserts text into an layer's `StringBuffer`.
#[derive(Clone, Debug)]
pub struct InsertText {
    id: EntityId,
    offset: usize,
    text: String,
}

impl InsertText {
    /// Inserts `text` at byte `offset` of `id`'s text.
    pub fn new(id: EntityId, offset: usize, text: impl Into<String>) -> Self {
        Self {
            id,
            offset,
            text: text.into(),
        }
    }
}

impl ReversibleTransaction<Document> for InsertText {
    fn label(&self) -> String {
        format!("Insert {} character(s)", self.text.chars().count())
    }

    fn apply(&mut self, document: &mut Document) -> Result<(), TxnError> {
        text_mut(document, self.id)?.insert(self.offset, &self.text)?;
        Ok(())
    }

    fn revert(&mut self, document: &mut Document) -> Result<(), TxnError> {
        let range = self.offset..self.offset + self.text.len();
        text_mut(document, self.id)?.remove(range)?;
        Ok(())
    }
}

/// One step of a [`TextEdits`] group, in byte offsets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextOp {
    /// `text` was inserted at `offset`.
    Insert {
        /// Byte offset.
        offset: usize,
        /// The inserted text.
        text: String,
    },
    /// `text` was removed from `offset`.
    Delete {
        /// Byte offset.
        offset: usize,
        /// The removed text, the delta that brings it back.
        text: String,
    },
}

impl TextOp {
    fn apply(&self, buffer: &mut StringBuffer) -> Result<(), TxnError> {
        match self {
            Self::Insert { offset, text } => buffer.insert(*offset, text)?,
            Self::Delete { offset, text } => {
                buffer.remove(*offset..*offset + text.len())?;
            }
        }
        Ok(())
    }

    fn revert(&self, buffer: &mut StringBuffer) -> Result<(), TxnError> {
        match self {
            Self::Insert { offset, text } => {
                buffer.remove(*offset..*offset + text.len())?;
            }
            Self::Delete { offset, text } => buffer.insert(*offset, text)?,
        }
        Ok(())
    }
}

/// A run of typing in one text layer, recorded as the inserts and deletes
/// that happened, so one undo step takes back a burst of typing exactly.
#[derive(Clone, Debug)]
pub struct TextEdits {
    id: EntityId,
    ops: Vec<TextOp>,
}

impl TextEdits {
    /// An empty group for `id`.
    #[must_use]
    pub fn new(id: EntityId) -> Self {
        Self {
            id,
            ops: Vec::new(),
        }
    }

    /// The layer the group edits.
    #[must_use]
    pub fn id(&self) -> EntityId {
        self.id
    }

    /// Adds a step that already happened.
    pub fn push(&mut self, op: TextOp) {
        self.ops.push(op);
    }

    /// The recorded steps, oldest first.
    #[must_use]
    pub fn ops(&self) -> &[TextOp] {
        &self.ops
    }

    /// `true` if nothing was recorded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ops.is_empty()
    }
}

impl ReversibleTransaction<Document> for TextEdits {
    fn label(&self) -> String {
        let typed: usize = self
            .ops
            .iter()
            .map(|op| match op {
                TextOp::Insert { text, .. } => text.chars().count(),
                TextOp::Delete { .. } => 0,
            })
            .sum();
        let deleted: usize = self
            .ops
            .iter()
            .map(|op| match op {
                TextOp::Delete { text, .. } => text.chars().count(),
                TextOp::Insert { .. } => 0,
            })
            .sum();
        match (typed, deleted) {
            (0, deleted) => format!("Delete {deleted} character(s)"),
            (typed, 0) => format!("Type {typed} character(s)"),
            (typed, deleted) => format!("Edit text (+{typed} -{deleted})"),
        }
    }

    fn apply(&mut self, document: &mut Document) -> Result<(), TxnError> {
        let buffer = text_mut(document, self.id)?;
        for (done, op) in self.ops.iter().enumerate() {
            if let Err(error) = op.apply(buffer) {
                // Atomic: take back what already went in.
                for op in self.ops[..done].iter().rev() {
                    let _ = op.revert(buffer);
                }
                return Err(error);
            }
        }
        Ok(())
    }

    fn revert(&mut self, document: &mut Document) -> Result<(), TxnError> {
        let buffer = text_mut(document, self.id)?;
        for (undone, op) in self.ops.iter().rev().enumerate() {
            if let Err(error) = op.revert(buffer) {
                let count = self.ops.len();
                for op in &self.ops[count - undone..] {
                    let _ = op.apply(buffer);
                }
                return Err(error);
            }
        }
        Ok(())
    }
}

/// Several transactions as one undo step, applied in order and reverted in
/// reverse; a failure part way takes back what already went in.
pub struct Batch<T> {
    label: String,
    steps: Vec<Box<dyn ReversibleTransaction<T>>>,
}

impl<T> fmt::Debug for Batch<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Batch")
            .field("label", &self.label)
            .field("steps", &self.steps.len())
            .finish()
    }
}

impl<T> Batch<T> {
    /// An empty batch.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            steps: Vec::new(),
        }
    }

    /// Adds a step.
    #[must_use]
    pub fn then<X: ReversibleTransaction<T> + 'static>(mut self, step: X) -> Self {
        self.steps.push(Box::new(step));
        self
    }

    /// Adds a boxed step.
    pub fn push(&mut self, step: Box<dyn ReversibleTransaction<T>>) {
        self.steps.push(step);
    }

    /// Number of steps.
    #[must_use]
    pub fn len(&self) -> usize {
        self.steps.len()
    }

    /// `true` if there are no steps.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }
}

impl<T> ReversibleTransaction<T> for Batch<T> {
    fn label(&self) -> String {
        self.label.clone()
    }

    fn apply(&mut self, target: &mut T) -> Result<(), TxnError> {
        for done in 0..self.steps.len() {
            if let Err(error) = self.steps[done].apply(target) {
                for step in self.steps[..done].iter_mut().rev() {
                    let _ = step.revert(target);
                }
                return Err(error);
            }
        }
        Ok(())
    }

    fn revert(&mut self, target: &mut T) -> Result<(), TxnError> {
        let count = self.steps.len();
        for undone in 0..count {
            let index = count - 1 - undone;
            if let Err(error) = self.steps[index].revert(target) {
                for step in &mut self.steps[index + 1..] {
                    let _ = step.apply(target);
                }
                return Err(error);
            }
        }
        Ok(())
    }
}

/// Puts a layer into a folder, or at the top level with no `parent`.
#[derive(Debug)]
pub struct AddLayer {
    parent: Option<EntityId>,
    index: usize,
    id: EntityId,
    layer: Option<Layer>,
}

impl AddLayer {
    /// Adds `layer` at `index` (bottom first) under `parent`.
    #[must_use]
    pub fn new(parent: Option<EntityId>, index: usize, layer: Layer) -> Self {
        Self {
            parent,
            index,
            id: layer.id,
            layer: Some(layer),
        }
    }
}

impl ReversibleTransaction<Document> for AddLayer {
    fn label(&self) -> String {
        "Add layer".to_owned()
    }

    fn apply(&mut self, document: &mut Document) -> Result<(), TxnError> {
        if document.layer(self.id).is_some() {
            return Err(CoreError::DuplicateId(self.id).into());
        }
        let siblings = document
            .children_mut(self.parent)
            .ok_or_else(|| TxnError::new("no such folder"))?;
        if self.index > siblings.len() {
            return Err(TxnError::new("the position is past the end"));
        }
        if let Some(layer) = self.layer.take() {
            siblings.insert(self.index, layer);
        }
        Ok(())
    }

    fn revert(&mut self, document: &mut Document) -> Result<(), TxnError> {
        self.layer = Some(document.remove(self.id).ok_or(CoreError::UnknownId(self.id))?);
        Ok(())
    }
}

/// Removes a layer, with everything inside it.
#[derive(Debug)]
pub struct RemoveLayer {
    id: EntityId,
    stash: Option<(Option<EntityId>, usize, Layer)>,
}

impl RemoveLayer {
    /// Removes `id`.
    #[must_use]
    pub fn new(id: EntityId) -> Self {
        Self { id, stash: None }
    }
}

impl ReversibleTransaction<Document> for RemoveLayer {
    fn label(&self) -> String {
        "Remove layer".to_owned()
    }

    fn apply(&mut self, document: &mut Document) -> Result<(), TxnError> {
        let (parent, index) = document
            .position(self.id)
            .ok_or(CoreError::UnknownId(self.id))?;
        let layer = document
            .remove(self.id)
            .ok_or(CoreError::UnknownId(self.id))?;
        self.stash = Some((parent, index, layer));
        Ok(())
    }

    fn revert(&mut self, document: &mut Document) -> Result<(), TxnError> {
        let (parent, index, layer) = self
            .stash
            .take()
            .ok_or_else(|| TxnError::new("nothing was removed"))?;
        document
            .children_mut(parent)
            .ok_or_else(|| TxnError::new("no such folder"))?
            .insert(index, layer);
        Ok(())
    }
}

/// Sets (or, with `None`, removes) one property of a layer.
#[derive(Debug)]
pub struct SetProperty {
    id: EntityId,
    key: String,
    value: Option<Value>,
}

impl SetProperty {
    /// Sets `key` of `id` to `value`.
    pub fn new(id: EntityId, key: impl Into<String>, value: impl Into<Value>) -> Self {
        Self {
            id,
            key: key.into(),
            value: Some(value.into()),
        }
    }

    /// Removes `key` of `id`.
    pub fn remove(id: EntityId, key: impl Into<String>) -> Self {
        Self {
            id,
            key: key.into(),
            value: None,
        }
    }

    // Applying and reverting are the same swap.
    fn swap(&mut self, document: &mut Document) -> Result<(), TxnError> {
        let properties = &mut layer_mut(document, self.id)?.properties;
        self.value = match self.value.take() {
            Some(value) => properties.set(self.key.clone(), value),
            None => properties.remove(&self.key),
        };
        Ok(())
    }
}

impl ReversibleTransaction<Document> for SetProperty {
    fn label(&self) -> String {
        format!("Set {}", self.key)
    }

    fn apply(&mut self, document: &mut Document) -> Result<(), TxnError> {
        self.swap(document)
    }

    fn revert(&mut self, document: &mut Document) -> Result<(), TxnError> {
        self.swap(document)
    }
}

/// Sets (or, with `None`, removes) one property of the picture itself.
#[derive(Debug)]
pub struct SetPictureProperty {
    key: String,
    value: Option<Value>,
}

impl SetPictureProperty {
    /// Sets `key` to `value`.
    pub fn new(key: impl Into<String>, value: impl Into<Value>) -> Self {
        Self {
            key: key.into(),
            value: Some(value.into()),
        }
    }

    /// Removes `key`.
    pub fn remove(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: None,
        }
    }

    // Applying and reverting are the same swap.
    fn swap(&mut self, document: &mut Document) {
        let properties = &mut document.properties;
        self.value = match self.value.take() {
            Some(value) => properties.set(self.key.clone(), value),
            None => properties.remove(&self.key),
        };
    }
}

impl ReversibleTransaction<Document> for SetPictureProperty {
    fn label(&self) -> String {
        format!("Set {}", self.key)
    }

    fn apply(&mut self, document: &mut Document) -> Result<(), TxnError> {
        self.swap(document);
        Ok(())
    }

    fn revert(&mut self, document: &mut Document) -> Result<(), TxnError> {
        self.swap(document);
        Ok(())
    }
}

/// Replaces all of a raster layer's pixels, which may change its size.
#[derive(Debug)]
pub struct SetPixels {
    id: EntityId,
    tile: RasterTile2D,
    label: String,
}

impl SetPixels {
    /// Gives `id` the pixels `tile`, as an undo step named `label`.
    pub fn new(id: EntityId, tile: RasterTile2D, label: impl Into<String>) -> Self {
        Self {
            id,
            tile,
            label: label.into(),
        }
    }

    fn swap(&mut self, document: &mut Document) -> Result<(), TxnError> {
        let LayerContent::Raster(raster) = &mut layer_mut(document, self.id)?.content else {
            return Err(TxnError::new("the layer has no raster"));
        };
        std::mem::swap(raster, &mut self.tile);
        Ok(())
    }
}

impl ReversibleTransaction<Document> for SetPixels {
    fn label(&self) -> String {
        self.label.clone()
    }

    fn apply(&mut self, document: &mut Document) -> Result<(), TxnError> {
        self.swap(document)
    }

    fn revert(&mut self, document: &mut Document) -> Result<(), TxnError> {
        self.swap(document)
    }
}

/// Replaces what a selection layer keeps.
#[derive(Debug)]
pub struct SetAbsorbed {
    id: EntityId,
    pieces: Vec<Absorbed>,
}

impl SetAbsorbed {
    /// Gives `id` the kept `pieces`.
    #[must_use]
    pub fn new(id: EntityId, pieces: Vec<Absorbed>) -> Self {
        Self { id, pieces }
    }

    fn swap(&mut self, document: &mut Document) -> Result<(), TxnError> {
        std::mem::swap(&mut layer_mut(document, self.id)?.absorbed, &mut self.pieces);
        Ok(())
    }
}

impl ReversibleTransaction<Document> for SetAbsorbed {
    fn label(&self) -> String {
        "Set selection".to_owned()
    }

    fn apply(&mut self, document: &mut Document) -> Result<(), TxnError> {
        self.swap(document)
    }

    fn revert(&mut self, document: &mut Document) -> Result<(), TxnError> {
        self.swap(document)
    }
}

/// Renames a layer.
#[derive(Debug)]
pub struct Rename {
    id: EntityId,
    name: String,
}

impl Rename {
    /// Renames `id` to `name`.
    pub fn new(id: EntityId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
        }
    }

    fn swap(&mut self, document: &mut Document) -> Result<(), TxnError> {
        let layer = layer_mut(document, self.id)?;
        std::mem::swap(&mut layer.name, &mut self.name);
        Ok(())
    }
}

impl ReversibleTransaction<Document> for Rename {
    fn label(&self) -> String {
        format!("Rename to {}", self.name)
    }

    fn apply(&mut self, document: &mut Document) -> Result<(), TxnError> {
        self.swap(document)
    }

    fn revert(&mut self, document: &mut Document) -> Result<(), TxnError> {
        self.swap(document)
    }
}

include!("reversible_edits_patch_raster_pixels.rs");

#[cfg(test)]
#[path = "reversible_edits_check_undo_and_redo.rs"]
mod tests;
