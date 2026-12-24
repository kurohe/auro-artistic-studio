//! Menu bars for studios and tools: menus described as data, drawn in the
//! shell's top bar after the Sue button, whose own menu is a
//! [`MenuBar::dropdown`].
//!
//! A studio lists its menus as [`Menu`]s of [`MenuItem`]s, each naming a
//! command. Every frame [`MenuBar::ui`] asks the studio for the state of
//! each command ([`ItemState`]): items whose command the studio cannot run
//! yet are drawn grayed out and do nothing, so a menu can show the whole
//! plan of a studio while only part of it works. An item may carry a note
//! that says why it is grayed ("Needs a selection"), shown when the pointer
//! or the keyboard rests on it.
//!
//! The menus themselves are drawn by [`crate::ui::menu`], the one menu
//! implementation: they open on click, follow the pointer across the bar
//! while one is open, open submenus on hover, answer the arrow keys,
//! Enter, Escape and typed letters, scroll when taller than the window,
//! and close on a pick, on Escape or on a click elsewhere. Left and Right
//! on a top level menu go to the menu beside it. Scripted runs open a menu
//! with [`MenuBar::open`].
//!
//! [`Skeleton`] is the shape every studio's bar shares (File, Edit, View,
//! the studio's own menus, Window, Help), with the standard items in one
//! order and one wording.

use std::borrow::Cow;
use std::collections::HashMap;

use egui::{Id, Rect, Sense, Ui, pos2, vec2};

use crate::Theme;
use crate::ui::menu::{MenuEvent, MenuRequest, MenuState};
use crate::ui::{Density, Radius, TextRole};

/// One entry of a menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuItem {
    /// Runs a command.
    Action {
        /// What people read.
        label: String,
        /// The command the studio runs.
        command: String,
        /// The shortcut shown at the right, e.g. `Ctrl+N`.
        shortcut: String,
        /// One line shown when the pointer or the keyboard rests on the
        /// item, mostly to say why it is grayed out ("Needs a
        /// selection"); empty for none.
        note: String,
    },
    /// A nested menu.
    Sub {
        /// What people read.
        label: String,
        /// The nested items.
        items: Vec<MenuItem>,
    },
    /// A line between groups.
    Separator,
}

impl MenuItem {
    /// An item that runs `command`.
    pub fn action(label: impl Into<String>, command: impl Into<String>) -> Self {
        Self::Action {
            label: label.into(),
            command: command.into(),
            shortcut: String::new(),
            note: String::new(),
        }
    }

    /// The same item showing `shortcut`.
    #[must_use]
    pub fn key(self, shortcut: impl Into<String>) -> Self {
        match self {
            Self::Action {
                label,
                command,
                note,
                ..
            } => Self::Action {
                label,
                command,
                shortcut: shortcut.into(),
                note,
            },
            other => other,
        }
    }

    /// The same item with a note, shown when the pointer or the keyboard
    /// rests on it: why it is grayed out, or what it will do.
    #[must_use]
    pub fn note(self, note: impl Into<String>) -> Self {
        match self {
            Self::Action {
                label,
                command,
                shortcut,
                ..
            } => Self::Action {
                label,
                command,
                shortcut,
                note: note.into(),
            },
            other => other,
        }
    }

    /// A nested menu.
    pub fn sub(label: impl Into<String>, items: Vec<Self>) -> Self {
        Self::Sub {
            label: label.into(),
            items,
        }
    }

    /// What people read (empty for a separator).
    #[must_use]
    pub fn label(&self) -> &str {
        match self {
            Self::Action { label, .. } | Self::Sub { label, .. } => label,
            Self::Separator => "",
        }
    }

    /// Every command in this item and below it.
    pub fn commands(&self) -> Vec<&str> {
        match self {
            Self::Action { command, .. } => vec![command.as_str()],
            Self::Sub { items, .. } => items.iter().flat_map(Self::commands).collect(),
            Self::Separator => Vec::new(),
        }
    }
}

/// A menu of the bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Menu {
    /// The title in the bar, e.g. `File`.
    pub title: String,
    /// Its items.
    pub items: Vec<MenuItem>,
}

impl Menu {
    /// A menu.
    pub fn new(title: impl Into<String>, items: Vec<MenuItem>) -> Self {
        Self {
            title: title.into(),
            items,
        }
    }
}

/// How a command's item looks right now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ItemState {
    /// `false` grays the item out.
    pub enabled: bool,
    /// `Some(true)` draws a check mark.
    pub checked: Option<bool>,
}

