//! Rich text. The characters live in the entity's `StringBuffer`; their
//! formatting lives beside it as [`TextMarks`]: ranges with a kind and a
//! value (bold, a link, a heading level). Features
//! add their own namespaced kinds, all read the same marks, and every text edit keeps them in place.
//!
//! Paragraphs end with a newline, and that newline carries the paragraph's
//! own marks (a heading, a list, the alignment), as a word processor's
//! paragraph mark does: a paragraph mark covers its whole paragraph, newline
//! included, so an empty paragraph keeps its style too. A rich text ends
//! with a newline for the same reason ([`ensure_final_newline`]). Edit with
//! [`TextMarks::insert_text`] and [`TextMarks::delete_text`] and the
//! paragraph marks follow their paragraphs.

use std::ops::Range;

use sue_core::codec::{CodecError, Reader, Writer};
use sue_core::{ComponentType, EntityId, Value};

/// Well-known mark kinds. Features may add their own (namespaced).
pub mod kind {
    /// Bold (value `true`).
    pub const BOLD: &str = "bold";
    /// Italic (value `true`).
    pub const ITALIC: &str = "italic";
    /// Underline (value `true`).
    pub const UNDERLINE: &str = "underline";
    /// Strikethrough (value `true`).
    pub const STRIKE: &str = "strike";
    /// Monospace code (value `true`).
    pub const CODE: &str = "code";
    /// A link: a URL as text, or an entity.
    pub const LINK: &str = "link";
    /// A heading level 1 to 6 over a whole paragraph.
    pub const HEADING: &str = "heading";
    /// A list item: `bullet` or `number`, over a paragraph.
    pub const LIST: &str = "list";
    /// A block quote, over a paragraph.
    pub const QUOTE: &str = "quote";
    /// Font family name.
    pub const FONT: &str = "font";
    /// Font size (a length quantity, usually points).
    pub const SIZE: &str = "size";
    /// Text color.
    pub const COLOR: &str = "color";
    /// A named paragraph style, over a paragraph.
    pub const STYLE: &str = "style";
    /// Paragraph alignment: `left`, `center`, `right` or `justify`.
    pub const ALIGN: &str = "align";
    /// A paragraph's indent from the left, in points (`Float`).
    pub const INDENT: &str = "indent";
}

/// The kinds that belong to whole paragraphs and travel with them.
pub const PARAGRAPH_KINDS: &[&str] = &[
    kind::HEADING,
    kind::LIST,
    kind::QUOTE,
    kind::STYLE,
    kind::ALIGN,
    kind::INDENT,
];

/// `true` if marks of `kind` cover whole paragraphs.
#[must_use]
pub fn is_paragraph_kind(kind: &str) -> bool {
    PARAGRAPH_KINDS.contains(&kind)
}

/// A line break inside a paragraph (Shift+Enter): the line ends, the
/// paragraph goes on.
pub const LINE_BREAK: char = '\u{2028}';

/// The character an embedded entity stands on (an add-on's own mark).
pub const OBJECT: char = '\u{FFFC}';

/// The byte ranges of `text`'s paragraphs, each with its newline. A text
/// that does not end with a newline ends with a paragraph without one; an
/// empty text has no paragraphs.
#[must_use]
pub fn paragraphs(text: &str) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut start = 0;
    for (index, byte) in text.bytes().enumerate() {
        if byte == b'\n' {
            ranges.push(start..index + 1);
            start = index + 1;
        }
    }
    if start < text.len() {
        ranges.push(start..text.len());
    }
    ranges
}

/// The index of the paragraph holding byte `offset` of `text` (the last
/// paragraph for the very end).
#[must_use]
pub fn paragraph_at(text: &str, offset: usize) -> usize {
    let offset = offset.min(text.len());
    let before = text.as_bytes()[..offset]
        .iter()
        .filter(|byte| **byte == b'\n')
        .count();
    let count = paragraphs(text).len();
    before.min(count.saturating_sub(1))
}

/// Adds the newline a rich text ends with, if it is missing. Returns `true`
/// if it added one.
pub fn ensure_final_newline(text: &mut String) -> bool {
    if text.ends_with('\n') {
        false
    } else {
        text.push('\n');
        true
    }
}

/// One paragraph's own marks: kind and value.
type ParagraphMarks = Vec<(String, Value)>;

/// One formatted range, in byte offsets of the text.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    /// The range it covers.
    pub range: Range<usize>,
    /// What it is, e.g. [`kind::BOLD`].
    pub kind: String,
    /// Its value.
    pub value: Value,
    /// `true` if typing at the end extends it (bold does, links do not).
    pub inclusive: bool,
}

