//! What a dock holds: palettes, tab groups, columns and rows.

use super::*;

/// How a palette's tab in a dock header looks: its name, its icon and the
/// keys that show it (empty for none).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TabFace {
    /// What the palette is called.
    pub name: String,
    /// Its icon; a tab with one shows only it when names do not fit.
    pub icon: Option<Icon>,
    /// The keys that show it, for its tooltip.
    pub keys: String,
}

/// A palette a studio's dock holds.
pub trait DockPanel: Copy + Eq + std::fmt::Debug + 'static {
    /// Every palette the studio has.
    fn all() -> &'static [Self];

    /// Its name in saved layouts; never translated, never changed.
    fn key(self) -> &'static str;

    /// The palette a saved layout names: its key, or a name older layouts
    /// used for it.
    fn named(text: &str) -> Option<Self> {
        Self::all()
            .iter()
            .copied()
            .find(|panel| panel.key() == text)
    }

    /// The width a narrow palette (a tool strip) starts at in a column of
    /// its own; such a palette never becomes a tab.
    fn fixed_width(self) -> Option<f32> {
        None
    }

    /// The least width it is usable at, when people drag its column's edge.
    fn min_width(self) -> f32 {
        least_width()
    }

    /// A palette that is nowhere until people tear it off another
    /// palette's tab (a missing one is not put back where the default
    /// layout has it).
    fn optional(self) -> bool {
        false
    }

    /// The least height it is usable at.
    fn min_height(self) -> f32 {
        least_height()
    }

    /// The size of its window when it floats.
    fn float_size(self) -> Vec2 {
        vec2(260.0, 320.0)
    }

    /// It stays open when its side folds into icons or the window runs
    /// out of room (a tool strip).
    fn anchored(self) -> bool {
        false
    }

    /// Whether the dock draws its name over it in a header, also when it
    /// is alone in its group. A group with more than one palette always
    /// has one, its tabs. A headed palette draws no title of its own: the
    /// header is its one title, and dragging it moves the palette.
    fn headed(self) -> bool {
        false
    }

    /// The room its header leaves at its left, for a button the studio
    /// draws there (a palette's menu).
    fn header_inset(self) -> f32 {
        0.0
    }

    /// The studio's work area, a tile like any other: the studio draws it
    /// in [`Laid::center`]. It never tabs with another palette, and a row
    /// of the scrolling workspace that holds it is as tall as the window.
    fn canvas(self) -> bool {
        false
    }

    /// Every layout style the studio has, the default one first. A studio
    /// with a single design may leave it empty and give its layout in
    /// [`Self::default_layout`] alone.
    fn styles() -> &'static [LayoutStyle<Self>] {
        &[]
    }

    /// Where the palettes are until people move them, and after Reset,
    /// for callers without a style at hand: the first style's layout
    /// (the first built one, so a grayed style is never the default).
    fn default_layout() -> DockLayout<Self> {
        Self::styles()
            .iter()
            .find(|style| style.available)
            .map_or_else(DockLayout::empty, |style| (style.layout)())
    }

    /// The style `id` names when it can be chosen, else the first style
    /// that can (a settings file may name a style that is not built yet,
    /// or one a later version dropped). `None` only without styles.
    fn style(id: &str) -> Option<&'static LayoutStyle<Self>> {
        let styles = Self::styles();
        styles
            .iter()
            .find(|style| style.available && style.id == id)
            .or_else(|| styles.iter().find(|style| style.available))
    }

    /// The layout of the style `id` names ([`Self::style`]), or
    /// [`Self::default_layout`] without styles.
    fn style_layout(id: &str) -> DockLayout<Self> {
        Self::style(id).map_or_else(Self::default_layout, |style| (style.layout)())
    }
}

/// One way a studio's workspace is designed: which palettes there are and
/// where they sit until people move them. A studio lists its styles in
/// [`DockPanel::styles`]; people pick one, and Reset goes back to that
/// style's layout ([`DockLayout::reset`]).
#[derive(Clone, Copy, Debug)]
pub struct LayoutStyle<P: DockPanel> {
    /// Its name in settings files; never translated, never changed.
    pub id: &'static str,
    /// The language database id of the name people read.
    pub label: &'static str,
    /// `false` lists it grayed out: it is not built yet and can never be
    /// the one in use.
    pub available: bool,
    /// Where the palettes are until people move them, and after Reset.
    pub layout: fn() -> DockLayout<P>,
}