impl ItemState {
    /// An item that works.
    #[must_use]
    pub const fn on() -> Self {
        Self {
            enabled: true,
            checked: None,
        }
    }

    /// An item that does nothing yet.
    #[must_use]
    pub const fn off() -> Self {
        Self {
            enabled: false,
            checked: None,
        }
    }

    /// A working item with a check mark when `checked`.
    #[must_use]
    pub const fn check(checked: bool) -> Self {
        Self {
            enabled: true,
            checked: Some(checked),
        }
    }
}

/// How tall the rows of a menu are: compact on a desktop, finger sized on
/// a touch screen.
fn menu_density(ctx: &egui::Context) -> Density {
    if crate::widgets::is_touch(ctx) {
        Density::Touch
    } else {
        Density::Compact
    }
}

/// The command that quits Sue. Phones and tablets leave an app the way the
/// system does (home, back, the app switcher), so their menus leave it out.
pub const QUIT: &str = "app.quit";

/// `items` without Quit and the lines it leaves at an end or doubled, as a
/// touch layout shows them.
#[must_use]
pub fn without_quit(items: &[MenuItem]) -> Vec<MenuItem> {
    let mut kept: Vec<MenuItem> = items
        .iter()
        .filter(|item| !matches!(item, MenuItem::Action { command, .. } if command == QUIT))
        .map(|item| match item {
            MenuItem::Sub { label, items } => MenuItem::Sub {
                label: label.clone(),
                items: without_quit(items),
            },
            other => other.clone(),
        })
        .collect();
    tidy(&mut kept);
    kept
}

/// `menus` as this layout shows them: whole on a desktop, without Quit on
/// a phone or tablet.
fn for_layout<'a>(ctx: &egui::Context, menus: &'a [Menu]) -> Cow<'a, [Menu]> {
    if crate::widgets::is_touch(ctx) {
        Cow::Owned(
            menus
                .iter()
                .map(|menu| Menu::new(menu.title.clone(), without_quit(&menu.items)))
                .collect(),
        )
    } else {
        Cow::Borrowed(menus)
    }
}

/// `items` as this layout shows them (see [`for_layout`]).
fn items_for_layout<'a>(ctx: &egui::Context, items: &'a [MenuItem]) -> Cow<'a, [MenuItem]> {
    if crate::widgets::is_touch(ctx) {
        Cow::Owned(without_quit(items))
    } else {
        Cow::Borrowed(items)
    }
}

/// A menu bar's state between frames: which menu is open, and the state of
/// that menu (its open submenus, the row the keyboard is on).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MenuBar {
    open: Option<usize>,
    menu: MenuState,
}

impl MenuBar {
    /// A closed bar.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Opens the menu titled `title` (scripted runs). Returns `false` if
    /// there is none.
    pub fn open(&mut self, menus: &[Menu], title: &str) -> bool {
        let found = menus
            .iter()
            .position(|menu| menu.title.eq_ignore_ascii_case(title));
        if found.is_some() {
            self.open = found;
            self.menu.open_at_once();
        }
        found.is_some()
    }

    /// Opens a [`Self::dropdown`] menu (scripted runs, a shortcut).
    pub fn open_dropdown(&mut self) {
        self.open = Some(0);
        self.menu.open_at_once();
    }

    /// Closes every menu.
    pub fn close(&mut self) {
        self.open = None;
        self.menu.close();
    }

    /// `true` while a menu is open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// The open menu's state: its open submenus and the row the pointer or
    /// the keyboard is on (tests, scripted runs).
    #[must_use]
    pub fn state(&self) -> &MenuState {
        &self.menu
    }

