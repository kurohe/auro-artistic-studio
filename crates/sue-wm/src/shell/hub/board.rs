//! The Hub Home's panels as dock panels: the same shared dock
//! ([`crate::dock`]) Sue Paint's palettes use, so Welcome, New/Open,
//! Jump Back In dock, tab, resize, collapse to icons
//! and keep their places between runs exactly as palettes do.
//!
//! [`Shell::board_ui`] lays them out in the room of Home and draws them;
//! the layout is kept in the rice under [`HUB_LAYOUT_KEY`]. On a phone the
//! page keeps its single scrolling column and none of this runs.

use egui::{Align, Layout, Rect, StrokeKind, Ui, UiBuilder, Vec2};
use sue_rice::RiceValue;

use crate::dock::{
    COLUMN_BAR, Column, DockLayout, DockPanel, GROUP_INSET, Group, LaidGroup, LayoutStyle, TabFace,
};
use crate::icons::Icon;
use crate::ui::Space;
use crate::{ShellView, Theme};

use super::super::{Shell, ShellIo};
use super::HubAct;

/// Where every panel of Home is.
pub(super) type Board = DockLayout<HubPanel>;

/// The rice key that keeps where the panels are between runs: the
/// layout's lines, one to a line.
pub const HUB_LAYOUT_KEY: &str = "display.hub_layout";

/// A panel of the Hub's Home: one of the dockable boxes of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HubPanel {
    /// The logo and "Welcome to Sue".
    Welcome,
    /// The New and Open buttons.
    NewOpen,
    /// The search field, the "More" menu and the feed of recent work.
    JumpBackIn,
}

const ALL: [HubPanel; 3] = [
    HubPanel::Welcome,
    HubPanel::NewOpen,
    HubPanel::JumpBackIn,
];

impl DockPanel for HubPanel {
    fn all() -> &'static [Self] {
        &ALL
    }

    /// Saved layouts name panels by these; never translated, never changed.
    fn key(self) -> &'static str {
        match self {
            Self::Welcome => "hub-welcome",
            Self::NewOpen => "hub-new-open",
            Self::JumpBackIn => "hub-jump-back-in",
        }
    }

    /// Every panel has a header, so each one can be grabbed and moved
    /// (a lone palette with no header could only be moved by its edge).
    fn headed(self) -> bool {
        true
    }

    fn min_width(self) -> f32 {
        match self {
            Self::NewOpen => 150.0,
            Self::Welcome => 220.0,
            Self::JumpBackIn => 320.0,
        }
    }

    fn min_height(self) -> f32 {
        match self {
            Self::Welcome | Self::NewOpen => 56.0,
            Self::JumpBackIn => 200.0,
        }
    }

    fn float_size(self) -> Vec2 {
        match self {
            Self::Welcome => Vec2::new(420.0, 90.0),
            Self::NewOpen => Vec2::new(240.0, 80.0),
            Self::JumpBackIn => Vec2::new(760.0, 520.0),
        }
    }

    fn styles() -> &'static [LayoutStyle<Self>] {
        &[LayoutStyle {
            id: "home",
            label: "hub-layout-home",
            available: true,
            layout: home_layout,
        }]
    }
}

/// The page as it was: the name and New/Open across the top, Jump Back In
/// taking the rest of the width, with its search and tags above the feed.
fn home_layout() -> DockLayout<HubPanel> {
    let mut dock = DockLayout::empty();
    dock.top = vec![
        Group::one(HubPanel::Welcome, 5.0),
        Group::one(HubPanel::NewOpen, 1.0),
    ];
    dock.top_height = 96.0;
    dock.right = vec![Column::of(&[(HubPanel::JumpBackIn, 1.0)], 900.0)];
    dock
}

impl HubPanel {
    /// What its tab shows when it is stacked with another panel.
    #[must_use]
    pub fn face(self) -> TabFace {
        let (name, icon) = match self {
            Self::Welcome => (tr!("hub-welcome"), Icon::Home),
            Self::NewOpen => (tr!("hub-new"), Icon::Plus),
            Self::JumpBackIn => (tr!("hub-jump-back-in"), Icon::Recent),
        };
        TabFace {
            name,
            icon: Some(icon),
            keys: String::new(),
        }
    }
}

