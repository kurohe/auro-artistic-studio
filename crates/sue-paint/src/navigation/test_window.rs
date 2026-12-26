use sue_core::{Document, EntityId, UndoStack};
use sue_rice::RiceSchema;
use sue_wm::icons::Icon;
use sue_wm::{Theme, World};

use super::*;
use crate::commands::registry;

/// Runs `work` with an applet context over an empty world, and hands
/// back the world and the history it ran on.
fn with_context<R>(
    work: impl FnOnce(&mut AppletContext<'_>) -> R,
) -> (R, World, UndoStack<World>) {
    with_rice(RiceSchema::new(), work)
}

/// Runs `work` with an applet context over an empty arena and the
/// settings `rice`, and hands back the world and the history.
fn with_rice<R>(
    rice: RiceSchema,
    work: impl FnOnce(&mut AppletContext<'_>) -> R,
) -> (R, World, UndoStack<World>) {
    let theme = Theme::from_rice(&rice);
    let mut world = World {
        arena: Arena::new(),
        rice,
    };
    let mut history = UndoStack::new();
    let mut typing = sue_wm::Typing::default();
    let mut requests = Vec::new();
    let catalog = sue_wm::Catalog::default();
    let mut textures = sue_platform::NoTextures;
    let mut transport = sue_wm::Transport::default();
    let work_list = sue_wm::WorkList::default();
    let mut transfers = sue_wm::Transfers::default();
    let mut cx = AppletContext {
        world: &mut world,
        history: &mut history,
        sue_history: None,
        typing: &mut typing,
        requests: &mut requests,
        catalog: &catalog,
        theme: &theme,
        textures: &mut textures,
        audio: None,
        transport: &mut transport,
        work: &work_list,
        transfers: &mut transfers,
        view: sue_wm::ShellView {
            form_factor: sue_platform::FormFactor::Desktop,
            profile: sue_rice::HardwareProfile::Balanced,
            now: std::time::Instant::now(),
            dt: 0.0,
            page: None,
            reveal: 1.0,
            interactive: false,
        },
    };
    let out = work(&mut cx);
    (out, world, history)
}

/// Sue Paint with `count` canvases open, the first one current.
fn paint_with(count: usize) -> SuePaint {
    SuePaint {
        docs: (0..count).map(|_| Doc::new(EntityId::new())).collect(),
        active: 0,
        ..SuePaint::default()
    }
}

/// The name a test runs for an entry: a family as its first member.
fn runnable(command: &Command<SuePaint>) -> String {
    if command.is_family() {
        format!("{}0", command.name)
    } else {
        command.name.to_owned()
    }
}

fn checked(paint: &SuePaint, cx: &AppletContext<'_>, name: &str) -> bool {
    registry().state(paint, &Facts::of(cx), name).checked == Some(true)
}

fn enabled(paint: &SuePaint, cx: &AppletContext<'_>, name: &str) -> bool {
    registry().state(paint, &Facts::of(cx), name).enabled
}

#[test]
fn every_entry_has_its_label_icon_and_group() {
    let _english = sue_lang::scope(sue_lang::ENGLISH);
    for command in COMMANDS {
        assert!(command.name.starts_with("window."), "{}", command.name);
        assert_eq!(command.group, "window", "{}", command.name);
        assert!(
            sue_lang::has("paint", command.label),
            "{}: no English label {:?}",
            command.name,
            command.label
        );
        assert!(
            Icon::from_name(command.icon).is_some(),
            "{}: the icon {:?} is not in the set",
            command.name,
            command.icon
        );
        assert!(registry().has(&runnable(command)), "{}", command.name);
    }
    assert_eq!(
        registry().label("window.canvas.0").as_deref(),
        Some("Go to Canvas")
    );
}

#[test]
fn the_default_keys_are_the_ones_the_group_always_had() {
    let keys: Vec<(&str, &str)> = COMMANDS
        .iter()
        .filter(|command| !command.chords.is_empty())
        .map(|command| (command.name, command.chords))
        .collect();
    assert_eq!(
        keys,
        [
            ("window.next_tab", "Ctrl+Tab"),
            ("window.prev_tab", "Ctrl+Shift+Tab"),
            ("window.hide_all", "Tab"),
            ("window.hide_menus", "Shift+Tab"),
        ]
    );
}

#[test]
fn the_lists_and_the_flags_say_the_same() {
    for name in RECORDABLE.iter().chain(&LEAVES_CANVAS) {
        assert!(
            COMMANDS.iter().any(|command| command.name == *name),
            "{name} is listed but not an entry"
        );
    }
    for command in COMMANDS {
        let name = command.name;
        assert_eq!(
            command.flags.has(Flags::RECORDABLE),
            RECORDABLE.contains(&name),
            "{name}"
        );
        assert_eq!(
            command.flags.has(Flags::LEAVES_CANVAS),
            LEAVES_CANVAS.contains(&name),
            "{name}"
        );
        // Only the interface choices are offered in the command palette:
        // the Window menu no longer lists them (the Sue menu does).
        assert_eq!(
            command.flags.has(Flags::PALETTE),
            name.starts_with("window.interface."),
            "{name}"
        );
    }
    let hidden: Vec<&str> = COMMANDS
        .iter()
        .filter(|command| command.flags.has(Flags::HIDDEN))
        .map(|command| command.name)
        .collect();
    assert!(hidden.is_empty(), "{hidden:?}");
}

#[test]
fn no_window_command_changes_a_document() {
    // Every command of the group, those that leave the canvas too,
    // runs on a studio with two canvases; the arena and the undo
    // history stay as they were, so no command needs an undo pair.
    let mut paint = paint_with(2);
    let ((), world, history) = with_context(|cx| {
        for command in COMMANDS {
            let name = runnable(command);
            let entities = cx.world.current().len();
            let revision = cx.world.current().revision();
            let steps = cx.history.len();
            assert!(registry().run(&mut paint, cx, &name), "{name}");
            assert_eq!(cx.world.current().len(), entities, "{name}");
            assert_eq!(cx.world.current().revision(), revision, "{name}");
            assert_eq!(cx.history.len(), steps, "{name}");
            paint.dialog = None;
        }
    });
    assert!(world.arena.is_empty());
    assert!(!history.can_undo());
}

#[test]
fn the_canvases_go_round_and_the_list_picks_one() {
    let mut paint = paint_with(1);
    with_context(|cx| {
        // One canvas: nowhere to go.
        assert!(!enabled(&paint, cx, "window.next_tab"));
        assert!(!enabled(&paint, cx, "window.prev_tab"));
        assert!(checked(&paint, cx, "window.canvas.0"));
        assert!(!enabled(&paint, cx, "window.canvas.1"));
        paint = paint_with(3);
        assert!(enabled(&paint, cx, "window.next_tab"));
        registry().run(&mut paint, cx, "window.prev_tab");
        assert_eq!(paint.active, 2, "back from the first is the last");
        registry().run(&mut paint, cx, "window.next_tab");
        assert_eq!(paint.active, 0, "on from the last is the first");
        registry().run(&mut paint, cx, "window.next_tab");
        assert_eq!(paint.active, 1);
        // The list: the current canvas is checked, a number past the
        // last is grayed and does nothing.
        assert!(checked(&paint, cx, "window.canvas.1"));
        assert!(!checked(&paint, cx, "window.canvas.0"));
        registry().run(&mut paint, cx, "window.canvas.2");
        assert_eq!(paint.active, 2);
        assert!(checked(&paint, cx, "window.canvas.2"));
        registry().run(&mut paint, cx, "window.canvas.7");
        assert!(!enabled(&paint, cx, "window.canvas.7"));
        assert!(!enabled(&paint, cx, "window.canvas.x"));
        assert_eq!(paint.active, 2);
        // New Window: a second view of the current canvas after it,
        // shown as a tab of its own: the canvases are not tiled
        // (Clip Studio Paint's New Window leaves tiling alone).
        let picture = paint.docs[2].picture;
        registry().run(&mut paint, cx, "window.new");
        assert_eq!(paint.docs.len(), 4);
        assert_eq!(paint.active, 3);
        assert_eq!(paint.docs[3].picture, picture);
        assert!(!paint.tiled && !checked(&paint, cx, "window.tile"));
        assert!(!enabled(&paint, cx, "window.cascade"));
        // Tile, then New Window keeps the canvases tiled; Cascade
        // puts them back in tabs.
        registry().run(&mut paint, cx, "window.tile");
        registry().run(&mut paint, cx, "window.new");
        assert_eq!(paint.docs.len(), 5);
        assert!(paint.tiled && checked(&paint, cx, "window.tile"));
        assert!(enabled(&paint, cx, "window.cascade"));
        registry().run(&mut paint, cx, "window.cascade");
        assert!(!paint.tiled && !enabled(&paint, cx, "window.cascade"));
        registry().run(&mut paint, cx, "window.tile");
        assert!(paint.tiled);
    });
    // With no canvas, New Window and the workspaces are grayed.
    let paint = paint_with(0);
    with_context(|cx| {
        for name in [
            "window.new",
            "window.workspace.save",
            "window.hide_menus",
            "window.workspace.use.0",
        ] {
            assert!(!enabled(&paint, cx, name), "{name}");
        }
    });
}

/// Every palette command of the Window menu.
const PALETTE_COMMANDS: [&str; 22] = [
    "window.command_bar",
    "window.quick_access",
    "window.tool",
    "window.sub_tool",
    "window.tool_property",
    "window.brush_grid",
    "window.brush_size",
    "window.color_wheel",
    "window.color_slider",
    "window.color_set",
    "window.color_history",
    "window.layer",
    "window.layer_property",
    "window.cels",
    "window.timeline",
    "window.navigator",
    "window.sub_view",
    "window.history",
    "window.auto_actions",
    "window.info",
    "window.item_bank",
    "window.material",
];

/// How many places `palette` is in: docked, collapsed or floating.
fn places(paint: &SuePaint, palette: Palette) -> usize {
    usize::from(paint.dock.find(palette).is_some())
        + usize::from(paint.dock.iconized.contains(&palette))
        + paint
            .dock
            .floating
            .iter()
            .filter(|(found, _)| *found == palette)
            .count()
}

#[test]
fn each_palette_item_shows_its_own_palette_and_hides_it_for_good() {
    let mut paint = paint_with(1);
    with_context(|cx| {
        for name in PALETTE_COMMANDS {
            let palette = Palette::of_window_command(name).expect(name);
            // Open palettes start checked; the strip's icons and the
            // folded Timeline do not, and their item opens them.
            let before = checked(&paint, cx, name);
            assert_eq!(
                before,
                paint.dock.is_open(palette) && palette != Palette::Timeline
            );
            registry().run(&mut paint, cx, name);
            assert_eq!(checked(&paint, cx, name), !before, "{name}");
            registry().run(&mut paint, cx, name);
            assert_eq!(checked(&paint, cx, name), before, "{name}: and back");
            if !before {
                registry().run(&mut paint, cx, name);
            }
            assert!(checked(&paint, cx, name), "{name}: shown");
            assert!(paint.palette_showing(palette), "{name}");
            assert!(paint.dock.has(palette), "{name}: as itself");
        }
        // No palette shows in two places: each one is in the dock
        // once, and the color palettes are each their own.
        for name in PALETTE_COMMANDS {
            let palette = Palette::of_window_command(name).expect(name);
            assert_eq!(places(&paint, palette), 1, "{name}");
        }
        assert!(checked(&paint, cx, "window.color_slider"));
        assert!(checked(&paint, cx, "window.color_wheel"));
    });
}

#[test]
fn a_palette_closed_for_good_comes_back_where_the_style_has_it() {
    let mut paint = paint_with(1);
    with_context(|cx| {
        // Closed from its own menu or its window's X: gone for good.
        paint.close_palette(Palette::ColorSlider);
        assert!(paint.dock.is_closed(Palette::ColorSlider));
        assert!(!checked(&paint, cx, "window.color_slider"));
        // The Window menu brings it back as a tab of the colors.
        registry().run(&mut paint, cx, "window.color_slider");
        let found = paint.dock.find(Palette::ColorSlider);
        assert!(found.is_some());
        assert_eq!(paint.dock.find(Palette::Color), found);
        // A floating palette closed leaves nothing behind.
        paint.dock.float(Palette::Info, egui::pos2(300.0, 200.0));
        paint.close_palette(Palette::Info);
        assert_eq!(places(&paint, Palette::Info), 0);
        registry().run(&mut paint, cx, "window.info");
        assert!(paint.dock.find(Palette::Info).is_some(), "back in its tabs");
        // Material, an icon in the strip, opens beside the strip.
        registry().run(&mut paint, cx, "window.material");
        assert_eq!(paint.dock.popped, Some(Palette::Material));
        assert!(checked(&paint, cx, "window.material"));
        // The folded Timeline: its item opens the row.
        assert!(!checked(&paint, cx, "window.timeline"));
        registry().run(&mut paint, cx, "window.timeline");
        assert!(!paint.dock.row_folded[1]);
        assert!(checked(&paint, cx, "window.timeline"));
    });
}

#[test]
fn hiding_everything_and_the_default_workspace() {
    let mut paint = paint_with(1);
    paint.dock.float(Palette::Info, egui::pos2(300.0, 200.0));
    paint.panels.navigator = false;
    let before = (paint.panels, paint.dock.clone());
    with_context(|cx| {
        registry().run(&mut paint, cx, "window.hide_all");
        assert!(!paint.any_panel());
        assert!(paint.hidden_all.is_some());
        // Every palette goes, the strip's and the floating ones too;
        // the command bar stays, as in Clip Studio Paint.
        for &palette in <Palette as sue_wm::dock::DockPanel>::all() {
            let showing = paint.palette_showing(palette);
            assert_eq!(showing, palette == Palette::CommandBar, "{palette:?}");
        }
        // Kept as they were, in the layout file too.
        let lines = before.1.to_lines();
        assert_eq!(paint.workspace_now("").lines[..lines.len()], lines[..]);
        // Show All Palettes: exactly as before.
        registry().run(&mut paint, cx, "window.hide_all");
        assert_eq!((paint.panels, paint.dock.clone()), before);
        assert!(paint.hidden_all.is_none());
        // Showing one palette while all are hidden brings the rest too.
        registry().run(&mut paint, cx, "window.hide_all");
        registry().run(&mut paint, cx, "window.layer");
        assert!(paint.hidden_all.is_none());
        assert!(paint.palette_showing(Palette::Info));
        registry().run(&mut paint, cx, "window.hide_menus");
        assert!(paint.menus_hidden);
        // Reset to Default with none chosen: the layout style's own
        // palettes and the menu bar back.
        paint.panels.tool = false;
        registry().run(&mut paint, cx, "window.workspace.reset");
        assert_eq!(paint.panels, Panels::default());
        assert_eq!(paint.dock, crate::dock::scrolling_layout());
        assert!(!paint.menus_hidden);
        // Use Current Workspace as Default (here with no data folder,
        // so kept for this run only), then Reset goes back to it.
        paint.panels.navigator = false;
        registry().run(&mut paint, cx, "window.workspace.default");
        assert!(paint.default_workspace.is_some());
        paint.panels.navigator = true;
        registry().run(&mut paint, cx, "window.workspace.reset");
        assert!(!paint.panels.navigator);
        // The dialogs.
        registry().run(&mut paint, cx, "window.workspace.save");
        assert!(matches!(paint.dialog, Some(Dialog::Workspace(_))));
        registry().run(&mut paint, cx, "window.workspace.manage");
        assert!(matches!(paint.dialog, Some(Dialog::Workspaces)));
    });
}

#[test]
fn workspaces_reload_and_check_the_one_in_use() {
    let mut paint = paint_with(1);
    with_context(|cx| {
        assert!(!enabled(&paint, cx, "window.workspace.reload"));
        paint.panels.navigator = false;
        paint.workspaces = vec![paint.workspace_now("Inking")];
        paint.panels.navigator = true;
        registry().run(&mut paint, cx, "window.workspace.use.0");
        assert!(checked(&paint, cx, "window.workspace.use.0"));
        assert!(!paint.panels.navigator);
        assert!(!enabled(&paint, cx, "window.workspace.use.1"));
        // Moved about, then Reload: as registered.
        paint.panels.navigator = true;
        registry().run(&mut paint, cx, "window.workspace.reload");
        assert!(!paint.panels.navigator);
        // Renamed in Manage Workspaces: nothing left to reload.
        paint.workspaces[0].name = "Inks".to_owned();
        assert!(!enabled(&paint, cx, "window.workspace.reload"));
        paint.workspaces[0].name = "Inking".to_owned();
        assert!(enabled(&paint, cx, "window.workspace.reload"));
    });
}

#[test]
fn the_rotated_niri_layout_is_the_only_selectable_style() {
    let mut paint = paint_with(1);
    with_context(|cx| {
        let old = "window.layout_style.classic";
        let active = "window.layout_style.sue_paint";
        assert!(!enabled(&paint, cx, old));
        assert!(enabled(&paint, cx, active));
        assert!(checked(&paint, cx, active));
        let dock = paint.dock.clone();
        registry().run(&mut paint, cx, old);
        assert_eq!(paint.layout_style, crate::layout_style::SUE_PAINT);
        assert_eq!(paint.dock, dock);
        assert!(cx.requests.is_empty(), "{:?}", cx.requests);
        assert!(!enabled(&paint, cx, "window.layout_style.nothing"));
    });
}

#[test]
fn the_interface_items_check_the_one_in_use() {
    let mut paint = paint_with(1);
    paint.interface = "tablet".to_owned();
    with_context(|cx| {
        for (name, on) in [
            ("window.interface.auto", false),
            ("window.interface.desktop", false),
            ("window.interface.tablet", true),
            ("window.interface.phone", false),
        ] {
            assert_eq!(checked(&paint, cx, name), on, "{name}");
        }
        // Without the setting registered, choosing says it cannot.
        assert!(registry().run(&mut paint, cx, "window.interface.phone"));
        assert!(
            matches!(cx.requests.as_slice(), [sue_wm::ShellRequest::Fail(_)]),
            "{:?}",
            cx.requests
        );
        assert!(cx.world.rice.get_str("display.interface").is_none());
    });
    // With it, the choice is the setting, said on the status line, and
    // one undo step takes it back (rule 7: a setting has its undo).
    let mut rice = RiceSchema::new();
    sue_wm::register_rice(&mut rice).expect("the shell's settings register");
    let ((), mut world, mut history) = with_rice(rice, |cx| {
        assert!(registry().run(&mut paint, cx, "window.interface.phone"));
        assert!(
            matches!(cx.requests.as_slice(), [sue_wm::ShellRequest::Notify(_)]),
            "{:?}",
            cx.requests
        );
    });
    assert_eq!(world.rice.get_str("display.interface"), Some("phone"));
    assert!(history.undo(&mut world).expect("the step undoes"));
    assert_eq!(world.rice.get_str("display.interface"), Some("auto"));
}