impl Mark {
    /// A mark over `range`. Formatting kinds extend when typing at their end.
    pub fn new(range: Range<usize>, kind: impl Into<String>, value: impl Into<Value>) -> Self {
        let kind = kind.into();
        let inclusive = kind != kind::LINK;
        Self {
            range,
            kind,
            value: value.into(),
            inclusive,
        }
    }
}

/// The formatting of an entity's text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextMarks {
    marks: Vec<Mark>,
}

impl TextMarks {
    /// No formatting.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a mark. Empty ranges are ignored.
    pub fn add(&mut self, mark: Mark) {
        if !mark.range.is_empty() {
            self.marks.push(mark);
            self.marks
                .sort_by_key(|mark| (mark.range.start, mark.range.end));
        }
    }

    /// Removes every mark of `kind` from `range`, splitting marks that
    /// stick out on either side. Returns the marks as they were, for undo.
    pub fn clear(&mut self, range: Range<usize>, kind: &str) -> Vec<Mark> {
        let before = self.marks.clone();
        let mut kept = Vec::with_capacity(self.marks.len());
        for mark in self.marks.drain(..) {
            let overlaps = mark.range.start < range.end && range.start < mark.range.end;
            if mark.kind != kind || !overlaps {
                kept.push(mark);
                continue;
            }
            if mark.range.start < range.start {
                let mut left = mark.clone();
                left.range.end = range.start;
                kept.push(left);
            }
            if range.end < mark.range.end {
                let mut right = mark;
                right.range.start = range.end;
                kept.push(right);
            }
        }
        self.marks = kept;
        self.marks
            .sort_by_key(|mark| (mark.range.start, mark.range.end));
        before
    }

    /// Replaces all marks (undo of [`Self::clear`]).
    pub fn restore(&mut self, marks: Vec<Mark>) {
        self.marks = marks;
    }

    /// Every mark, ordered by start.
    #[must_use]
    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }

    /// The marks that cover byte `offset`.
    pub fn at(&self, offset: usize) -> impl Iterator<Item = &Mark> {
        self.marks
            .iter()
            .filter(move |mark| mark.range.contains(&offset))
    }

    /// The value of `kind` at `offset`.
    #[must_use]
    pub fn value_at(&self, offset: usize, kind: &str) -> Option<&Value> {
        self.at(offset)
            .filter(|mark| mark.kind == kind)
            .last()
            .map(|mark| &mark.value)
    }

    /// Keeps marks in place after `len` bytes were inserted at `offset`.
    pub fn on_insert(&mut self, offset: usize, len: usize) {
        for mark in &mut self.marks {
            let Range { start, end } = mark.range;
            if offset <= start {
                mark.range = start + len..end + len;
            } else if offset < end || (offset == end && mark.inclusive) {
                mark.range.end = end + len;
            }
        }
    }

    /// Keeps marks in place after the bytes in `removed` were deleted.
    /// Marks that vanish entirely are dropped.
    pub fn on_delete(&mut self, removed: Range<usize>) {
        let len = removed.len();
        let shift = |position: usize| {
            if position <= removed.start {
                position
            } else if position >= removed.end {
                position - len
            } else {
                removed.start
            }
        };
        for mark in &mut self.marks {
            mark.range = shift(mark.range.start)..shift(mark.range.end);
        }
        self.marks.retain(|mark| !mark.range.is_empty());
    }
}

impl TextMarks {
    /// Every paragraph's own marks, in order. A paragraph takes the last
    /// paragraph mark of each kind that overlaps it.
    fn paragraph_marks(&self, text: &str) -> Vec<ParagraphMarks> {
        let ranges = paragraphs(text);
        let mut table = vec![ParagraphMarks::new(); ranges.len()];
        let starts: Vec<usize> = ranges.iter().map(|range| range.start).collect();
        for mark in &self.marks {
            if !is_paragraph_kind(&mark.kind) {
                continue;
            }
            let first = starts
                .partition_point(|start| *start <= mark.range.start)
                .saturating_sub(1);
            for (index, range) in ranges.iter().enumerate().skip(first) {
                if range.start >= mark.range.end {
                    break;
                }
                if mark.range.start < range.end {
                    let own = &mut table[index];
                    own.retain(|(kind, _)| *kind != mark.kind);
                    own.push((mark.kind.clone(), mark.value.clone()));
                }
            }
        }
        table
    }

    /// Replaces every paragraph mark with one per paragraph of `text`, each
    /// covering its whole paragraph, as `table` says.
    fn set_paragraph_marks(&mut self, text: &str, table: &[ParagraphMarks]) {
        self.marks.retain(|mark| !is_paragraph_kind(&mark.kind));
        for (range, own) in paragraphs(text).into_iter().zip(table) {
            for (kind, value) in own {
                self.marks.push(Mark {
                    range: range.clone(),
                    kind: kind.clone(),
                    value: value.clone(),
                    inclusive: true,
                });
            }
        }
        self.marks
            .sort_by_key(|mark| (mark.range.start, mark.range.end));
    }

