use super::*;
use egui::{Event, Key, Modifiers, Pos2, RawInput};

fn menus() -> Vec<Menu> {
    vec![
        Menu::new(
            "File",
            vec![
                MenuItem::action("New...", "file.new").key("Ctrl+N"),
                MenuItem::Separator,
                MenuItem::sub(
                    "Export",
                    vec![
                        MenuItem::action(".png", "file.export.png"),
                        MenuItem::action(".psd", "file.export.psd"),
                    ],
                ),
            ],
        ),
        Menu::new("Layer", vec![MenuItem::action("Delete", "layer.delete")]),
    ]
}

#[test]
fn items_list_their_commands_keys_and_notes() {
    let menus = menus();
    let commands: Vec<&str> = menus[0].items.iter().flat_map(MenuItem::commands).collect();
    assert_eq!(commands, ["file.new", "file.export.png", "file.export.psd"]);
    assert_eq!(
        menus[0].items[0],
        MenuItem::Action {
            label: "New...".to_owned(),
            command: "file.new".to_owned(),
            shortcut: "Ctrl+N".to_owned(),
            note: String::new(),
        }
    );
    // A note and a key do not undo each other.
    let item = MenuItem::action("Crop", "edit.crop")
        .note("Needs a selection")
        .key("Ctrl+K");
    assert_eq!(
        item,
        MenuItem::Action {
            label: "Crop".to_owned(),
            command: "edit.crop".to_owned(),
            shortcut: "Ctrl+K".to_owned(),
            note: "Needs a selection".to_owned(),
        }
    );
    assert_eq!(item.label(), "Crop");
    // Separators and submenus take no shortcut and no note.
    assert_eq!(MenuItem::Separator.key("Ctrl+X"), MenuItem::Separator);
    assert_eq!(MenuItem::Separator.note("Why"), MenuItem::Separator);
    assert_eq!(MenuItem::Separator.label(), "");
}

#[test]
fn scripted_runs_open_menus_by_title() {
    let menus = menus();
    let mut bar = MenuBar::new();
    assert!(!bar.is_open());
    assert!(bar.open(&menus, "layer"));
    assert!(bar.is_open());
    assert!(!bar.open(&menus, "Story"));
    assert!(bar.is_open(), "a missing title leaves the bar as it was");
    bar.close();
    assert!(!bar.is_open());
}

/// One frame of a bar 800 points wide with `events`.
fn frame(
    ctx: &egui::Context,
    bar: &mut MenuBar,
    menus: &[Menu],
    events: Vec<Event>,
) -> Option<String> {
    let theme = Theme::from_rice(&sue_rice::RiceSchema::new());
    let state = |command: &str| {
        if command == "layer.delete" || command.starts_with("file.") {
            ItemState::on()
        } else {
            ItemState::off()
        }
    };
    let mut picked = None;
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
        events,
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 24.0));
        picked = bar.ui(ui, rect, menus, &state, &theme);
    });
    output.textures_delta.clear();
    picked
}

fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn a_frame_draws_an_open_menu_and_picks_nothing_without_input() {
    let menus = menus();
    let ctx = egui::Context::default();
    let mut bar = MenuBar::new();
    bar.open(&menus, "File");
    assert_eq!(frame(&ctx, &mut bar, &menus, Vec::new()), None);
    assert!(bar.is_open());
}

/// Every text one frame of the bar draws, with `events`.
fn drawn(
    ctx: &egui::Context,
    bar: &mut MenuBar,
    menus: &[Menu],
    events: Vec<Event>,
) -> Vec<String> {
    let theme = Theme::from_rice(&sue_rice::RiceSchema::new());
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
        events,
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 24.0));
        bar.ui(ui, rect, menus, &|_| ItemState::on(), &theme);
    });
    output.textures_delta.clear();
    let mut found = Vec::new();
    for clipped in &output.shapes {
        let mut look = |shape: &egui::Shape| {
            if let egui::Shape::Text(text) = shape {
                found.push(text.galley.text().to_owned());
            }
        };
        match &clipped.shape {
            egui::Shape::Vec(shapes) => shapes.iter().for_each(&mut look),
            shape => look(shape),
        }
    }
    found
}

#[test]
fn the_menu_beside_shows_in_the_frame_the_key_goes_to_it() {
    let menus = menus();
    let ctx = egui::Context::default();
    let mut bar = MenuBar::new();
    // egui keeps a menu hidden for the first frame it ever shows, to
    // learn its size: let each menu show once.
    bar.open(&menus, "Layer");
    drawn(&ctx, &mut bar, &menus, Vec::new());
    bar.open(&menus, "File");
    drawn(&ctx, &mut bar, &menus, Vec::new());
    let texts = drawn(&ctx, &mut bar, &menus, Vec::new());
    assert!(texts.iter().any(|text| text == "New..."), "{texts:?}");
    // No frame without a menu: Right draws Layer at once.
    let texts = drawn(&ctx, &mut bar, &menus, vec![key(Key::ArrowRight)]);
    assert_eq!(bar.open, Some(1));
    assert!(texts.iter().any(|text| text == "Delete"), "{texts:?}");
    assert!(!texts.iter().any(|text| text == "New..."), "{texts:?}");
    let texts = drawn(&ctx, &mut bar, &menus, vec![key(Key::ArrowLeft)]);
    assert!(texts.iter().any(|text| text == "New..."), "{texts:?}");
}

