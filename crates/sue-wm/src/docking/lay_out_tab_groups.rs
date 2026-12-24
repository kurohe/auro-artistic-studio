//! Where tab groups, their tabs and headers go.

use super::*;

/// A group where it goes this frame.
#[derive(Clone, Debug, PartialEq)]
pub struct LaidGroup<P> {
    /// What holds it.
    pub holder: Holder,
    /// Its place in its holder.
    pub index: usize,
    /// Its whole rect.
    pub rect: Rect,
    /// The tabs that show.
    pub tabs: Vec<P>,
    /// The tab showing.
    pub active: P,
    /// Where the palette showing is drawn: below the header, if any.
    pub body: Rect,
    /// Each tab's rect in the header (empty without one): shared out
    /// evenly by [`DockLayout::layout`], where the strip laid them once
    /// it is drawn ([`DockLayout::tabs_ui`]).
    pub tab_rects: Vec<(P, Rect)>,
}

/// A line people drag between two groups.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Split {
    /// What holds both groups.
    pub holder: Holder,
    /// The group above (or left).
    pub upper: usize,
    /// The group below (or right).
    pub lower: usize,
    /// The line's rect.
    pub rect: Rect,
    /// The holder's length along the split: a column's height, the
    /// bottom row's width.
    pub span: f32,
}

/// Where everything goes this frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Laid<P> {
    /// The groups that show.
    pub groups: Vec<LaidGroup<P>>,
    /// This geometry is the rotated, vertically scrolling workspace.
    pub workspace: bool,
    /// How far the content extends below its viewport.
    pub scroll_max: f32,
    /// Columns: side, index, rect.
    pub columns: Vec<(Side, usize, Rect)>,
    /// Lines between groups.
    pub splits: Vec<Split>,
    /// Columns' inner edges people drag: side, column, rect.
    pub edges: Vec<(Side, usize, Rect)>,
    /// The icon strip at the right, when it shows.
    pub strip: Option<Rect>,
    /// Palettes in the right strip: the collapsed ones, the right side's
    /// folded columns, then those the window had no room for.
    pub icons: Vec<P>,
    /// The icon strip at the left, while the left columns are folded.
    pub left_strip: Option<Rect>,
    /// Palettes in the left strip.
    pub left_icons: Vec<P>,
    /// Closed sides' bars.
    pub handles: Vec<(Side, Rect)>,
    /// The top row, when it shows.
    pub top: Option<Rect>,
    /// The bottom row, when it shows.
    pub bottom: Option<Rect>,
    /// What is left for the work area.
    pub center: Rect,
    /// [`Self::icons`] in groups: palettes that were tabs of one group
    /// share an icon group.
    pub icon_groups: Vec<Vec<P>>,
    /// [`Self::left_icons`] in groups.
    pub left_icon_groups: Vec<Vec<P>>,
    /// The top row folded into icons, across the window.
    pub top_strip: Option<IconStrip<P>>,
    /// The bottom row folded into icons, under the work area.
    pub bottom_strip: Option<IconStrip<P>>,
    /// Closed rows' bars.
    pub row_handles: Vec<(Row, Rect)>,
}

/// A row folded into icons: where it is and its icon groups, left to
/// right.
#[derive(Clone, Debug, PartialEq)]
pub struct IconStrip<P> {
    /// The strip.
    pub rect: Rect,
    /// The icons, a group per palette group of the row.
    pub groups: Vec<Vec<P>>,
}

impl<P: DockPanel> Laid<P> {
    /// Fills the whole strip with the void surface, so nothing behind it
    /// (a wallpaper) shows through the gaps. Call it before `paint_rows`
    /// in a workspace that should look solid rather than see-through.
    pub fn paint_backdrop(&self, ui: &Ui, theme: &Theme) {
        ui.painter().rect_filled(self.center, 0.0, theme.surface(0));
    }

    /// Paints the rows of the strip, the one rule for every workspace
    /// (the Hub, a studio): each row in the panel color, with a bar of
    /// void along its top. Nothing is filled between the rows, so what
    /// is behind the strip (a wallpaper) shows through the gaps.
    pub fn paint_rows(&self, ui: &Ui, theme: &Theme) {
        for (_, _, row) in &self.columns {
            ui.painter().rect_filled(*row, 0.0, theme.panel);
            let bar = Rect::from_min_size(row.min, vec2(row.width(), COLUMN_BAR));
            ui.painter().rect_filled(bar, 0.0, theme.void);
        }
    }

    /// Each palette showing and the rect it is drawn in.
    pub fn docked(&self) -> impl Iterator<Item = (P, Rect)> + '_ {
        self.groups.iter().map(|group| (group.active, group.body))
    }
}

/// Heights (or widths) sharing `length` by weight, each at least its
/// least. What a group's weight would give below its least is taken from
/// the largest group with room to spare above its own least, then the
/// next largest, so a crowded column never squeezes one palette (a Layer
/// palette's list) to nothing while another keeps room it does not
/// need. When the leasts alone do not fit, each gets the same share of
/// its least.
pub(super) fn share(length: f32, entries: &[(f32, f32)]) -> Vec<f32> {
    let length = length.max(0.0);
    let leasts: Vec<f32> = entries.iter().map(|(_, least)| least.max(0.0)).collect();
    let needed: f32 = leasts.iter().sum();
    if needed >= length {
        let ratio = if needed > 0.0 { length / needed } else { 0.0 };
        return leasts.iter().map(|least| least * ratio).collect();
    }
    let total: f32 = entries.iter().map(|(weight, _)| weight.max(0.01)).sum();
    let mut sizes: Vec<f32> = entries
        .iter()
        .map(|(weight, _)| length * weight.max(0.01) / total)
        .collect();
    let mut deficit = 0.0;
    for (size, least) in sizes.iter_mut().zip(&leasts) {
        if *size < *least {
            deficit += *least - *size;
            *size = *least;
        }
    }
    // The leasts fit, so the groups' spare room covers the deficit.
    while deficit > 0.001 {
        let Some((size, least)) = sizes
            .iter_mut()
            .zip(&leasts)
            .filter(|(size, least)| **size > **least + 0.001)
            .max_by(|a, b| a.0.total_cmp(b.0))
        else {
            break;
        };
        let given = (*size - least).min(deficit);
        *size -= given;
        deficit -= given;
    }
    sizes
}

