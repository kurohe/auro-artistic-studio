//! Line-oriented syntax of the rice TOML files.
//!
//! One table per setting, each field on its own line:
//!
//! ```text
//! [layout.gap]
//! value = 8
//! range = [0, 64]
//! doc = "Space between panes"
//! ```
//!
use std::ops::Range;

use crate::RiceError;

/// A value literal.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Literal {
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
}

/// One bound of a `[min..max]` range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Bound {
    Int(i64),
    Float(f64),
}

impl Bound {
    pub(crate) fn as_f64(self) -> f64 {
        match self {
            Self::Int(int) => int as f64,
            Self::Float(float) => float,
        }
    }
}

/// An `@tag` forcing a widget type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tag {
    Color,
    Keybind,
    Shader,
    Text,
}

/// Metadata parsed from a trailing comment.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Metadata {
    pub(crate) range: Option<(Option<Bound>, Option<Bound>)>,
    pub(crate) choices: Option<Vec<String>>,
    pub(crate) tag: Option<Tag>,
    pub(crate) description: Option<String>,
}

/// A `name = value` line of a setting's table.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Field {
    Value {
        literal: Literal,
        /// Byte range of the value literal within the original line.
        span: Range<usize>,
    },
    Doc(String),
    Range((Option<Bound>, Option<Bound>)),
    Choices(Vec<String>),
    Kind(Tag),
}

/// The meaning of one source line.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Line {
    /// Blank or comment-only.
    Blank,
    /// `[section.key]` header.
    Table(String),
    /// `name = value`.
    Field(Field),
}

fn syntax(line: usize, message: impl Into<String>) -> RiceError {
    RiceError::Syntax {
        line,
        message: message.into(),
    }
}

/// Only blanks or a `#` comment may follow a header or a value.
fn end_of_line(tail: &str, line: usize) -> Result<(), RiceError> {
    let tail = tail.trim_start();
    if tail.is_empty() || tail.starts_with('#') {
        Ok(())
    } else {
        Err(syntax(line, format!("unexpected `{tail}`")))
    }
}

/// Parses one line. `line` is the 1-based line number, used in errors.
pub(crate) fn parse_line(raw: &str, line: usize) -> Result<Line, RiceError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return Ok(Line::Blank);
    }
    if let Some(rest) = trimmed.strip_prefix('[') {
        let (name, tail) = rest
            .split_once(']')
            .ok_or_else(|| syntax(line, "unclosed table header"))?;
        end_of_line(tail, line)?;
        return Ok(Line::Table(normalize_key(name.trim(), line)?));
    }
    let equals = raw
        .find('=')
        .ok_or_else(|| syntax(line, "expected `name = value`"))?;
    let name = raw[..equals].trim();
    let after = &raw[equals + 1..];
    let start = equals + 1 + (after.len() - after.trim_start().len());
    let rest = &raw[start..];
    let bad = |message: &str| RiceError::Metadata {
        line,
        message: message.to_owned(),
    };
    let scalar = || -> Result<(Literal, usize), RiceError> {
        let (literal, len) = parse_value(rest, line)?;
        end_of_line(&rest[len..], line)?;
        Ok((literal, len))
    };
    let text = || -> Result<String, RiceError> {
        match scalar()?.0 {
            Literal::Str(text) => Ok(text),
            _ => Err(bad("expected a string")),
        }
    };
    let field = match name {
        "value" => {
            let (literal, len) = scalar()?;
            Field::Value {
                literal,
                span: start..start + len,
            }
        }
        "doc" => Field::Doc(text()?),
        "kind" => Field::Kind(match text()?.as_str() {
            "color" => Tag::Color,
            "keybind" => Tag::Keybind,
            "shader" => Tag::Shader,
            "text" => Tag::Text,
            _ => return Err(bad("kind is text, keybind, color or shader")),
        }),
        "choices" => {
            let options = parse_array(rest, line)?
                .into_iter()
                .map(|item| match item {
                    Literal::Str(text) if !text.is_empty() => Ok(text),
                    _ => Err(bad("choices must be non-empty strings")),
                })
                .collect::<Result<Vec<_>, _>>()?;
            if options.is_empty() {
                return Err(bad("choices must not be empty"));
            }
            Field::Choices(options)
        }
        "range" => {
            let bound = |item: &Literal| match item {
                Literal::Int(int) => Ok(Bound::Int(*int)),
                Literal::Float(float) => Ok(Bound::Float(*float)),
                _ => Err(bad("range bounds must be numbers")),
            };
            match parse_array(rest, line)?.as_slice() {
                [low, high] => Field::Range((Some(bound(low)?), Some(bound(high)?))),
                _ => return Err(bad("a range is `[least, most]`")),
            }
        }
        // TOML has no open-ended arrays, so one-sided ranges get their own names.
        "min" | "max" => {
            let bound = match scalar()?.0 {
                Literal::Int(int) => Bound::Int(int),
                Literal::Float(float) => Bound::Float(float),
                _ => return Err(bad("range bounds must be numbers")),
            };
            Field::Range(if name == "min" {
                (Some(bound), None)
            } else {
                (None, Some(bound))
            })
        }
        other => return Err(bad(&format!("unknown field `{other}`"))),
    };
    Ok(Line::Field(field))
}

