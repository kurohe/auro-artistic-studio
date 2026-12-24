//! Menus: the one implementation behind the menu bar, the Sue menu,
//! right-click menus and popovers.
//!
//! A menu is a list of [`MenuItem`]s shown at a point, with its nested
//! menus opening beside it. [`MenuState`] is what it keeps between frames;
//! [`MenuState::show`] draws it and says what happened.
//!
//! With the pointer: a row lights up under it, a nested menu opens when
//! the pointer is on its row (and stays while the pointer travels to it),
//! a click picks, a click anywhere else closes.
//!
//! With the keyboard: Up and Down walk the rows (Home and End jump to the
//! first and the last), Right or Enter opens a nested menu, Left or Escape
//! leaves it, Enter or Space picks, Escape closes, and typing the start of
//! a label jumps to it. The keyboard may rest on an item that cannot be
//! used now, so that its note can say why.
//!
//! A menu taller than the room it has scrolls: with the wheel, by dragging
//! on a touch screen, by resting the pointer on the strip at either end,
//! and by itself to keep the keyboard's row in view.
//!
//! While a menu is open it holds the keyboard: whatever had keyboard focus
//! gives it up, and gets it back when the menu closes.

use egui::{
    Align2, Area, Context, CornerRadius, Event, Id, Key, Modifiers, Pos2, Rect, Response, Sense,
    Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2,
};

use super::tooltip::{Side, Tip, tip_beside};
use super::{Density, Elevation, Layer, Radius, Space, TextRole, focus};
use crate::Theme;
use crate::menubar::{ItemState, MenuItem};

/// Height of a separator.
const GAP: f32 = 9.0;
/// The least width of a menu.
const MIN_WIDTH: f32 = 180.0;
/// Where a label starts in its row: the room of the check mark.
const MARK: f32 = 26.0;
/// Height of the strip at an end of a menu that scrolls.
const STRIP: f32 = 16.0;
/// How far the rows fade out where they pass under a strip.
const FADE: f32 = 10.0;
/// How long typed letters count as one word, in milliseconds.
const TYPE_AHEAD_MS: u64 = 1000;
/// Rows a second a menu scrolls while the pointer rests on a strip.
const STRIP_ROWS_PER_SECOND: f32 = 10.0;
/// The pointer speed, in points a second, over which it is on its way
/// somewhere and not choosing a row.
const TRAVEL_SPEED: f32 = 60.0;

/// What a menu did this frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuEvent {
    /// It is open and nothing was decided.
    Open,
    /// The item running this command was picked; the menu has closed.
    Picked(String),
    /// It is closed: by Escape, by a click elsewhere, or it never was open.
    Closed,
    /// Left was pressed where there is nothing to leave: a menu bar opens
    /// the menu before this one. The menu is still open.
    Previous,
    /// Right was pressed on a row with no nested menu: a menu bar opens
    /// the menu after this one. The menu is still open.
    Next,
}

/// What one frame of a menu needs.
#[derive(Clone, Copy)]
pub struct MenuRequest<'a> {
    /// Names the menu. It has to stay the same from frame to frame and
    /// differ from every other menu's.
    pub id: Id,
    /// Where the top left corner of the menu goes when there is room.
    pub anchor: Pos2,
    /// What opened the menu (a bar, a button): a click on it does not
    /// close the menu, since it toggles it itself.
    pub owner: Rect,
    /// The rows.
    pub items: &'a [MenuItem],
    /// How each command's row looks now.
    pub state: &'a dyn Fn(&str) -> ItemState,
    /// How tall the rows are.
    pub density: Density,
}

/// A menu between frames: whether it is open, which nested menus are, and
/// where the pointer or the keyboard is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MenuState {
    open: bool,
    /// The row whose nested menu is open, level by level.
    path: Vec<usize>,
    /// The level and row the pointer or the keyboard is on.
    cursor: Option<(usize, usize)>,
    /// The cursor was last moved by a key.
    by_key: bool,
    /// The cursor's row has to be scrolled into view.
    reveal: bool,
    /// The letters typed so far, in lower case.
    typed: String,
    /// When the last of them was typed, in milliseconds.
    typed_at: u64,
    /// Goes up with every opening, so that each starts fresh.
    serial: u32,
    /// Drawn at least once since it opened.
    shown: bool,
    /// What held keyboard focus when it opened.
    focus_before: Option<Id>,
    /// The focus has to be handed back.
    hand_back: bool,
}

/// What a menu remembers between frames that is no part of its state: the
/// pointer, where its menus were drawn, and how long the cursor has
/// rested.
#[derive(Clone, Debug, Default)]
struct Memo {
    pointer: Option<Pos2>,
    rects: Vec<Rect>,
    rest: Option<((usize, usize), f64)>,
}

