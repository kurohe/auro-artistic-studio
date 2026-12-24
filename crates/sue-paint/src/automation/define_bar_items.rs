//! The items of the command bar and of Quick Access's sets, and how they
//! are kept: `command_bar.txt` and `quick_access.txt` in Sue Paint's data
//! folder, and the bar lines of every registered workspace.
//!
//! An item is a command of the registry (a menu command, an option), a
//! tool, a sub tool, a drawing color, a palette that pops up, an Auto
//! Action, a line between groups, or a group of items under one button.
//! Each can show an icon of its own, picked by its stable name in Sue's
//! icon set (so an icon pack replaces it too).
//!
//! The files are plain text in English, whatever language Sue speaks:
//! people copy, share and edit them (docs/paint-command-bar-files.md).

use std::path::Path;

use sue_wm::AppletContext;
use sue_wm::dock::DockPanel;
use sue_wm::icons::Icon;

use crate::dock::Palette;
use crate::extras::{read, write};
use crate::studio::SuePaint;
use crate::tools::Tool;

#[path = "run_bar_items.rs"]
mod run_bar_items;
#[cfg(test)]
pub(crate) use run_bar_items::tool_command;
pub(crate) use run_bar_items::new_quick_set;
pub(crate) use run_bar_items::delete_quick_set;
pub(crate) use run_bar_items::delete_quick_set_state;
pub(crate) use run_bar_items::quick_access_settings;
pub use run_bar_items::bar_button_rect;

/// The file the command bar's items are kept in.
pub(crate) const COMMAND_BAR_FILE: &str = "command_bar.txt";

/// The file Quick Access's sets are kept in.
pub(crate) const QUICK_ACCESS_FILE: &str = "quick_access.txt";

/// The first line of a command bar file.
const BAR_HEADER: &str = "sue-command-bar 1";

/// The first line of a Quick Access file.
const QUICK_HEADER: &str = "sue-quick-access 1";

/// The line that says the workspace holds the command bar's items, and
/// the word before each of their lines (`bar command file.new`).
const BAR_WORD: &str = "bar";

/// The line that says the workspace holds Quick Access's sets, and the
/// word before each of their lines.
const QUICK_WORD: &str = "quick";

/// The extension of a command bar or a Quick Access file people share.
pub(crate) const SHARE_EXTENSION: &str = "txt";

/// The command that opens the command palette: the shell's, not one of
/// Sue Paint's registry, and a button of the command bar since 0.0.75.
pub(crate) const PALETTE_COMMAND: &str = "app.palette";

/// The command bar a new install starts with, in groups with a line
/// between each two: Clip Studio Paint's file, undo, edit and view
/// buttons, then Sue's own, then the timelapse recording button at the
/// end as Clip Studio Paint has it.
pub(crate) const DEFAULT_BAR: [&[&str]; 6] = [
    &["file.new", "file.open", "file.save"],
    &["edit.undo", "edit.redo"],
    &[
        "edit.clear",
        "edit.clear_outside",
        "edit.fill",
        "select.none",
        "edit.transform.scale",
    ],
    &[
        "view.flip_h",
        "view.rotate_left",
        "view.rotate_right",
        "view.fit",
    ],
    &[
        "view.snap_ruler",
        "view.snap_grid",
        "help.shortcuts",
        "help.about",
        PALETTE_COMMAND,
    ],
    &["file.timelapse.record"],
];

/// Quick Access's first set as Clip Studio Paint ships it, in groups:
/// undo; delete and the clipboard; the transforms; flips and the view;
/// quick mask; the brush size; then the button to its settings.
const DEFAULT_SET_1: [&[&str]; 7] = [
    &["edit.undo", "edit.redo"],
    &["edit.clear", "edit.cut", "edit.copy", "edit.paste"],
    &[
        "edit.transform.scale",
        "edit.transform.free",
        "edit.transform.mesh",
    ],
    &["view.flip_h", "view.flip_v", "view.reset_display"],
    &["select.quick_mask"],
    &["brush.bigger", "brush.smaller"],
    &["window.quick_access.settings"],
];

/// Quick Access's second set: the layer commands people reach for most.
const DEFAULT_SET_2: [&[&str]; 2] = [
    &[
        "layer.new",
        "layer.new.vector",
        "layer.new.folder",
        "layer.duplicate",
    ],
    &["layer.merge_down", "layer.delete"],
];

