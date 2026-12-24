use super::*;

#[test]
fn the_bar_has_every_menu_and_commands_are_namespaced() {
    let menus = menus();
    let titles: Vec<&str> = menus.iter().map(|menu| menu.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "File",
            "Edit",
            "Storyboard",
            "Layer",
            "Select",
            "View",
            "Filter",
            "Window"
        ]
    );
    for menu in &menus {
        for item in &menu.items {
            for command in item.commands() {
                assert!(command.contains('.'), "{command} has no area");
            }
        }
    }
}

/// Every label of `items` and of the menus inside them, with where it
/// sits.
fn labels(items: &[MenuItem], path: &str, out: &mut Vec<(String, String)>) {
    for item in items {
        match item {
            MenuItem::Action { label, command, .. } => {
                out.push((format!("{path} > {command}"), label.clone()));
            }
            MenuItem::Sub { label, items } => {
                out.push((format!("{path} > {label}"), label.clone()));
                labels(items, &format!("{path} > {label}"), out);
            }
            MenuItem::Separator => {}
        }
    }
}

fn every_label() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for menu in menus() {
        out.push((menu.title.clone(), menu.title.clone()));
        labels(&menu.items, &menu.title, &mut out);
    }
    out
}

/// Words Title Case keeps small inside a label.
const SMALL: [&str; 18] = [
    "a", "an", "and", "as", "at", "by", "for", "from", "in", "into", "of", "on", "or", "per",
    "the", "to", "with", "vs",
];

#[test]
fn every_label_is_title_case() {
    let _english = sue_lang::scope(sue_lang::ENGLISH);
    let mut wrong = Vec::new();
    for (place, label) in every_label() {
        let words: Vec<&str> = label
            .split(|c: char| c.is_whitespace() || c == '/' || c == '(')
            .filter(|word| !word.is_empty())
            .collect();
        for (at, word) in words.iter().enumerate() {
            let Some(first) = word.chars().next() else {
                continue;
            };
            let small = SMALL.contains(&word.trim_end_matches("..."));
            if first.is_lowercase() && (at == 0 || !small) {
                wrong.push(format!("{place}: {label:?}"));
                break;
            }
        }
    }
    assert!(wrong.is_empty(), "not Title Case: {wrong:#?}");
}

#[test]
fn the_window_menu_names_each_palette_by_its_title() {
    let _english = sue_lang::scope(sue_lang::ENGLISH);
    let menus = menus();
    let mut titles = std::collections::BTreeSet::new();
    for (command, palette) in window_palettes() {
        let title = palette.title();
        assert_eq!(label_of(&menus, command), Some(title.as_str()), "{command}");
        assert_eq!(
            registry().label(command).as_deref(),
            Some(title.as_str()),
            "{command}: the registry's label is the palette's title"
        );
        assert!(
            titles.insert(title.clone()),
            "two palettes are called {title}"
        );
    }
    // Clip Studio Paint's names, not the older Sue ones.
    for (command, title) in [
        ("window.sub_tool", "Sub Tool"),
        ("window.tool_property", "Tool Property"),
        ("window.brush_grid", "Brush Size"),
        ("window.layer_property", "Layer Property"),
        ("window.auto_actions", "Auto Action"),
        ("window.info", "Information"),
    ] {
        assert_eq!(label_of(&menus, command), Some(title), "{command}");
    }
}

#[test]
fn the_canvas_list_follows_the_open_canvases() {
    let _english = sue_lang::scope(sue_lang::ENGLISH);
    let mut menus = menus();
    let two = ["Illustration".to_owned(), "Comic".to_owned()];
    assert!(set_canvases(&mut menus, &two));
    // Numbered, so two windows of one canvas read apart.
    assert_eq!(label_of(&menus, "window.canvas.0"), Some("1 Illustration"));
    assert_eq!(label_of(&menus, "window.canvas.1"), Some("2 Comic"));
    assert!(
        !set_canvases(&mut menus, &two),
        "the same canvases change nothing"
    );
    assert!(set_canvases(&mut menus, &[]));
    assert_eq!(label_of(&menus, "window.canvas.0"), None);
    // Clip Studio Paint's order: New Window, Cascade, Tile, then Sue's
    // canvas in a window of its own, then the next and previous
    // canvas.
    let items = canvas_items(&[]);
    let names: Vec<&str> = items.iter().flat_map(MenuItem::commands).collect();
    assert_eq!(
        names,
        [
            "window.new",
            "window.cascade",
            "window.tile",
            "window.float",
            "window.next_tab",
            "window.prev_tab"
        ]
    );
}