/// A side of the work area with columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    /// Its place in [`DockLayout::folded`] and [`DockLayout::hidden`].
    #[must_use]
    pub fn index(self) -> usize {
        match self {
            Side::Left => 0,
            Side::Right => 1,
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Side::Left => "left",
            Side::Right => "right",
        }
    }
}

/// A row of the dock: across the top of the window, or along the work
/// area's bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Row {
    Top,
    Bottom,
}

impl Row {
    /// Its place in [`DockLayout::row_folded`] and
    /// [`DockLayout::row_hidden`].
    #[must_use]
    pub fn index(self) -> usize {
        match self {
            Row::Top => 0,
            Row::Bottom => 1,
        }
    }

    /// What holds its groups.
    #[must_use]
    pub fn holder(self) -> Holder {
        match self {
            Row::Top => Holder::Top,
            Row::Bottom => Holder::Bottom,
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Row::Top => "top",
            Row::Bottom => "bottom",
        }
    }
}

/// Palettes stacked as tabs, one showing, with a share of their column's
/// height (or of the bottom row's width).
#[derive(Clone, Debug, PartialEq)]
pub struct Group<P> {
    /// The tabs, in order.
    pub tabs: Vec<P>,
    /// The tab showing.
    pub active: usize,
    /// Its share of the room.
    pub weight: f32,
}

impl<P: DockPanel> Group<P> {
    /// A group of one palette.
    #[must_use]
    pub fn one(panel: P, weight: f32) -> Self {
        Self {
            tabs: vec![panel],
            active: 0,
            weight,
        }
    }

    /// The tabs `shown` lets show.
    pub(super) fn visible(&self, shown: &dyn Fn(P) -> bool) -> Vec<P> {
        self.tabs
            .iter()
            .copied()
            .filter(|tab| shown(*tab))
            .collect()
    }

    /// The tab showing: the chosen one, or the first that may show.
    pub(super) fn current(&self, shown: &dyn Fn(P) -> bool) -> Option<P> {
        self.tabs
            .get(self.active)
            .copied()
            .filter(|tab| shown(*tab))
            .or_else(|| self.visible(shown).first().copied())
    }

    pub(super) fn fixed(&self) -> bool {
        self.tabs.iter().any(|tab| tab.fixed_width().is_some())
    }
}

/// A column of palette groups sharing its height by weight.
#[derive(Clone, Debug, PartialEq)]
pub struct Column<P> {
    /// The groups, top to bottom.
    pub groups: Vec<Group<P>>,
    /// Its width in points (palettes with a fixed width decide it).
    pub width: f32,
}

impl<P: DockPanel> Column<P> {
    /// A column of one palette per group, each with its weight.
    #[must_use]
    pub fn of(panels: &[(P, f32)], width: f32) -> Self {
        Self {
            groups: panels
                .iter()
                .map(|(panel, weight)| Group::one(*panel, *weight))
                .collect(),
            width,
        }
    }

    pub(super) fn anchored(&self) -> bool {
        self.groups
            .iter()
            .any(|group| group.tabs.iter().any(|tab| tab.anchored()))
    }
}

/// What holds a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Holder {
    /// Column `usize` on a side, counted from the window's edge inward.
    Column(Side, usize),
    /// A horizontal row in a vertically scrolling workspace. Its groups
    /// are side by side, while the rows themselves form the scroll strip.
    WorkspaceRow(Side, usize),
    /// The row across the top.
    Top,
    /// The row along the bottom.
    Bottom,
}

impl Holder {
    /// A row: its groups sit side by side.
    #[must_use]
    pub fn is_row(self) -> bool {
        matches!(self, Holder::Top | Holder::Bottom | Holder::WorkspaceRow(..))
    }
}