    /// Draws the bar into `rect` and any open menu over everything. Returns
    /// the command of the item picked this frame.
    pub fn ui(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        menus: &[Menu],
        state: &dyn Fn(&str) -> ItemState,
        theme: &Theme,
    ) -> Option<String> {
        let menus = for_layout(ui.ctx(), menus);
        let menus = &*menus;
        let base = ui.scope_id().with("sue-menubar");
        if self.open.is_some_and(|open| open >= menus.len()) {
            self.close();
        }
        let painter = ui.painter().with_clip_rect(rect);
        let font = theme.text_font(TextRole::Body);
        let radius = theme.radius(Radius::Md);
        let mut x = rect.left() + 4.0;
        let mut titles = Vec::with_capacity(menus.len());
        // Only a pointer that moves takes the bar from menu to menu: one
        // resting on a title leaves the keyboard free to go elsewhere.
        let moved = ui.input(|input| input.pointer.delta() != egui::Vec2::ZERO);
        let mut hovered = Vec::with_capacity(menus.len());
        for (index, menu) in menus.iter().enumerate() {
            let galley = painter.layout_no_wrap(menu.title.clone(), font.clone(), theme.text);
            let title = Rect::from_min_size(
                pos2(x, rect.top() + 2.0),
                vec2(galley.size().x + 18.0, rect.height() - 4.0),
            );
            x = title.right();
            let response = ui.interact(title, base.with(("title", index)), Sense::click());
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::MenuItem, true, menu.title.as_str())
            });
            if response.clicked() {
                if self.open == Some(index) {
                    self.close();
                } else {
                    self.open = Some(index);
                    self.menu.open();
                }
            } else if moved && response.hovered() && self.open.is_some() && self.open != Some(index)
            {
                // While a menu is open, the pointer moving along the bar
                // shows the menu under it.
                self.open = Some(index);
                self.menu.switch(&menu.items, false);
            }
            hovered.push(response.hovered());
            titles.push((title, galley));
        }
        // The open menu. When the keys go to the menu beside it, that
        // one is drawn in this frame too, so no frame shows neither.
        let mut picked = None;
        for _ in 0..2 {
            let Some(open) = self.open else {
                self.menu.idle(ui.ctx());
                break;
            };
            let event = self.menu.show(
                ui.ctx(),
                &MenuRequest {
                    id: base.with(("menu", open)),
                    anchor: titles[open].0.left_bottom() + vec2(0.0, 1.0),
                    owner: rect,
                    items: &menus[open].items,
                    state,
                    density: menu_density(ui.ctx()),
                },
                theme,
            );
            let switched = matches!(event, MenuEvent::Previous | MenuEvent::Next);
            picked = self.answer(event, menus);
            if !switched {
                break;
            }
        }
        // The titles, the open one lit as it now is.
        for (index, (title, galley)) in titles.into_iter().enumerate() {
            let shown = self.open == Some(index);
            if shown || hovered[index] {
                painter.rect_filled(
                    title,
                    radius,
                    if shown {
                        theme.fill_selected()
                    } else {
                        theme.fill_hover()
                    },
                );
            }
            painter.galley(title.center() - galley.size() / 2.0, galley, theme.text);
        }
        picked
    }

    /// What the bar does about what its open menu did.
    fn answer(&mut self, event: MenuEvent, menus: &[Menu]) -> Option<String> {
        let open = self.open?;
        let count = menus.len();
        match event {
            MenuEvent::Open => None,
            MenuEvent::Picked(command) => {
                self.close();
                Some(command)
            }
            MenuEvent::Closed => {
                self.close();
                None
            }
            MenuEvent::Previous | MenuEvent::Next => {
                let next = if event == MenuEvent::Next {
                    (open + 1) % count
                } else {
                    (open + count - 1) % count
                };
                self.open = Some(next);
                self.menu.switch(&menus[next].items, true);
                None
            }
        }
    }

    /// A single menu under a button the caller drew (the Sue button):
    /// `toggle` is the button's click, which opens or closes it. Returns
    /// the command of the item picked this frame.
    pub fn dropdown(
        &mut self,
        ui: &mut Ui,
        button: Rect,
        toggle: bool,
        items: &[MenuItem],
        state: &dyn Fn(&str) -> ItemState,
        theme: &Theme,
    ) -> Option<String> {
        if toggle {
            if self.open.is_some() {
                self.close();
            } else {
                self.open = Some(0);
                self.menu.open();
            }
        }
        if self.open.is_none() {
            self.menu.idle(ui.ctx());
            return None;
        }
        let base: Id = ui.scope_id().with("sue-dropdown");
        let items = items_for_layout(ui.ctx(), items);
        let items = &*items;
        let event = self.menu.show(
            ui.ctx(),
            &MenuRequest {
                id: base,
                anchor: button.left_bottom() + vec2(0.0, 1.0),
                owner: button,
                items,
                state,
                density: menu_density(ui.ctx()),
            },
            theme,
        );
        match event {
            MenuEvent::Picked(command) => {
                self.close();
                Some(command)
            }
            MenuEvent::Closed => {
                self.close();
                None
            }
            // One menu has no menu beside it.
            MenuEvent::Open | MenuEvent::Previous | MenuEvent::Next => None,
        }
    }
}