/// Parses a one-line array of scalars.
fn parse_array(rest: &str, line: usize) -> Result<Vec<Literal>, RiceError> {
    let mut rest = rest
        .strip_prefix('[')
        .ok_or_else(|| syntax(line, "expected an array"))?
        .trim_start();
    let mut items = Vec::new();
    loop {
        if let Some(tail) = rest.strip_prefix(']') {
            end_of_line(tail, line)?;
            return Ok(items);
        }
        // Bare items end at `,` or `]`; strings are read whole.
        let (item, len) = if rest.starts_with(['"', '\'']) {
            parse_value(rest, line)?
        } else {
            let end = rest.find([',', ']']).unwrap_or(rest.len());
            let token = rest[..end].trim_end();
            (parse_value(token, line)?.0, end)
        };
        items.push(item);
        rest = rest[len..].trim_start();
        if let Some(tail) = rest.strip_prefix(',') {
            rest = tail.trim_start();
        } else if !rest.starts_with(']') {
            return Err(syntax(line, "expected `,` or `]`"));
        }
    }
}

/// Validates a bare or dotted key such as `gap` or `layout . gap`, and returns
/// it without the optional whitespace around dots.
pub(crate) fn normalize_key(key: &str, line: usize) -> Result<String, RiceError> {
    let bare = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
    };
    let parts: Vec<&str> = key.split('.').map(str::trim).collect();
    if parts.iter().all(|part| bare(part)) {
        Ok(parts.join("."))
    } else {
        Err(syntax(line, format!("`{key}` is not a bare key")))
    }
}

/// Parses the value at the start of `rest`; returns it and its byte length.
fn parse_value(rest: &str, line: usize) -> Result<(Literal, usize), RiceError> {
    let unsupported = |feature| RiceError::Unsupported { line, feature };
    match rest.chars().next() {
        None => Err(syntax(line, "missing value")),
        Some('"') if rest.starts_with("\"\"\"") => Err(unsupported("multi-line strings")),
        Some('\'') if rest.starts_with("'''") => Err(unsupported("multi-line strings")),
        Some('"') => parse_basic_string(rest, line),
        Some('\'') => {
            let close = rest[1..]
                .find('\'')
                .ok_or_else(|| syntax(line, "unterminated literal string"))?;
            Ok((Literal::Str(rest[1..=close].to_owned()), close + 2))
        }
        Some('[') => Err(unsupported("arrays")),
        Some('{') => Err(unsupported("inline tables")),
        Some(_) => {
            let end = rest
                .find(|ch: char| ch == '#' || ch.is_whitespace())
                .unwrap_or(rest.len());
            let literal = parse_bare(&rest[..end]).map_err(|problem| match problem {
                BareProblem::Unsupported(feature) => unsupported(feature),
                BareProblem::Invalid(message) => syntax(line, message),
            })?;
            Ok((literal, end))
        }
    }
}

fn parse_basic_string(rest: &str, line: usize) -> Result<(Literal, usize), RiceError> {
    let mut text = String::new();
    let mut chars = rest.char_indices().skip(1);
    while let Some((index, ch)) = chars.next() {
        match ch {
            '"' => return Ok((Literal::Str(text), index + 1)),
            '\\' => {
                let (_, escape) = chars
                    .next()
                    .ok_or_else(|| syntax(line, "unterminated string"))?;
                let decoded = match escape {
                    'n' => '\n',
                    't' => '\t',
                    'r' => '\r',
                    'b' => '\u{8}',
                    'f' => '\u{c}',
                    '"' => '"',
                    '\\' => '\\',
                    'u' | 'U' => {
                        let digits = if escape == 'u' { 4 } else { 8 };
                        let hex: String = chars.by_ref().take(digits).map(|(_, ch)| ch).collect();
                        u32::from_str_radix(&hex, 16)
                            .ok()
                            .filter(|_| hex.len() == digits)
                            .and_then(char::from_u32)
                            .ok_or_else(|| {
                                syntax(line, format!("invalid unicode escape \\{escape}{hex}"))
                            })?
                    }
                    other => return Err(syntax(line, format!("invalid escape \\{other}"))),
                };
                text.push(decoded);
            }
            ch if ch.is_control() && ch != '\t' => {
                return Err(syntax(line, "control characters must be escaped"));
            }
            ch => text.push(ch),
        }
    }
    Err(syntax(line, "unterminated string"))
}

