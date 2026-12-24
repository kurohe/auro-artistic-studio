//! Plain text, Markdown, CSV and TSV. Delete this folder to remove it.

use super::*;

/// Where these handlers stand among the others: lower is asked first.
pub(crate) const ORDER: u8 = 40;

/// Adds these handlers to the registry.
pub(crate) fn register(formats: &mut FormatRegistry, _registry: &mut Option<ComponentRegistry>) {
    formats.register(TextFormat::plain());
    formats.register(TextFormat::markdown());
    formats.register(DelimitedFormat::csv());
    formats.register(DelimitedFormat::tsv());
}

/// Plain text and Markdown.
#[derive(Clone, Copy, Debug)]
pub struct TextFormat {
    info: FormatInfo,
}

impl TextFormat {
    /// Plain text.
    #[must_use]
    pub fn plain() -> Self {
        Self {
            info: FormatInfo {
                id: "txt",
                name: "Plain text",
                extensions: &["txt", "text", "log"],
                mime: "text/plain",
                category: "Document",
            },
        }
    }

    /// Markdown.
    #[must_use]
    pub fn markdown() -> Self {
        Self {
            info: FormatInfo {
                id: "md",
                name: "Markdown",
                extensions: &["md", "markdown"],
                mime: "text/markdown",
                category: "Document",
            },
        }
    }
}

impl FormatHandler for TextFormat {
    fn info(&self) -> FormatInfo {
        self.info
    }

    fn can_import(&self) -> bool {
        true
    }

    fn import(
        &self,
        bytes: &[u8],
        name: &str,
        _options: &Properties,
    ) -> Result<Bundle, FormatError> {
        let text = std::str::from_utf8(bytes)
            .map_err(|_| FormatError::new("the file is not UTF-8 text"))?;
        let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
        Ok(Bundle::single(
            Entity::new(name, StringBuffer::from(text))
                .with_class(class::DOCUMENT)
                .with_meta(meta::FORMAT, self.info.name)
                .with_meta(meta::BYTES, bytes.len().to_string()),
        ))
    }

    fn can_export(&self, entity: &Entity) -> bool {
        entity.string_buffer().is_some()
    }

    fn export(
        &self,
        arena: &Arena,
        ids: &[EntityId],
        _options: &Properties,
    ) -> Result<Vec<u8>, FormatError> {
        let mut out = String::new();
        for id in ids {
            if let Some(text) = arena.get_by_id(*id)?.string_buffer() {
                if !out.is_empty() {
                    out.push_str("\n\n");
                }
                out.push_str(text.as_str());
            }
        }
        Ok(out.into_bytes())
    }
}

/// Comma- or tab-separated tables.
#[derive(Clone, Copy, Debug)]
pub struct DelimitedFormat {
    info: FormatInfo,
    delimiter: char,
}

impl DelimitedFormat {
    /// Comma-separated values.
    #[must_use]
    pub fn csv() -> Self {
        Self {
            info: FormatInfo {
                id: "csv",
                name: "CSV table",
                extensions: &["csv"],
                mime: "text/csv",
                category: "Table",
            },
            delimiter: ',',
        }
    }

    /// Tab-separated values.
    #[must_use]
    pub fn tsv() -> Self {
        Self {
            info: FormatInfo {
                id: "tsv",
                name: "TSV table",
                extensions: &["tsv", "tab"],
                mime: "text/tab-separated-values",
                category: "Table",
            },
            delimiter: '\t',
        }
    }

    /// `rows` of cell text in this format: a cell that holds the
    /// delimiter, a quote or a line end is quoted (RFC 4180), and every
    /// row ends with CRLF.
    #[must_use]
    pub fn write_rows<S: AsRef<str>>(&self, rows: &[Vec<S>]) -> Vec<u8> {
        let mut out = String::new();
        for row in rows {
            for (column, cell) in row.iter().enumerate() {
                if column > 0 {
                    out.push(self.delimiter);
                }
                let text = cell.as_ref();
                if text.contains([self.delimiter, '"', '\n', '\r']) {
                    out.push('"');
                    out.push_str(&text.replace('"', "\"\""));
                    out.push('"');
                } else {
                    out.push_str(text);
                }
            }
            out.push_str("\r\n");
        }
        out.into_bytes()
    }
}

/// Splits delimited text into rows of fields (RFC 4180 quoting).
fn parse_delimited(text: &str, delimiter: char) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if quoted {
            match ch {
                '"' if chars.peek() == Some(&'"') => {
                    field.push('"');
                    chars.next();
                }
                '"' => quoted = false,
                _ => field.push(ch),
            }
            continue;
        }
        match ch {
            '"' if field.is_empty() => quoted = true,
            '\r' => {}
            '\n' => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            _ if ch == delimiter => row.push(std::mem::take(&mut field)),
            _ => field.push(ch),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

fn typed(field: &str) -> Option<Value> {
    if field.is_empty() {
        return None;
    }
    let trimmed = field.trim();
    if let Ok(int) = trimmed.parse::<i64>() {
        return Some(Value::Int(int));
    }
    if let Ok(float) = trimmed.parse::<f64>()
        && float.is_finite()
    {
        return Some(Value::Float(float));
    }
    Some(Value::Text(field.to_owned()))
}

impl FormatHandler for DelimitedFormat {
    fn info(&self) -> FormatInfo {
        self.info
    }

    fn can_import(&self) -> bool {
        true
    }

    fn import(
        &self,
        bytes: &[u8],
        name: &str,
        _options: &Properties,
    ) -> Result<Bundle, FormatError> {
        let text = std::str::from_utf8(bytes)
            .map_err(|_| FormatError::new("the file is not UTF-8 text"))?;
        let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
        let mut table = Table::new();
        for (row, fields) in parse_delimited(text, self.delimiter)
            .into_iter()
            .enumerate()
        {
            for (column, field) in fields.iter().enumerate() {
                if let Some(value) = typed(field) {
                    table.set(
                        row as u32,
                        column as u32,
                        Some(sue_model::Cell::value(value)),
                    );
                }
            }
        }
        Ok(Bundle::single(
            Entity::empty(name, class::SHEET)
                .with_ext(table)
                .with_meta(meta::FORMAT, self.info.name)
                .with_meta(meta::BYTES, bytes.len().to_string()),
        ))
    }

    fn can_export(&self, entity: &Entity) -> bool {
        entity.ext::<Table>().is_some()
    }

    fn export(
        &self,
        arena: &Arena,
        ids: &[EntityId],
        _options: &Properties,
    ) -> Result<Vec<u8>, FormatError> {
        let id = ids
            .first()
            .ok_or_else(|| FormatError::new("nothing to export"))?;
        let table = arena
            .get_by_id(*id)?
            .ext::<Table>()
            .ok_or_else(|| FormatError::new("only tables export to this format"))?;
        let (rows, columns) = table.size();
        let cells: Vec<Vec<String>> = (0..rows)
            .map(|row| {
                (0..columns)
                    .map(|column| {
                        table
                            .value(row, column)
                            .map(ToString::to_string)
                            .unwrap_or_default()
                    })
                    .collect()
            })
            .collect();
        Ok(self.write_rows(&cells))
    }
}
