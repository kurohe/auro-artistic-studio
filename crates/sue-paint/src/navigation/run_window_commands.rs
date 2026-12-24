//! The Window menu's commands: canvases, workspaces, the interface and
//! the palettes.
//!
//! Each command is one entry of [`COMMANDS`] with its own `run` and
//! `state`, its label, its default keys, its icon and its flags. No
//! Window command changes a document: they show and hide palettes, move
//! between canvases and keep workspaces, so none has a document undo
//! step. The interface choices change the setting `display.interface`,
//! which Sue's own history takes back like any other setting.

use sue_wm::{AppletContext, Call, Command, Facts, Flags, ItemState};

use super::{doc_open, flag, when};
use crate::dialogs::Dialog;
use crate::dock::Palette;
use crate::studio::{Doc, Panels, SuePaint};

/// The commands of this group that Auto Actions may record: none. They
/// change how the studio looks, not the picture, so a recorded action
/// that replays them would only move palettes about (no `window.`
/// command was ever recorded).
pub(super) const RECORDABLE: [&str; 0] = [];

/// The commands of this group that go outside the canvas, so a test that
/// runs every command on a canvas skips them: New Window opens a second
/// view of the canvas, Canvas in Its Own Window moves the canvas out of
/// the column, and each interface choice changes the setting
/// `display.interface`, which lays the whole studio out anew.
pub(super) const LEAVES_CANVAS: [&str; 8] = [
    "window.hub_welcome",
    "window.hub_jump_back_in",
    "window.new",
    "window.float",
    "window.interface.auto",
    "window.interface.desktop",
    "window.interface.tablet",
    "window.interface.phone",
];

/// `true` when `a` and `b` are the same text; usable in a `const`.
const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut at = 0;
    while at < a.len() {
        if a[at] != b[at] {
            return false;
        }
        at += 1;
    }
    true
}

/// `true` when `list` holds `name`; usable in a `const`.
const fn listed(list: &[&str], name: &str) -> bool {
    let mut at = 0;
    while at < list.len() {
        if same(list[at], name) {
            return true;
        }
        at += 1;
    }
    false
}

/// The flags `name` takes from [`RECORDABLE`] and [`LEAVES_CANVAS`], so
/// the lists and the table can never say different things.
const fn flags_of(name: &str) -> Flags {
    let mut flags = Flags::NONE;
    if listed(&RECORDABLE, name) {
        flags = flags.with(Flags::RECORDABLE);
    }
    if listed(&LEAVES_CANVAS, name) {
        flags = flags.with(Flags::LEAVES_CANVAS);
    }
    flags
}

/// A command of this group: its name, label key, icon, `run` and `state`.
const fn c(
    name: &'static str,
    label: &'static str,
    icon: &'static str,
    run: fn(&mut SuePaint, &mut AppletContext<'_>, Call<'_>),
    state: fn(&SuePaint, &Facts<'_>, Call<'_>) -> ItemState,
) -> Command<SuePaint> {
    Command::new(name, label, "window", run)
        .icon(icon)
        .state(state)
        .with(flags_of(name))
}

/// A family of this group: every name that goes on from `prefix`.
const fn family(
    prefix: &'static str,
    label: &'static str,
    icon: &'static str,
    run: fn(&mut SuePaint, &mut AppletContext<'_>, Call<'_>),
    state: fn(&SuePaint, &Facts<'_>, Call<'_>) -> ItemState,
) -> Command<SuePaint> {
    Command::family(prefix, label, "window", run)
        .icon(icon)
        .state(state)
        .with(flags_of(prefix))
}

// Canvases.

/// Next Canvas: the canvas after the current one, round to the first.
fn next_tab(paint: &mut SuePaint, _: &mut AppletContext<'_>, _: Call<'_>) {
    let count = paint.docs.len().max(1);
    paint.active = (paint.active + 1) % count;
}

/// Previous Canvas: the canvas before the current one, round to the last.
fn prev_tab(paint: &mut SuePaint, _: &mut AppletContext<'_>, _: Call<'_>) {
    let count = paint.docs.len().max(1);
    paint.active = (paint.active + count - 1) % count;
}

/// Next and Previous Canvas work while there is another canvas to go to.
fn more_than_one(paint: &SuePaint, _: &Facts<'_>, _: Call<'_>) -> ItemState {
    when(paint.docs.len() > 1)
}