/// The skeleton every studio shares (D11, [`sue_wm::Skeleton`]) is in
/// Sue Paint's menus, each item in its menu. Sue Paint keeps Clip
/// Studio Paint's bar (its own menus before View) and names three
/// items as Clip Studio does: Export is the export submenus,
/// Settings is Preferences and Select All lives in Select.
#[test]
fn the_menus_hold_the_skeleton_every_studio_shares() {
    let _english = sue_lang::scope(sue_lang::ENGLISH);
    let menus = menus();
    let in_menu = |title: &str, command: &str| {
        let menu = menus
            .iter()
            .find(|menu| menu.title == title)
            .unwrap_or_else(|| panic!("no {title} menu"));
        menu.items
            .iter()
            .any(|item| item.commands().contains(&command))
    };
    for slot in sue_wm::Slot::ALL {
        let (title, command) = match (slot, slot.command()) {
            (sue_wm::Slot::Recent, _) => {
                assert!(label_of(&menus, "file.recent.clear").is_some());
                continue;
            }
            (sue_wm::Slot::Export, _) => ("File", "file.export.png"),
            (sue_wm::Slot::Settings, _) => ("File", "file.preferences"),
            (sue_wm::Slot::SelectAll, _) => ("Select", "select.all"),
            (_, Some(command)) => (
                match command.split('.').next() {
                    Some("file" | "app") => "File",
                    Some("edit") => "Edit",
                    // Help has no menu: its commands are in the Sue
                    // menu (Contact) and the command palette.
                    _ => continue,
                },
                command,
            ),
            (_, None) => unreachable!("only Open Recent runs no command"),
        };
        assert!(in_menu(title, command), "{slot:?}: {command} in {title}");
    }
}

#[test]
fn the_file_menu_keeps_clip_studio_paints_order() {
    let _english = sue_lang::scope(sue_lang::ENGLISH);
    let menus = menus();
    let order: Vec<String> = commands(&menus[..1])
        .into_iter()
        .map(|(_, command)| command)
        .collect();
    let at = |command: &str| {
        order
            .iter()
            .position(|found| found == command)
            .unwrap_or_else(|| panic!("{command} is not in File"))
    };
    let chain = [
        "file.new",
        "file.open",
        "file.close",
        "file.save",
        "file.save_as",
        "file.revert",
        "file.export.sequence",
        "file.export.webtoon",
        "file.timelapse.record",
        "file.import.image",
        "file.import.pose_scanner",
        "file.print",
        "file.preferences",
        "file.command_bar",
        "file.shortcuts",
        "file.modifiers",
        "file.fonts",
        "file.pressure",
        "app.quit",
    ];
    for pair in chain.windows(2) {
        assert!(at(pair[0]) < at(pair[1]), "{} before {}", pair[0], pair[1]);
    }
}

#[test]
fn the_storyboard_menu_has_each_transport_command_once() {
    let _english = sue_lang::scope(sue_lang::ENGLISH);
    let menus = menus();
    let storyboard = menus
        .iter()
        .find(|menu| menu.title == "Storyboard")
        .expect("a Storyboard menu");
    let names: Vec<&str> = storyboard
        .items
        .iter()
        .flat_map(MenuItem::commands)
        .collect();
    for command in [
        "anim.play",
        "anim.first",
        "anim.prev",
        "anim.next",
        "anim.last",
        "anim.cel.prev",
        "anim.cel.next",
        "anim.cel.rename_timeline",
        "anim.cel.rename_layer",
    ] {
        assert_eq!(
            names.iter().filter(|name| **name == command).count(),
            1,
            "{command}"
        );
    }
    // The animation part keeps Clip Studio Paint's order: New Animation
    // Layer first, Timeline after the transport.
    let top: Vec<&str> = storyboard.items.iter().map(MenuItem::label).collect();
    let layer = top.iter().position(|label| *label == "New Animation Layer");
    let play = top.iter().position(|label| *label == "Play/Stop");
    let timeline = top.iter().position(|label| *label == "Timeline");
    assert!(layer.is_some() && layer < play, "{top:?}");
    assert!(play.is_some() && play < timeline, "{top:?}");
}

#[test]
fn the_labels_come_from_the_language_in_use() {
    let english: Vec<String> = {
        let _english = sue_lang::scope(sue_lang::ENGLISH);
        every_label().into_iter().map(|(_, label)| label).collect()
    };
    let german: Vec<String> = {
        let _german = sue_lang::scope("de");
        every_label().into_iter().map(|(_, label)| label).collect()
    };
    assert_eq!(
        english.len(),
        german.len(),
        "the same tree in every language"
    );
    let _german = sue_lang::scope("de");
    let menus = menus();
    let titles: Vec<&str> = menus.iter().map(|menu| menu.title.as_str()).collect();
    assert_eq!(titles[0], "Datei");
    assert_eq!(titles[1], "Bearbeiten");
    assert_eq!(
        label_of(&menus, "edit.undo"),
        registry().label("edit.undo").as_deref()
    );
    assert_ne!(label_of(&menus, "edit.undo"), Some("Undo"));
    // The Window menu reads the palettes' titles in German too.
    for (command, palette) in window_palettes() {
        assert_eq!(
            label_of(&menus, command),
            Some(palette.title().as_str()),
            "{command}"
        );
    }
    let translated = english
        .iter()
        .zip(&german)
        .filter(|(english, german)| english != german)
        .count();
    assert!(
        translated * 2 > english.len(),
        "most labels are German: {translated} of {}",
        english.len()
    );
}