/// Shows `items` as a right-click menu in `ui` (inside egui's context menu),
/// nested menus opening to the side, each item grayed or checked as
/// `state` says, its note shown on hover. Returns the command picked; the
/// menu closes then.
///
/// New code opens its right-click menus with [`crate::ui::context_menu`],
/// which draws them like every other menu and answers the keyboard.
pub fn context_items(
    ui: &mut Ui,
    items: &[MenuItem],
    state: &dyn Fn(&str) -> ItemState,
) -> Option<String> {
    let mut picked = None;
    for item in items {
        match item {
            MenuItem::Action {
                label,
                command,
                shortcut,
                note,
            } => {
                let now = state(command);
                let mut button =
                    egui::Button::new(label.as_str()).selected(now.checked == Some(true));
                if !shortcut.is_empty() {
                    button = button.shortcut_text(shortcut.as_str());
                }
                let mut response = ui.add_enabled(now.enabled, button);
                if !note.is_empty() {
                    response = response
                        .on_hover_text(note.as_str())
                        .on_disabled_hover_text(note.as_str());
                }
                if response.clicked() {
                    picked = Some(command.clone());
                    ui.close();
                }
            }
            MenuItem::Sub { label, items } => {
                ui.menu_button(label.as_str(), |ui| {
                    if let Some(command) = context_items(ui, items, state) {
                        picked = Some(command);
                    }
                });
            }
            MenuItem::Separator => {
                ui.separator();
            }
        }
    }
    picked
}

// ----- The skeleton of D11 -----------------------------------------------------

/// The standard items every studio's menus have, in [`Skeleton`]'s order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Slot {
    /// File, New.
    New,
    /// File, Open.
    Open,
    /// File, Open Recent: a nested menu the studio fills.
    Recent,
    /// File, Close.
    Close,
    /// File, Save.
    Save,
    /// File, Save As.
    SaveAs,
    /// File, Export.
    Export,
    /// File, Print.
    Print,
    /// File, Settings.
    Settings,
    /// File, Back to the Hub.
    Hub,
    /// File, Quit Sue.
    Quit,
    /// Edit, Undo.
    Undo,
    /// Edit, Redo.
    Redo,
    /// Edit, Cut.
    Cut,
    /// Edit, Copy.
    Copy,
    /// Edit, Paste.
    Paste,
    /// Edit, Select All.
    SelectAll,
    /// Help, the studio's guide.
    Guide,
    /// Help, Keyboard Shortcuts.
    Shortcuts,
    /// Help, Check for Updates.
    Updates,
    /// Help, About the studio.
    About,
}

impl Slot {
    /// Every slot, in the order the menus show them.
    pub const ALL: [Self; 21] = [
        Self::New,
        Self::Open,
        Self::Recent,
        Self::Close,
        Self::Save,
        Self::SaveAs,
        Self::Export,
        Self::Print,
        Self::Settings,
        Self::Hub,
        Self::Quit,
        Self::Undo,
        Self::Redo,
        Self::Cut,
        Self::Copy,
        Self::Paste,
        Self::SelectAll,
        Self::Guide,
        Self::Shortcuts,
        Self::Updates,
        Self::About,
    ];

    /// The groups of the File menu, a line between each two.
    const FILE: [&'static [Self]; 6] = [
        &[Self::New, Self::Open, Self::Recent],
        &[Self::Close, Self::Save, Self::SaveAs],
        &[Self::Export],
        &[Self::Print],
        &[Self::Settings],
        &[Self::Hub, Self::Quit],
    ];

    /// The groups of the Edit menu.
    const EDIT: [&'static [Self]; 3] = [
        &[Self::Undo, Self::Redo],
        &[Self::Cut, Self::Copy, Self::Paste],
        &[Self::SelectAll],
    ];

    /// The groups of the Help menu.
    const HELP: [&'static [Self]; 3] = [
        &[Self::Guide, Self::Shortcuts],
        &[Self::Updates],
        &[Self::About],
    ];