/// The open canvas a member of `window.canvas.` names, counted from 0.
fn canvas_index(paint: &SuePaint, call: Call<'_>) -> Option<usize> {
    call.arg
        .parse::<usize>()
        .ok()
        .filter(|&index| index < paint.docs.len())
}

/// One canvas of the Window, Canvas list: it becomes the current one.
fn canvas(paint: &mut SuePaint, _: &mut AppletContext<'_>, call: Call<'_>) {
    if let Some(index) = canvas_index(paint, call) {
        paint.active = index;
    }
}

/// A canvas of the list is checked while it is the current one, and
/// grayed when no canvas has that number.
fn canvas_state(paint: &SuePaint, _: &Facts<'_>, call: Call<'_>) -> ItemState {
    match canvas_index(paint, call) {
        Some(index) => flag(index == paint.active),
        None => ItemState::off(),
    }
}

/// New Window: a second view of the current canvas, in a window of its
/// own on the Hub; the canvases stay in tabs or tiled as they were.
fn new_window(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if let Some(doc) = paint.doc() {
        let mut view = Doc::new(doc.picture);
        view.view = doc.view;
        view.layer = doc.layer;
        view.frame = doc.frame;
        view.track = doc.track;
        paint.docs.insert(paint.active + 1, view);
        paint.active += 1;
        paint.float_canvas(paint.active, cx);
    }
}

/// Canvas in Its Own Window: the current canvas moves into a window of
/// its own, which can go to another screen; run again (or in that
/// window), it comes back into the tabs.
fn float(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.toggle_canvas_window(cx);
}

/// Checked while the current canvas is in a window of its own.
fn float_state(paint: &SuePaint, _: &Facts<'_>, _: Call<'_>) -> ItemState {
    match paint.doc() {
        Some(doc) => flag(doc.window.is_some()),
        None => ItemState::off(),
    }
}

/// Cascade: one canvas at a time, in tabs.
fn cascade(paint: &mut SuePaint, _: &mut AppletContext<'_>, _: Call<'_>) {
    paint.tiled = false;
}

/// Cascade works while the canvases are tiled.
fn cascade_state(paint: &SuePaint, _: &Facts<'_>, _: Call<'_>) -> ItemState {
    when(paint.tiled)
}

/// Tile: every canvas side by side.
fn tile(paint: &mut SuePaint, _: &mut AppletContext<'_>, _: Call<'_>) {
    paint.tiled = true;
}

/// Tile is checked while the canvases are tiled.
fn tile_state(paint: &SuePaint, _: &Facts<'_>, _: Call<'_>) -> ItemState {
    flag(paint.tiled)
}

// Workspaces.

/// Register Workspace...: asks for a name for the palettes as they are.
fn workspace_save(paint: &mut SuePaint, _: &mut AppletContext<'_>, _: Call<'_>) {
    paint.dialog = Some(Dialog::Workspace(tr!(
        "workspace-2",
        value = paint.workspaces.len() + 1
    )));
}

/// Manage Workspaces...: the list of registered workspaces.
fn workspace_manage(paint: &mut SuePaint, _: &mut AppletContext<'_>, _: Call<'_>) {
    paint.dialog = Some(Dialog::Workspaces);
}

/// Use Current Workspace as Default.
fn workspace_default(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.set_default_workspace(cx);
}

/// Reset to Default: the workspace people chose as the default (Use
/// Current Workspace as Default), or Sue Paint's own when there is none
/// or the palettes already are as it says.
fn workspace_reset(paint: &mut SuePaint, _: &mut AppletContext<'_>, _: Call<'_>) {
    let saved = paint
        .default_workspace
        .clone()
        .filter(|space| space.lines != paint.workspace_now("").lines);
    paint.hidden_all = None;
    paint.current_workspace = None;
    if let Some(space) = saved {
        paint.apply_layout(&space.lines);
    } else {
        // The layout style's own arrangement.
        paint.dock = paint.style_layout();
        paint.panels = Panels::default();
        paint.menus_hidden = false;
    }
}

/// One registered workspace of Window, Workspace: its palettes come back.
fn workspace_use(paint: &mut SuePaint, cx: &mut AppletContext<'_>, call: Call<'_>) {
    if let Ok(index) = call.arg.parse::<usize>() {
        paint.pick_workspace(index, cx);
    }
}