    /// The value of paragraph kind `kind` for paragraph `index` of `text`.
    #[must_use]
    pub fn paragraph_value(&self, text: &str, index: usize, kind: &str) -> Option<&Value> {
        let range = paragraphs(text).into_iter().nth(index)?;
        self.marks
            .iter()
            .rev()
            .find(|mark| {
                mark.kind == kind && mark.range.start < range.end && range.start < mark.range.end
            })
            .map(|mark| &mark.value)
    }

    /// Sets (or with `None` clears) paragraph kind `kind` on every
    /// paragraph of `text` that `range` touches.
    pub fn set_paragraphs(
        &mut self,
        text: &str,
        range: Range<usize>,
        kind: &str,
        value: Option<Value>,
    ) {
        let mut table = self.paragraph_marks(text);
        let first = paragraph_at(text, range.start);
        let last = paragraph_at(text, range.end.max(range.start + 1) - 1).max(first);
        for own in table.iter_mut().take(last + 1).skip(first) {
            own.retain(|(known, _)| known != kind);
            if let Some(value) = &value {
                own.push((kind.to_owned(), value.clone()));
            }
        }
        self.set_paragraph_marks(text, &table);
    }

    /// Sets (or with `None` clears) character kind `kind` over `range`.
    pub fn set(&mut self, range: Range<usize>, kind: &str, value: Option<Value>) {
        if range.is_empty() {
            return;
        }
        self.clear(range.clone(), kind);
        if let Some(value) = value {
            self.add(Mark::new(range, kind, value));
        }
        self.normalize();
    }

    /// `true` if every byte of `range` has `kind` set to a true value
    /// (`range` empty: the byte before it, as typing there would get).
    #[must_use]
    pub fn covers(&self, range: Range<usize>, kind: &str) -> bool {
        let truthy = |value: &Value| value.as_bool() != Some(false);
        if range.is_empty() {
            let at = range.start.saturating_sub(1);
            return self.value_at(at, kind).is_some_and(truthy);
        }
        let mut position = range.start;
        let mut spans: Vec<&Mark> = self
            .marks
            .iter()
            .filter(|mark| {
                mark.kind == kind
                    && truthy(&mark.value)
                    && mark.range.start < range.end
                    && range.start < mark.range.end
            })
            .collect();
        spans.sort_by_key(|mark| mark.range.start);
        for mark in spans {
            if mark.range.start > position {
                return false;
            }
            position = position.max(mark.range.end);
        }
        position >= range.end
    }

    /// Joins marks of the same kind and value that touch or overlap.
    pub fn normalize(&mut self) {
        self.marks
            .sort_by(|a, b| (&a.kind, a.range.start).cmp(&(&b.kind, b.range.start)));
        let mut joined: Vec<Mark> = Vec::with_capacity(self.marks.len());
        for mark in self.marks.drain(..) {
            if let Some(last) = joined.last_mut()
                && last.kind == mark.kind
                && last.value == mark.value
                && last.inclusive == mark.inclusive
                && mark.range.start <= last.range.end
                && !is_paragraph_kind(&mark.kind)
            {
                last.range.end = last.range.end.max(mark.range.end);
                continue;
            }
            joined.push(mark);
        }
        joined.retain(|mark| !mark.range.is_empty());
        joined.sort_by_key(|mark| (mark.range.start, mark.range.end));
        self.marks = joined;
    }

    /// The marks inside `range`, moved to start at 0 (what a copy takes).
    #[must_use]
    pub fn slice(&self, range: Range<usize>) -> Self {
        let mut out = Self::new();
        for mark in &self.marks {
            let start = mark.range.start.max(range.start);
            let end = mark.range.end.min(range.end);
            if start < end {
                let mut piece = mark.clone();
                piece.range = start - range.start..end - range.start;
                out.marks.push(piece);
            }
        }
        out
    }