/// The palettes that can pop up from a button, as Clip Studio Paint's
/// "Pop-up palettes".
pub(crate) const POPUP_PALETTES: [Palette; 11] = [
    Palette::Color,
    Palette::ColorSlider,
    Palette::ColorSet,
    Palette::ColorHistory,
    Palette::SubTool,
    Palette::ToolProperty,
    Palette::BrushGrid,
    Palette::Layer,
    Palette::LayerProperty,
    Palette::Navigator,
    Palette::History,
];

/// What a button does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Item {
    /// Runs a command of the registry (or opens the command palette).
    Command(String),
    /// Picks a tool.
    Tool(Tool),
    /// Picks a sub tool, by its tool and its name.
    SubTool(Tool, String),
    /// Makes this the drawing color.
    Color([u8; 3]),
    /// Pops a palette up under the button.
    Popup(Palette),
    /// Plays an Auto Action, by its name.
    AutoAction(String),
    /// A line between groups of buttons.
    Separator,
    /// Several items under one button: the one shown runs, the others are
    /// in its drop-down.
    Group(Vec<Slot>),
}

/// A button: what it does, and the icon people gave it (by its name in
/// Sue's icon set), if any.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Slot {
    pub item: Item,
    pub icon: Option<String>,
}

impl Slot {
    /// A button with its own icon.
    #[must_use]
    pub(crate) const fn of(item: Item) -> Self {
        Self { item, icon: None }
    }

    /// A button that runs `command`.
    #[must_use]
    pub(crate) fn command(command: &str) -> Self {
        Self::of(Item::Command(command.to_owned()))
    }

    /// The icon it shows: its own, else its item's.
    #[must_use]
    pub(crate) fn shown_icon(&self) -> Option<Icon> {
        self.icon
            .as_deref()
            .and_then(Icon::from_name)
            .or_else(|| self.item.icon())
    }
}

/// How a button is moved along its bar: by dragging it, or only while
/// Ctrl is held (Clip Studio Paint's "Change Order").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Reorder {
    /// A drag moves it.
    Drag,
    /// A drag with Ctrl held moves it; a plain drag does nothing.
    #[default]
    CtrlDrag,
}

impl Reorder {
    const fn word(self) -> &'static str {
        match self {
            Self::Drag => "drag",
            Self::CtrlDrag => "ctrl-drag",
        }
    }

    fn from_word(word: &str) -> Option<Self> {
        [Self::Drag, Self::CtrlDrag]
            .into_iter()
            .find(|reorder| reorder.word() == word)
    }
}

/// The command bar's buttons.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Bar {
    pub items: Vec<Slot>,
    pub reorder: Reorder,
}

impl Default for Bar {
    fn default() -> Self {
        // Save keeps the ways to save and export in its list, as Clip
        // Studio Paint's Save button does.
        let items = grouped(&DEFAULT_BAR)
            .into_iter()
            .map(|slot| {
                if slot == Slot::command("file.save") {
                    Slot::of(Item::Group(
                        SAVE_GROUP
                            .iter()
                            .map(|command| Slot::command(command))
                            .collect(),
                    ))
                } else {
                    slot
                }
            })
            .collect();
        Self {
            items,
            reorder: Reorder::CtrlDrag,
        }
    }
}

/// The default bar's Save button and what its list holds.
const SAVE_GROUP: [&str; 5] = [
    "file.save",
    "file.save_as",
    "file.export.png",
    "file.export.jpg",
    "file.export.jxl",
];

/// A set of Quick Access: its name and buttons.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct QuickSet {
    pub name: String,
    pub items: Vec<Slot>,
}

/// Quick Access: its sets, the one showing and how buttons move.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct QuickAccess {
    pub sets: Vec<QuickSet>,
    pub shown: usize,
    pub reorder: Reorder,
}

impl Default for QuickAccess {
    fn default() -> Self {
        Self {
            sets: vec![
                QuickSet {
                    name: set_name(1),
                    items: grouped(&DEFAULT_SET_1),
                },
                QuickSet {
                    name: set_name(2),
                    items: grouped(&DEFAULT_SET_2),
                },
            ],
            shown: 0,
            reorder: Reorder::CtrlDrag,
        }
    }
}

impl QuickAccess {
    /// The set showing, to change.
    pub(crate) fn set_mut(&mut self) -> Option<&mut QuickSet> {
        self.sets.get_mut(self.shown)
    }

