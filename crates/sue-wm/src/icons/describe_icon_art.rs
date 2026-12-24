//! Parts, keylines, art and styles.

use super::*;

/// The width of the pen in units of the 24 unit canvas.
pub const WEIGHT: f32 = 1.5;

/// The margin of the canvas nothing is drawn in, in units.
pub const MARGIN: f32 = 2.0;

/// How many pens wide the gap is that [`Part::Clear`] cuts: the pen
/// itself and a clear pen on each side of it.
pub const CLEAR: f32 = 3.0;

/// The largest tile that is made, in pixels. A larger icon is drawn from
/// a tile of this size, scaled up.
pub(super) const LARGEST: f32 = 512.0;

/// One layer of an icon: path data, and what is done with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Drawn along with the pen.
    Stroke(&'static str),
    /// Filled. Every subpath is closed, and one that runs the other way
    /// round than the subpath it lies in is a hole.
    Fill(&'static str),
    /// A gap cut into the parts before it: what a pen three times as
    /// wide would cover is taken away. Followed by a `Stroke` of the
    /// same data, it lets a line cross a shape with clear space on both
    /// sides.
    Clear(&'static str),
}

impl Part {
    /// The path data.
    #[must_use]
    pub const fn data(&self) -> &'static str {
        match self {
            Self::Stroke(data) | Self::Fill(data) | Self::Clear(data) => data,
        }
    }
}

/// The shape an icon is fitted to, centered on the canvas.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Keyline {
    /// A circle 20 units across: round pictures.
    Circle,
    /// A square of 18 units: square pictures and those that lie
    /// diagonally.
    Square,
    /// A box 20 wide and 16 high.
    Wide,
    /// A box 16 wide and 20 high.
    Tall,
}

impl Keyline {
    /// All four.
    pub const ALL: [Self; 4] = [Self::Circle, Self::Square, Self::Wide, Self::Tall];

    /// Its name: `circle`, `square`, `wide`, `tall`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Circle => "circle",
            Self::Square => "square",
            Self::Wide => "wide",
            Self::Tall => "tall",
        }
    }

    /// Its width and height, in units.
    #[must_use]
    pub const fn size(self) -> [f32; 2] {
        match self {
            Self::Circle => [20.0, 20.0],
            Self::Square => [18.0, 18.0],
            Self::Wide => [20.0, 16.0],
            Self::Tall => [16.0, 20.0],
        }
    }

    /// The box it fills on the canvas: `[left, top, right, bottom]`.
    #[must_use]
    pub fn bounds(self) -> [f32; 4] {
        let [width, height] = self.size();
        let middle = fit::CANVAS / 2.0;
        [
            middle - width / 2.0,
            middle - height / 2.0,
            middle + width / 2.0,
            middle + height / 2.0,
        ]
    }
}

/// The drawing of one icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Art {
    /// The shape it is fitted to.
    pub keyline: Keyline,
    /// The icon as a line, part over part.
    pub line: &'static [Part],
    /// Its solid twin, for the "on" half of an on and off pair. Empty
    /// for an icon that has none.
    pub solid: &'static [Part],
}

impl Art {
    /// The parts drawn for `style`: the solid twin when it is asked for
    /// and there is one, the line otherwise.
    #[must_use]
    pub const fn parts(&self, style: IconStyle) -> &'static [Part] {
        match style {
            IconStyle::Solid if !self.solid.is_empty() => self.solid,
            _ => self.line,
        }
    }
}

/// How an icon is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum IconStyle {
    /// As a line of one weight: the style of every icon.
    #[default]
    Line,
    /// Filled: the "on" half of an on and off pair. An icon without a
    /// solid twin is drawn as its line.
    Solid,
}

impl IconStyle {
    /// Both.
    pub const ALL: [Self; 2] = [Self::Line, Self::Solid];

    /// Its name: `line`, `solid`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Line => "line",
            Self::Solid => "solid",
        }
    }
}
