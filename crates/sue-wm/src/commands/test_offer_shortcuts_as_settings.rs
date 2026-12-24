use super::*;

#[test]
fn studio_shortcuts_are_settings_with_any_number_of_chords() {
    let table = vec![
        Shortcut::new("file.save_as", "Save As...", "Ctrl+Shift+S or Ctrl+Alt+S"),
        Shortcut::new("view.zoom_in", "Zoom In", "Ctrl+="),
    ];
    assert_eq!(
        setting("sue_paint_keys", "file.save_as"),
        "sue_paint_keys.file_save_as"
    );
    let mut rice = RiceSchema::new();
    rice.register_all(&declarations("demo_keys", &table))
        .unwrap();
    assert_eq!(chords(&rice, "demo_keys", &table[0]).chords().len(), 2);
    // Rebinding changes what runs it.
    rice.set(
        "demo_keys.view_zoom_in",
        sue_rice::RiceValue::Keybind("Ctrl+Plus or F9".parse().unwrap()),
    )
    .unwrap();
    let mut input = InputState::default();
    input.events.push(egui::Event::Key {
        key: egui::Key::F9,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    assert_eq!(
        take(&mut input, &rice, "demo_keys", &table),
        vec!["view.zoom_in"]
    );
}

#[test]
fn defaults_group_by_command_and_read_as_plain_text() {
    use egui::{Key, Modifiers};
    let grouped = super::table(
        [
            (
                Modifiers::COMMAND | Modifiers::SHIFT,
                Key::S,
                "file.save_as",
            ),
            (Modifiers::COMMAND, Key::Minus, "view.zoom_out"),
            (Modifiers::ALT | Modifiers::SHIFT, Key::S, "file.save_as"),
        ],
        str::to_uppercase,
    );
    assert_eq!(grouped.len(), 2);
    assert_eq!(grouped[0].chords.to_string(), "Ctrl+Shift+S or Alt+Shift+S");
    assert_eq!(grouped[0].label, "FILE.SAVE_AS");
    assert_eq!(grouped[1].chords.to_string(), "Ctrl+-");
}

#[test]
fn menus_and_kept_chords_follow_the_settings() {
    let table = vec![Shortcut::new(
        "file.save_as",
        "Save As",
        "Ctrl+Shift+S or F12",
    )];
    let mut rice = RiceSchema::new();
    rice.register_all(&declarations("demo_keys", &table))
        .unwrap();
    let mut menus = vec![Menu::new(
        "File",
        vec![MenuItem::action("Save As...", "file.save_as").key("Ctrl+Alt+S")],
    )];
    let mut bound = Bound::default();
    assert_eq!(
        bound.chords(&table).len(),
        2,
        "the defaults before a refresh"
    );
    bound.refresh(&mut menus, &rice, "demo_keys", &table);
    let shown = |menus: &[Menu]| match &menus[0].items[0] {
        MenuItem::Action { shortcut, .. } => shortcut.clone(),
        _ => String::new(),
    };
    assert_eq!(shown(&menus), "Ctrl+Shift+S");
    rice.set(
        "demo_keys.file_save_as",
        sue_rice::RiceValue::Keybind("F9".parse().unwrap()),
    )
    .unwrap();
    bound.refresh(&mut menus, &rice, "demo_keys", &table);
    assert_eq!(shown(&menus), "F9");
    assert_eq!(bound.chords(&table), vec!["F9".parse::<Keybind>().unwrap()]);
    assert_eq!(rows(&rice, "demo_keys", &table)[0].1, "F9");
}

fn press(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

fn binds(text: &str) -> Keybinds {
    text.parse().unwrap()
}

/// A studio's table as a registry makes it: a row for every command,
/// most of them without a default chord.
fn every_command() -> Vec<Shortcut> {
    vec![
        Shortcut::new("file.save_as", "Save As", "Ctrl+Shift+S"),
        Shortcut::new("layer.merge_down", "Merge Down", ""),
        Shortcut::new("view.grid", "Grid", ""),
        Shortcut::new("view.zoom_in", "Zoom In", "Ctrl+="),
        Shortcut::new("anim.next_frame", "Next Frame", ""),
    ]
}

#[test]
fn sparse_keys_read_and_write_as_one_text() {
    let text =
        "layer.merge_down=Ctrl+E view.grid=F7 or Ctrl+= or Shift+, anim.next=. tool.x=Ctrl++";
    let keys = SparseKeys::parse(text);
    assert_eq!(keys.len(), 4);
    assert_eq!(keys.get("layer.merge_down"), Some(&binds("Ctrl+E")));
    assert_eq!(
        keys.get("view.grid"),
        Some(&binds("F7 or Ctrl+= or Shift+,"))
    );
    assert_eq!(keys.get("anim.next"), Some(&binds(".")));
    assert_eq!(keys.get("tool.x"), Some(&binds("Ctrl++")));
    assert_eq!(keys.get("view.ruler"), None);
    assert_eq!(keys.to_string(), text);
    assert_eq!(SparseKeys::parse(&keys.to_string()), keys);
    // Keys that are a character people use to part things.
    for chord in [
        "=",
        "Ctrl+;",
        "Alt+#",
        "Shift+Space",
        "Ctrl+-",
        "+",
        "Ctrl+\\",
        "'",
    ] {
        let mut keys = SparseKeys::default();
        keys.set("a.b", binds(chord));
        keys.set("c.d", binds("F2"));
        let back = SparseKeys::parse(&keys.to_string());
        assert_eq!(back, keys, "{chord}");
        assert_eq!(back.get("a.b"), Some(&binds(chord)), "{chord}");
    }
    // Hand-edited text: stray words, a bad chord, extra spaces, a
    // name given twice (the last one counts, in the first one's place).
    let odd = SparseKeys::parse(
        "  junk a.b=Ctrl+Nonsense   c.d=F2 or or e.f=F3 or Bad or F4 =F9 c.d=F5\tor",
    );
    assert_eq!(odd.to_string(), "c.d=F5 e.f=F3 or F4");
    assert!(SparseKeys::parse("").is_empty());
    assert!(SparseKeys::parse("or or or").is_empty());
    // A stray `or` before an entry does not cost that entry its key.
    assert_eq!(
        SparseKeys::parse("a.b=F1 or c.d=F2 or e.f== or=F6").to_string(),
        "a.b=F1 c.d=F2 e.f=="
    );
    // A name the text cannot hold is never written: it would read
    // back as a key of another command.
    let mut keys = SparseKeys::parse("a.b=F1");
    for name in ["my action", "a=b", "or", "", "tab\tbed"] {
        assert!(!SparseKeys::holds(name), "{name:?}");
        keys.set(name, binds("F9"));
    }
    assert!(SparseKeys::holds("auto.play.3"));
    assert_eq!(keys.to_string(), "a.b=F1");
    // No chords takes a command out; the others keep their order.
    let mut keys = SparseKeys::parse("a.b=F1 c.d=F2 e.f=F3");
    keys.set("c.d", Keybinds::default());
    keys.set("x.y", Keybinds::default());
    keys.set("a.b", binds("F8 or F9"));
    assert_eq!(keys.to_string(), "a.b=F8 or F9 e.f=F3");
    assert_eq!(
        keys.iter().map(|(name, _)| name).collect::<Vec<_>>(),
        ["a.b", "e.f"]
    );
}

#[test]
fn keys_of_commands_without_a_default_round_trip_through_a_settings_file() {
    let table = every_command();
    let mut rice = RiceSchema::new();
    rice.register_all(&declarations("demo_keys", &table))
        .unwrap();
    // A command without a default goes to the shared setting.
    let (path, value) = bind(&rice, "demo_keys", "view.grid", &binds("Ctrl+G or F7"));
    assert_eq!(path, "demo_keys.custom");
    assert_eq!(value, RiceValue::Text("view.grid=Ctrl+G or F7".to_owned()));
    rice.set(&path, value).unwrap();
    let (path, value) = bind(&rice, "demo_keys", "anim.next_frame", &binds("."));
    rice.set(&path, value).unwrap();
    // So does a name the table does not have (a sub tool).
    let (path, value) = bind(&rice, "demo_keys", "subtool.g_pen", &binds("Ctrl+="));
    rice.set(&path, value).unwrap();
    // A command with a default keeps its own setting.
    let (path, value) = bind(&rice, "demo_keys", "file.save_as", &binds("F12"));
    assert_eq!(path, "demo_keys.file_save_as");
    assert_eq!(value, RiceValue::Keybind(binds("F12")));
    rice.set(&path, value).unwrap();

    let written = rice.to_toml();
    assert!(
        written.contains(
            "value = \"view.grid=Ctrl+G or F7 anim.next_frame=. subtool.g_pen=Ctrl+=\""
        ),
        "{written}"
    );
    assert!(!written.contains("view_grid"), "{written}");
    assert!(!written.contains("layer_merge_down"), "{written}");
    assert_eq!(
        written.lines().filter(|line| line.starts_with('[')).count(),
        3,
        "three settings for five commands: {written}"
    );

    // Read back as a new run does: the file, then the declarations.
    let mut back = RiceSchema::parse(&written).unwrap();
    back.register_all(&declarations("demo_keys", &table))
        .unwrap();
    assert_eq!(
        resolve(&back, "demo_keys", &table),
        resolve(&rice, "demo_keys", &table)
    );
    assert_eq!(
        chords(&back, "demo_keys", &table[2]),
        binds("Ctrl+G or F7"),
        "view.grid"
    );
    assert_eq!(chords(&back, "demo_keys", &table[4]), binds("."));
    assert!(chords(&back, "demo_keys", &table[1]).is_empty());
    assert_eq!(chords(&back, "demo_keys", &table[0]), binds("F12"));
    assert_eq!(
        SparseKeys::read(&back, "demo_keys").get("subtool.g_pen"),
        Some(&binds("Ctrl+="))
    );
    assert_eq!(
        back.to_toml(),
        written,
        "nothing changes on a second save"
    );
    assert_eq!(
        rows(&back, "demo_keys", &table)[2],
        ("Grid".to_owned(), "Ctrl+G, F7".to_owned())
    );

    // The key runs the command.
    let mut input = InputState::default();
    input
        .events
        .push(press(egui::Key::G, egui::Modifiers::COMMAND));
    input
        .events
        .push(press(egui::Key::Period, egui::Modifiers::NONE));
    assert_eq!(
        take(&mut input, &back, "demo_keys", &table),
        ["view.grid", "anim.next_frame"]
    );

    // Taking the key away again leaves no trace of the command.
    let (path, value) = bind(&back, "demo_keys", "view.grid", &Keybinds::default());
    back.set(&path, value).unwrap();
    assert_eq!(
        back.get_str("demo_keys.custom"),
        Some("anim.next_frame=. subtool.g_pen=Ctrl+=")
    );
    assert!(chords(&back, "demo_keys", &table[2]).is_empty());
}

#[test]
fn keys_a_settings_file_must_escape_come_back_as_they_were() {
    let table = every_command();
    let mut rice = RiceSchema::new();
    rice.register_all(&declarations("demo_keys", &table))
        .unwrap();
    let given = [
        ("view.grid", "Ctrl+\""),
        ("layer.merge_down", "\\ or Alt+#"),
        ("anim.next_frame", "' or Shift+Space"),
    ];
    for (command, chords) in given {
        let (path, value) = bind(&rice, "demo_keys", command, &binds(chords));
        assert_eq!(path, "demo_keys.custom");
        rice.set(&path, value).unwrap();
    }
    let written = rice.to_toml();
    let mut back = RiceSchema::parse(&written).unwrap();
    back.register_all(&declarations("demo_keys", &table))
        .unwrap();
    let keys = SparseKeys::read(&back, "demo_keys");
    assert_eq!(keys.len(), 3, "{written}");
    for (command, chords) in given {
        assert_eq!(keys.get(command), Some(&binds(chords)), "{written}");
    }
    assert_eq!(back.to_toml(), written);
}

#[test]
fn a_command_that_gains_a_default_keeps_the_key_someone_gave_it() {
    let old = vec![
        Shortcut::new("view.grid", "Grid", ""),
        Shortcut::new("view.ruler", "Ruler", ""),
    ];
    let mut rice = RiceSchema::new();
    rice.register_all(&declarations("demo_keys", &old)).unwrap();
    assert!(adopt(&rice, "demo_keys").is_empty());
    for (command, chord) in [("view.grid", "F7"), ("view.ruler", "F8")] {
        let (path, value) = bind(&rice, "demo_keys", command, &binds(chord));
        rice.set(&path, value).unwrap();
    }
    assert!(adopt(&rice, "demo_keys").is_empty(), "nothing to move yet");
    // A newer build ships view.grid with Ctrl+'.
    let new = vec![
        Shortcut::new("view.grid", "Grid", "Ctrl+'"),
        Shortcut::new("view.ruler", "Ruler", ""),
    ];
    let mut next = RiceSchema::parse(&rice.to_toml()).unwrap();
    next.register_all(&declarations("demo_keys", &new)).unwrap();
    let changes = adopt(&next, "demo_keys");
    assert_eq!(
        changes,
        [
            (
                "demo_keys.view_grid".to_owned(),
                RiceValue::Keybind(binds("F7"))
            ),
            (
                "demo_keys.custom".to_owned(),
                RiceValue::Text("view.ruler=F8".to_owned())
            ),
        ]
    );
    for (path, value) in changes {
        next.set(&path, value).unwrap();
    }
    assert_eq!(
        resolve(&next, "demo_keys", &new),
        [binds("F7"), binds("F8")]
    );
    assert!(adopt(&next, "demo_keys").is_empty());
}

#[test]
fn one_chord_held_by_two_commands_is_reported() {
    let table = vec![
        Shortcut::new("tool.rotate", "Rotate Tool", "R"),
        Shortcut::new("brush.bigger", "Bigger Brush", "]"),
        Shortcut::new("view.grid", "Grid", ""),
        Shortcut::new("file.save", "Save", "Ctrl+S or Super+S"),
    ];
    let mut rice = RiceSchema::new();
    rice.register_all(&declarations("demo_keys", &table))
        .unwrap();
    assert!(
        conflicts(&rice, "demo_keys", &table).is_empty(),
        "Ctrl+S and Super+S of one command are no conflict"
    );
    // Bigger Brush on R, and the Grid on Ctrl+S, with Super for Ctrl.
    rice.set(
        "demo_keys.brush_bigger",
        RiceValue::Keybind(binds("] or R")),
    )
    .unwrap();
    let (path, value) = bind(&rice, "demo_keys", "view.grid", &binds("Super+S"));
    rice.set(&path, value).unwrap();
    assert_eq!(
        conflicts(&rice, "demo_keys", &table),
        [
            Conflict {
                chord: "R".parse().unwrap(),
                commands: vec!["tool.rotate".to_owned(), "brush.bigger".to_owned()],
            },
            Conflict {
                chord: "Super+S".parse().unwrap(),
                commands: vec!["view.grid".to_owned(), "file.save".to_owned()],
            },
        ]
    );
    // What the report is for: only the first row gets the key today.
    let mut input = InputState::default();
    input
        .events
        .push(press(egui::Key::R, egui::Modifiers::NONE));
    assert_eq!(
        take(&mut input, &rice, "demo_keys", &table),
        ["tool.rotate"]
    );
    // Once R is cleared from Rotate it is no conflict, and it works.
    rice.set("demo_keys.tool_rotate", RiceValue::Keybind(binds("")))
        .unwrap();
    assert_eq!(conflicts(&rice, "demo_keys", &table).len(), 1);
    input
        .events
        .push(press(egui::Key::R, egui::Modifiers::NONE));
    assert_eq!(
        take(&mut input, &rice, "demo_keys", &table),
        ["brush.bigger"]
    );
    // Different modifiers are different chords.
    let apart = [("a", binds("Ctrl+R")), ("b", binds("Ctrl+Shift+R"))];
    assert!(conflicts_among(&apart).is_empty());
}

fn shown(menus: &[Menu], wanted: &str) -> String {
    fn find(items: &[MenuItem], wanted: &str) -> Option<String> {
        items.iter().find_map(|item| match item {
            MenuItem::Action {
                command, shortcut, ..
            } if command == wanted => Some(shortcut.clone()),
            MenuItem::Sub { items, .. } => find(items, wanted),
            _ => None,
        })
    }
    menus
        .iter()
        .find_map(|menu| find(&menu.items, wanted))
        .unwrap_or_else(|| panic!("no menu item runs {wanted}"))
}



#[test]
fn a_bound_table_takes_keys_as_the_settings_have_them() {
    let table = every_command();
    let mut rice = RiceSchema::new();
    rice.register_all(&declarations("demo_keys", &table))
        .unwrap();
    let mut menus = vec![Menu::new(
        "View",
        vec![MenuItem::action("Grid", "view.grid").key("Ctrl+'")],
    )];
    let mut bound = Bound::default();
    let mut input = InputState::default();
    let zoom = || press(egui::Key::Equals, egui::Modifiers::COMMAND);
    // Before the first refresh it reads the settings itself.
    input.events.push(zoom());
    assert_eq!(
        bound.take(&mut input, &rice, "demo_keys", &table),
        ["view.zoom_in"]
    );
    bound.refresh(&mut menus, &rice, "demo_keys", &table);
    assert_eq!(shown(&menus, "view.grid"), "", "it has a row and no key");
    assert_eq!(bound.chords(&table).len(), 2);
    input.events.push(zoom());
    assert_eq!(
        bound.take(&mut input, &rice, "demo_keys", &table),
        ["view.zoom_in"]
    );
    assert!(input.events.is_empty(), "the press was consumed");
    // A key given since the refresh works at once, and after it.
    let (path, value) = bind(&rice, "demo_keys", "view.grid", &binds("F7"));
    rice.set(&path, value).unwrap();
    input
        .events
        .push(press(egui::Key::F7, egui::Modifiers::NONE));
    assert_eq!(
        bound.take(&mut input, &rice, "demo_keys", &table),
        ["view.grid"]
    );
    assert_eq!(
        bound.first_chord(&table, "view.grid"),
        "",
        "not refreshed yet"
    );
    bound.refresh(&mut menus, &rice, "demo_keys", &table);
    assert_eq!(shown(&menus, "view.grid"), "F7");
    assert_eq!(bound.chords(&table).len(), 3);
    // A tooltip reads the key as set now.
    assert_eq!(bound.first_chord(&table, "view.grid"), "F7");
    assert_eq!(bound.first_chord(&table, "no.such.command"), "");
    input
        .events
        .push(press(egui::Key::F7, egui::Modifiers::NONE));
    assert_eq!(
        bound.take(&mut input, &rice, "demo_keys", &table),
        ["view.grid"]
    );
}