    /// A new empty set after the others, named after its number, shown.
    pub(crate) fn add_set(&mut self) {
        let mut number = self.sets.len() + 1;
        while self.sets.iter().any(|set| set.name == set_name(number)) {
            number += 1;
        }
        self.sets.push(QuickSet {
            name: set_name(number),
            items: Vec::new(),
        });
        self.shown = self.sets.len() - 1;
    }

    /// Takes the set showing away; the last set stays.
    pub(crate) fn delete_set(&mut self) -> bool {
        if self.sets.len() <= 1 || self.shown >= self.sets.len() {
            return false;
        }
        self.sets.remove(self.shown);
        self.shown = self.shown.min(self.sets.len() - 1);
        true
    }
}

/// "Set 1", "Set 2": a new set's name.
fn set_name(number: usize) -> String {
    tr!("quick-access-set-n", number = number)
}

/// Buttons from groups of command names, a line between each two groups.
fn grouped(groups: &[&[&str]]) -> Vec<Slot> {
    let mut items = Vec::new();
    for (index, group) in groups.iter().enumerate() {
        if index > 0 {
            items.push(Slot::of(Item::Separator));
        }
        items.extend(group.iter().map(|command| Slot::command(command)));
    }
    items
}

/// `true` if `command` can be a button: a command of the registry that is
/// not a family, or the command palette.
#[must_use]
pub(crate) fn known_command(command: &str) -> bool {
    command == PALETTE_COMMAND || crate::commands::registry().has(command)
}

/// The name of the shared icon for `tool`, as its palette shows it.
#[must_use]
pub(crate) const fn tool_icon_name(tool: Tool) -> &'static str {
    match tool {
        Tool::Zoom => "tool-zoom",
        Tool::Hand => "tool-hand",
        Tool::Operation => "tool-operation",
        Tool::MoveLayer => "tool-move-layer",
        Tool::Select => "tool-select",
        Tool::AutoSelect => "tool-auto-select",
        Tool::Eyedropper => "tool-eyedropper",
        Tool::Pen => "tool-pen",
        Tool::Pencil => "tool-pencil",
        Tool::Brush => "tool-brush",
        Tool::Airbrush => "tool-airbrush",
        Tool::Decoration => "tool-decoration",
        Tool::Eraser => "tool-eraser",
        Tool::Blend => "tool-blend",
        Tool::Fill => "tool-fill",
        Tool::Gradient => "tool-gradient",
        Tool::Figure => "tool-figure",
        Tool::Frame => "tool-frame",
        Tool::Ruler => "tool-ruler",
        Tool::Text => "tool-text",
        Tool::Balloon => "tool-balloon",
        Tool::CorrectLine => "tool-correct-line",
        Tool::Pictor => "tool-pictor",
    }
}

/// The name of the shared icon for `palette`, as its tab shows it.
#[must_use]
pub(crate) const fn palette_icon_name(palette: Palette) -> &'static str {
    match palette {
        Palette::CommandBar => "palette-command-bar",
        Palette::QuickAccess => "star",
        Palette::Tools => "palette-tools",
        Palette::SubTool => "palette-sub-tools",
        Palette::ToolProperty => "palette-tool-property",
        Palette::SubToolDetail => "wrench",
        Palette::BrushSize => "palette-brush-size",
        Palette::BrushGrid => "palette-brush-grid",
        Palette::Color => "palette-color-wheel",
        Palette::ColorSlider => "palette-color-sliders",
        Palette::ColorSet => "palette-color-set",
        Palette::ColorHistory => "palette-color-history",
        Palette::Navigator => "palette-navigator",
        Palette::SubView => "palette-sub-view",
        Palette::Material => "palette-materials",
        Palette::History => "palette-history",
        Palette::AutoAction => "palette-auto-action",
        Palette::ItemBank => "palette-item-bank",
        Palette::Info => "palette-info",
        Palette::Timeline => "palette-timeline",
        Palette::Cels => "palette-cels",
        Palette::Layer => "layers",
        Palette::LayerProperty => "layer-property",
        Palette::Canvas => "palette-navigator",
    }
}

impl Item {
    /// The icon the item shows of itself, if it has one (a color shows a
    /// swatch, a line is a line).
    #[must_use]
    pub(crate) fn icon(&self) -> Option<Icon> {
        match self {
            Self::Command(command) if command == PALETTE_COMMAND => Some(Icon::Search),
            Self::Command(command) => crate::commands::registry()
                .find(command)
                .and_then(|(found, _)| Icon::from_name(found.icon)),
            Self::Tool(tool) | Self::SubTool(tool, _) => Icon::from_name(tool_icon_name(*tool)),
            Self::Popup(palette) => Icon::from_name(palette_icon_name(*palette)),
            Self::AutoAction(_) => Some(Icon::PaletteAutoAction),
            Self::Group(items) => items.first().and_then(Slot::shown_icon),
            Self::Color(_) | Self::Separator => None,
        }
    }

