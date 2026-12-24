//! Sue Paint's menu bar, as data. Every item names a command; the studio
//! grays out the ones it cannot run yet, so the menus show the whole plan.
//!
//! The menus hold the tree of command names. A command's label comes from
//! the registry ([`crate::commands`]), its key from the settings (the
//! studio writes them in each frame), its state from the registry too.
//! Items whose submenu says the rest (".png (PNG)..." under Save
//! Duplicate) keep a shorter label of their own, and the Window menu's
//! palettes read their palette's title. The menus follow Clip Studio
//! Paint's order; every label is Title Case.

use sue_wm::{Menu, MenuItem};

use crate::commands::registry;
use crate::dock::Palette;

#[path = "list_menus.rs"]
mod list_menus;
pub use list_menus::menus;

/// The Open Recent items for `files` (newest first), then Clear Recent
/// Files.
#[must_use]
pub fn recent_items(files: &[std::path::PathBuf]) -> Vec<MenuItem> {
    let mut items: Vec<MenuItem> = files
        .iter()
        .enumerate()
        .map(|(index, path)| {
            let name = path.file_name().map_or_else(
                || path.display().to_string(),
                |name| name.to_string_lossy().into_owned(),
            );
            named(&name, &format!("file.recent.open.{index}"))
        })
        .collect();
    if !items.is_empty() {
        items.push(SEP);
    }
    items.push(item("file.recent.clear"));
    items
}

/// Every command of `menus` with its label, in menu order.
#[must_use]
pub fn commands(menus: &[Menu]) -> Vec<(String, String)> {
    fn walk(items: &[MenuItem], out: &mut Vec<(String, String)>) {
        for item in items {
            match item {
                MenuItem::Action { label, command, .. } => {
                    out.push((label.trim_end_matches("...").to_owned(), command.clone()))
                }
                MenuItem::Sub { items, .. } => walk(items, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    for menu in menus {
        walk(&menu.items, &mut out);
    }
    out
}

/// The items of Window, Workspace in Clip Studio Paint's order: Reset to
/// Default, Register Workspace, Manage Workspaces, Sue's Use Current
/// Workspace as Default, Reload with the name of the workspace in use
/// (`current`), then the registered ones (`names`, Illustration and
/// Animation among them), the one in use checked by its state.
#[must_use]
pub fn workspace_items(names: &[String], current: Option<&str>) -> Vec<MenuItem> {
    let mut items = vec![
        item("window.workspace.reset"),
        item("window.workspace.save"),
        item("window.workspace.manage"),
        item("window.workspace.default"),
        match current {
            Some(name) => named(
                &tr!("reload-workspace", name = name),
                "window.workspace.reload",
            ),
            None => item("window.workspace.reload"),
        },
        SEP,
    ];
    if !names.is_empty() {
        items.push(SEP);
    }
    items.extend(
        names
            .iter()
            .enumerate()
            .map(|(index, name)| named(name, &format!("window.workspace.use.{index}"))),
    );
    items
}

/// Shows the registered workspaces `names` in Window, Workspace.
#[cfg(test)]
pub fn set_workspaces(menus: &mut [Menu], names: &[String]) {
    set_workspaces_in_use(menus, names, None);
}

/// Shows the registered workspaces `names` in Window, Workspace, with
/// `current` the one in use.
pub fn set_workspaces_in_use(menus: &mut [Menu], names: &[String], current: Option<&str>) {
    let items = workspace_items(names, current);
    for menu in menus.iter_mut().filter(|menu| menu.title == tr!("window")) {
        for item in &mut menu.items {
            if let MenuItem::Sub {
                label,
                items: inside,
            } = item
                && *label == tr!("workspace")
            {
                *inside = items;
                return;
            }
        }
    }
}

/// The items of Window, Layout Style: every style of the registry, the
/// one in use checked and the ones not built yet grayed by their state.
#[must_use]
pub fn layout_style_items() -> Vec<MenuItem> {
    crate::layout_style::STYLES
        .iter()
        .map(|style| {
            named(
                &crate::layout_style::label(style),
                &format!("{}{}", crate::layout_style::COMMAND_PREFIX, style.id),
            )
        })
        .collect()
}

/// Gives the item for `command` the label `label` (Hide All Palettes
/// reads Show All Palettes while they are hidden); `false` when it
/// already had it.
pub fn set_label(menus: &mut [Menu], command: &str, label: &str) -> bool {
    fn walk(items: &mut [MenuItem], command: &str, label: &str) -> Option<bool> {
        items.iter_mut().find_map(|item| match item {
            MenuItem::Action {
                label: now,
                command: found,
                ..
            } if found == command => {
                let changed = now != label;
                label.clone_into(now);
                Some(changed)
            }
            MenuItem::Sub { items, .. } => walk(items, command, label),
            _ => None,
        })
    }
    menus
        .iter_mut()
        .find_map(|menu| walk(&mut menu.items, command, label))
        .unwrap_or(false)
}

/// Puts `items` in the Open Recent submenu of `menus`.
pub fn set_recent(menus: &mut [Menu], items: Vec<MenuItem>) {
    for menu in menus.iter_mut().filter(|menu| menu.title == tr!("file")) {
        for item in &mut menu.items {
            if let MenuItem::Sub {
                label,
                items: inside,
            } = item
                && *label == tr!("open-recent")
            {
                *inside = items;
                return;
            }
        }
    }
}

/// An item for `command`, labeled as the registry labels it.
fn item(command: &str) -> MenuItem {
    let label = registry()
        .label(command)
        .unwrap_or_else(|| command.to_owned());
    MenuItem::action(label, command)
}

/// Why Pick Screen Color is grayed where the system lets no program
/// read the screen; nothing where it works.
fn screen_note() -> String {
    if sue_platform::screen::available() {
        String::new()
    } else {
        tr!("pick-screen-color-unavailable")
    }
}

/// An item for `command` with a label of its own: a recent file, a
/// workspace, or a submenu entry whose title says the rest.
fn named(label: &str, command: &str) -> MenuItem {
    MenuItem::action(label, command)
}

/// What the menus call `command`, if a menu has it.
#[must_use]
pub fn label_of<'m>(menus: &'m [Menu], command: &str) -> Option<&'m str> {
    fn find<'m>(items: &'m [MenuItem], command: &str) -> Option<&'m str> {
        items.iter().find_map(|item| match item {
            MenuItem::Action {
                label,
                command: found,
                ..
            } if found == command => Some(label.as_str()),
            MenuItem::Sub { items, .. } => find(items, command),
            _ => None,
        })
    }
    menus.iter().find_map(|menu| find(&menu.items, command))
}

