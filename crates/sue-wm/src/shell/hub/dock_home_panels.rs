//! The Hub Home's panels as dock panels: the same shared dock
//! ([`crate::dock`]) Sue Paint's palettes use, so Welcome, New/Open,
//! Jump Back In dock, tab, resize, collapse to icons
//! and keep their places between runs exactly as palettes do.
//!
//! [`Shell::board_ui`] lays them out in the room of Home and draws them;
//! the layout is kept in the rice under [`HUB_LAYOUT_KEY`]. On a phone the
//! page keeps its single scrolling column and none of this runs.

use egui::{Align, Layout, Rect, Ui, UiBuilder, Vec2, pos2};
use sue_rice::{RiceSchema, RiceValue};

use crate::dock::{
    Column, DockLayout, DockPanel, Group, LaidGroup, LayoutStyle, TAB_STRIP,
    TabFace,
};
use crate::icons::Icon;
use crate::ui::{Density, MenuEvent, MenuRequest, MenuState, Space};
use crate::{ItemState, MenuItem, ShellRequest, ShellView, Theme};

use super::super::{Shell, ShellIo, split, window::MAX_VIEWS};
use super::HubAct;

/// Where every panel of Home is.
pub(super) type Board = DockLayout<HubPanel>;

/// The rice key that keeps where the panels are between runs: the
/// layout's lines, one to a line.
pub const HUB_LAYOUT_KEY: &str = "display.hub_layout";

/// The height of an arrangement's top row, in points.
const ARRANGED_TOP: f32 = 300.0;

/// The gap between the top row and the main row.
const ARRANGED_GAP: f32 = 12.0;

/// A board from an arrangement: `applet|top row/main row`, a row's groups
/// split by `;`, each `weight@active=view,view`. `slot_of` finds the place
/// of an open view; views not open are left out. Also returns the views
/// placed.
fn arranged_board(
    spec: &str,
    height: f32,
    slot_of: impl Fn(&str, &str) -> Option<u8>,
) -> Option<(Board, Vec<(u8, String)>)> {
    let (applet, rows) = spec.split_once('|')?;
    let (top, main) = rows.split_once('/')?;
    let mut placed = Vec::new();
    let mut row = |text: &str| -> Vec<Group<HubPanel>> {
        text.split(';')
            .filter_map(|group| {
                let (head, views) = group.split_once('=')?;
                let (weight, active) = head.split_once('@')?;
                let tabs: Vec<HubPanel> = views
                    .split(',')
                    .filter_map(|view| {
                        let slot = slot_of(applet, view)?;
                        placed.push((slot, view.to_owned()));
                        Some(HubPanel::View(slot))
                    })
                    .collect();
                (!tabs.is_empty()).then(|| Group {
                    active: active.parse().unwrap_or(0).min(tabs.len() - 1),
                    tabs,
                    weight: weight.parse().unwrap_or(1.0),
                })
            })
            .collect()
    };
    let mut board = Board::empty();
    board.top = row(top);
    board.top_height = ARRANGED_TOP;
    let groups = row(main);
    if !groups.is_empty() {
        board.right = vec![Column { groups, width: height }];
    }
    Some((board, placed))
}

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
    /// An applet's view ([`ShellRequest::OpenView`]): place `n` of the
    /// views, in the order they were opened in. Sue Paint's canvases are here.
    View(u8),
}