#[test]
fn the_keyboard_walks_the_bar_and_picks() {
    let menus = menus();
    let ctx = egui::Context::default();
    let mut bar = MenuBar::new();
    bar.open(&menus, "File");
    frame(&ctx, &mut bar, &menus, Vec::new());
    // Down lands on the first row, Down again skips the line.
    frame(&ctx, &mut bar, &menus, vec![key(Key::ArrowDown)]);
    assert_eq!(bar.state().cursor(), Some((0, 0)));
    frame(&ctx, &mut bar, &menus, vec![key(Key::ArrowDown)]);
    assert_eq!(bar.state().cursor(), Some((0, 2)));
    // Right opens Export on its first row; Left comes back.
    frame(&ctx, &mut bar, &menus, vec![key(Key::ArrowRight)]);
    assert_eq!(bar.state().path(), [2]);
    assert_eq!(bar.state().cursor(), Some((1, 0)));
    frame(&ctx, &mut bar, &menus, vec![key(Key::ArrowLeft)]);
    assert_eq!(bar.state().path(), [] as [usize; 0]);
    assert_eq!(bar.state().cursor(), Some((0, 2)));
    // Left on the top level goes to the menu before, wrapping to Layer.
    frame(&ctx, &mut bar, &menus, vec![key(Key::ArrowLeft)]);
    assert_eq!(bar.open, Some(1));
    assert_eq!(bar.state().cursor(), Some((0, 0)));
    // Enter picks Delete and closes the bar.
    let picked = frame(&ctx, &mut bar, &menus, vec![key(Key::Enter)]);
    assert_eq!(picked.as_deref(), Some("layer.delete"));
    assert!(!bar.is_open());
}

#[test]
fn a_pointer_resting_on_a_title_leaves_the_keyboard_free() {
    let menus = menus();
    let ctx = egui::Context::default();
    let mut bar = MenuBar::new();
    bar.open(&menus, "File");
    // The pointer comes to rest on File's title.
    frame(
        &ctx,
        &mut bar,
        &menus,
        vec![Event::PointerMoved(pos2(10.0, 12.0))],
    );
    frame(&ctx, &mut bar, &menus, Vec::new());
    assert_eq!(bar.open, Some(0));
    frame(&ctx, &mut bar, &menus, vec![key(Key::ArrowRight)]);
    frame(&ctx, &mut bar, &menus, Vec::new());
    frame(&ctx, &mut bar, &menus, Vec::new());
    assert_eq!(bar.open, Some(1), "Right went to Layer, and it stays");
    // A pointer that moves over File's title shows File again.
    frame(
        &ctx,
        &mut bar,
        &menus,
        vec![Event::PointerMoved(pos2(12.0, 12.0))],
    );
    assert_eq!(bar.open, Some(0));
}

#[test]
fn escape_closes_the_bar() {
    let menus = menus();
    let ctx = egui::Context::default();
    let mut bar = MenuBar::new();
    bar.open(&menus, "Layer");
    frame(&ctx, &mut bar, &menus, Vec::new());
    assert_eq!(frame(&ctx, &mut bar, &menus, vec![key(Key::Escape)]), None);
    assert!(!bar.is_open());
}

fn labels(items: &[MenuItem]) -> Vec<&str> {
    items
        .iter()
        .map(|item| match item {
            MenuItem::Separator => "-",
            other => other.label(),
        })
        .collect()
}

#[test]
fn the_skeleton_has_the_standard_menus_in_one_order() {
    let _english = sue_lang::scope(sue_lang::ENGLISH);
    let menus = Skeleton::new("Auro Artistic Studio Writer").build();
    let titles: Vec<&str> = menus.iter().map(|menu| menu.title.as_str()).collect();
    // View and Window are empty, so they are not shown.
    assert_eq!(titles, ["File", "Edit", "Help"]);
    assert_eq!(
        labels(&menus[0].items),
        [
            "New...",
            "Open...",
            "Open Recent",
            "-",
            "Close",
            "Save",
            "Save As...",
            "-",
            "Export...",
            "-",
            "Print...",
            "-",
            "Settings...",
            "-",
            "Back to the Hub",
            "Quit Auro Artistic Studio",
        ]
    );
    assert_eq!(
        labels(&menus[1].items),
        [
            "Undo",
            "Redo",
            "-",
            "Cut",
            "Copy",
            "Paste",
            "-",
            "Select All"
        ]
    );
    assert_eq!(
        labels(&menus[2].items),
        [
            "Auro Artistic Studio Writer Guide",
            "Keyboard Shortcuts",
            "-",
            "Check for Updates",
            "-",
            "About Auro Artistic Studio Writer",
        ]
    );
    // Every standard item runs its slot's command.
    let commands: Vec<&str> = menus
        .iter()
        .flat_map(|menu| menu.items.iter().flat_map(MenuItem::commands))
        .collect();
    let slots: Vec<&str> = Slot::ALL.iter().filter_map(|slot| slot.command()).collect();
    assert_eq!(commands, slots);
    // No key is made up: keys come from the studio's registry.
    assert!(menus.iter().all(|menu| menu.items.iter().all(|item| {
        !matches!(item, MenuItem::Action { shortcut, .. } if !shortcut.is_empty())
    })));
}