fn sub(label: &str, items: Vec<MenuItem>) -> MenuItem {
    MenuItem::sub(label, items)
}

const SEP: MenuItem = MenuItem::Separator;

/// The palettes of the Window menu, in Clip Studio Paint's order, one
/// group between each two lines: the command that shows each and the
/// palette it shows. The item reads the palette's own title, so the menu,
/// the palette's title, its tab and its tooltip say the same.
const WINDOW_PALETTES: [&[(&str, Palette)]; 5] = [
    &[
        ("window.command_bar", Palette::CommandBar),
        ("window.quick_access", Palette::QuickAccess),
        ("window.tool", Palette::Tools),
        ("window.sub_tool", Palette::SubTool),
        ("window.tool_property", Palette::ToolProperty),
        ("window.brush_size", Palette::BrushSize),
        ("window.sub_tool_detail", Palette::SubToolDetail),
    ],
    &[
        ("window.color_wheel", Palette::Color),
        ("window.color_slider", Palette::ColorSlider),
        ("window.color_set", Palette::ColorSet),
        ("window.color_history", Palette::ColorHistory),
    ],
    &[
        ("window.layer", Palette::Layer),
        ("window.layer_property", Palette::LayerProperty),
        ("window.cels", Palette::Cels),
        ("window.timeline", Palette::Timeline),
    ],
    &[
        ("window.navigator", Palette::Navigator),
        ("window.sub_view", Palette::SubView),
    ],
    &[
        ("window.history", Palette::History),
        ("window.auto_actions", Palette::AutoAction),
        ("window.info", Palette::Info),
        ("window.item_bank", Palette::ItemBank),
        ("window.material", Palette::Material),
    ],
];

/// Every palette command of the Window menu with the palette it shows.
#[cfg(test)]
fn window_palettes() -> impl Iterator<Item = (&'static str, Palette)> {
    WINDOW_PALETTES
        .iter()
        .flat_map(|group| group.iter().copied())
}

/// Window, Material Folders: one item per kind of material, each showing
/// the Material palette open at that folder.
fn material_folder_items() -> Vec<MenuItem> {
    crate::materials::MaterialKinds::builtin()
        .iter()
        .map(|kind| {
            named(
                &title_case(&crate::localize(&kind.name)),
                &format!("{}{}", crate::commands::FOLDER_PREFIX, kind.id),
            )
        })
        .collect()
}

/// `text` with each word's first letter capital, as menu items read.
fn title_case(text: &str) -> String {
    text.split(' ')
        .map(|word| {
            let mut letters = word.chars();
            letters.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(letters).collect()
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The Window menu's palette items, a line between each two groups.
fn palette_items() -> Vec<MenuItem> {
    let mut items = Vec::new();
    for group in WINDOW_PALETTES {
        items.push(SEP);
        items.extend(
            group
                .iter()
                .map(|(command, palette)| named(&palette.title(), command)),
        );
    }
    items
}

/// The items of Window, Canvas: the commands, then a numbered item for
/// each of the open canvases `names` (Clip Studio Paint's list, the
/// current one checked by its state).
#[must_use]
pub fn canvas_items(names: &[String]) -> Vec<MenuItem> {
    let mut items = vec![
        item("window.new"),
        item("window.cascade"),
        item("window.tile"),
        item("window.float"),
        SEP,
        item("window.next_tab"),
        item("window.prev_tab"),
    ];
    if !names.is_empty() {
        items.push(SEP);
    }
    items.extend(names.iter().enumerate().map(|(index, name)| {
        named(
            &tr!("numbered-canvas", number = index + 1, name = name.as_str()),
            &format!("window.canvas.{index}"),
        )
    }));
    items
}

/// Shows the open canvases `names` in Window, Canvas; `false` when the
/// menu already showed them.
pub fn set_canvases(menus: &mut [Menu], names: &[String]) -> bool {
    let items = canvas_items(names);
    for menu in menus.iter_mut().filter(|menu| menu.title == tr!("window")) {
        for item in &mut menu.items {
            if let MenuItem::Sub {
                label,
                items: inside,
            } = item
                && *label == tr!("canvas")
            {
                if *inside == items {
                    return false;
                }
                *inside = items;
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
#[path = "test_menus.rs"]
mod tests;