const ALL: [HubPanel; 2 + sue_addon::MAX_WINDOWS + MAX_VIEWS] = {
    let mut all = [HubPanel::Welcome; 2 + sue_addon::MAX_WINDOWS + MAX_VIEWS];
    all[1] = HubPanel::JumpBackIn;
    let mut slot = 0;
    while slot < sue_addon::MAX_WINDOWS {
        all[2 + slot] = HubPanel::Window(slot as u8);
        slot += 1;
    }
    let mut slot = 0;
    while slot < MAX_VIEWS {
        all[2 + sue_addon::MAX_WINDOWS + slot] = HubPanel::View(slot as u8);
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

const VIEW_KEYS: [&str; MAX_VIEWS] = [
    "hub-view-0",
    "hub-view-1",
    "hub-view-2",
    "hub-view-3",
    "hub-view-4",
    "hub-view-5",
    "hub-view-6",
    "hub-view-7",
    "hub-view-8",
    "hub-view-9",
    "hub-view-10",
    "hub-view-11",
    "hub-view-12",
    "hub-view-13",
    "hub-view-14",
    "hub-view-15",
    "hub-view-16",
    "hub-view-17",
    "hub-view-18",
    "hub-view-19",
    "hub-view-20",
    "hub-view-21",
    "hub-view-22",
    "hub-view-23",
    "hub-view-24",
    "hub-view-25",
    "hub-view-26",
    "hub-view-27",
    "hub-view-28",
    "hub-view-29",
    "hub-view-30",
    "hub-view-31",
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
            Self::View(slot) => VIEW_KEYS[usize::from(slot) % VIEW_KEYS.len()],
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
        matches!(self, Self::Window(_) | Self::View(_))
    }

    /// The room at the left of every header for the panel's menu button.
    fn header_inset(self) -> f32 {
        TAB_STRIP
    }

    /// Every panel has a header, so each one can be grabbed and moved
    /// (a lone palette with no header could only be moved by its edge).
    fn headed(self) -> bool {
        true
    }

    fn float_size(self) -> Vec2 {
        match self {
            Self::Welcome => Vec2::new(620.0, 180.0),
            Self::JumpBackIn => Vec2::new(760.0, 520.0),
            Self::Window(_) => Vec2::new(360.0, 280.0),
            Self::View(_) => Vec2::new(640.0, 480.0),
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
            Self::View(_) => (String::new(), Icon::External),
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

    /// `true` when `panel` is on the page at all: a window has its add-on, a
    /// view is open.
    fn on_board(&self, panel: HubPanel) -> bool {
        match panel {
            HubPanel::Window(slot) => usize::from(slot) < self.window_count(),
            HubPanel::View(slot) => self.views[usize::from(slot)].is_some(),
            _ => true,
        }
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
            HubPanel::View(slot) => TabFace {
                name: self.views[usize::from(slot)]
                    .as_ref()
                    .map(|open| open.title.clone())
                    .unwrap_or_default(),
                icon: Some(Icon::External),
                keys: String::new(),
            },
            other => other.face(),
        }
    }

    /// Draws add-on `index` and queues what it asked for.
    /// Paints the Background add-ons over the page, behind the windows.
    pub(in crate::shell) fn background_ui(
        &mut self,
        root: &mut Ui,
        page: Rect,
        io: &mut ShellIo<'_>,
        theme: &Theme,
    ) {
        let backgrounds: Vec<usize> = (0..self.hub.addons.len())
            .filter(|index| self.hub.addons[*index].place() == sue_addon::AddonPlace::Background)
            .collect();
        for index in backgrounds {
            let mut acts = Vec::new();
            let mut child = root.new_child(UiBuilder::new().max_rect(page));
            self.addon_ui(index, &mut child, io, theme, &mut acts);
        }
    }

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
        self.read_board(&io.world.rice);
        let before = self.hub.board.to_lines();
        // The first row's inset is cut away, so its header meets the top bar.
        let lift = crate::dock::GROUP_INSET + crate::dock::COLUMN_BAR;
        let body = Rect::from_min_max(egui::pos2(pane.left(), pane.top() - lift), pane.max);
        self.arrange_board(body.height());
        // Every add-on window and every open view is on the page, as a tab
        // beside Jump Back In until it is moved (a window closed on purpose
        // stays closed; the place of a view that is gone is free again).
        for &panel in HubPanel::all().iter().filter(|panel| panel.optional()) {
            if !self.on_board(panel) {
                if matches!(panel, HubPanel::View(_)) {
                    self.hub.board.closed.retain(|closed| *closed != panel);
                }
            } else if !self.hub.board.is_open(panel) && !self.hub.board.closed.contains(&panel) {
                self.hub.board.dock(panel, crate::dock::Side::Right);
            }
        }
        let live: Vec<HubPanel> = HubPanel::all()
            .iter()
            .copied()
            .filter(|panel| self.on_board(*panel))
            .collect();
        let shown = |panel: HubPanel| live.contains(&panel);
        // The same vertical strip of rows Sue Paint's workspace uses.
        let original_clip = ui.clip_rect();
        ui.set_clip_rect(pane.intersect(original_clip));
        let mut laid = self
            .hub
            .board
            .layout_vertical_strip(body, &shown, self.hub.board_scroll.max(0.0));
        // No smooth scrolling: one turn of the wheel jumps the board a
        // whole screen. At its ends the turn is left for the Hub's pages.
        let turn = ui.input(|input| input.smooth_scroll_delta.y);
        if turn == 0.0 {
            self.hub.wheel_spent = false;
        }
        // Stops are fixed, one screen apart: content one and a half screens
        // tall has two, the second ending in blank space.
        let screen = body.height().max(1.0);
        let last_stop = ((laid.scroll_max - 0.5).max(0.0) / screen).ceil() * screen;
        self.hub.home_stops = (last_stop / screen).round() as usize + 1;
        let can_follow = (turn < 0.0 && self.hub.board_scroll < last_stop)
            || (turn > 0.0 && self.hub.board_scroll > 0.0);
        if ui.rect_contains_pointer(body) && (can_follow || self.hub.wheel_spent) {
            // The rest of a turn already used is swallowed.
            ui.input_mut(|input| input.smooth_scroll_delta.y = 0.0);
            if !self.hub.wheel_spent && turn != 0.0 {
                self.hub.board_scroll -= screen.copysign(turn);
                self.hub.wheel_spent = true;
            }
        }
        // Rounded so that a resized window stays on a stop.
        self.hub.board_scroll =
            ((self.hub.board_scroll / screen).round() * screen).clamp(0.0, last_stop);
        laid = self
            .hub
            .board
            .layout_vertical_strip(body, &shown, self.hub.board_scroll);
        let mut placed = Vec::with_capacity(laid.groups.len());
        for group in &laid.groups {
            placed.push(self.board_group_ui(ui, group, io, theme, view.clone(), full, acts));
        }
        for (group, rects) in laid.groups.iter_mut().zip(placed) {
            if !rects.is_empty() {
                group.tab_rects = rects;
            }
        }
        self.hub.board.splitters(ui, &laid, theme, "hub-board");
        // A view's panel closed with its own button: the view closes.
        for (slot, open) in self.views.iter().enumerate() {
            if let Some(open) = open
                && self.hub.board.is_closed(HubPanel::View(slot as u8))
            {
                io.requests.push(ShellRequest::CloseView {
                    applet: open.applet.clone(),
                    view: open.view.clone(),
                });
            }
        }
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
        ui.set_clip_rect(original_clip);
        let after = self.hub.board.to_lines();
        if after != before {
            let _ = io
                .world
                .rice
                .set(HUB_LAYOUT_KEY, RiceValue::Text(after.join("\n")));
        }
    }

    /// Applies a waiting arrangement, keeps its main row as tall as the
    /// window, and brings Home's panels back once its views are closed.
    fn arrange_board(&mut self, body_height: f32) {
        let height = (body_height - ARRANGED_TOP - ARRANGED_GAP).max(1.0);
        if let Some(spec) = self.hub.arrange.take() {
            let views = &self.views;
            let slot_of = |applet: &str, view: &str| {
                let key = format!("{applet}/{view}");
                views
                    .iter()
                    .position(|open| open.as_ref().is_some_and(|open| open.key() == key))
                    .map(|slot| slot as u8)
            };
            if let Some((board, placed)) = arranged_board(&spec, height, slot_of) {
                self.hub.arranged = placed
                    .iter()
                    .filter_map(|(slot, _)| views[usize::from(*slot)].as_ref())
                    .map(|open| open.key())
                    .collect();
                self.hub.board = board;
                self.hub.board_scroll = 0.0;
                self.hub.fitted = Some(height);
            }
            return;
        }
        if let Some(column) = self.hub.board.right.first_mut()
            && self.hub.fitted == Some(column.width)
        {
            column.width = height;
            self.hub.fitted = Some(height);
        }
        let gone = !self.hub.arranged.is_empty()
            && !self
                .views
                .iter()
                .flatten()
                .any(|open| open.view.starts_with("canvas:") && self.hub.arranged.contains(&open.key()));
        if gone {
            self.hub.arranged.clear();
            self.hub.board.fill_missing_from(&HubPanel::default_layout());
        }
    }

    /// Reads the saved layout of Home, once.
    pub(in crate::shell) fn read_board(&mut self, rice: &RiceSchema) {
        if self.hub.board_read {
            return;
        }
        let saved = rice.get_str(HUB_LAYOUT_KEY).unwrap_or("");
        let lines: Vec<String> = saved
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(ToOwned::to_owned)
            .collect();
        if let Some(board) = Board::from_lines(&lines) {
            self.hub.board = board;
        }
        // A side folded away in a saved layout is unfolded. A panel closed
        // on purpose (Welcome, Jump Back In) stays closed: Window shows it.
        self.hub.board.hidden = [false; 2];
        self.hub.board.row_hidden = [false; 2];
        self.hub.board_read = true;
    }

    /// Window, Welcome or Jump Back In: shows the panel `key` names, or
    /// hides it while it shows, and keeps that in the saved layout.
    pub(in crate::shell) fn toggle_hub_panel(&mut self, key: &str, rice: &mut RiceSchema) {
        let Some(panel) = HubPanel::named(key) else {
            return;
        };
        self.read_board(rice);
        if self.hub.board.is_closed(panel) || !self.hub.board.is_open(panel) {
            self.hub.board.closed.retain(|closed| *closed != panel);
            self.hub.board.fill_missing_from(&HubPanel::default_layout());
            if !self.hub.board.is_open(panel) {
                self.hub.board.dock(panel, crate::dock::Side::Right);
            }
        } else {
            self.hub.board.close(panel);
        }
        let lines = self.hub.board.to_lines().join("\n");
        let _ = rice.set(HUB_LAYOUT_KEY, RiceValue::Text(lines));
        self.touch();
    }

    /// The menu button at the left of a panel's header (three lines, as
    /// Sue Paint's palettes have), and its menu: Hide the panel.
    fn panel_menu(&mut self, ui: &mut Ui, group: &LaidGroup<HubPanel>, theme: &Theme) {
        let panel = group.active;
        let side = Density::Compact.icon_button().min(TAB_STRIP);
        let button = Rect::from_min_size(
            group.rect.min + Vec2::splat((TAB_STRIP - side) / 2.0),
            Vec2::splat(side),
        );
        let name = self.face_of(panel).name;
        let title = tr!("hub-panel-menu-of", title = name.as_str());
        let id = ui.make_persistent_id(("sue-hub-panel-menu", panel.key()));
        let mut state: MenuState = ui.data(|data| data.get_temp(id)).unwrap_or_default();
        let clicked = Density::Compact.scope(ui, |ui| {
            crate::ui::icon_button(("sue-hub-panel-menu-button", panel.key()), Icon::Menu, &title)
                .selected(state.is_open())
                .quiet()
                .show_at(ui, button, theme)
                .clicked()
        });
        if clicked {
            if state.is_open() {
                state.close();
            } else {
                state.open();
            }
        }
        if state.is_open() {
            let items = [MenuItem::action(
                tr!("hide-hub-panel", title = name.as_str()),
                "hide",
            )];
            let event = state.show(
                ui.ctx(),
                &MenuRequest {
                    id,
                    anchor: pos2(button.left(), button.bottom() + theme.space(Space::S1)),
                    owner: button,
                    items: &items,
                    state: &|_| ItemState::on(),
                    density: Density::Compact,
                },
                theme,
            );
            if matches!(event, MenuEvent::Picked(_)) {
                self.hub.board.close(panel);
            }
        }
        ui.data_mut(|data| data.insert_temp(id, state));
    }

    /// View place `slot`, drawn by its applet over the whole panel body.
    fn view_body_ui(
        &mut self,
        slot: u8,
        ui: &mut Ui,
        io: &mut ShellIo<'_>,
        theme: &Theme,
        view: ShellView,
    ) {
        let Some(open) = self.views[usize::from(slot)].clone() else {
            return;
        };
        let theme = self.page_theme(&open.applet, &io.world.rice, theme);
        ui.style_mut().visuals = theme.visuals(self.config.caret_blink);
        let _language = sue_lang::scope(&crate::applet_language(&io.world.rice, &open.applet));
        let (applets, mut cx) = split(io, &theme, view);
        if let Some(applet) = applets.get_mut(&open.applet) {
            applet.view_ui(&open.view, ui, &mut cx);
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
        // A view fills its panel; the others keep a margin and scroll.
        let pad = if matches!(group.active, HubPanel::View(_)) {
            0.0
        } else {
            theme.space(Space::S4)
        };
        let inner = group.body.shrink(pad);
        let mut body_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(inner)
                .id_salt(("sue-hub-panel", group.active.key()))
                .layout(Layout::top_down(Align::Min)),
        );
        body_ui.set_clip_rect(group.body);
        let width = inner.width().max(0.0);
        if let HubPanel::View(slot) = group.active {
            self.view_body_ui(slot, &mut body_ui, io, theme, view);
        } else {
            egui::ScrollArea::vertical()
                .id_salt(("sue-hub-panel-scroll", group.active.key()))
                .auto_shrink([false, false])
                .show(&mut body_ui, |ui| match group.active {
                    HubPanel::View(_) => {}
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
        }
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
        let places = self.hub.board.tabs_ui(ui, group, &face, theme);
        self.panel_menu(ui, group, theme);
        places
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
        assert_eq!(HubPanel::named("hub-view-2"), Some(HubPanel::View(2)));
    }

    #[test]
    fn an_arrangement_places_open_views_and_skips_the_rest() {
        let slot_of = |_: &str, view: &str| match view {
            "a" => Some(0),
            "b" => Some(1),
            _ => None,
        };
        let (board, placed) =
            arranged_board("x|1@1=a,b/0.5@0=gone", 500.0, slot_of).expect("reads");
        assert_eq!(board.top.len(), 1);
        assert_eq!(board.top[0].active, 1);
        assert!(board.right.is_empty());
        assert_eq!(placed.len(), 2);
    }

    #[test]
    fn keys_are_unique() {
        let mut keys: Vec<_> = HubPanel::all().iter().map(|p| p.key()).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), HubPanel::all().len());
    }
}