    /// What it is called, in the language in use.
    #[must_use]
    pub(crate) fn label(&self) -> String {
        match self {
            Self::Command(command) if command == PALETTE_COMMAND => {
                tr!("search-every-command")
            }
            Self::Command(command) => crate::commands::registry()
                .label(command)
                .unwrap_or_else(|| command.clone())
                .trim_end_matches("...")
                .to_owned(),
            Self::Tool(tool) => tool.label(),
            Self::SubTool(_, name) => crate::localize(name),
            Self::Color(rgb) => tr!("drawing-color-hex", hex = crate::color::hex(*rgb)),
            Self::Popup(palette) => palette.title(),
            Self::AutoAction(name) => name.clone(),
            Self::Separator => tr!("separator"),
            Self::Group(items) => items.first().map_or_else(
                || tr!("group"),
                |first| tr!("group-of", first = first.item.label()),
            ),
        }
    }

    /// Its line in a file: `command file.new`, `color 1e90ff`; a group
    /// writes its own lines.
    fn line(&self) -> Option<String> {
        Some(match self {
            Self::Command(command) => format!("command {command}"),
            Self::Tool(tool) => format!("tool {}", tool.id()),
            Self::SubTool(tool, name) => format!("sub-tool {} {name}", tool.id()),
            Self::Color(rgb) => format!("color {}", crate::color::hex(*rgb)),
            Self::Popup(palette) => format!("popup {}", palette.key()),
            Self::AutoAction(name) => format!("auto-action {name}"),
            Self::Separator => "separator".to_owned(),
            Self::Group(_) => return None,
        })
    }

    /// The item of a line written by [`Self::line`], if Sue Paint knows
    /// it now.
    fn from_line(line: &str) -> Option<Self> {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        Some(match word {
            "command" if known_command(rest) => Self::Command(rest.to_owned()),
            "tool" => Self::Tool(Tool::from_id(rest)?),
            "sub-tool" => {
                let (tool, name) = rest.split_once(' ')?;
                Self::SubTool(Tool::from_id(tool)?, name.to_owned())
            }
            "color" => Self::Color(crate::color::parse_hex(rest)?),
            "popup" => Self::Popup(
                Palette::named(rest).filter(|palette| POPUP_PALETTES.contains(palette))?,
            ),
            "auto-action" if !rest.is_empty() => Self::AutoAction(rest.to_owned()),
            "separator" => Self::Separator,
            _ => return None,
        })
    }
}

/// The lines of `items`, as a file holds them.
#[must_use]
pub(crate) fn items_text(items: &[Slot]) -> Vec<String> {
    let mut lines = Vec::new();
    for slot in items {
        match &slot.item {
            Item::Group(members) => {
                lines.push("group".to_owned());
                lines.extend(items_text(members));
                lines.push("end".to_owned());
            }
            item => lines.extend(item.line()),
        }
        if let Some(icon) = &slot.icon {
            lines.push(format!("icon {icon}"));
        }
    }
    lines
}

/// The items of `lines` written by [`items_text`]. A line Sue Paint does
/// not know (a command it no longer has, a word of a newer Sue) is
/// skipped; so is a group left with fewer than two items, whose one item
/// takes its place.
#[must_use]
pub(crate) fn items_from<'a>(lines: impl IntoIterator<Item = &'a str>) -> Vec<Slot> {
    // A stack of open groups; the bar itself at the bottom.
    let mut stack: Vec<Vec<Slot>> = vec![Vec::new()];
    // The last line was an item Sue Paint knows, so an icon line is its.
    let mut last_known = false;
    for line in lines
        .into_iter()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        let top = stack.len() - 1;
        if line == "group" {
            stack.push(Vec::new());
            last_known = false;
        } else if line == "end" {
            if top == 0 {
                last_known = false;
                continue;
            }
            let members = stack.pop().unwrap_or_default();
            let parent = &mut stack[top - 1];
            last_known = close_group(parent, members);
        } else if let Some(icon) = line.strip_prefix("icon ") {
            if last_known && let Some(slot) = stack[top].last_mut() {
                slot.icon = Some(icon.to_owned());
            }
        } else if let Some(item) = Item::from_line(line) {
            // A group holds buttons, never lines between them.
            let inside = top > 0;
            if inside && item == Item::Separator {
                last_known = false;
                continue;
            }
            stack[top].push(Slot::of(item));
            last_known = true;
        } else {
            last_known = false;
        }
    }
    // Groups the file never closed close at its end.
    while stack.len() > 1 {
        let members = stack.pop().unwrap_or_default();
        let top = stack.len() - 1;
        close_group(&mut stack[top], members);
    }
    stack.pop().unwrap_or_default()
}