/// A registered workspace is checked while it is the one in use, and
/// grayed when no workspace has that number.
fn workspace_use_state(paint: &SuePaint, _: &Facts<'_>, call: Call<'_>) -> ItemState {
    match call
        .arg
        .parse::<usize>()
        .ok()
        .and_then(|index| paint.workspaces.get(index))
    {
        Some(space) => flag(paint.current_workspace.as_deref() == Some(space.name.as_str())),
        None => ItemState::off(),
    }
}

/// Reload: the workspace in use, as it was registered.
fn workspace_reload(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.reload_workspace(cx);
}

/// Reload works while a registered workspace is in use (not one renamed
/// or deleted in Manage Workspaces since).
fn workspace_reload_state(paint: &SuePaint, _: &Facts<'_>, _: Call<'_>) -> ItemState {
    when(
        paint
            .current_workspace
            .as_ref()
            .is_some_and(|name| paint.workspaces.iter().any(|space| space.name == *name)),
    )
}

// Layout styles.

/// A style of Window, Layout Style: the setting `sue_paint.layout_style`,
/// which Sue's own history takes back like any other setting. A style
/// that is not built yet is never chosen.
fn layout_style(paint: &mut SuePaint, cx: &mut AppletContext<'_>, call: Call<'_>) {
    let Some(style) = crate::layout_style::by_id(call.arg).filter(|style| style.available) else {
        return;
    };
    if style.id == paint.layout_style {
        return;
    }
    match cx.edit_rice(sue_rice::SetRiceValue::new(
        crate::layout_style::KEY,
        sue_rice::RiceValue::Text(style.id.to_owned()),
    )) {
        Ok(_) => paint.follow_layout_style(cx),
        Err(error) => cx.fail(tr!("cannot-change-the-layout-style", error = error)),
    }
}

/// The style in use is checked; one not built yet is grayed out.
fn layout_style_state(paint: &SuePaint, _: &Facts<'_>, call: Call<'_>) -> ItemState {
    match crate::layout_style::by_id(call.arg) {
        Some(style) if style.available => flag(style.id == paint.layout_style),
        _ => ItemState::off(),
    }
}

// The interface.

/// The interface a `window.interface.` command chooses: `auto`,
/// `desktop`, `tablet` or `phone`.
fn chosen_interface(call: Call<'_>) -> &'static str {
    match call.name {
        "window.interface.desktop" => "desktop",
        "window.interface.tablet" => "tablet",
        "window.interface.phone" => "phone",
        _ => "auto",
    }
}

/// Automatic, Desktop, Tablet or Phone: the setting `display.interface`.
fn interface(_: &mut SuePaint, cx: &mut AppletContext<'_>, call: Call<'_>) {
    let chosen = chosen_interface(call).to_owned();
    match cx.edit_rice(sue_rice::SetRiceValue::new(
        "display.interface",
        sue_rice::RiceValue::Text(chosen),
    )) {
        Ok(_) => cx.notify(tr!("the-interface-changes-now")),
        Err(error) => cx.fail(tr!("cannot-change-the-interface", error = error)),
    }
}

/// The interface in use is checked.
fn interface_state(paint: &SuePaint, _: &Facts<'_>, call: Call<'_>) -> ItemState {
    flag(paint.interface == chosen_interface(call))
}

// Showing and hiding.

/// Hide All Palettes: every palette goes, docked, floating, in a window
/// or in the strip (the command bar stays, as in Clip Studio Paint);
/// while they are hidden the item reads Show All Palettes and puts every
/// palette back exactly as it was.
fn hide_all(paint: &mut SuePaint, _: &mut AppletContext<'_>, _: Call<'_>) {
    paint.toggle_hide_all();
}

/// Hide All Palettes always works; its label says which way it goes.
fn hide_all_state(_: &SuePaint, _: &Facts<'_>, _: Call<'_>) -> ItemState {
    ItemState::on()
}

/// The rice key that keeps where the Hub's panels are, and whether they
/// show (the shell's `display.hub_layout`).
const HUB_LAYOUT_KEY: &str = "display.hub_layout";

/// The Hub panel a Window item of the Hub shows or hides.
fn hub_panel_of(name: &str) -> &'static str {
    if name == "window.hub_welcome" {
        "hub-welcome"
    } else {
        "hub-jump-back-in"
    }
}

