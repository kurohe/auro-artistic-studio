//! The options of the drawing engine: each named once, and the checklist
//! an engine shows them in. Data only; the interface draws the rows.

/// One setting an engine can list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrushOption {
    Size,
    Opacity,
    Smooth,
    Hardness,
    Texture,
    BlurEdge,
}

/// A heading of the checklist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SectionKind {
    Basic,
    Shape,
}

/// A heading and the options it shows while checked.
#[derive(Debug)]
pub struct Section {
    pub kind: SectionKind,
    pub options: &'static [BrushOption],
}

/// The Pixtor's checklist.
pub const PIXTOR: &[Section] = &[
    Section {
        kind: SectionKind::Basic,
        options: &[
            BrushOption::Size,
            BrushOption::Opacity,
            BrushOption::Smooth,
            BrushOption::Hardness,
        ],
    },
    Section {
        kind: SectionKind::Shape,
        options: &[BrushOption::Texture, BrushOption::BlurEdge],
    },
];