    /// The command the item runs: the same name in every studio, which a
    /// studio's command registry answers. Open Recent runs none (it is a
    /// nested menu).
    #[must_use]
    pub const fn command(self) -> Option<&'static str> {
        Some(match self {
            Self::New => "file.new",
            Self::Open => "file.open",
            Self::Recent => return None,
            Self::Close => "file.close",
            Self::Save => "file.save",
            Self::SaveAs => "file.save_as",
            Self::Export => "file.export",
            Self::Print => "file.print",
            Self::Settings => "file.settings",
            Self::Hub => "file.leave",
            Self::Quit => "app.quit",
            Self::Undo => "edit.undo",
            Self::Redo => "edit.redo",
            Self::Cut => "edit.cut",
            Self::Copy => "edit.copy",
            Self::Paste => "edit.paste",
            Self::SelectAll => "edit.select_all",
            Self::Guide => "help.guide",
            Self::Shortcuts => "help.shortcuts",
            Self::Updates => "help.updates",
            Self::About => "help.about",
        })
    }

    /// What the item reads in the language in use; `studio` names the
    /// studio in "Sue Paint Guide" and "About Sue Paint".
    #[must_use]
    pub fn label(self, studio: &str) -> String {
        match self {
            Self::New => tr!("menu-new"),
            Self::Open => tr!("menu-open"),
            Self::Recent => tr!("menu-open-recent"),
            Self::Close => tr!("menu-close"),
            Self::Save => tr!("menu-save"),
            Self::SaveAs => tr!("menu-save-as"),
            Self::Export => tr!("menu-export"),
            Self::Print => tr!("menu-print"),
            Self::Settings => tr!("menu-settings"),
            Self::Hub => tr!("menu-back-to-hub"),
            Self::Quit => tr!("menu-quit"),
            Self::Undo => tr!("menu-undo"),
            Self::Redo => tr!("menu-redo"),
            Self::Cut => tr!("menu-cut"),
            Self::Copy => tr!("menu-copy"),
            Self::Paste => tr!("menu-paste"),
            Self::SelectAll => tr!("menu-select-all"),
            Self::Guide => tr!("menu-guide", studio = studio),
            Self::Shortcuts => tr!("menu-keyboard-shortcuts"),
            Self::Updates => tr!("menu-check-for-updates"),
            Self::About => tr!("menu-about", studio = studio),
        }
    }

    /// The standard item: an action running [`Self::command`], or for Open
    /// Recent an empty nested menu.
    fn item(self, studio: &str) -> MenuItem {
        match self.command() {
            Some(command) => MenuItem::action(self.label(studio), command),
            None => MenuItem::sub(self.label(studio), Vec::new()),
        }
    }
}

/// The note of an item that a later version of Sue will make work.
#[must_use]
pub fn note_coming_later() -> String {
    tr!("menu-note-coming-later")
}

/// The note of an item that works on a selection when there is none.
#[must_use]
pub fn note_needs_selection() -> String {
    tr!("menu-note-needs-selection")
}

/// The menus every studio shares (D11 of the 0.0.8 plan): File (New, Open,
/// Open Recent, Close, Save, Save As, Export, Print, Settings, Back to the
/// Hub, Quit Sue), Edit (Undo, Redo, Cut, Copy, Paste, Select All), View,
/// the studio's own menus, Window, Help (the guide, Keyboard Shortcuts,
/// Check for Updates, About).
///
/// A studio puts its own items after a standard one with
/// [`after`](Self::after), swaps one with [`set`](Self::set) (Export as a
/// nested menu of formats, say), and fills View, Window and its own menus.
/// Keys are not part of the skeleton: they come from the studio's command
/// registry ([`crate::shortcuts::show_in_menus`]). A menu left with nothing
/// in it is not shown, and lines never stand at the top or the bottom of a
/// menu or two in a row.
///
/// ```
/// use sue_wm::{Menu, MenuItem, Skeleton, Slot};
/// let _english = sue_lang::scope(sue_lang::ENGLISH);
/// let menus = Skeleton::new("Sue Paint")
///     .after(Slot::New, vec![MenuItem::action("New from Clipboard", "file.new_clipboard")])
///     .view(vec![MenuItem::action("Zoom In", "view.zoom_in")])
///     .menu(Menu::new("Layer", vec![MenuItem::action("Delete", "layer.delete")]))
///     .build();
/// let titles: Vec<&str> = menus.iter().map(|menu| menu.title.as_str()).collect();
/// assert_eq!(titles, ["File", "Edit", "View", "Layer", "Help"]);
/// ```
#[derive(Clone, Debug)]
pub struct Skeleton {
    studio: String,
    replaced: HashMap<Slot, Option<MenuItem>>,
    after: HashMap<Slot, Vec<MenuItem>>,
    edit: Vec<MenuItem>,
    view: Vec<MenuItem>,
    own: Vec<Menu>,
    window: Vec<MenuItem>,
}