/// Why a bare token is not a value.
#[derive(Debug)]
pub(crate) enum BareProblem {
    Unsupported(&'static str),
    Invalid(String),
}

/// Parses a bare literal: a bool, an integer or a finite float.
pub(crate) fn parse_bare(token: &str) -> Result<Literal, BareProblem> {
    let invalid = || BareProblem::Invalid(format!("`{token}` is not a valid value"));
    match token {
        "true" => return Ok(Literal::Bool(true)),
        "false" => return Ok(Literal::Bool(false)),
        "inf" | "+inf" | "-inf" | "nan" | "+nan" | "-nan" => {
            return Err(BareProblem::Unsupported("non-finite floats"));
        }
        _ => {}
    }
    let bytes = token.as_bytes();
    let date_like = bytes.len() >= 10 && bytes[4] == b'-' && bytes[7] == b'-';
    if date_like || token.contains(':') {
        return Err(BareProblem::Unsupported("dates and times"));
    }
    for (prefix, radix) in [("0x", 16), ("0o", 8), ("0b", 2)] {
        if let Some(digits) = token.strip_prefix(prefix) {
            if !underscores_between_digits(digits, radix) {
                return Err(invalid());
            }
            return i64::from_str_radix(&digits.replace('_', ""), radix)
                .map(Literal::Int)
                .map_err(|_| invalid());
        }
    }
    let unsigned = token.strip_prefix(['+', '-']).unwrap_or(token);
    if unsigned.is_empty() || !underscores_between_digits(unsigned, 10) {
        return Err(invalid());
    }
    let cleaned = token.replace('_', "");
    if unsigned.contains(['.', 'e', 'E']) {
        let integer_part = unsigned.split(['.', 'e', 'E']).next().unwrap_or("");
        if integer_part.is_empty() || unsigned.ends_with('.') || has_leading_zero(integer_part) {
            return Err(invalid());
        }
        return cleaned
            .parse::<f64>()
            .ok()
            .filter(|float| float.is_finite())
            .map(Literal::Float)
            .ok_or_else(invalid);
    }
    if has_leading_zero(unsigned) || !unsigned.bytes().all(|b| b.is_ascii_digit() || b == b'_') {
        return Err(invalid());
    }
    cleaned
        .parse::<i64>()
        .map(Literal::Int)
        .map_err(|_| invalid())
}

fn has_leading_zero(digits: &str) -> bool {
    digits.len() > 1 && digits.starts_with('0')
}

/// `_` is allowed only between two digits of the literal's radix.
fn underscores_between_digits(text: &str, radix: u32) -> bool {
    let bytes = text.as_bytes();
    let is_digit = |index: usize| {
        bytes
            .get(index)
            .is_some_and(|&byte| char::from(byte).is_digit(radix))
    };
    bytes
        .iter()
        .enumerate()
        .filter(|&(_, &byte)| byte == b'_')
        .all(|(index, _)| index > 0 && is_digit(index - 1) && is_digit(index + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(raw: &str) -> Literal {
        match parse_line(raw, 1).unwrap() {
            Line::Field(Field::Value { literal, .. }) => literal,
            other => panic!("expected a value, got {other:?}"),
        }
    }

    #[test]
    fn classifies_lines() {
        assert_eq!(parse_line("   ", 1).unwrap(), Line::Blank);
        assert_eq!(parse_line("# note", 1).unwrap(), Line::Blank);
        assert_eq!(
            parse_line("[layout.gap]", 1).unwrap(),
            Line::Table("layout.gap".into())
        );
    }

    #[test]
    fn records_value_spans() {
        let raw = "value = 8 # pixels";
        let Line::Field(Field::Value { literal, span }) = parse_line(raw, 1).unwrap() else {
            panic!("not a value");
        };
        assert_eq!(literal, Literal::Int(8));
        assert_eq!(&raw[span], "8");
        assert_eq!(value(r##"value = "#c9a227""##), Literal::Str("#c9a227".into()));
    }

    #[test]
    fn parses_arrays() {
        assert_eq!(
            parse_line(r#"choices = ["a,b", "]"]"#, 1).unwrap(),
            Line::Field(Field::Choices(vec!["a,b".into(), "]".into()]))
        );
        assert_eq!(
            parse_line("range = [0.0, 1.0]", 1).unwrap(),
            Line::Field(Field::Range((
                Some(Bound::Float(0.0)),
                Some(Bound::Float(1.0))
            )))
        );
    }

    #[test]
    fn parses_numbers() {
        assert_eq!(parse_bare("1_000").unwrap(), Literal::Int(1000));
        assert_eq!(parse_bare("6.5").unwrap(), Literal::Float(6.5));
        for bad in ["007", "1__0", "1.", ".5", "12abc"] {
            assert!(parse_bare(bad).is_err(), "{bad} should be rejected");
        }
    }

    #[test]
    fn the_older_css_shape_no_longer_reads() {
        for raw in ["layout {", "  gap: 8;", "}"] {
            assert!(parse_line(raw, 4).is_err(), "{raw}");
        }
    }
}