/// Puts a group of `members` at the end of `parent`: a group of two or
/// more, the one item alone, or nothing. `true` when something was put.
fn close_group(parent: &mut Vec<Slot>, mut members: Vec<Slot>) -> bool {
    match members.len() {
        0 => false,
        1 => {
            parent.extend(members.pop());
            true
        }
        _ => {
            parent.push(Slot::of(Item::Group(members)));
            true
        }
    }
}

/// The command bar as `command_bar.txt` holds it.
#[must_use]
pub(crate) fn bar_text(bar: &Bar) -> String {
    let mut lines = vec![
        BAR_HEADER.to_owned(),
        format!("reorder {}", bar.reorder.word()),
    ];
    lines.extend(items_text(&bar.items));
    lines.join("\n") + "\n"
}

/// The command bar from the text of `command_bar.txt`; `None` when it is
/// not such a file.
#[must_use]
pub(crate) fn bar_from(text: &str) -> Option<Bar> {
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    if lines.next() != Some(BAR_HEADER) {
        return None;
    }
    let mut bar = Bar {
        items: Vec::new(),
        reorder: Reorder::CtrlDrag,
    };
    let rest: Vec<&str> = lines
        .filter(
            |line| match line.strip_prefix("reorder ").and_then(Reorder::from_word) {
                Some(reorder) => {
                    bar.reorder = reorder;
                    false
                }
                None => true,
            },
        )
        .collect();
    bar.items = items_from(rest);
    Some(bar)
}

/// Takes away lines at either end and lines next to each other.
pub(crate) fn tidy_lines(items: &mut Vec<Slot>) {
    let mut kept: Vec<Slot> = Vec::with_capacity(items.len());
    for slot in items.drain(..) {
        let line = slot.item == Item::Separator;
        if line && kept.last().is_none_or(|last| last.item == Item::Separator) {
            continue;
        }
        kept.push(slot);
    }
    if kept.last().is_some_and(|last| last.item == Item::Separator) {
        kept.pop();
    }
    *items = kept;
}

/// Quick Access as `quick_access.txt` holds it.
#[must_use]
pub(crate) fn quick_text(quick: &QuickAccess) -> String {
    let mut lines = vec![
        QUICK_HEADER.to_owned(),
        format!("reorder {}", quick.reorder.word()),
        format!("shown {}", quick.shown),
    ];
    for set in &quick.sets {
        lines.push(format!("[{}]", set.name));
        lines.extend(items_text(&set.items));
    }
    lines.join("\n") + "\n"
}

/// Quick Access from the text of `quick_access.txt`; `None` when it is
/// not such a file.
#[must_use]
pub(crate) fn quick_from(text: &str) -> Option<QuickAccess> {
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    if lines.next() != Some(QUICK_HEADER) {
        return None;
    }
    let mut quick = QuickAccess {
        sets: Vec::new(),
        shown: 0,
        reorder: Reorder::CtrlDrag,
    };
    let mut current: Option<(String, Vec<&str>)> = None;
    let finish = |set: Option<(String, Vec<&str>)>, sets: &mut Vec<QuickSet>| {
        if let Some((name, lines)) = set {
            sets.push(QuickSet {
                name,
                items: items_from(lines),
            });
        }
    };
    for line in lines {
        if let Some(name) = line
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
        {
            finish(current.take(), &mut quick.sets);
            current = Some((name.to_owned(), Vec::new()));
        } else if let Some((_, lines)) = current.as_mut() {
            lines.push(line);
        } else if let Some(reorder) = line.strip_prefix("reorder ").and_then(Reorder::from_word) {
            quick.reorder = reorder;
        } else if let Some(shown) = line
            .strip_prefix("shown ")
            .and_then(|shown| shown.parse().ok())
        {
            quick.shown = shown;
        }
    }
    finish(current.take(), &mut quick.sets);
    if quick.sets.is_empty() {
        quick.sets.push(QuickSet {
            name: set_name(1),
            items: Vec::new(),
        });
    }
    quick.shown = quick.shown.min(quick.sets.len() - 1);
    Some(quick)
}