impl Shell {
    /// Home laid out as dock panels in `pane`. Reads the saved layout once
    /// from [`HUB_LAYOUT_KEY`] and writes it back whenever a drag, split or
    /// tab change alters it.
    #[allow(clippy::too_many_arguments, reason = "one frame of the Hub board")]
    pub(super) fn board_ui(
        &mut self,
        ui: &mut Ui,
        pane: Rect,
        io: &mut ShellIo<'_>,
        theme: &Theme,
        view: ShellView,
        full: bool,
        acts: &mut Vec<HubAct>,
    ) {
        if !self.hub.board_read {
            let saved = io.world.rice.get_str(HUB_LAYOUT_KEY).unwrap_or("");
            let lines: Vec<String> = saved
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(ToOwned::to_owned)
                .collect();
            if let Some(board) = Board::from_lines(&lines) {
                self.hub.board = board;
            }
            // Jump Back In must always be on the page. A saved layout can
            // list it as closed (the loader keeps closed panels closed) or
            // fold the side it sits on. Forget the closing, put the panel
            // back if it is not open, and unfold every side.
            let feed = HubPanel::JumpBackIn;
            self.hub.board.closed.retain(|panel| *panel != feed);
            if !self.hub.board.is_open(feed) {
                self.hub.board.dock(feed, crate::dock::Side::Right);
            }
            self.hub.board.hidden = [false; 2];
            self.hub.board.row_hidden = [false; 2];
            self.hub.board_read = true;
        }
        let before = self.hub.board.to_lines();
        let body = pane.shrink(GROUP_INSET);
        let shown = |_panel: HubPanel| true;
        // The same vertical strip of rows Sue Paint's workspace uses.
        let original_clip = ui.clip_rect();
        ui.set_clip_rect(body.intersect(original_clip));
        let mut laid = self
            .hub
            .board
            .layout_vertical_strip(body, &shown, self.hub.board_scroll.max(0.0));
        if crate::dock::strip_wheel(ui, body, &mut self.hub.board_scroll, laid.scroll_max) {
            laid = self
                .hub
                .board
                .layout_vertical_strip(body, &shown, self.hub.board_scroll);
        }
        for (_, _, row) in &laid.columns {
            ui.painter().rect_filled(*row, 0.0, theme.panel);
            let bar = Rect::from_min_size(row.min, egui::vec2(row.width(), COLUMN_BAR));
            ui.painter().rect_filled(bar, 0.0, theme.void);
        }
        let mut placed = Vec::with_capacity(laid.groups.len());
        for group in &laid.groups {
            placed.push(self.board_group_ui(ui, group, io, theme, view.clone(), full, acts));
            ui.painter()
                .rect_stroke(group.rect, 0.0, theme.hairline(), StrokeKind::Inside);
        }
        for (group, rects) in laid.groups.iter_mut().zip(placed) {
            if !rects.is_empty() {
                group.tab_rects = rects;
            }
        }
        self.hub.board.splitters(ui, &laid, theme, "hub-board");
        self.hub
            .board
            .drop_ui(ui, &laid, &|panel: HubPanel| panel.face().name, theme);
        crate::dock::strip_scrollbar(
            ui,
            body,
            &mut self.hub.board_scroll,
            laid.scroll_max,
            theme,
            "hub-board",
        );
        ui.set_clip_rect(original_clip);
        let after = self.hub.board.to_lines();
        if after != before {
            let _ = io
                .world
                .rice
                .set(HUB_LAYOUT_KEY, RiceValue::Text(after.join("\n")));
        }
    }

    /// One docked group on Home: its drag grip, active panel body, and
    /// header tabs. Returns where the header laid each tab.
    #[allow(clippy::too_many_arguments, reason = "one group of the Hub board")]
    fn board_group_ui(
        &mut self,
        ui: &mut Ui,
        group: &LaidGroup<HubPanel>,
        io: &mut ShellIo<'_>,
        theme: &Theme,
        view: ShellView,
        full: bool,
        acts: &mut Vec<HubAct>,
    ) -> Vec<(HubPanel, Rect)> {
        let grab = Rect::from_min_max(
            group.rect.min,
            egui::pos2(group.rect.right(), group.body.top()),
        );
        if grab.is_positive() {
            self.hub.board.grip(ui, grab, group.active, "hub-board");
        }
        let pad = theme.space(Space::S4);
        let inner = group.body.shrink(pad);
        let mut body_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(inner)
                .id_salt(("sue-hub-panel", group.active.key()))
                .layout(Layout::top_down(Align::Min)),
        );
        body_ui.set_clip_rect(group.body);
        let width = inner.width().max(0.0);
        egui::ScrollArea::vertical()
            .id_salt(("sue-hub-panel-scroll", group.active.key()))
            .auto_shrink([false, false])
            .show(&mut body_ui, |ui| match group.active {
                HubPanel::Welcome => Self::welcome_ui(ui, width, theme),
                HubPanel::NewOpen => self.new_open_ui(ui, io, theme, acts),
                HubPanel::JumpBackIn => {
                    self.jump_back_in_ui(ui, width, io, theme);
                    self.feed_ui(ui, io, theme, view, full, acts);
                }
            });
        let faces: Vec<(HubPanel, TabFace)> = group
            .tabs
            .iter()
            .map(|panel| (*panel, panel.face()))
            .collect();
        let face = |panel: HubPanel| {
            faces
                .iter()
                .find(|(found, _)| *found == panel)
                .map(|(_, face)| face.clone())
                .unwrap_or_default()
        };
        self.hub.board.tabs_ui(ui, group, &face, theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_panel_is_placed_and_the_layout_round_trips() {
        let dock = HubPanel::default_layout();
        for panel in HubPanel::all() {
            assert!(dock.has(*panel), "{panel:?} has a place");
        }
        let again = DockLayout::<HubPanel>::from_lines(&dock.to_lines()).expect("reads back");
        assert_eq!(again.to_lines(), dock.to_lines());
    }

    #[test]
    fn keys_are_unique() {
        let mut keys: Vec<_> = HubPanel::all().iter().map(|p| p.key()).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), HubPanel::all().len());
    }
}
