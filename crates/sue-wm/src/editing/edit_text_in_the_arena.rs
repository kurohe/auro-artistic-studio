//! Text editing over the arena. [`ArenaText`] lets an `egui::TextEdit` edit
//! an entity's `StringBuffer` in place (no copy of the text, backbone rule 5) while it
//! records every insert and delete. [`Typing`] groups those deltas into one
//! undo step per burst of typing and records it in the global `UndoStack`,
//! so `Ctrl+Z` and `Ctrl+Y` work the same in every text field (backbone rule 2).
//! Rich text, whose formatting moves with every edit, hands [`Typing`] the
//! formatting as it was when the burst began ([`Typing::record_with`]), so
//! the same undo step puts both back. Typing that is not a text buffer's (a
//! table cell's text) joins the same bursts with [`Typing::hold`].

use std::any::TypeId;
use std::ops::Range;
use std::time::Duration;

use sue_platform::time::Instant;

use egui::TextBuffer;
use egui::text::CharIndex;
use sue_core::txn::{Batch, SetProperty, TextEdits, TextOp};
use sue_core::{EntityId, ReversibleTransaction, StringBuffer, TxnError, UndoStack, Value};

use crate::{DocumentEdit, World};

/// How long a pause ends a burst of typing.
pub const TYPING_PAUSE: Duration = Duration::from_millis(900);

fn byte_of(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map_or(text.len(), |(byte, _)| byte)
}

/// A layer's text, editable by egui, recording what changes.
pub struct ArenaText<'a> {
    buffer: &'a mut StringBuffer,
    ops: &'a mut Vec<TextOp>,
}

impl<'a> ArenaText<'a> {
    /// Wraps `buffer`; changes are appended to `ops`.
    pub fn new(buffer: &'a mut StringBuffer, ops: &'a mut Vec<TextOp>) -> Self {
        Self { buffer, ops }
    }
}

impl TextBuffer for ArenaText<'_> {
    fn is_mutable(&self) -> bool {
        true
    }

    fn as_str(&self) -> &str {
        self.buffer.as_str()
    }

    fn insert_text(&mut self, text: &str, char_index: CharIndex) -> usize {
        let offset = byte_of(self.buffer.as_str(), char_index.0);
        if text.is_empty() || self.buffer.insert(offset, text).is_err() {
            return 0;
        }
        self.ops.push(TextOp::Insert {
            offset,
            text: text.to_owned(),
        });
        text.chars().count()
    }

    fn delete_char_range(&mut self, char_range: Range<CharIndex>) {
        let text = self.buffer.as_str();
        let (start, end) = (
            byte_of(text, char_range.start.0),
            byte_of(text, char_range.end.0),
        );
        if start >= end {
            return;
        }
        if let Ok(removed) = self.buffer.remove(start..end) {
            self.ops.push(TextOp::Delete {
                offset: start,
                text: removed,
            });
        }
    }

    fn type_id(&self) -> TypeId {
        TypeId::of::<ArenaText<'static>>()
    }
}

/// Groups typing into undo steps.
#[derive(Debug, Default)]
pub struct Typing {
    /// The document, the open group and when it last typed.
    pending: Option<(EntityId, TextEdits, Instant)>,
    /// The layer property that changed with the text, as it was when the
    /// open group began.
    before: Option<(EntityId, String, Option<Value>)>,
    /// Typing that is not a text buffer's, made in place: what it edits,
    /// the step that undoes the burst, and when it last typed.
    held: Option<(u64, Held, Instant)>,
}

/// A held burst's undo step, recorded as it is.
struct Held(Box<dyn ReversibleTransaction<World>>);

impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Held").field(&self.0.label()).finish()
    }
}

impl ReversibleTransaction<World> for Held {
    fn label(&self) -> String {
        self.0.label()
    }

    fn apply(&mut self, world: &mut World) -> Result<(), TxnError> {
        self.0.apply(world)
    }

    fn revert(&mut self, world: &mut World) -> Result<(), TxnError> {
        self.0.revert(world)
    }
}

impl Typing {
    /// Records `ops` typed into the layer `layer` of `document` at `now`.
    /// A different layer or a pause first closes the open group.
    pub fn record(
        &mut self,
        history: &mut UndoStack<World>,
        document: EntityId,
        layer: EntityId,
        ops: Vec<TextOp>,
        now: Instant,
    ) {
        if ops.is_empty() {
            return;
        }
        if self.held.is_some() {
            self.flush(history);
        }
        let stale = self.pending.as_ref().is_some_and(|(known, group, last)| {
            *known != document
                || group.id() != layer
                || now.duration_since(*last) >= TYPING_PAUSE
        });
        if stale {
            self.flush(history);
        }
        let (_, group, last) = self
            .pending
            .get_or_insert_with(|| (document, TextEdits::new(layer), now));
        for op in ops {
            group.push(op);
        }
        *last = now;
    }