/// Equal tabs across a group's tab strip: where the tabs are until the
/// strip is drawn and says where it laid them ([`DockLayout::tabs_ui`]).
pub(super) fn tab_rects<P: Copy>(strip: Rect, tabs: &[P]) -> Vec<(P, Rect)> {
    if tabs.is_empty() {
        return Vec::new();
    }
    let width = (strip.width() / tabs.len() as f32).min(140.0);
    tabs.iter()
        .enumerate()
        .map(|(at, tab)| {
            let left = strip.left() + at as f32 * width;
            (
                *tab,
                Rect::from_min_size(pos2(left, strip.top()), vec2(width, strip.height())),
            )
        })
        .collect()
}

/// Where the tab of the palette whose key is `key` is in a dock header,
/// as the last frame drew it (none when no header drew it then): for what
/// points at a palette (a tour, a test), whether its name shows or only
/// its icon.
pub fn tab_place(ctx: &egui::Context, key: &str) -> Option<Rect> {
    let now = ctx.cumulative_pass_nr();
    ctx.data(|data| data.get_temp::<(u64, Rect)>(tab_place_id(key)))
        .filter(|(pass, _)| pass + 1 >= now)
        .map(|(_, place)| place)
}

/// Where the tab named `name` (its palette's name, as its tooltip says
/// it) is in a dock header, as the last frame drew it: for a test or a
/// tour that points at a palette by the name it reads, while a folded tab
/// shows only its icon.
pub fn tab_place_named(ctx: &egui::Context, name: &str) -> Option<Rect> {
    let now = ctx.cumulative_pass_nr();
    ctx.data(|data| data.get_temp::<(u64, Rect)>(tab_name_id(name)))
        .filter(|(pass, _)| pass + 1 >= now)
        .map(|(_, place)| place)
}

/// Where the bottom row (the timeline's, under the work area) was laid
/// in the last frame, while it is open: for a test or a tour that drags
/// its edge or looks at how tall it is.
pub fn bottom_row(ctx: &egui::Context) -> Option<Rect> {
    let now = ctx.cumulative_pass_nr();
    ctx.data(|data| data.get_temp::<(u64, Rect)>(Id::unique("sue-dock-bottom-row")))
        .filter(|(pass, _)| pass + 1 >= now)
        .map(|(_, place)| place)
}

/// Where [`tab_place_named`] keeps a tab's place.
pub(super) fn tab_name_id(name: &str) -> Id {
    Id::unique(("sue-dock-tab-named", name))
}

/// Where [`tab_place`] keeps a tab's place.
pub(super) fn tab_place_id(key: &str) -> Id {
    Id::unique(("sue-dock-tab-place", key))
}

/// Whether a group of `tabs` has a header: more than one tab, or one
/// that is [headed](DockPanel::headed).
pub(super) fn has_header<P: DockPanel>(tabs: &[P]) -> bool {
    tabs.len() > 1 || tabs.iter().any(|tab| tab.headed())
}

/// A drop at `at` on `group`'s header: between the tabs, before the
/// first whose middle lies right of `at`, else after the last. The line
/// shows where the tab goes.
pub(super) fn header_drop<P: Copy>(group: &LaidGroup<P>, at: Pos2) -> Option<(Target<P>, Rect)> {
    let (first, last) = (group.tab_rects.first()?, group.tab_rects.last()?);
    let strip = Rect::from_min_max(
        pos2(group.rect.left(), first.1.top()),
        pos2(group.rect.right(), first.1.bottom()),
    );
    if !strip.contains(at) {
        return None;
    }
    let line = |x: f32| Rect::from_min_size(pos2(x - 1.5, strip.top()), vec2(3.0, strip.height()));
    Some(
        match group
            .tab_rects
            .iter()
            .find(|(_, rect)| at.x < rect.center().x)
        {
            Some((tab, rect)) => (
                Target::Join {
                    anchor: *tab,
                    before: true,
                },
                line(rect.left()),
            ),
            None => (
                Target::Join {
                    anchor: last.0,
                    before: false,
                },
                line(last.1.right()),
            ),
        },
    )
}

/// A group's place in `rect`: its tab strip and body.
pub(super) fn lay_group<P: DockPanel>(
    holder: Holder,
    index: usize,
    group: &Group<P>,
    rect: Rect,
    shown: &dyn Fn(P) -> bool,
) -> Option<LaidGroup<P>> {
    let tabs = group.visible(shown);
    let active = group.current(shown)?;
    // Padding all around: every group is a window of its own.
    let rect = rect.shrink(GROUP_INSET);
    let (body, tab_rects) = if has_header(&tabs) {
        let strip = Rect::from_min_size(rect.min, vec2(rect.width(), TAB_STRIP));
        let inset = active.header_inset().min(strip.width());
        (
            Rect::from_min_max(pos2(rect.left(), strip.bottom()), rect.max),
            tab_rects(
                Rect::from_min_max(pos2(strip.left() + inset, strip.top()), strip.max),
                &tabs,
            ),
        )
    } else {
        (rect, Vec::new())
    };
    Some(LaidGroup {
        holder,
        index,
        rect,
        tabs,
        active,
        body,
        tab_rects,
    })
}