#[test]
fn a_studio_fills_the_skeleton() {
    let _english = sue_lang::scope(sue_lang::ENGLISH);
    let menus = Skeleton::new("Auro Artistic Studio Paint")
        .after(
            Slot::New,
            vec![MenuItem::action("New from Clipboard", "file.new_clipboard")],
        )
        .recent(vec![MenuItem::action("Cat.auro", "file.recent.open.0")])
        .set(
            Slot::Export,
            MenuItem::sub("Export", vec![MenuItem::action(".png", "file.export.png")]),
        )
        .without(Slot::Print)
        .after(
            Slot::Print,
            vec![MenuItem::action("Print Settings", "file.print_settings")],
        )
        .edit(vec![MenuItem::action("Clear", "edit.clear")])
        .view(vec![MenuItem::action("Zoom In", "view.zoom_in")])
        .menu(Menu::new(
            "Layer",
            vec![MenuItem::action("Delete", "layer.delete")],
        ))
        .menu(Menu::new("Empty", vec![MenuItem::Separator]))
        .window(vec![MenuItem::action("Layer", "window.layer")])
        .build();
    let titles: Vec<&str> = menus.iter().map(|menu| menu.title.as_str()).collect();
    assert_eq!(titles, ["File", "Edit", "View", "Layer", "Window", "Help"]);
    assert_eq!(
        labels(&menus[0].items)[..9],
        [
            "New...",
            "New from Clipboard",
            "Open...",
            "Open Recent",
            "-",
            "Close",
            "Save",
            "Save As...",
            "-",
        ]
    );
    assert!(matches!(&menus[0].items[3], MenuItem::Sub { items, .. } if items.len() == 1));
    assert!(matches!(&menus[0].items[9], MenuItem::Sub { label, .. } if label == "Export"));
    // Print is gone; what was put after it stays.
    assert_eq!(
        labels(&menus[0].items)[10..13],
        ["-", "Print Settings", "-"]
    );
    assert_eq!(labels(&menus[1].items).last(), Some(&"Clear"));
    assert_eq!(labels(&menus[1].items)[menus[1].items.len() - 2], "-");
}

#[test]
fn lines_never_stand_at_an_end_or_two_in_a_row() {
    let mut items = vec![
        MenuItem::Separator,
        MenuItem::action("A", "a"),
        MenuItem::Separator,
        MenuItem::Separator,
        MenuItem::sub(
            "B",
            vec![
                MenuItem::Separator,
                MenuItem::action("C", "c"),
                MenuItem::Separator,
            ],
        ),
        MenuItem::Separator,
    ];
    tidy(&mut items);
    assert_eq!(
        items,
        vec![
            MenuItem::action("A", "a"),
            MenuItem::Separator,
            MenuItem::sub("B", vec![MenuItem::action("C", "c")]),
        ]
    );
}

#[test]
fn phones_and_tablets_show_no_quit_desktops_do() {
    let mut menus = menus();
    menus[0].items.push(MenuItem::Separator);
    menus[0]
        .items
        .push(MenuItem::action("Quit Auro Artistic Studio", QUIT).key("Ctrl+Q"));
    let shown = |touch: bool| {
        let ctx = egui::Context::default();
        crate::widgets::set_touch(&ctx, touch);
        let mut bar = MenuBar::new();
        bar.open(&menus, "File");
        drawn(&ctx, &mut bar, &menus, Vec::new());
        drawn(&ctx, &mut bar, &menus, Vec::new())
    };
    let desktop = shown(false);
    assert!(desktop.iter().any(|text| text == "Quit Auro Artistic Studio"), "{desktop:?}");
    let touch = shown(true);
    assert!(touch.iter().any(|text| text == "New..."), "{touch:?}");
    assert!(!touch.iter().any(|text| text == "Quit Auro Artistic Studio"), "{touch:?}");
    // The line before Quit goes with it.
    let file = without_quit(&menus[0].items);
    assert!(!matches!(file.last(), Some(MenuItem::Separator)));
    assert_eq!(file.len(), 3);
}

#[test]
fn the_notes_read_from_the_language_database() {
    let _english = sue_lang::scope(sue_lang::ENGLISH);
    assert_eq!(note_coming_later(), "Coming later");
    assert_eq!(note_needs_selection(), "Needs a selection");
}
