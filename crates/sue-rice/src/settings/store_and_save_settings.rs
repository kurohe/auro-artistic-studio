//! The parsed rice: typed entries, two-way binding and format-preserving
//! write-back.

use std::collections::HashMap;
use std::ops::Range;

use sue_core::{ReversibleTransaction, TxnError};

use crate::read_rice_lines::{self as parser, Field, Line, Literal, Metadata};
use crate::{Keybinds, Rgba, RiceDeclaration, RiceDiagnostic, RiceError, RiceParameter, RiceValue};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LineState {
    /// Written back byte for byte.
    Clean,
    /// Only the value span is replaced.
    ValueChanged,
    /// The whole line is regenerated (its type was replaced).
    Rewrite,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Origin {
    File {
        /// Index of the `[section.key]` header.
        line: usize,
        /// Index of the table's last field.
        end: usize,
        value_line: usize,
        value_span: Range<usize>,
        state: LineState,
    },
    Registered,
}

/// One parameter of a [`RiceSchema`].
#[derive(Clone, Debug, PartialEq)]
pub struct RiceEntry {
    path: String,
    section: String,
    key: String,
    parameter: RiceParameter,
    description: Option<String>,
    label: Option<String>,
    origin: Origin,
}

impl RiceEntry {
    /// Dotted path, e.g. `layout.gap`. This is the widget binding.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Table the entry belongs to (`""` for top-level keys).
    #[must_use]
    pub fn section(&self) -> &str {
        &self.section
    }

    /// Key within its table.
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    /// The typed parameter.
    #[must_use]
    pub fn parameter(&self) -> &RiceParameter {
        &self.parameter
    }

    /// Tooltip text.
    #[must_use]
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    /// Human label derived from the key: `border_width` → "Border width".
    #[must_use]
    pub fn label(&self) -> String {
        self.label
            .clone()
            .unwrap_or_else(|| humanize(self.key.rsplit('.').next().unwrap_or(&self.key)))
    }

    /// 1-based source line, if the entry came from a file.
    #[must_use]
    pub fn line(&self) -> Option<usize> {
        match self.origin {
            Origin::File { line, .. } => Some(line + 1),
            Origin::Registered => None,
        }
    }

    fn mark_changed(&mut self) {
        if let Origin::File { state, .. } = &mut self.origin
            && *state == LineState::Clean
        {
            *state = LineState::ValueChanged;
        }
    }

    /// The entry as a fresh `[section.key]` table.
    fn render(&self) -> String {
        let mut table = format!("[{}]\nvalue = {}", self.path, self.parameter.literal());
        let metadata = self.parameter.metadata();
        if !metadata.is_empty() {
            table.push('\n');
            table.push_str(&metadata);
        }
        if let Some(doc) = &self.description {
            table.push_str("\ndoc = ");
            table.push_str(&crate::infer_setting_types::quote(doc));
        }
        table
    }
}

/// A table being read.
struct Pending {
    path: String,
    line: usize,
    end: usize,
    value: Option<(usize, Literal, Range<usize>)>,
    metadata: Metadata,
}

/// Turns an identifier into a label: `left_dock-width` → "Left dock width".
/// Turns a key into a label: `ui_scale` reads `UI scale`, `settle_grace_ms`
/// reads `Settle grace (ms)`. Known acronyms are capitalized and a trailing
/// unit goes in parentheses.
pub(crate) fn humanize(id: &str) -> String {
    const ACRONYMS: [(&str, &str); 8] = [
        ("ui", "UI"),
        ("ai", "AI"),
        ("gpu", "GPU"),
        ("vram", "VRAM"),
        ("jxl", "JPEG XL"),
        ("jpeg", "JPEG"),
        ("url", "URL"),
        ("os", "OS"),
    ];
    const UNITS: [(&str, &str); 4] = [("ms", "ms"), ("px", "px"), ("mib", "MiB"), ("hz", "Hz")];
    let mut words: Vec<String> = id
        .split(['_', '-', '.'])
        .filter(|word| !word.is_empty())
        .map(|word| {
            ACRONYMS
                .iter()
                .find(|(key, _)| word.eq_ignore_ascii_case(key))
                .map_or_else(|| word.to_owned(), |(_, acronym)| (*acronym).to_owned())
        })
        .collect();
    if words.len() > 1
        && let Some((_, unit)) = UNITS.iter().find(|(key, _)| {
            words
                .last()
                .is_some_and(|last| last.eq_ignore_ascii_case(key))
        })
    {
        words.pop();
        words.push(format!("({unit})"));
    }
    let spaced = words.join(" ");
    let mut chars = spaced.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// What [`RiceSchema::register`] did with a declaration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegisterOutcome {
    /// The key was missing and the default was added.
    Inserted,
    /// The user's value was kept (and re-clamped to the declared range).
    KeptUserValue,
    /// The user's value had the wrong type and was replaced by the default.
    ReplacedIncompatible,
}

/// A parsed rice TOML document, bound two ways: to the Settings GUI through
/// [`SettingsTree`](crate::SettingsTree) and back to text through
/// [`to_toml`](Self::to_toml).
#[derive(Clone, Debug, Default)]
pub struct RiceSchema {
    lines: Vec<String>,
    entries: Vec<RiceEntry>,
    index: HashMap<String, usize>,
    sections: Vec<String>,
    diagnostics: Vec<RiceDiagnostic>,
    revision: u64,
}

impl RiceSchema {
    /// An empty schema.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Parses a rice TOML document.
    ///
    /// # Errors
    /// Syntax errors, unsupported value forms, metadata that does not fit its value,
    /// and duplicate tables or fields, each with its line number. Out-of-range
    /// values are clamped and reported in [`diagnostics`](Self::diagnostics).
    pub fn parse(source: &str) -> Result<Self, RiceError> {
        let mut schema = Self::default();
        let mut pending: Option<Pending> = None;
        for (index, raw) in source.lines().enumerate() {
            let line = index + 1;
            match parser::parse_line(raw, line)? {
                Line::Blank => {}
                Line::Table(path) => {
                    if let Some(done) = pending.take() {
                        schema.finish(done)?;
                    }
                    pending = Some(Pending {
                        path,
                        line: index,
                        end: index,
                        value: None,
                        metadata: Metadata::default(),
                    });
                }
                Line::Field(field) => {
                    let table = pending.as_mut().ok_or_else(|| RiceError::Syntax {
                        line,
                        message: "a field needs a `[section.key]` table".to_owned(),
                    })?;
                    table.end = index;
                    let meta = &mut table.metadata;
                    let twice = match field {
                        Field::Value { literal, span } => {
                            table.value.replace((index, literal, span)).is_some()
                        }
                        Field::Doc(doc) => meta.description.replace(doc).is_some(),
                        Field::Choices(choices) => meta.choices.replace(choices).is_some(),
                        Field::Kind(tag) => meta.tag.replace(tag).is_some(),
                        // `min` and `max` together make one range.
                        Field::Range((low, high)) => {
                            let (old_low, old_high) = meta.range.unwrap_or((None, None));
                            meta.range = Some((low.or(old_low), high.or(old_high)));
                            (low.is_some() && old_low.is_some())
                                || (high.is_some() && old_high.is_some())
                        }
                    };
                    if twice {
                        return Err(RiceError::Duplicate {
                            line,
                            path: table.path.clone(),
                        });
                    }
                }
            }
            schema.lines.push(raw.to_owned());
        }
        if let Some(done) = pending {
            schema.finish(done)?;
        }
        Ok(schema)
    }

    /// Turns a finished table into an entry.
    fn finish(&mut self, table: Pending) -> Result<(), RiceError> {
        let line = table.line + 1;
        let path = table.path;
        if self.index.contains_key(&path) {
            return Err(RiceError::Duplicate { line, path });
        }
        let Some((value_line, literal, value_span)) = table.value else {
            return Err(RiceError::Syntax {
                line,
                message: format!("`{path}` has no value"),
            });
        };
        let (parameter, note) = RiceParameter::infer(literal, &table.metadata)
            .map_err(|message| RiceError::Metadata { line, message })?;
        if let Some(message) = note {
            self.diagnostics.push(RiceDiagnostic {
                line: Some(line),
                path: path.clone(),
                message,
            });
        }
        let (section, key) = path.rsplit_once('.').unwrap_or(("", &path));
        let (section, key) = (section.to_owned(), key.to_owned());
        self.note_section(&section);
        self.push_entry(RiceEntry {
            path,
            section,
            key,
            parameter,
            description: table.metadata.description,
            label: None,
            origin: Origin::File {
                line: table.line,
                end: table.end,
                value_line,
                value_span,
                state: LineState::Clean,
            },
        });
        Ok(())
    }

    fn note_section(&mut self, section: &str) {
        if !self.sections.iter().any(|known| known == section) {
            self.sections.push(section.to_owned());
        }
    }

    fn push_entry(&mut self, entry: RiceEntry) {
        self.index.insert(entry.path.clone(), self.entries.len());
        self.entries.push(entry);
    }

    /// Every entry, in file order followed by registration order.
    #[must_use]
    pub fn entries(&self) -> &[RiceEntry] {
        &self.entries
    }

    /// Number of parameters.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// `true` if there are no parameters.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Table names in order of first appearance.
    #[must_use]
    pub fn sections(&self) -> &[String] {
        &self.sections
    }

    /// Recoverable problems found while loading or registering.
    #[must_use]
    pub fn diagnostics(&self) -> &[RiceDiagnostic] {
        &self.diagnostics
    }

    /// Increases on every change, so views can detect staleness.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The entry at `path`.
    #[must_use]
    pub fn entry(&self, path: &str) -> Option<&RiceEntry> {
        self.index.get(path).map(|&index| &self.entries[index])
    }

    /// The parameter at `path`.
    #[must_use]
    pub fn parameter(&self, path: &str) -> Option<&RiceParameter> {
        self.entry(path).map(RiceEntry::parameter)
    }

    /// The value at `path`.
    #[must_use]
    pub fn get(&self, path: &str) -> Option<RiceValue> {
        self.parameter(path).map(RiceParameter::value)
    }

    /// A toggle's state.
    #[must_use]
    pub fn get_bool(&self, path: &str) -> Option<bool> {
        match self.parameter(path)? {
            RiceParameter::Bool { value } => Some(*value),
            _ => None,
        }
    }

    /// An integer.
    #[must_use]
    pub fn get_i64(&self, path: &str) -> Option<i64> {
        match self.parameter(path)? {
            RiceParameter::IntRange { value, .. } => Some(*value),
            _ => None,
        }
    }

    /// A number, from either a float or an integer parameter.
    #[must_use]
    pub fn get_f64(&self, path: &str) -> Option<f64> {
        match self.parameter(path)? {
            RiceParameter::FloatRange { value, .. } => Some(*value),
            RiceParameter::IntRange { value, .. } => Some(*value as f64),
            _ => None,
        }
    }

    /// A color.
    #[must_use]
    pub fn get_color(&self, path: &str) -> Option<Rgba> {
        match self.parameter(path)? {
            RiceParameter::ColorHex { value } => Some(*value),
            _ => None,
        }
    }

    /// Every chord bound at `path`.
    #[must_use]
    pub fn get_keybind(&self, path: &str) -> Option<Keybinds> {
        match self.parameter(path)? {
            RiceParameter::Keybind { value } => Some(value.clone()),
            _ => None,
        }
    }

    /// Text, a choice, or a shader path.
    #[must_use]
    pub fn get_str(&self, path: &str) -> Option<&str> {
        match self.parameter(path)? {
            RiceParameter::EnumChoice { value, .. }
            | RiceParameter::ShaderPath { value }
            | RiceParameter::Text { value } => Some(value),
            _ => None,
        }
    }

    /// Sets the value at `path` and returns the old one.
    ///
    /// # Errors
    /// [`RiceError::UnknownKey`], or the parameter's type and range errors.
    pub fn set(&mut self, path: &str, value: RiceValue) -> Result<RiceValue, RiceError> {
        let &index = self
            .index
            .get(path)
            .ok_or_else(|| RiceError::UnknownKey(path.to_owned()))?;
        let entry = &mut self.entries[index];
        let old = entry.parameter.set(path, value)?;
        entry.mark_changed();
        self.revision += 1;
        Ok(old)
    }

    /// Registers a declared parameter. A missing key gets the default.
    /// A present key keeps the user's value if its type is compatible
    /// (re-clamped to the declared range). An incompatible value is replaced
    /// and reported.
    ///
    /// # Errors
    /// [`RiceError::InvalidPath`] unless the path is `section.key` made of bare
    /// keys.
    pub fn register(
        &mut self,
        declaration: &RiceDeclaration,
    ) -> Result<RegisterOutcome, RiceError> {
        let invalid = || RiceError::InvalidPath(declaration.path.clone());
        let path = parser::normalize_key(&declaration.path, 0).map_err(|_| invalid())?;
        let (section, key) = path.rsplit_once('.').ok_or_else(invalid)?;

        if let Some(&index) = self.index.get(&path) {
            let entry = &mut self.entries[index];
            if entry.parameter.same_type(&declaration.default) {
                let previous = entry.parameter.value();
                // The declaration's range and choices are authoritative.
                let metadata_changed = entry.parameter.metadata() != declaration.default.metadata();
                let mut adopted = declaration.default.clone();
                let note = adopted.set_clamped(&path, previous.clone())?;
                let value_changed = adopted.value() != previous;
                entry.parameter = adopted;
                if entry.description.is_none() {
                    entry.description = Some(declaration.description.clone());
                }
                entry.label.clone_from(&declaration.label);
                if metadata_changed {
                    if let Origin::File { state, .. } = &mut entry.origin {
                        *state = LineState::Rewrite;
                    }
                } else if value_changed {
                    entry.mark_changed();
                }
                if metadata_changed || value_changed {
                    self.revision += 1;
                }
                if let Some(message) = note {
                    let line = entry.line();
                    self.diagnostics.push(RiceDiagnostic {
                        line,
                        path,
                        message,
                    });
                }
                return Ok(RegisterOutcome::KeptUserValue);
            }
            let message = format!(
                "expected {}, found {}; reset to the default",
                declaration.default.type_name(),
                entry.parameter.type_name()
            );
            entry.parameter = declaration.default.clone();
            entry.description = Some(declaration.description.clone());
            entry.label.clone_from(&declaration.label);
            if let Origin::File { state, .. } = &mut entry.origin {
                *state = LineState::Rewrite;
            }
            let line = entry.line();
            self.diagnostics.push(RiceDiagnostic {
                line,
                path,
                message,
            });
            self.revision += 1;
            return Ok(RegisterOutcome::ReplacedIncompatible);
        }

        let entry = RiceEntry {
            path: path.clone(),
            section: section.to_owned(),
            key: key.to_owned(),
            parameter: declaration.default.clone(),
            description: Some(declaration.description.clone()),
            label: declaration.label.clone(),
            origin: Origin::Registered,
        };
        self.note_section(section);
        self.push_entry(entry);
        self.revision += 1;
        Ok(RegisterOutcome::Inserted)
    }

    /// Registers every declaration.
    ///
    /// # Errors
    /// The first [`register`](Self::register) error.
    pub fn register_all(&mut self, declarations: &[RiceDeclaration]) -> Result<(), RiceError> {
        for declaration in declarations {
            self.register(declaration)?;
        }
        Ok(())
    }

    /// Writes the schema back as TOML. Untouched lines are kept byte for
    /// byte; edited values are spliced into their original span; registered
    /// defaults are added as new tables at the end.
    #[must_use]
    pub fn to_toml(&self) -> String {
        let mut lines: Vec<Option<String>> = self.lines.iter().cloned().map(Some).collect();
        let mut registered = Vec::new();
        for entry in &self.entries {
            match &entry.origin {
                Origin::File {
                    state: LineState::Clean,
                    ..
                } => {}
                Origin::File {
                    state: LineState::ValueChanged,
                    value_line,
                    value_span,
                    ..
                } => {
                    let raw = &self.lines[*value_line];
                    lines[*value_line] = Some(format!(
                        "{}{}{}",
                        &raw[..value_span.start],
                        entry.parameter.literal(),
                        &raw[value_span.end..]
                    ));
                }
                Origin::File {
                    state: LineState::Rewrite,
                    line,
                    end,
                    ..
                } => {
                    lines[*line] = Some(entry.render());
                    for gone in &mut lines[*line + 1..=*end] {
                        *gone = None;
                    }
                }
                Origin::Registered => registered.push(entry),
            }
        }
        let mut out = String::new();
        for line in lines.into_iter().flatten() {
            out.push_str(&line);
            out.push('\n');
        }
        for entry in registered {
            if !out.is_empty() && !out.ends_with("\n\n") {
                out.push('\n');
            }
            out.push_str(&entry.render());
            out.push('\n');
        }
        out
    }
}

/// Sets one rice value as an undoable transaction: the bridge from a Settings
/// widget edit back into the schema.
#[derive(Clone, Debug)]
pub struct SetRiceValue {
    path: String,
    value: RiceValue,
    previous: Option<RiceValue>,
}

impl SetRiceValue {
    /// Sets `path` to `value`.
    pub fn new(path: impl Into<String>, value: RiceValue) -> Self {
        Self {
            path: path.into(),
            value,
            previous: None,
        }
    }
}

impl ReversibleTransaction<RiceSchema> for SetRiceValue {
    fn label(&self) -> String {
        format!("Set {} to {}", self.path, self.value)
    }

    fn apply(&mut self, schema: &mut RiceSchema) -> Result<(), TxnError> {
        self.previous = Some(schema.set(&self.path, self.value.clone())?);
        Ok(())
    }

    fn revert(&mut self, schema: &mut RiceSchema) -> Result<(), TxnError> {
        let previous = self
            .previous
            .clone()
            .ok_or_else(|| TxnError::new("SetRiceValue reverted before it was applied"))?;
        schema.set(&self.path, previous)?;
        Ok(())
    }
}

/// Sets several rice values as one undoable step, such as a reload from disk. All values change, or none do.
#[derive(Clone, Debug)]
pub struct SetRiceValues {
    label: String,
    edits: Vec<SetRiceValue>,
}

impl SetRiceValues {
    /// Sets every `(path, value)` pair, labelled `label` in history views.
    pub fn new(
        label: impl Into<String>,
        values: impl IntoIterator<Item = (String, RiceValue)>,
    ) -> Self {
        Self {
            label: label.into(),
            edits: values
                .into_iter()
                .map(|(path, value)| SetRiceValue::new(path, value))
                .collect(),
        }
    }

    /// Number of values set.
    #[must_use]
    pub fn len(&self) -> usize {
        self.edits.len()
    }

    /// `true` if nothing is set.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.edits.is_empty()
    }
}

impl ReversibleTransaction<RiceSchema> for SetRiceValues {
    fn label(&self) -> String {
        self.label.clone()
    }

    fn apply(&mut self, schema: &mut RiceSchema) -> Result<(), TxnError> {
        for applied in 0..self.edits.len() {
            if let Err(error) = self.edits[applied].apply(schema) {
                // Atomic: undo the values already set, newest first.
                for edit in self.edits[..applied].iter_mut().rev() {
                    edit.revert(schema)?;
                }
                return Err(error);
            }
        }
        Ok(())
    }

    fn revert(&mut self, schema: &mut RiceSchema) -> Result<(), TxnError> {
        for edit in self.edits.iter_mut().rev() {
            edit.revert(schema)?;
        }
        Ok(())
    }
}
