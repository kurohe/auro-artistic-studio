//! Finding and replacing in text, for every studio that edits it: plain
//! text with or without matching case and whole words, or a regular
//! expression whose replacement can name what it caught (`$1`, `${name}`).

use std::ops::Range;

use regex::{Regex, RegexBuilder};

/// What to look for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    /// The text, or the regular expression.
    pub text: String,
    /// Capitals and small letters must match.
    pub case: bool,
    /// Only whole words.
    pub words: bool,
    /// `text` is a regular expression.
    pub regex: bool,
}

/// A query ready to search with.
#[derive(Clone, Debug)]
pub struct Finder {
    query: Query,
    regex: Option<Regex>,
}

impl Finder {
    /// Prepares `query`.
    ///
    /// # Errors
    /// What is wrong with its regular expression, in words.
    pub fn new(query: &Query) -> Result<Self, String> {
        let regex = if query.regex && !query.text.is_empty() {
            let pattern = if query.words {
                format!(r"\b(?:{})\b", query.text)
            } else {
                query.text.clone()
            };
            let regex = RegexBuilder::new(&pattern)
                .case_insensitive(!query.case)
                .multi_line(true)
                .build()
                .map_err(|error| match error {
                    regex::Error::Syntax(_) => tr!("regular-expression-not-valid"),
                    _ => tr!("regular-expression-too-large"),
                })?;
            Some(regex)
        } else {
            None
        };
        Ok(Self {
            query: query.clone(),
            regex,
        })
    }

    /// Every match in `text`, in order, none of them empty.
    #[must_use]
    pub fn matches(&self, text: &str) -> Vec<Range<usize>> {
        if self.query.text.is_empty() {
            return Vec::new();
        }
        match &self.regex {
            Some(regex) => regex
                .find_iter(text)
                .map(|found| found.range())
                .filter(|range| !range.is_empty())
                .collect(),
            None => plain(&self.query, text),
        }
    }

}

/// Plain text matches, case folded unless asked not to.
fn plain(query: &Query, text: &str) -> Vec<Range<usize>> {
    let (hay, needle) = if query.case {
        (text.to_owned(), query.text.clone())
    } else {
        (text.to_lowercase(), query.text.to_lowercase())
    };
    // Lowercasing may change lengths; only use it when it did not.
    let (hay, needle) = if hay.len() == text.len() {
        (hay, needle)
    } else {
        (text.to_owned(), query.text.clone())
    };
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = hay[from..].find(&needle) {
        let start = from + at;
        let end = start + needle.len();
        let boundary = |at: usize, before: bool| {
            let ch = if before {
                text[..at].chars().next_back()
            } else {
                text[at..].chars().next()
            };
            ch.is_none_or(|ch| !ch.is_alphanumeric())
        };
        if !query.words || (boundary(start, true) && boundary(end, false)) {
            out.push(start..end);
        }
        from = end.max(start + 1);
        while from < hay.len() && !hay.is_char_boundary(from) {
            from += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(text: &str, case: bool, words: bool, regex: bool) -> Query {
        Query {
            text: text.to_owned(),
            case,
            words,
            regex,
        }
    }

}