/// Window, Welcome and Jump Back In: shows the Hub's panel, or hides it
/// while it shows. The shell owns the Hub, so it is asked to.
fn hub_panel(_: &mut SuePaint, cx: &mut AppletContext<'_>, call: Call<'_>) {
    cx.request(sue_wm::ShellRequest::Command(format!(
        "hub-panel:{}",
        hub_panel_of(call.name)
    )));
}

/// The Hub panel's item is checked while the panel shows: the saved Hub
/// layout does not list it as closed.
fn hub_panel_state(_: &SuePaint, facts: &Facts<'_>, call: Call<'_>) -> ItemState {
    let closed = format!("close {}", hub_panel_of(call.name));
    let layout = facts.rice.get_str(HUB_LAYOUT_KEY).unwrap_or("");
    flag(!layout.lines().any(|line| line.trim() == closed))
}

/// Hide Menu Bar.
fn hide_menus(paint: &mut SuePaint, _: &mut AppletContext<'_>, _: Call<'_>) {
    paint.menus_hidden = !paint.menus_hidden;
}

// The palettes. Every palette is one of its own: its item shows it (at
// the front of its tabs, or open beside the strip) or, while it shows,
// hides it for good, as its Close does.

/// The palette a palette item of the Window menu shows.
fn palette_of(call: Call<'_>) -> Option<Palette> {
    Palette::of_window_command(call.name)
}

/// A palette's item: shows the palette, or hides it while it shows.
fn palette(paint: &mut SuePaint, _: &mut AppletContext<'_>, call: Call<'_>) {
    if let Some(palette) = palette_of(call) {
        paint.toggle_palette(palette);
    }
}

/// A palette's item is checked while the palette shows.
fn palette_state(paint: &SuePaint, _: &Facts<'_>, call: Call<'_>) -> ItemState {
    flag(palette_of(call).is_some_and(|palette| paint.palette_showing(palette)))
}

