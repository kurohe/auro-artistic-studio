//! Every setting there is ([`BrushOption`]), and what each brush engine lists of them.

/// One setting an engine can list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrushOption {
    Size,
    Opacity,
    Smooth,
    Texture,
    BlurEdge,
    /// How the stroke's color mixes with the pixels under it.
    BlendMode,
    /// Opacity of an area, which pressure does not change.
    AreaOpacity,
    /// Close and fill's Target color.
    CloseTarget,
    ConnectedOnly,
    CloseGap,
    Tolerance,
    AreaScaling,
    /// Refer multiple with what it shows while on.
    Refer,
    /// The shape a drag lays: freehand, square or circle.
    Formation,
    /// Whether the shape, the freehand one too, is filled or only outlined.
    Filled,
    /// A dotted line round every pixel painted at all, as a selection
    /// shows. No brush engine lists it; drawing a selection uses it.
    DottedOutline,
}

/// A heading of the checklist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SectionKind {
    Basic,
    Shape,
    /// The basics of a tool that fills areas.
    Fill,
    Area,
    Reference,
}

/// A heading and the options it shows while checked.
#[derive(Debug)]
pub struct Section {
    pub kind: SectionKind,
    pub options: &'static [BrushOption],
}

/// The basics of a stroke.
const STROKE: &[BrushOption] = &[BrushOption::Size, BrushOption::Opacity, BrushOption::Smooth];

/// The Pictor's checklist.
pub const PICTOR: &[Section] = &[
    Section {
        kind: SectionKind::Basic,
        options: &[
            BrushOption::Size,
            BrushOption::Opacity,
            BrushOption::Smooth,
            BrushOption::BlendMode,
        ],
    },
    Section {
        kind: SectionKind::Shape,
        options: &[
            BrushOption::Formation,
            BrushOption::Filled,
            BrushOption::Texture,
            BrushOption::BlurEdge,
        ],
    },
];

/// The Eraser's checklist: the Pictor's without Texture and Blending mode.
pub const ERASER: &[Section] = &[
    Section {
        kind: SectionKind::Basic,
        options: STROKE,
    },
    Section {
        kind: SectionKind::Shape,
        options: &[BrushOption::BlurEdge],
    },
];

/// The Blend tool's blur checklist.
pub const BLEND: &[Section] = &[
    Section {
        kind: SectionKind::Basic,
        options: STROKE,
    },
    Section {
        kind: SectionKind::Shape,
        options: &[BrushOption::BlurEdge],
    },
];

/// How an area is found.
const AREA: &[BrushOption] = &[
    BrushOption::ConnectedOnly,
    BrushOption::CloseGap,
    BrushOption::Tolerance,
    BrushOption::AreaScaling,
];

/// The Fill tool's checklist.
pub const FILL: &[Section] = &[
    Section {
        kind: SectionKind::Fill,
        options: &[BrushOption::AreaOpacity, BrushOption::BlurEdge],
    },
    Section {
        kind: SectionKind::Area,
        options: AREA,
    },
    Section {
        kind: SectionKind::Reference,
        options: &[BrushOption::Refer],
    },
];

/// Close and fill's checklist: the Fill tool's with its Target color.
pub const CLOSE_FILL: &[Section] = &[
    Section {
        kind: SectionKind::Fill,
        options: FILL[0].options,
    },
    Section {
        kind: SectionKind::Area,
        options: &[
            BrushOption::CloseTarget,
            BrushOption::ConnectedOnly,
            BrushOption::CloseGap,
            BrushOption::Tolerance,
            BrushOption::AreaScaling,
        ],
    },
    Section {
        kind: SectionKind::Reference,
        options: FILL[2].options,
    },
];

/// Auto Select's checklist: the Fill tool's without Opacity.
pub const AUTO_SELECT: &[Section] = &[
    Section {
        kind: SectionKind::Fill,
        options: &[BrushOption::BlurEdge],
    },
    Section {
        kind: SectionKind::Area,
        options: AREA,
    },
    Section {
        kind: SectionKind::Reference,
        options: FILL[2].options,
    },
];
