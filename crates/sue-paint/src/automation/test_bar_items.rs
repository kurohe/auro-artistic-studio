use super::*;

#[test]
fn edits_keep_lines_tidy_and_groups_whole() {
    let mut items = grouped(&[&["edit.undo"], &["edit.redo"], &["view.fit"]]);
    // Deleting the middle button leaves one line between the others.
    edit::delete(&mut items, 2);
    assert_eq!(commands(&items), ["edit.undo", "|", "view.fit"]);
    // Moving the last to the front.
    assert_eq!(edit::move_to(&mut items, 2, 0), 0);
    assert_eq!(commands(&items), ["view.fit", "edit.undo", "|"]);
    // A move to the end.
    assert_eq!(edit::move_to(&mut items, 0, 3), 2);
    assert_eq!(commands(&items), ["edit.undo", "|", "view.fit"]);
    // A color put into a button makes a group; a second goes in it.
    assert!(edit::into_group(
        &mut items,
        0,
        Slot::of(Item::Color([1, 1, 1]))
    ));
    assert!(edit::into_group(
        &mut items,
        0,
        Slot::of(Item::Color([2, 2, 2]))
    ));
    assert!(!edit::into_group(
        &mut items,
        1,
        Slot::of(Item::Color([3, 3, 3]))
    ));
    let Item::Group(members) = &items[0].item else {
        panic!("a group: {items:?}");
    };
    assert_eq!(members.len(), 3);
    edit::choose_in_group(&mut items, 0, 2);
    let Item::Group(members) = &items[0].item else {
        panic!("a group");
    };
    assert_eq!(members[0].item, Item::Color([2, 2, 2]));
}

fn commands(items: &[Slot]) -> Vec<String> {
    items
        .iter()
        .map(|slot| match &slot.item {
            Item::Command(command) => command.clone(),
            Item::Separator => "|".to_owned(),
            other => format!("{other:?}"),
        })
        .collect()
}

#[test]
fn every_tool_button_has_the_key_of_its_tool_command() {
    for tool in Tool::ALL {
        let command = tool_command(tool).unwrap_or_else(|| panic!("{tool:?}"));
        let (found, _) = crate::commands::registry().find(command).unwrap();
        assert_eq!(
            found.chords,
            tool.key().unwrap().to_string(),
            "{tool:?} {command}"
        );
    }
    assert_eq!(tool_command(Tool::Eraser), Some("tool.eraser"));
    assert_eq!(tool_command(Tool::Pencil), Some("tool.pen"));
}

#[test]
fn every_default_button_is_a_command_with_an_icon() {
    for slot in Bar::default().items.iter().chain(
        QuickAccess::default()
            .sets
            .iter()
            .flat_map(|set| &set.items),
    ) {
        // A group's buttons count too (the default bar's Save).
        let members = match &slot.item {
            Item::Group(members) => members.clone(),
            _ => vec![slot.clone()],
        };
        for slot in &members {
            let Item::Command(command) = &slot.item else {
                continue;
            };
            assert!(known_command(command), "{command}");
            assert!(slot.shown_icon().is_some(), "{command} has no icon");
        }
    }
    for tool in Tool::ALL {
        assert!(Icon::from_name(tool_icon_name(tool)).is_some(), "{tool:?}");
    }
    for palette in <Palette as DockPanel>::all() {
        assert!(
            Icon::from_name(palette_icon_name(*palette)).is_some(),
            "{palette:?}"
        );
    }
}

#[test]
fn every_kind_of_item_round_trips_through_its_file() {
    let bar = Bar {
        items: vec![
            Slot::command("file.new"),
            Slot::of(Item::Separator),
            Slot {
                item: Item::Tool(Tool::Pen),
                icon: Some("star".to_owned()),
            },
            Slot::of(Item::SubTool(Tool::Pen, "G-Pen".to_owned())),
            Slot::of(Item::Color([0x1e, 0x90, 0xff])),
            Slot::of(Item::Popup(Palette::Color)),
            Slot::of(Item::AutoAction("Flip and fit".to_owned())),
            Slot::of(Item::Group(vec![
                Slot::of(Item::Color([255, 0, 0])),
                Slot {
                    item: Item::Color([0, 255, 0]),
                    icon: Some("heart".to_owned()),
                },
            ])),
            Slot::command(PALETTE_COMMAND),
        ],
        reorder: Reorder::Drag,
    };
    let text = bar_text(&bar);
    assert!(text.starts_with("sue-command-bar 1\nreorder drag\ncommand file.new\n"));
    assert!(text.contains("sub-tool pen G-Pen\n"));
    assert!(text.contains("color #1e90ff\n"), "{text}");
    assert_eq!(bar_from(&text), Some(bar));
    // Written in any language, the words stay English.
    let _german = sue_lang::scope("de");
    assert_eq!(bar_text(&bar_from(&text).unwrap()), text);
}