/// Where a dragged palette goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target<P> {
    /// A tab in `anchor`'s group: just before `anchor` when `before`, else
    /// the last.
    Join { anchor: P, before: bool },
    /// A group of its own just before (above, or left of in the bottom
    /// row) or after `anchor`'s group.
    Beside { anchor: P, after: bool },
    /// A column of its own on `side`: next to `anchor`'s column, inward
    /// when the flag is `true`, or the innermost.
    Column {
        side: Side,
        beside: Option<(P, bool)>,
    },
    /// A group of its own at the end of the top row.
    Top,
    /// A group of its own at the end of the bottom row.
    Bottom,
    /// An icon in the strip.
    Icon,
    /// A window of its own at this place.
    Float(Pos2),
}

/// What is being dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Drag<P> {
    /// A column's inner edge.
    Edge {
        side: Side,
        column: usize,
        from: f32,
        width: f32,
        /// The workspace rotates column extents onto the vertical axis.
        vertical: bool,
    },
    /// The line between two groups.
    Split {
        holder: Holder,
        upper: usize,
        lower: usize,
        from: f32,
        weights: (f32, f32),
        per_point: f32,
    },
    /// The bottom row's top edge: where the drag began, the row's height
    /// as it was drawn then, and the most it may grow to (the room the
    /// layout leaves it).
    Bottom { from: f32, height: f32, most: f32 },
    /// The top row's bottom edge.
    Top { from: f32, height: f32 },
    /// A palette, by its title bar, tab or icon: where the drag began and
    /// where the pointer was last seen (a pen or a finger goes away in the
    /// same moment it lifts, so the drop happens there).
    Panel { panel: P, from: Pos2, at: Pos2 },
}

/// Where every palette is.
#[derive(Clone, Debug, PartialEq)]
pub struct DockLayout<P> {
    /// Columns from the window's left edge inward.
    pub left: Vec<Column<P>>,
    /// Columns from the window's right edge inward.
    pub right: Vec<Column<P>>,
    /// The row across the top of the window, left to right.
    pub top: Vec<Group<P>>,
    /// The top row's height.
    pub top_height: f32,
    /// The row along the bottom of the work area, left to right.
    pub bottom: Vec<Group<P>>,
    /// The bottom row's height.
    pub bottom_height: f32,
    /// Floating palettes and their windows' rects, inside the studio.
    pub floating: Vec<(P, Rect)>,
    /// Palettes popped out into windows of their own and those windows'
    /// rects, relative to the main window (they may lie outside it).
    pub windows: Vec<(P, Rect)>,
    /// Palettes collapsed to icons in the strip.
    pub iconized: Vec<P>,
    /// The collapsed palette showing beside the strip.
    pub popped: Option<P>,
    /// The palette whose menu is open.
    pub menu: Option<P>,
    /// Each side's columns folded into icons (Clip Studio Paint's single
    /// arrow), left then right. Anchored palettes stay.
    pub folded: [bool; 2],
    /// Each side closed whole (Clip Studio Paint's double arrow).
    pub hidden: [bool; 2],
    /// Whether the open columns take all the width the row has, so no
    /// empty centre is left between them: the leftover goes to the open
    /// right column, or to the left one when there is none.
    pub fill_width: bool,
    /// Each row folded into a strip of icons, top then bottom (a Timeline
    /// that is only an icon under the work area).
    pub row_folded: [bool; 2],
    /// Each row closed whole, leaving a thin bar that opens it again.
    pub row_hidden: [bool; 2],
    /// Collapsed palettes that share an icon group with the one before
    /// them in [`Self::iconized`] (they were tabs of one group).
    pub icon_joined: Vec<P>,
    /// Palettes people closed for good: [`Self::fill_missing`] leaves them
    /// closed, and saved layouts remember it.
    pub closed: Vec<P>,
    /// Floating palettes rolled up to their header (Clip Studio Paint's
    /// Minimize). Not kept in the layout's lines: a palette opens whole.
    pub rolled: Vec<P>,
    pub(super) drag: Option<Drag<P>>,
}

impl<P: DockPanel> Default for DockLayout<P> {
    fn default() -> Self {
        P::default_layout()
    }
}