    /// Records `ops` typed into a layer whose property `key` changed with
    /// them, as rich text marks do: `before` is its value before these ops.
    /// Only the first `before` of a group is kept, so the undo step restores
    /// the property as it was when the burst began.
    #[expect(clippy::too_many_arguments)]
    pub fn record_with(
        &mut self,
        history: &mut UndoStack<World>,
        document: EntityId,
        layer: EntityId,
        ops: Vec<TextOp>,
        key: &str,
        before: Option<Value>,
        now: Instant,
    ) {
        if ops.is_empty() {
            return;
        }
        self.record(history, document, layer, ops, now);
        let same = self
            .before
            .as_ref()
            .is_some_and(|(known, name, _)| *known == layer && name == key);
        if !same {
            self.before = Some((layer, key.to_owned(), before));
        }
    }

    /// Records typing that already happened in place but is not a text
    /// buffer's (a table cell typed in). `key` names what it edits: edits
    /// of one key in a row, without a pause, are one undo step, and `undo`
    /// is the step for the whole burst, so only the first one's is kept
    /// (taken from the state before the burst).
    pub fn hold(
        &mut self,
        history: &mut UndoStack<World>,
        key: u64,
        undo: Box<dyn ReversibleTransaction<World>>,
        now: Instant,
    ) {
        let joins = self.held.as_ref().is_some_and(|(known, _, last)| {
            *known == key && now.duration_since(*last) < TYPING_PAUSE
        });
        if joins {
            if let Some((_, _, last)) = &mut self.held {
                *last = now;
            }
            return;
        }
        self.flush(history);
        self.held = Some((key, Held(undo), now));
    }

    /// Closes the open group into one undo step.
    pub fn flush(&mut self, history: &mut UndoStack<World>) {
        if let Some((_, held, _)) = self.held.take() {
            history.record(held);
        }
        let before = self.before.take();
        if let Some((document, group, _)) = self.pending.take()
            && !group.is_empty()
        {
            match before {
                Some((id, key, value)) => {
                    let label = sue_core::ReversibleTransaction::label(&group);
                    let restore = match value {
                        Some(value) => SetProperty::new(id, key, value),
                        None => SetProperty::remove(id, key),
                    };
                    // Text first, then the property; undone the other way.
                    let edit = Batch::new(label).then(group).then(restore);
                    history.record(DocumentEdit { document, edit });
                }
                None => {
                    history.record(DocumentEdit {
                        document,
                        edit: group,
                    });
                }
            }
        }
    }

    /// Closes the group once typing paused. Returns `true` if it did.
    pub fn flush_if_paused(&mut self, history: &mut UndoStack<World>, now: Instant) -> bool {
        let paused = |last: &Instant| now.duration_since(*last) >= TYPING_PAUSE;
        if self.pending.as_ref().is_some_and(|(_, _, last)| paused(last))
            || self.held.as_ref().is_some_and(|(_, _, last)| paused(last))
        {
            self.flush(history);
            return true;
        }
        false
    }

    /// When the open group will close by itself.
    #[must_use]
    pub fn deadline(&self) -> Option<Instant> {
        self.pending
            .as_ref()
            .map(|(_, _, last)| *last)
            .or(self.held.as_ref().map(|(_, _, last)| *last))
            .map(|last| last + TYPING_PAUSE)
    }

    /// `true` while a group is open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.pending.is_some() || self.held.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sue_core::{Document, Layer, LayerContent};

    #[test]
    fn typing_undoes_in_bursts() {
        let layer = Layer::new("text", LayerContent::Text(StringBuffer::new()));
        let id = layer.id;
        let mut world = World::default();
        let document = world.open(Document {
            layers: vec![layer],
            ..Document::default()
        });
        let mut history = UndoStack::new();
        let mut typing = Typing::default();
        let start = Instant::now();
        for (at, text) in [(start, "a"), (start + TYPING_PAUSE * 2, "b")] {
            let mut ops = Vec::new();
            let layer = world.document_mut(document).unwrap().layer_mut(id).unwrap();
            let LayerContent::Text(buffer) = &mut layer.content else {
                panic!("a text layer");
            };
            ArenaText::new(buffer, &mut ops).insert_text(text, CharIndex(0));
            typing.record(&mut history, document, id, ops, at);
        }
        typing.flush(&mut history);
        assert_eq!(history.len(), 2);
    }
}