/// Where a menu of some level goes.
#[derive(Clone, Copy)]
enum Anchor {
    /// The first menu: its top left corner.
    Root(Pos2),
    /// A nested menu: the menu it belongs to, and the row that opened it.
    Nested { parent: Rect, row: Rect },
}

/// What drawing one menu found.
struct Drawn {
    rect: Rect,
    /// The row whose nested menu is open.
    open_row: Option<Rect>,
    /// The cursor's row, when it is in view.
    cursor_row: Option<Rect>,
    picked: Option<String>,
}

/// The pointer, as the rows need it.
#[derive(Clone, Copy)]
struct Pointer {
    at: Option<Pos2>,
    /// It may move the cursor: it moved, or no key has taken the cursor.
    acts: bool,
    velocity: egui::Vec2,
}

/// `true` for a row the cursor can be on.
fn selectable(item: &MenuItem) -> bool {
    !matches!(item, MenuItem::Separator)
}

/// How the row of `item` looks: a nested menu can be opened while any
/// command in it works.
fn state_of(item: &MenuItem, state: &dyn Fn(&str) -> ItemState) -> ItemState {
    match item {
        MenuItem::Action { command, .. } => state(command),
        MenuItem::Sub { .. } => {
            if item.commands().iter().any(|command| state(command).enabled) {
                ItemState::on()
            } else {
                ItemState::off()
            }
        }
        MenuItem::Separator => ItemState::off(),
    }
}

/// The rows of the menu reached by opening `path` from `root`.
fn items_at<'a>(root: &'a [MenuItem], path: &[usize]) -> Option<&'a [MenuItem]> {
    let mut items = root;
    for index in path {
        match items.get(*index) {
            Some(MenuItem::Sub { items: nested, .. }) => items = nested,
            _ => return None,
        }
    }
    Some(items)
}

/// The row after (or before) `from` that the cursor can be on, wrapping.
/// From nowhere it is the first (or the last).
fn step(items: &[MenuItem], from: Option<usize>, forward: bool) -> Option<usize> {
    let count = items.len();
    let mut at = from;
    for _ in 0..count {
        let next = match (at, forward) {
            (None, true) => 0,
            (None, false) => count - 1,
            (Some(index), true) => (index + 1) % count,
            (Some(index), false) => (index + count - 1) % count,
        };
        if selectable(&items[next]) {
            return Some(next);
        }
        at = Some(next);
    }
    None
}

/// The row whose label starts with what was `typed` (in lower case),
/// looking from the cursor on. One letter, or one letter typed again and
/// again, goes to the next such row each time.
fn type_ahead(items: &[MenuItem], from: Option<usize>, typed: &str) -> Option<usize> {
    let first = typed.chars().next()?;
    let again = typed.chars().all(|letter| letter == first);
    let (needle, start) = if again {
        (first.to_string(), from.map_or(0, |index| index + 1))
    } else {
        (typed.to_owned(), from.unwrap_or(0))
    };
    let count = items.len();
    (0..count)
        .map(|offset| (start + offset) % count)
        .find(|index| {
            let item = &items[*index];
            selectable(item)
                && item
                    .label()
                    .trim_start()
                    .to_lowercase()
                    .starts_with(&needle)
        })
}

