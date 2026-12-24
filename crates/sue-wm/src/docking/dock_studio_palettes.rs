//! A dock for a studio's palettes, as Clip Studio Paint's: columns at the
//! left and right of the work area, a row across the top of the window (a
//! command bar's) and a row along the work area's bottom, each made of
//! palette groups that share the room by weight; a group holds one palette
//! or several as tabs. Palettes can also float in windows inside the
//! studio, pop out into windows of their own (outside the main window
//! too), or collapse to icons in a strip at the right.
//!
//! People drag a palette by its title bar, its tab or its icon onto a
//! group (it becomes a tab there), above, below or beside a group (a group
//! of its own), against a column's edge (a column of its own), onto the
//! top or the bottom, into the strip, or anywhere else to float it; they
//! drag the lines between columns, rows and groups to share the room
//! differently. Every column resizes, the narrow ones (a tool strip) too.
//! A studio may also have optional palettes that are nowhere until people
//! tear them off another palette's tab ([`DockPanel::optional`],
//! [`DockLayout::begin_drag`]). The layout reads and writes as lines of
//! text ([`DockLayout::to_lines`]), so a studio keeps it between runs and
//! under names (workspaces).
//!
//! The studio says what its palettes are ([`DockPanel`]) and draws them in
//! the rects [`DockLayout::layout`] gives; the dock draws the tabs, the
//! splitters and the drop targets and does the moving.

use egui::{
    Align2, Color32, CursorIcon, Id, LayerId, Order, Pos2, Rect, Sense, Stroke, StrokeKind, Ui,
    Vec2, pos2, vec2,
};

use crate::Theme;
use crate::icons::Icon;
use crate::ui::{Density, Tab, TabStrip};

/// Where [`DockLayout::splitters`] keeps the bottom row's place.
fn bottom_row_id() -> Id {
    Id::unique("sue-dock-bottom-row")
}

/// A place kept in the last frame (or this one).
fn fresh_place(ctx: &egui::Context, id: Id) -> Option<Rect> {
    let (pass, rect) = ctx.data(|data| data.get_temp::<(u64, Rect)>(id))?;
    (ctx.cumulative_pass_nr().saturating_sub(pass) <= 1).then_some(rect)
}

/// The bottom row (the Timeline's) as the last frame laid it.
#[must_use]
pub fn bottom_row(ctx: &egui::Context) -> Option<Rect> {
    fresh_place(ctx, bottom_row_id())
}

/// Where the last frame drew the tab of the palette named `name`.
#[must_use]
pub fn tab_place_named(ctx: &egui::Context, name: &str) -> Option<Rect> {
    fresh_place(ctx, lay_out_tab_groups::tab_name_id(name))
}

/// The width of the icon strip.
pub const STRIP: f32 = 34.0;

/// The bar at the top of every column and strip.
pub const COLUMN_BAR: f32 = 12.0;

/// How wide a closed side's bar is.
pub const HANDLE: f32 = 14.0;

/// The share of the screen that is the least any palette, row or work
/// area can be shrunk to, each way.
pub const LEAST_SHARE: f32 = 0.01;

/// The screen's width and height in points, as f32 bits, kept by
/// [`set_screen`] (1920 by 1080 until a layout has seen the real one).
static SCREEN_W: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x44F0_0000);
static SCREEN_H: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x4438_0000);

/// Tells the dock how big the screen it is laid out on is.
pub fn set_screen(size: Vec2) {
    use std::sync::atomic::Ordering::Relaxed;
    if size.x.is_finite() && size.y.is_finite() && size.x > 0.0 && size.y > 0.0 {
        SCREEN_W.store(size.x.to_bits(), Relaxed);
        SCREEN_H.store(size.y.to_bits(), Relaxed);
    }
}

/// The least width of anything in the dock: 1% of the screen's width.
#[must_use]
pub fn least_width() -> f32 {
    (f32::from_bits(SCREEN_W.load(std::sync::atomic::Ordering::Relaxed)) * LEAST_SHARE).max(1.0)
}

/// The least height of anything in the dock: 1% of the screen's height.
#[must_use]
pub fn least_height() -> f32 {
    (f32::from_bits(SCREEN_H.load(std::sync::atomic::Ordering::Relaxed)) * LEAST_SHARE).max(1.0)
}

/// The least height of the bottom row (the timeline's): 1% of the screen.
pub const BOTTOM_LEAST: f32 = 0.0;

/// How much of the work area the bottom row always leaves above it.
pub const BOTTOM_LEAVES: f32 = 0.0;

/// The height of a group's header: its tab strip, when it has more than
/// one tab or its palette is [headed](DockPanel::headed). The height of a
/// compact tab strip, which it is drawn with.
pub const TAB_STRIP: f32 = crate::ui::Density::Compact.tab_strip();

/// The work area never gets narrower than this while columns can
/// collapse.
pub const MIN_CENTER: f32 = 0.0;

/// How far from a column's edge a drop makes a column of its own.
const EDGE_DROP: f32 = 14.0;

/// How far a palette moves before it is being dragged.
const DRAG_START: f32 = 6.0;

/// The padding every group keeps from what is around it, in points: two
/// groups side by side are twice this apart, and a group is this far from
/// the edge of the window and from the work area.
pub const GROUP_INSET: f32 = 6.0;

impl<P: DockPanel> DockLayout<P> {
    /// No palette anywhere; a studio fills it in for its default layout.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            left: Vec::new(),
            right: Vec::new(),
            top: Vec::new(),
            top_height: 38.0,
            bottom: Vec::new(),
            bottom_height: 160.0,
            floating: Vec::new(),
            windows: Vec::new(),
            iconized: Vec::new(),
            popped: None,
            menu: None,
            folded: [false; 2],
            hidden: [false; 2],
            fill_width: false,
            row_folded: [false; 2],
            row_hidden: [false; 2],
            icon_joined: Vec::new(),
            closed: Vec::new(),
            rolled: Vec::new(),
            drag: None,
        }
    }

    fn columns(&self, side: Side) -> &Vec<Column<P>> {
        match side {
            Side::Left => &self.left,
            Side::Right => &self.right,
        }
    }

    fn columns_mut(&mut self, side: Side) -> &mut Vec<Column<P>> {
        match side {
            Side::Left => &mut self.left,
            Side::Right => &mut self.right,
        }
    }

    fn groups_mut(&mut self, holder: Holder) -> Option<&mut Vec<Group<P>>> {
        match holder {
            Holder::Column(side, column) | Holder::WorkspaceRow(side, column) => self
                .columns_mut(side)
                .get_mut(column)
                .map(|column| &mut column.groups),
            Holder::Top => Some(&mut self.top),
            Holder::Bottom => Some(&mut self.bottom),
        }
    }

}

#[cfg(test)]
#[path = "test_dock_studio_palettes.rs"]
mod tests;

// The rest of this module, one job to a file.
#[path = "describe_dock_layouts.rs"]
mod describe_dock_layouts;
pub use describe_dock_layouts::*;
#[path = "lay_out_tab_groups.rs"]
mod lay_out_tab_groups;
pub use lay_out_tab_groups::*;
#[path = "move_and_close_palettes.rs"]
mod move_and_close_palettes;
#[path = "save_and_read_layouts.rs"]
mod save_and_read_layouts;
#[path = "place_dock_areas.rs"]
mod place_dock_areas;
pub use place_dock_areas::*;
#[path = "drag_and_drop_palettes.rs"]
mod drag_and_drop_palettes;