/// The command bar's and Quick Access's lines of a workspace, gathered
/// while its lines are read.
#[derive(Default)]
pub(crate) struct WorkspaceBar {
    /// The bar's lines; `None` until the line that says the workspace
    /// holds the bar.
    bar: Option<Vec<String>>,
    /// Quick Access's lines, the same way.
    quick: Option<Vec<String>>,
}

/// Which bar a button is on: the command bar, or a set of Quick Access.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Holder {
    CommandBar,
    QuickAccess(usize),
}

/// Something dragged onto a command bar or Quick Access from elsewhere (a
/// palette, a menu, the other bar): the button it becomes. A palette that
/// lets its things be dragged out sets this as egui's drag payload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BarPayload(pub Slot);

/// A color dragged out of a color palette (a color set's swatch or a
/// Color History one). A bar it is dropped on gets a button that makes
/// it the drawing color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ColorDrag(pub [u8; 3]);

/// What the bars show between frames: the popover open (a palette that
/// pops up, a group's list, the icon picker), and the button being
/// dragged.
#[derive(Clone, Debug, Default)]
pub(crate) struct BarUi {
    /// A popover under a button: what it is for, the button, and where
    /// the button was drawn.
    pub open: Option<(Popover, Holder, usize, egui::Rect)>,
    /// The words typed into the icon picker's search.
    pub icon_query: String,
    /// The button being moved by a drag: its bar and place.
    pub dragging: Option<(Holder, usize)>,
    /// The button a right click was on (none: the bar itself), for the
    /// menu it opened.
    pub menu_target: Option<(Holder, Option<usize>)>,
}

/// The kind of popover a button opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Popover {
    /// The palette a popup button shows.
    Palette,
    /// A group's buttons.
    Group,
    /// Icon Settings: the icons to give the button.
    Icon,
}

/// Edits of a bar's buttons, each a plain change of a list, shared by the
/// bars' right-click menus and their settings dialog.
pub(crate) mod edit {
    use super::{Item, Slot, tidy_lines};

    /// Puts `slot` at `at` (or at the end). Returns where it went.
    pub(crate) fn insert(items: &mut Vec<Slot>, at: Option<usize>, slot: Slot) -> usize {
        let at = at.map_or(items.len(), |at| at.min(items.len()));
        items.insert(at, slot);
        at
    }

    /// Takes the button at `at` away; lines left together become one.
    pub(crate) fn delete(items: &mut Vec<Slot>, at: usize) -> Option<Slot> {
        (at < items.len()).then(|| {
            let gone = items.remove(at);
            tidy_lines(items);
            gone
        })
    }

    /// Moves the button at `from` so it stands before the one that was at
    /// `to` (`to` may be the length: the end). Returns where it is now.
    pub(crate) fn move_to(items: &mut Vec<Slot>, from: usize, to: usize) -> usize {
        if from >= items.len() {
            return from;
        }
        let slot = items.remove(from);
        let to = if to > from { to - 1 } else { to }.min(items.len());
        items.insert(to, slot);
        to
    }

    /// Puts `slot` into the group at `at`: a group takes it at its end, a
    /// button becomes a group of itself and `slot`. A line takes nothing.
    pub(crate) fn into_group(items: &mut [Slot], at: usize, slot: Slot) -> bool {
        let Some(target) = items.get_mut(at) else {
            return false;
        };
        match &mut target.item {
            Item::Separator => false,
            Item::Group(members) => {
                members.push(slot);
                true
            }
            _ => {
                let alone = std::mem::replace(target, Slot::of(Item::Separator));
                *target = Slot::of(Item::Group(vec![alone, slot]));
                true
            }
        }
    }

    /// Brings the member `member` of the group at `at` to the front, so the
    /// group shows it and runs it.
    pub(crate) fn choose_in_group(items: &mut [Slot], at: usize, member: usize) {
        if let Some(Slot {
            item: Item::Group(members),
            ..
        }) = items.get_mut(at)
            && member < members.len()
        {
            let chosen = members.remove(member);
            members.insert(0, chosen);
        }
    }
}

#[cfg(test)]
#[path = "test_bar_items.rs"]
mod tests;