impl Skeleton {
    /// The skeleton of the studio called `studio` (its name as people read
    /// it, for the guide and About).
    pub fn new(studio: impl Into<String>) -> Self {
        Self {
            studio: studio.into(),
            replaced: HashMap::new(),
            after: HashMap::new(),
            edit: Vec::new(),
            view: Vec::new(),
            own: Vec::new(),
            window: Vec::new(),
        }
    }

    /// Puts `items` right after the standard item `slot` (after what an
    /// earlier call put there).
    #[must_use]
    pub fn after(mut self, slot: Slot, items: Vec<MenuItem>) -> Self {
        self.after.entry(slot).or_default().extend(items);
        self
    }

    /// Shows `item` where the standard item `slot` would be.
    #[must_use]
    pub fn set(mut self, slot: Slot, item: MenuItem) -> Self {
        self.replaced.insert(slot, Some(item));
        self
    }

    /// Fills Open Recent with `items`.
    #[must_use]
    pub fn recent(self, items: Vec<MenuItem>) -> Self {
        let label = Slot::Recent.label(&self.studio);
        self.set(Slot::Recent, MenuItem::sub(label, items))
    }

    /// Leaves the standard item `slot` out (what is put after it stays).
    #[must_use]
    pub fn without(mut self, slot: Slot) -> Self {
        self.replaced.insert(slot, None);
        self
    }

    /// Adds `items` at the end of the Edit menu, after a line.
    #[must_use]
    pub fn edit(mut self, items: Vec<MenuItem>) -> Self {
        Self::append(&mut self.edit, items);
        self
    }

    /// Adds `items` to the View menu.
    #[must_use]
    pub fn view(mut self, items: Vec<MenuItem>) -> Self {
        self.view.extend(items);
        self
    }

    /// Adds one of the studio's own menus, after View and the menus added
    /// before it.
    #[must_use]
    pub fn menu(mut self, menu: Menu) -> Self {
        self.own.push(menu);
        self
    }

    /// Adds `items` to the Window menu.
    #[must_use]
    pub fn window(mut self, items: Vec<MenuItem>) -> Self {
        self.window.extend(items);
        self
    }

    /// `items` after a line at the end of `into`.
    fn append(into: &mut Vec<MenuItem>, items: Vec<MenuItem>) {
        if !items.is_empty() {
            into.push(MenuItem::Separator);
            into.extend(items);
        }
    }

    /// The items of one standard menu: its groups with lines between them.
    fn standard(&self, groups: &[&[Slot]]) -> Vec<MenuItem> {
        let mut items = Vec::new();
        for group in groups {
            items.push(MenuItem::Separator);
            for slot in *group {
                match self.replaced.get(slot) {
                    Some(Some(item)) => items.push(item.clone()),
                    Some(None) => {}
                    None => items.push(slot.item(&self.studio)),
                }
                if let Some(extra) = self.after.get(slot) {
                    items.extend(extra.iter().cloned());
                }
            }
        }
        items
    }

    /// The menus, in the order the bar shows them.
    #[must_use]
    pub fn build(self) -> Vec<Menu> {
        let file = self.standard(&Slot::FILE);
        let mut edit = self.standard(&Slot::EDIT);
        edit.extend(self.edit.iter().cloned());
        let help = self.standard(&Slot::HELP);
        let mut menus = vec![
            Menu::new(tr!("menu-file"), file),
            Menu::new(tr!("menu-edit"), edit),
            Menu::new(tr!("menu-view"), self.view),
        ];
        menus.extend(self.own);
        menus.push(Menu::new(tr!("menu-window"), self.window));
        menus.push(Menu::new(tr!("menu-help"), help));
        for menu in &mut menus {
            tidy(&mut menu.items);
        }
        menus.retain(|menu| !menu.items.is_empty());
        menus
    }
}

/// Takes away lines at the top and the bottom of `items` and every line
/// right after another, in nested menus too.
fn tidy(items: &mut Vec<MenuItem>) {
    let mut kept: Vec<MenuItem> = Vec::with_capacity(items.len());
    for mut item in items.drain(..) {
        if let MenuItem::Sub { items, .. } = &mut item {
            tidy(items);
        }
        let line = matches!(item, MenuItem::Separator);
        if line
            && kept
                .last()
                .is_none_or(|last| matches!(last, MenuItem::Separator))
        {
            continue;
        }
        kept.push(item);
    }
    if kept
        .last()
        .is_some_and(|last| matches!(last, MenuItem::Separator))
    {
        kept.pop();
    }
    *items = kept;
}

#[cfg(test)]
#[path = "test_draw_menu_bars.rs"]
mod tests;
