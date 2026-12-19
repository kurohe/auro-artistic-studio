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
    /// Start: "Welcome to Sue" with the New and Open buttons, and the
    /// buttons add-ons put there (one panel; it used to be two).
    Welcome,
    /// The search field, the "More" menu and the feed of recent work.
    JumpBackIn,
    /// The window of an add-on: slot `n` of the add-ons that ask for a
    /// window, in the order of their ids.
    Window(u8),
}

const ALL: [HubPanel; 2 + sue_addon::MAX_WINDOWS] = {
    let mut all = [HubPanel::Welcome; 2 + sue_addon::MAX_WINDOWS];
    all[1] = HubPanel::JumpBackIn;
    let mut slot = 0;
    while slot < sue_addon::MAX_WINDOWS {
        all[2 + slot] = HubPanel::Window(slot as u8);
        slot += 1;
    }
    all
};

const WINDOW_KEYS: [&str; 8] = [
    "hub-addon-0",
    "hub-addon-1",
    "hub-addon-2",
    "hub-addon-3",
    "hub-addon-4",
    "hub-addon-5",
    "hub-addon-6",
    "hub-addon-7",
];

impl DockPanel for HubPanel {
    fn all() -> &'static [Self] {
        &ALL
    }

    /// Saved layouts name panels by these; never translated, never changed.
    fn key(self) -> &'static str {
        match self {
            Self::Welcome => "hub-welcome",
            Self::JumpBackIn => "hub-jump-back-in",
            Self::Window(slot) => WINDOW_KEYS[usize::from(slot) % WINDOW_KEYS.len()],
        }
    }

    /// Layouts saved when Start was two panels name New and Open: it is
    /// Start now.
    fn named(text: &str) -> Option<Self> {
        if text == "hub-new-open" {
            return Some(Self::Welcome);
        }
        Self::all().iter().copied().find(|panel| panel.key() == text)
    }

    /// A window add-on is where a person put it; it is not part of the
    /// default layout.
    fn optional(self) -> bool {
        matches!(self, Self::Window(_))
    }

    /// Every panel has a header, so each one can be grabbed and moved
    /// (a lone palette with no header could only be moved by its edge).
    fn headed(self) -> bool {
        true
    }

    fn min_width(self) -> f32 {
        match self {
            Self::Welcome => 320.0,
            Self::JumpBackIn => 320.0,
            Self::Window(_) => 220.0,
        }
    }

    fn min_height(self) -> f32 {
        match self {
            Self::Welcome => 56.0,
            Self::JumpBackIn | Self::Window(_) => 200.0,
        }
    }

    fn float_size(self) -> Vec2 {
        match self {
            Self::Welcome => Vec2::new(620.0, 180.0),
            Self::JumpBackIn => Vec2::new(760.0, 520.0),
            Self::Window(_) => Vec2::new(360.0, 280.0),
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
        Group::one(HubPanel::Welcome, 1.0),
    ];
    dock.top_height = 170.0;
    dock.right = vec![Column::of(&[(HubPanel::JumpBackIn, 1.0)], 900.0)];
    dock
}

impl HubPanel {
    /// What its tab shows when it is stacked with another panel.
    #[must_use]
    pub fn face(self) -> TabFace {
        let (name, icon) = match self {
            Self::Welcome => (tr!("hub-welcome"), Icon::Home),
            Self::JumpBackIn => (tr!("hub-jump-back-in"), Icon::Recent),
            Self::Window(_) => (String::new(), Icon::Plus),
        };
        TabFace {
            name,
            icon: Some(icon),
            keys: String::new(),
        }
    }
}