    /// Keeps the marks in place after `inserted` went into `before` at byte
    /// `offset`. Characters typed take the formatting before them; the
    /// paragraphs a newline splits off keep their paragraph's marks.
    /// `source` gives pasted text its own formatting: its character marks,
    /// and its paragraphs' marks for the paragraphs its newlines end.
    pub fn insert_text(
        &mut self,
        before: &str,
        offset: usize,
        inserted: &str,
        source: Option<&Self>,
    ) {
        if inserted.is_empty() {
            return;
        }
        let offset = offset.min(before.len());
        let mut table = self.paragraph_marks(before);
        if table.is_empty() {
            table.push(ParagraphMarks::new());
        }
        let at = paragraph_at(before, offset).min(table.len() - 1);
        let own = table[at].clone();
        let breaks = inserted.bytes().filter(|byte| *byte == b'\n').count();
        let mut added: Vec<ParagraphMarks> = vec![own; breaks];
        if let Some(source) = source {
            let theirs = source.paragraph_marks(inserted);
            for (slot, marks) in added.iter_mut().zip(theirs) {
                *slot = marks;
            }
        }
        // The paragraphs the new newlines end come first; the paragraph's
        // own newline (and its marks) end the last piece.
        for (index, marks) in added.into_iter().enumerate() {
            table.insert(at + index, marks);
        }
        self.on_insert(offset, inserted.len());
        if let Some(source) = source {
            let range = offset..offset + inserted.len();
            let mut kinds: Vec<String> = source
                .marks
                .iter()
                .chain(&self.marks)
                .map(|mark| mark.kind.clone())
                .filter(|kind| !is_paragraph_kind(kind))
                .collect();
            kinds.sort();
            kinds.dedup();
            for kind in kinds {
                self.clear(range.clone(), &kind);
            }
            for mark in &source.marks {
                if !is_paragraph_kind(&mark.kind) {
                    let mut moved = mark.clone();
                    moved.range = mark.range.start + offset..mark.range.end + offset;
                    self.marks.push(moved);
                }
            }
        }
        let mut after = String::with_capacity(before.len() + inserted.len());
        after.push_str(&before[..offset]);
        after.push_str(inserted);
        after.push_str(&before[offset..]);
        table.truncate(paragraphs(&after).len());
        self.set_paragraph_marks(&after, &table);
        self.normalize();
    }

    /// Keeps the marks in place after `range` of `before` was deleted. When
    /// paragraphs join, the joined paragraph keeps the marks of the first,
    /// unless the deletion took that one from its very start (deleting
    /// whole paragraphs leaves the next one as it was).
    pub fn delete_text(&mut self, before: &str, range: Range<usize>) {
        let range = range.start.min(before.len())..range.end.min(before.len());
        if range.is_empty() {
            return;
        }
        let mut table = self.paragraph_marks(before);
        let ranges = paragraphs(before);
        let first = paragraph_at(before, range.start);
        let joins = before.as_bytes()[range.clone()]
            .iter()
            .filter(|byte| **byte == b'\n')
            .count();
        if joins > 0 && first < table.len() {
            let from_start = ranges
                .get(first)
                .is_some_and(|own| own.start == range.start);
            let last = (first + joins).min(table.len() - 1);
            let kept = if from_start {
                table[last].clone()
            } else {
                table[first].clone()
            };
            table.splice(first..=last, [kept]);
        }
        self.on_delete(range.clone());
        let mut after = String::with_capacity(before.len() - range.len());
        after.push_str(&before[..range.start]);
        after.push_str(&before[range.end..]);
        table.truncate(paragraphs(&after).len());
        self.set_paragraph_marks(&after, &table);
        self.normalize();
    }

    /// Fits the marks to `text`: drops what lies past its end and gives each
    /// paragraph one mark of each of its paragraph kinds. For marks made
    /// elsewhere (an import) before they are edited.
    pub fn fit(&mut self, text: &str) {
        let len = text.len();
        for mark in &mut self.marks {
            mark.range.end = mark.range.end.min(len);
            mark.range.start = mark.range.start.min(mark.range.end);
        }
        self.marks.retain(|mark| !mark.range.is_empty());
        let table = self.paragraph_marks(text);
        self.set_paragraph_marks(text, &table);
        self.normalize();
    }
}

impl ComponentType for TextMarks {
    const NAME: &'static str = "sue.text.marks";
    const VERSION: u32 = 1;

    fn encode(&self, out: &mut Writer) {
        out.len(self.marks.len());
        for mark in &self.marks {
            out.varint(mark.range.start as u64);
            out.varint(mark.range.end as u64);
            out.str(&mark.kind);
            mark.value.encode(out);
            out.bool(mark.inclusive);
        }
    }

    fn decode(_version: u32, input: &mut Reader<'_>) -> Result<Self, CodecError> {
        let count = input.len(5)?;
        let mut marks = Vec::with_capacity(count);
        for _ in 0..count {
            let start = usize::try_from(input.varint()?).map_err(|_| input.error("offset"))?;
            let end = usize::try_from(input.varint()?).map_err(|_| input.error("offset"))?;
            if start > end {
                return Err(input.error("mark range is reversed"));
            }
            marks.push(Mark {
                range: start..end,
                kind: input.str()?,
                value: Value::decode(input)?,
                inclusive: input.bool()?,
            });
        }
        Ok(Self { marks })
    }

    fn heap_bytes(&self) -> usize {
        self.marks.len() * size_of::<Mark>()
    }

    fn remap_entities(&mut self, map: &mut dyn FnMut(EntityId) -> EntityId) {
        for mark in &mut self.marks {
            mark.value.remap_entities(map);
        }
    }
}

#[cfg(test)]
#[path = "rich_text_check_behavior.rs"]
mod tests;