#[test]
fn unknown_lines_and_lone_groups_are_skipped() {
    let items = items_from([
        "command no.such.command",
        "icon star",
        "command edit.undo",
        "icon heart",
        "wobble 3",
        "group",
        "separator",
        "command edit.redo",
        "end",
        "group",
        "end",
        "end",
        "group",
        "color 000000",
        "color FFFFFF",
    ]);
    assert_eq!(
        items,
        [
            Slot {
                item: Item::Command("edit.undo".to_owned()),
                icon: Some("heart".to_owned()),
            },
            Slot::command("edit.redo"),
            Slot::of(Item::Group(vec![
                Slot::of(Item::Color([0, 0, 0])),
                Slot::of(Item::Color([255, 255, 255])),
            ])),
        ]
    );
}

#[test]
fn quick_access_keeps_its_sets_in_their_order() {
    let mut quick = QuickAccess::default();
    quick.add_set();
    quick.sets[2].items.push(Slot::command("view.fit"));
    quick.sets[2].name = "Inking".to_owned();
    let text = quick_text(&quick);
    assert_eq!(quick_from(&text), Some(quick.clone()));
    assert!(quick_from("not quick access").is_none());
    // The last set stays.
    let mut one = QuickAccess {
        sets: vec![quick.sets[0].clone()],
        ..quick
    };
    assert!(!one.delete_set());
    assert_eq!(one.sets.len(), 1);
}

#[test]
fn the_first_set_is_the_one_clip_studio_ships() {
    let quick = QuickAccess::default();
    let names = commands(&quick.sets[0].items);
    assert_eq!(names.first().map(String::as_str), Some("edit.undo"));
    assert_eq!(
        names.last().map(String::as_str),
        Some("window.quick_access.settings")
    );
    assert!(names.contains(&"select.quick_mask".to_owned()));
    assert_eq!(quick.sets[0].name, "Set 1");
    assert_eq!(quick.sets[1].name, "Set 2");
}

#[test]
fn a_workspace_kept_before_the_command_bar_was_in_it_leaves_the_bar() {
    let mut paint = SuePaint::default();
    paint.bar.items = vec![Slot::command("view.fit")];
    let old: Vec<String> = ["panels 1111111111", "menus 1"].map(String::from).to_vec();
    paint.apply_layout(&old);
    assert_eq!(paint.bar.items, [Slot::command("view.fit")]);
    // One kept now holds the bar, an empty one too.
    paint.bar.items.clear();
    let now = paint.workspace_now("").lines;
    paint.bar.items = vec![Slot::command("view.fit")];
    paint.apply_layout(&now);
    assert!(paint.bar.items.is_empty());
}

#[test]
fn a_workspace_keeps_the_bar_and_quick_access_in_every_language() {
    let mut paint = SuePaint::default();
    paint.bar.items.push(Slot::of(Item::Color([1, 2, 3])));
    paint.quick_access.add_set();
    paint.quick_access.sets[2]
        .items
        .push(Slot::of(Item::Tool(Tool::Eraser)));
    let english = {
        let _english = sue_lang::scope(sue_lang::ENGLISH);
        paint.workspace_now("Inking").lines
    };
    for language in ["de", "ja"] {
        let _scope = sue_lang::scope(language);
        let lines = paint.workspace_now("Inking").lines;
        assert_eq!(lines, english, "{language}");
        let mut back = SuePaint::default();
        back.apply_layout(&lines);
        assert_eq!(back.bar, paint.bar, "{language}");
        assert_eq!(
            back.quick_access.sets, paint.quick_access.sets,
            "{language}"
        );
    }
    assert!(english.contains(&"bar command file.new".to_owned()));
    assert!(english.contains(&"quick tool eraser".to_owned()));
}
