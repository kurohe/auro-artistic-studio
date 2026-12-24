//! What can be wrong with an icon pack.

use super::*;

// ----- Notes and errors --------------------------------------------------------

/// Something in a pack that could not be read, or read only in part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// Something in one SVG file.
    Svg(svg::Problem),
    /// The pack has no manifest: its folder's name stands for its name.
    NoManifest,
    /// A line of the manifest that is not `key = value`.
    ManifestLine {
        /// Its number, from 1.
        line: usize,
    },
    /// A key the manifest format does not have.
    UnknownKey {
        /// The key.
        key: String,
    },
    /// The manifest gives no name.
    NoName,
    /// The manifest's `format` is missing or not a number: format 1 is
    /// assumed.
    NoFormat,
    /// The pack was made for a newer Sue.
    NewerFormat {
        /// The format it names.
        format: u32,
    },
    /// An SVG file named after no icon Sue has.
    UnknownIcon {
        /// The name.
        name: String,
    },
    /// A solid twin for an icon that has none in Sue: not used.
    NoSolidTwin {
        /// The icon.
        name: String,
    },
    /// The pack replaces an icon that has a solid twin, and not the twin:
    /// Sue's own solid twin is drawn for the state that is on.
    NoSolid {
        /// The icon.
        name: String,
    },
    /// A file that is no part of a pack (another kind of file, a folder,
    /// a link): left out.
    Skipped,
    /// More files than a pack may hold: the rest are left out.
    TooManyFiles,
    /// The pack that was chosen is not installed: Sue's own icons are
    /// drawn.
    ChosenMissing {
        /// Its id.
        id: String,
    },
}

/// A problem and the file it is in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    /// The file, as named in the pack (`folder.svg`), or the pack's id
    /// for a note about the whole pack.
    pub file: String,
    /// What is wrong.
    pub problem: Problem,
}

impl Note {
    /// The note in words, in the current language.
    #[must_use]
    pub fn message(&self) -> String {
        let file = self.file.as_str();
        match &self.problem {
            Problem::Svg(problem) => match problem {
                svg::Problem::NotText => tr!("icon-pack-not-text", file = file),
                svg::Problem::TooLarge { bytes } => {
                    tr!(
                        "icon-pack-too-large",
                        file = file,
                        bytes = bytes.to_string()
                    )
                }
                svg::Problem::NoSvg => tr!("icon-pack-no-svg", file = file),
                svg::Problem::Empty => tr!("icon-pack-empty", file = file),
                svg::Problem::PathData { element, at, .. } => tr!(
                    "icon-pack-path-data",
                    file = file,
                    element = element.as_str(),
                    at = at.to_string()
                ),
                svg::Problem::BadValue { element, attribute } => tr!(
                    "icon-pack-bad-value",
                    file = file,
                    element = element.as_str(),
                    attribute = attribute.as_str()
                ),
                svg::Problem::NotDrawn { element } => {
                    tr!(
                        "icon-pack-not-drawn",
                        file = file,
                        element = element.as_str()
                    )
                }
                svg::Problem::Ignored { attribute } => tr!(
                    "icon-pack-ignored",
                    file = file,
                    attribute = attribute.as_str()
                ),
                svg::Problem::StyleSheet => tr!("icon-pack-style-sheet", file = file),
                svg::Problem::PlainInk => tr!("icon-pack-plain-ink", file = file),
                svg::Problem::NoMask { id } => {
                    tr!("icon-pack-no-mask", file = file, id = id.as_str())
                }
                svg::Problem::TooDeep => tr!(
                    "icon-pack-too-deep",
                    file = file,
                    most = svg::DEEPEST.to_string()
                ),
                svg::Problem::TooDetailed => tr!(
                    "icon-pack-too-detailed",
                    file = file,
                    most = svg::MOST_SEGMENTS.to_string()
                ),
            },
            Problem::NoManifest => tr!("icon-pack-no-manifest", file = file),
            Problem::ManifestLine { line } => {
                tr!(
                    "icon-pack-manifest-line",
                    file = file,
                    line = line.to_string()
                )
            }
            Problem::UnknownKey { key } => {
                tr!("icon-pack-unknown-key", file = file, key = key.as_str())
            }
            Problem::NoName => tr!("icon-pack-no-name", file = file),
            Problem::NoFormat => tr!("icon-pack-no-format", file = file),
            Problem::NewerFormat { format } => tr!(
                "icon-pack-newer-format",
                file = file,
                format = format.to_string()
            ),
            Problem::UnknownIcon { name } => {
                tr!("icon-pack-unknown-icon", file = file, name = name.as_str())
            }
            Problem::NoSolidTwin { name } => {
                tr!("icon-pack-no-solid-twin", file = file, name = name.as_str())
            }
            Problem::NoSolid { name } => {
                tr!("icon-pack-no-solid", file = file, name = name.as_str())
            }
            Problem::Skipped => tr!("icon-pack-skipped", file = file),
            Problem::TooManyFiles => tr!("icon-pack-too-many-files", file = file),
            Problem::ChosenMissing { id } => tr!("icon-pack-chosen-missing", id = id.as_str()),
        }
    }
}

/// Why something asked of the icon home was not done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackError {
    /// A pack id that is not `a-z`, `0-9` and `-`, or longer than 64.
    BadId(String),
    /// No pack of that id is installed.
    NotInstalled(String),
    /// The source holds neither a manifest nor a single icon.
    NotAPack,
    /// The archive cannot be read.
    Archive(String),
    /// The source is larger than a pack may be.
    TooLarge,
    /// The icon has no solid twin to replace.
    NoSolidTwin(Icon),
    /// The SVG of a single icon draws nothing Sue can read.
    Unusable(Vec<Note>),
    /// Reading or writing a file failed.
    Io(String),
}

impl PackError {
    /// The error in words, in the current language.
    #[must_use]
    pub fn message(&self) -> String {
        match self {
            Self::BadId(id) => tr!("icon-pack-bad-id", id = id.as_str()),
            Self::NotInstalled(id) => tr!("icon-pack-not-installed", id = id.as_str()),
            Self::NotAPack => tr!("icon-pack-not-a-pack"),
            Self::Archive(why) => tr!("icon-pack-archive", why = why.as_str()),
            Self::TooLarge => tr!("icon-pack-pack-too-large"),
            Self::NoSolidTwin(icon) => tr!("icon-pack-icon-no-solid", name = icon.name()),
            Self::Unusable(notes) => {
                let why: Vec<String> = notes.iter().map(Note::message).collect();
                tr!("icon-pack-unusable", why = why.join(" "))
            }
            Self::Io(why) => tr!("icon-pack-io", why = why.as_str()),
        }
    }
}

impl std::fmt::Display for PackError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message())
    }
}

impl std::error::Error for PackError {}

pub(super) fn io(error: &std::io::Error) -> PackError {
    PackError::Io(error.to_string())
}