pub(super) const COMMANDS: &[Command<SuePaint>] = &[
    c(
        "window.next_tab",
        "next-canvas",
        "chevron-right",
        next_tab,
        more_than_one,
    )
    .keys("Ctrl+Tab"),
    c(
        "window.prev_tab",
        "previous-canvas",
        "chevron-left",
        prev_tab,
        more_than_one,
    )
    .keys("Ctrl+Shift+Tab"),
    c(
        "window.new",
        "new-window",
        "duplicate",
        new_window,
        doc_open,
    ),
    c(
        "window.cascade",
        "cascade",
        "window-restore",
        cascade,
        cascade_state,
    ),
    c("window.tile", "tile", "view-grid", tile, tile_state),
    c(
        "window.workspace.save",
        "register-workspace-ellipsis",
        "save",
        workspace_save,
        doc_open,
    ),
    c(
        "window.workspace.manage",
        "manage-workspaces-ellipsis",
        "settings",
        workspace_manage,
        doc_open,
    ),
    c(
        "window.workspace.default",
        "use-current-workspace-as-default",
        "check",
        workspace_default,
        doc_open,
    ),
    c(
        "window.workspace.reset",
        "reset-workspace-to-default",
        "reset",
        workspace_reset,
        doc_open,
    ),
    c(
        "window.interface.auto",
        "automatic-follows-the-device",
        "layout-style",
        interface,
        interface_state,
    )
    .with(Flags::PALETTE),
    c(
        "window.interface.desktop",
        "desktop",
        "layout-style",
        interface,
        interface_state,
    )
    .with(Flags::PALETTE),
    c(
        "window.interface.tablet",
        "tablet",
        "layout-style",
        interface,
        interface_state,
    )
    .with(Flags::PALETTE),
    c(
        "window.interface.phone",
        "phone",
        "layout-style",
        interface,
        interface_state,
    )
    .with(Flags::PALETTE),
    c(
        "window.hide_all",
        "hide-all-palettes",
        "eye-off",
        hide_all,
        hide_all_state,
    )
    .keys("Tab"),
    c(
        "window.hide_menus",
        "hide-menu-bar",
        "menu",
        hide_menus,
        doc_open,
    )
    .keys("Shift+Tab"),
    c(
        "window.hub_welcome",
        "hub-welcome-panel",
        "home",
        hub_panel,
        hub_panel_state,
    ),
    c(
        "window.hub_jump_back_in",
        "hub-jump-back-in-panel",
        "recent",
        hub_panel,
        hub_panel_state,
    ),
    c(
        "window.command_bar",
        "command-bar",
        "palette-command-bar",
        palette,
        palette_state,
    ),
    c(
        "window.tool",
        "tool",
        "palette-tools",
        palette,
        palette_state,
    ),
    c(
        "window.sub_tool",
        "tool-group",
        "palette-sub-tools",
        palette,
        palette_state,
    ),
    c(
        "window.tool_property",
        "tool-settings",
        "palette-tool-property",
        palette,
        palette_state,
    ),
    c(
        "window.brush_size",
        "tool-sliders",
        "palette-brush-size",
        palette,
        palette_state,
    ),
    c(
        "window.brush_grid",
        "brush-size",
        "palette-brush-grid",
        palette,
        palette_state,
    ),
    c(
        "window.color_wheel",
        "color-wheel",
        "palette-color-wheel",
        palette,
        palette_state,
    ),
    c(
        "window.color_slider",
        "color-slider",
        "palette-color-sliders",
        palette,
        palette_state,
    ),
    c(
        "window.color_set",
        "color-set",
        "palette-color-set",
        palette,
        palette_state,
    ),
    c(
        "window.color_history",
        "color-history",
        "palette-color-history",
        palette,
        palette_state,
    ),
    c(
        "window.navigator",
        "navigator",
        "palette-navigator",
        palette,
        palette_state,
    ),
    c(
        "window.sub_view",
        "sub-view",
        "palette-sub-view",
        palette,
        palette_state,
    ),
    c("window.layer", "layer-2", "layers", palette, palette_state),
    c(
        "window.layer_property",
        "layer-properties",
        "layer-property",
        palette,
        palette_state,
    ),
    c(
        "window.history",
        "history",
        "palette-history",
        palette,
        palette_state,
    ),
    c(
        "window.timeline",
        "timeline",
        "palette-timeline",
        palette,
        palette_state,
    ),
    c(
        "window.cels",
        "animation-cels",
        "palette-cels",
        palette,
        palette_state,
    ),
    c(
        "window.material",
        "material",
        "palette-materials",
        palette,
        palette_state,
    ),
    c(
        "window.auto_actions",
        "auto-action-palette",
        "palette-auto-action",
        palette,
        palette_state,
    ),
    c(
        "window.item_bank",
        "item-bank",
        "palette-item-bank",
        palette,
        palette_state,
    ),
    c(
        "window.info",
        "information",
        "palette-info",
        palette,
        palette_state,
    ),
    family(
        "window.workspace.use.",
        "workspace",
        "layout-style",
        workspace_use,
        workspace_use_state,
    ),
    c(
        "window.workspace.reload",
        "reload-workspace-plain",
        "reset",
        workspace_reload,
        workspace_reload_state,
    ),
    family(
        crate::layout_style::COMMAND_PREFIX,
        "layout-style",
        "layout-style",
        layout_style,
        layout_style_state,
    ),
    // The numbered list of open canvases under Window, Canvas, as Clip
    // Studio Paint has it (gap CC-6): `window.canvas.0` is the first.
    family(
        "window.canvas.",
        "go-to-canvas",
        "picture",
        canvas,
        canvas_state,
    ),
    c(
        "window.float",
        "canvas-in-its-own-window",
        "external",
        float,
        float_state,
    ),
    // Quick Access (gaps WS-2, FG-38): its palette, then its sets and its
    // settings, from its palette menu and its own button.
    c(
        "window.quick_access",
        "quick-access",
        "star",
        palette,
        palette_state,
    ),
    c(
        "window.quick_access.new_set",
        "new-set",
        "plus",
        crate::bar_items::new_quick_set,
        doc_any,
    ),
    c(
        "window.quick_access.delete_set",
        "delete-set",
        "delete",
        crate::bar_items::delete_quick_set,
        crate::bar_items::delete_quick_set_state,
    ),
    c(
        "window.quick_access.settings",
        "quick-access-settings-ellipsis",
        "settings",
        crate::bar_items::quick_access_settings,
        doc_any,
    ),
    c(
        "window.sub_tool_detail",
        "sub-tool-detail",
        "wrench",
        palette,
        palette_state,
    ),
];

/// A command that works with or without a canvas.
fn doc_any(_: &SuePaint, _: &Facts<'_>, _: Call<'_>) -> ItemState {
    ItemState::on()
}

#[cfg(test)]
#[path = "test_window.rs"]
mod tests;