impl Shell {
    /// Takes the add-ons registered since the last frame. Windows get their
    /// slots in the order of their ids, so a layout keeps meaning the same
    /// add-on whatever order the code registered them in.
    pub(super) fn sync_addons(&mut self, ui: &Ui) {
        let fresh = sue_addon::take_registered::<super::HubHost>();
        if !fresh.is_empty() {
            for addon in fresh {
                self.hub.addons.retain(|old| old.id() != addon.id());
                self.hub.addons.push(addon);
            }
            self.hub.addons.sort_by(|a, b| a.id().cmp(b.id()));
        }
        let mut busy = false;
        for addon in &mut self.hub.addons {
            busy |= addon.poll();
        }
        if busy {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));
        }
    }

    /// The index in the add-ons of the one in window slot `slot`.
    fn window_addon(&self, slot: u8) -> Option<usize> {
        self.hub
            .addons
            .iter()
            .enumerate()
            .filter(|(_, addon)| {
                addon.place() == sue_addon::AddonPlace::Window && !sue_addon::is_start_panel(&***addon)
            })
            .nth(usize::from(slot))
            .map(|(index, _)| index)
    }

    /// How many add-on windows there are (at most the slots).
    fn window_count(&self) -> usize {
        self.hub
            .addons
            .iter()
            .filter(|addon| {
                addon.place() == sue_addon::AddonPlace::Window && !sue_addon::is_start_panel(&***addon)
            })
            .count()
            .min(sue_addon::MAX_WINDOWS)
    }

    /// What `panel`'s tab shows.
    fn face_of(&self, panel: HubPanel) -> TabFace {
        match panel {
            HubPanel::Window(slot) => match self.window_addon(slot) {
                Some(index) => TabFace {
                    name: self.hub.addons[index].title(),
                    icon: Some(self.hub.addons[index].icon().unwrap_or(Icon::Plus)),
                    keys: String::new(),
                },
                None => TabFace::default(),
            },
            other => other.face(),
        }
    }

    /// Draws add-on `index` and queues what it asked for.
    pub(super) fn addon_ui(
        &mut self,
        index: usize,
        ui: &mut Ui,
        io: &mut ShellIo<'_>,
        theme: &Theme,
        acts: &mut Vec<HubAct>,
    ) {
        let mut cx = sue_addon::AddonCx::<super::HubHost>::new(theme);
        self.hub.addons[index].ui(ui, &mut cx);
        let asked = cx.take();
        acts.extend(asked.requests.into_iter().map(HubAct::request));
        for (kind, response) in asked.buttons {
            match kind {
                sue_addon::ShellButton::New => {
                    self.hub.buttons.push((super::HubButton::New, response.rect));
                    self.hub.walk.push(response.clone());
                    self.new_menu_ui(ui, &response, io, theme, acts);
                }
                sue_addon::ShellButton::Open => {
                    self.hub.buttons.push((super::HubButton::Open, response.rect));
                    self.hub.walk.push(response);
                }
            }
        }
    }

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
        // Every add-on window is on the page, as a tab beside Jump Back In
        // until it is moved (a window closed on purpose stays closed).
        for slot in 0..self.window_count() {
            let panel = HubPanel::Window(slot as u8);
            if !self.hub.board.is_open(panel) && !self.hub.board.closed.contains(&panel) {
                self.hub.board.dock(panel, crate::dock::Side::Right);
            }
        }
        let before = self.hub.board.to_lines();
        let body = pane.shrink(GROUP_INSET);
        let windows = self.window_count();
        let shown = |panel: HubPanel| match panel {
            HubPanel::Window(slot) => usize::from(slot) < windows,
            _ => true,
        };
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
        let names: Vec<(HubPanel, String)> = HubPanel::all()
            .iter()
            .map(|panel| (*panel, self.face_of(*panel).name))
            .collect();
        let name_of = |panel: HubPanel| {
            names
                .iter()
                .find(|(found, _)| *found == panel)
                .map(|(_, name)| name.clone())
                .unwrap_or_default()
        };
        self.hub.board.drop_ui(ui, &laid, &name_of, theme);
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
                HubPanel::Welcome => self.start_ui(ui, width, io, theme, acts),
                HubPanel::Window(slot) => {
                    if let Some(index) = self.window_addon(slot) {
                        self.addon_ui(index, ui, io, theme, acts);
                    }
                }
                HubPanel::JumpBackIn => {
                    self.jump_back_in_ui(ui, width, io, theme);
                    self.feed_ui(ui, io, theme, view, full, acts);
                }
            });
        let faces: Vec<(HubPanel, TabFace)> = group
            .tabs
            .iter()
            .map(|panel| (*panel, self.face_of(*panel)))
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
            if panel.optional() {
                continue;
            }
            assert!(dock.has(*panel), "{panel:?} has a place");
        }
        let again = DockLayout::<HubPanel>::from_lines(&dock.to_lines()).expect("reads back");
        assert_eq!(again.to_lines(), dock.to_lines());
    }

    #[test]
    fn an_old_new_and_open_panel_is_start() {
        assert_eq!(HubPanel::named("hub-new-open"), Some(HubPanel::Welcome));
        assert_eq!(HubPanel::named("hub-addon-3"), Some(HubPanel::Window(3)));
    }

    #[test]
    fn keys_are_unique() {
        let mut keys: Vec<_> = HubPanel::all().iter().map(|p| p.key()).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), HubPanel::all().len());
    }
}