impl MenuState {
    /// A closed menu.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn start(&mut self) {
        // What a menu that was closed without a frame still owes.
        let owed = self.focus_before.take().filter(|_| self.shown);
        *self = Self {
            open: true,
            serial: self.serial.wrapping_add(1),
            focus_before: owed,
            hand_back: false,
            shown: owed.is_some(),
            ..Self::default()
        };
        // A menu opened over one that held the keyboard keeps holding it.
    }

    /// Opens the menu. It appears at once, whole: a menu that faded in
    /// would need frames that Sue's frame pacing does not know of.
    pub fn open(&mut self) {
        self.start();
    }

    /// Opens the menu, for scripted runs. The same as
    /// [`open`](Self::open), kept so that scripts say what they mean.
    pub fn open_at_once(&mut self) {
        self.start();
    }

    /// Closes the menu and every nested one.
    pub fn close(&mut self) {
        if self.open {
            self.open = false;
            self.path.clear();
            self.cursor = None;
            self.typed.clear();
            self.hand_back = self.shown;
            self.shown = false;
        }
    }

    /// `true` while the menu is open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The row whose nested menu is open, level by level.
    #[must_use]
    pub fn path(&self) -> &[usize] {
        &self.path
    }

    /// The level and the row the pointer or the keyboard is on.
    #[must_use]
    pub fn cursor(&self) -> Option<(usize, usize)> {
        self.cursor
    }

    /// Shows other rows in the open menu (a menu bar going to the next
    /// menu): nested menus close, and with `by_key` the keyboard starts
    /// on the first row.
    pub fn switch(&mut self, items: &[MenuItem], by_key: bool) {
        self.path.clear();
        self.typed.clear();
        self.serial = self.serial.wrapping_add(1);
        self.cursor = None;
        if by_key {
            self.cursor = step(items, None, true).map(|index| (0, index));
            self.by_key = true;
            self.reveal = true;
        }
    }

    /// Gives keyboard focus back to what had it, when a menu that was
    /// closed from outside still owes that. A closed menu that is not
    /// shown calls this each frame; [`show`](Self::show) does it too.
    pub fn idle(&mut self, ctx: &Context) {
        if self.open || !self.hand_back {
            return;
        }
        self.hand_back = false;
        if let Some(id) = self.focus_before.take() {
            // Only when nothing took the keyboard meanwhile.
            ctx.memory_mut(|memory| {
                if memory.focused().is_none() {
                    memory.request_focus(id);
                }
            });
        }
    }

    /// Closes the menu and hands the keyboard back.
    fn finish(&mut self, ctx: &Context) {
        self.close();
        self.idle(ctx);
    }

    /// Opens the nested menu of row `index` at `level`.
    fn open_nested(&mut self, level: usize, index: usize) {
        self.path.truncate(level);
        self.path.push(index);
    }

}

/// A right-click menu between frames, and where it was opened.
#[derive(Clone, Default)]
struct Shown {
    menu: MenuState,
    at: Pos2,
}

/// Where [`context_menu`] keeps the menu of the control `widget`.
fn context_id(widget: Id) -> Id {
    widget.with("sue-context-menu")
}

/// `true` when the control `widget` has a right-click menu from
/// [`context_menu`]: a long press on it opens that menu, not its tooltip.
pub(crate) fn has_context_menu(ctx: &Context, widget: Id) -> bool {
    ctx.data(|data| data.get_temp::<Shown>(context_id(widget)).is_some())
}

/// A right-click menu on the control behind `response`: it opens where the
/// control is clicked with the secondary button (or pressed and held on a
/// touch screen), with rows as tall as `ui` asks ([`Density::of`]).
/// Returns the command picked this frame.
pub fn context_menu(
    ui: &Ui,
    response: &Response,
    items: &[MenuItem],
    state: &dyn Fn(&str) -> ItemState,
    theme: &Theme,
) -> Option<String> {
    let ctx = ui.ctx();
    let id = context_id(response.id);
    let mut shown: Shown = ctx.data(|data| data.get_temp(id)).unwrap_or_default();
    if response.secondary_clicked() {
        shown.at = response
            .interact_pointer_pos()
            .or_else(|| ctx.input(|input| input.pointer.latest_pos()))
            .unwrap_or_else(|| response.rect.left_bottom());
        shown.menu.open();
    }
    let event = shown.menu.show(
        ctx,
        &MenuRequest {
            id,
            anchor: shown.at,
            owner: Rect::NOTHING,
            items,
            state,
            density: Density::of(ui),
        },
        theme,
    );
    ctx.data_mut(|data| data.insert_temp(id, shown));
    match event {
        MenuEvent::Picked(command) => Some(command),
        _ => None,
    }
}

/// A floating surface under `anchor` (over it when there is no room
/// under) holding whatever `add_contents` draws: a picker, a list of
/// choices, a small form. It shows while `open` is true and sets it to
/// false on Escape and on a click outside it. Returns what `add_contents`
/// returned while it shows.
pub fn popover<R>(
    ctx: &Context,
    id: Id,
    anchor: Rect,
    open: &mut bool,
    theme: &Theme,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let layer = Layer::Popover.id(id);
    let pad = theme.space(Space::S4).round() as i8;
    let frame = egui::Frame::new()
        .fill(theme.surface(3))
        .stroke(theme.hairline())
        .corner_radius(theme.corner(Radius::Xl))
        .shadow(theme.elevation(Elevation::Floating))
        .inner_margin(egui::Margin::same(pad));
    egui::Popup::new(id, ctx.clone(), anchor, layer)
        .open_bool(open)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .gap(theme.space(Space::S2))
        .frame(frame)
        .show(add_contents)
        .map(|shown| shown.inner)
}

#[cfg(test)]
#[path = "test_open_menus.rs"]
mod tests;

// The rest of this module, one job to a file.
#[path = "show_menu_popups.rs"]
mod show_menu_popups;
