use super::*;

#[test]
fn the_eraser_end_picks_the_eraser_and_turning_back_the_tool_before() {
    let mut toolbox = Toolbox::default();
    let mut end = EraserEnd::default();
    toolbox.pick(Tool::Pictor);
    let brushes = toolbox.subs(Tool::Pictor).len();
    toolbox.pick_sub(Tool::Pictor, brushes - 1);
    toolbox.pick_sub(Tool::Eraser, toolbox.subs(Tool::Eraser).len() - 1);
    let eraser_sub = toolbox.picked(Tool::Eraser);
    // Mid-stroke nothing changes; once the stroke ends, the Eraser,
    // with its own sub tool kept.
    assert!(!end.follow(true, true, &mut toolbox));
    assert_eq!(toolbox.tool(), Tool::Pictor);
    assert!(end.follow(true, false, &mut toolbox));
    assert_eq!(toolbox.tool(), Tool::Eraser);
    assert_eq!(toolbox.picked(Tool::Eraser), eraser_sub);
    assert!(!end.follow(true, false, &mut toolbox), "only on a change");
    // Turning back waits for the stroke too, then returns exactly.
    assert!(!end.follow(false, true, &mut toolbox));
    assert_eq!(toolbox.tool(), Tool::Eraser);
    assert!(end.follow(false, false, &mut toolbox));
    assert_eq!(toolbox.tool(), Tool::Pictor);
    assert_eq!(toolbox.picked(Tool::Pictor), brushes - 1);
    // A tool picked by hand while the eraser end is in use stays.
    assert!(end.follow(true, false, &mut toolbox));
    toolbox.pick(Tool::Fill);
    assert!(!end.follow(false, false, &mut toolbox));
    assert_eq!(toolbox.tool(), Tool::Fill);
    // On the Eraser already, turning back leaves it there.
    toolbox.pick(Tool::Eraser);
    assert!(!end.follow(true, false, &mut toolbox));
    assert!(!end.follow(false, false, &mut toolbox));
    assert_eq!(toolbox.tool(), Tool::Eraser);
}

#[test]
fn sub_tools_duplicate_delete_and_reset() {
    let mut toolbox = Toolbox::default();
    let first = toolbox.subs(Tool::Pen).len();
    let name = toolbox.subs(Tool::Pen)[0].name.clone();
    toolbox.duplicate_sub(Tool::Pen, 0);
    assert_eq!(toolbox.subs(Tool::Pen).len(), first + 1);
    assert_eq!(toolbox.subs(Tool::Pen)[1].name, format!("{name} 2"));
    assert_eq!(toolbox.picked(Tool::Pen), 1, "the copy is picked");
    toolbox.pick(Tool::Pen);
    toolbox.current_mut().tip.size = 99.0;
    assert!(toolbox.reset_sub(Tool::Pen, 1));
    assert_eq!(
        toolbox.subs(Tool::Pen)[1].tip.size,
        toolbox.subs(Tool::Pen)[0].tip.size,
        "as it came"
    );
    assert_eq!(
        toolbox.subs(Tool::Pen)[1].name,
        format!("{name} 2"),
        "keeping its name"
    );
    assert!(toolbox.delete_sub(Tool::Pen, 1));
    assert_eq!(toolbox.subs(Tool::Pen).len(), first);
    let mut one = Toolbox::default();
    while one.subs(Tool::Text).len() > 1 {
        one.delete_sub(Tool::Text, 0);
    }
    assert!(!one.delete_sub(Tool::Text, 0), "a tool keeps one");
}

#[test]
fn every_tool_has_sub_tools_and_keys_cycle() {
    let mut toolbox = Toolbox::default();
    for tool in Tool::ALL {
        assert!(!toolbox.subs(tool).is_empty(), "{tool:?}");
        assert!(!tool.label().is_empty());
    }
    assert_eq!(toolbox.tool(), Tool::Pictor);
    toolbox.cycle('E');
    assert_eq!(toolbox.tool(), Tool::Eraser);
    assert!(toolbox.current().tip.eraser);
}

/// The names of `slot`'s groups and how many each holds.
fn groups(toolbox: &Toolbox, slot: usize) -> Vec<(String, usize)> {
    toolbox.slots()[slot]
        .groups()
        .iter()
        .map(|group| (group.name.clone(), group.len))
        .collect()
}

fn slot_named(toolbox: &Toolbox, name: &str) -> usize {
    toolbox
        .slots()
        .iter()
        .position(|slot| slot.name == name)
        .unwrap_or_else(|| panic!("no tool {name}"))
}

#[test]
fn the_default_palette_is_clip_studio_paints_order_and_groups() {
    let toolbox = Toolbox::default();
    let names: Vec<&str> = toolbox
        .slots()
        .iter()
        .map(|slot| slot.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "Zoom",
            "Hand",
            "Operation",
            "Move Layer",
            "Selection",
            "Auto Select",
            "Eyedropper",
            "Pictor",
            "Eraser",
            "Blend",
            "Liquify",
            "Fill",
            "Gradient",
            "Figure",
            "Frame Border",
            "Ruler",
            "Text",
            "Balloon",
            "Correct Line",
        ]
    );
    // Every tool that is not retired is there; Liquify is a second
    // Blend entry.
    let kinds: Vec<Tool> = toolbox
        .slots()
        .iter()
        .filter(|slot| slot.name != "Liquify")
        .map(|slot| slot.kind)
        .collect();
    for tool in Tool::ALL.into_iter().filter(|tool| !tool.retired()) {
        assert!(kinds.contains(&tool), "{tool:?}");
    }
    assert!(kinds.iter().all(|tool| !tool.retired()));
    let figure = slot_named(&toolbox, "Figure");
    assert_eq!(
        groups(&toolbox, figure),
        [("Figure".to_owned(), 1)]
    );
    // Fill in Ver. 4's order, Lasso fill among them (A25V-22).
    let fill: Vec<&str> = toolbox
        .subs(Tool::Fill)
        .iter()
        .map(|sub| sub.name.as_str())
        .collect();
    assert_eq!(
        fill,
        [
            "Refer Other Layers",
            "Refer Only Editing Layer",
            "Close and fill",
            "Paint unpainted area"
        ]
    );
    // Auto Select's three (CC-2), each looking at its own layers.
    let refers: Vec<Refer> = toolbox
        .subs(Tool::AutoSelect)
        .iter()
        .map(SubTool::referred)
        .collect();
    assert_eq!(refers, [Refer::Editing, Refer::All, Refer::Reference]);
}

#[test]
fn liquify_is_a_tool_of_its_own_with_one_sub_tool_and_modes() {
    let mut toolbox = Toolbox::default();
    let liquify = slot_named(&toolbox, "Liquify");
    assert_eq!(toolbox.slots()[liquify].subs().len(), 1);
    assert_eq!(toolbox.slots()[liquify].key, Some('J'), "J, after Blend");
    toolbox.pick_slot(liquify);
    assert_eq!(toolbox.tool(), Tool::Blend);
    assert!(crate::blend::is_liquify(toolbox.current().mode));
    assert_eq!(toolbox.subs(Tool::Blend).len(), 1, "the entry's own list");
    // Every mode is a mode of the one sub tool.
    for mode in crate::blend::LiquifyMode::ALL {
        toolbox.current_mut().mode = mode.mode();
        assert_eq!(
            crate::blend::LiquifyMode::of_mode(toolbox.current().mode),
            Some(mode)
        );
    }
    // Picking Blend goes to the Blend tool, without Liquify.
    toolbox.pick(Tool::Blend);
    assert_eq!(toolbox.current_slot(), slot_named(&toolbox, "Blend"));
    assert!(
        toolbox
            .subs(Tool::Blend)
            .iter()
            .all(|sub| !crate::blend::is_liquify(sub.mode))
    );
    // J goes round Blend and Liquify, as P does the Pen and Sketch.
    toolbox.cycle('J');
    assert_eq!(toolbox.current_slot(), liquify);
    toolbox.cycle('J');
    assert_eq!(toolbox.current_slot(), slot_named(&toolbox, "Blend"));
}

#[test]
fn a_sub_tool_becomes_a_tool_and_goes_back() {
    let mut toolbox = Toolbox::default();
    let pen = slot_named(&toolbox, "Pen");
    let count = toolbox.slots().len();
    let pens = toolbox.slots()[pen].subs().len();
    toolbox.pick(Tool::Pen);
    toolbox.pick_sub(Tool::Pen, 3);
    let turnip = toolbox.current().clone();
    assert_eq!(turnip.name, "Turnip pen");
    // Dragged onto the tool palette, under the Pen.
    let made = toolbox.promote_sub(pen, 3, pen + 1).expect("made");
    assert_eq!(made, pen + 1);
    assert_eq!(toolbox.slots().len(), count + 1);
    let slot = &toolbox.slots()[made];
    assert_eq!(slot.name, "Turnip pen");
    assert_eq!(slot.kind, Tool::Pen);
    assert_eq!(slot.subs(), std::slice::from_ref(&turnip));
    assert_eq!(toolbox.slots()[pen].subs().len(), pens - 1);
    assert_eq!(toolbox.current_slot(), made, "it stays the tool in use");
    assert_eq!(*toolbox.current(), turnip, "with its own settings");
    // The new tool has no key; the Pen still picks with P.
    toolbox.pick(Tool::Pen);
    assert_eq!(toolbox.current_slot(), pen);
    // Back into the Pen, then into its Marker group, as its first.
    toolbox.pick_slot(made);
    assert!(toolbox.demote_slot(made, pen));
    assert_eq!(toolbox.slots().len(), count);
    assert_eq!(toolbox.current_slot(), pen);
    assert_eq!(*toolbox.current(), turnip);
    let groups_now = groups(&toolbox, pen);
    assert_eq!(
        groups_now.last().unwrap().0,
        "Turnip pen",
        "a group of its own"
    );
    let marker = 1;
    let last = toolbox.slots()[pen].subs().len() - 1;
    assert!(toolbox.move_sub(pen, last, pen, marker, 0));
    assert_eq!(
        groups(&toolbox, pen),
        [("Pen".to_owned(), 6), ("Marker".to_owned(), 5)],
        "its emptied group went"
    );
    assert_eq!(toolbox.slots()[pen].subs()[6], turnip);
    assert_eq!(*toolbox.current(), turnip, "still picked");
    // The last sub tool of a tool leaving it takes the tool away.
    let eraser = slot_named(&toolbox, "Eraser");
    let made = toolbox.promote_sub(pen, 0, eraser + 1).unwrap();
    assert!(toolbox.move_sub(made, 0, pen, 0, 0));
    assert_eq!(toolbox.slots().len(), count);
    assert_eq!(toolbox.slots()[pen].subs()[0].name, "G-pen");
}

#[test]
fn sub_tool_edits_keep_groups_whole() {
    let mut toolbox = Toolbox::default();
    let pen = slot_named(&toolbox, "Pen");
    toolbox.pick(Tool::Pen);
    // A copy lands in its original's group.
    toolbox.duplicate_sub(Tool::Pen, 8);
    assert_eq!(
        groups(&toolbox, pen),
        [("Pen".to_owned(), 7), ("Marker".to_owned(), 5)]
    );
    assert_eq!(toolbox.current().name, "Felt pen 2");
    // An Item Bank sub tool lands at the end of the group shown (the
    // Pen's own while its first sub tool is picked).
    let mut bank = Toolbox::default();
    bank.pick(Tool::Pen);
    let mut sub = Tool::Pen.sub_tools()[0].clone();
    sub.name = "From the bank".to_owned();
    bank.add_sub(sub);
    assert_eq!(bank.current().name, "From the bank");
    assert_eq!(bank.tool(), Tool::Pen);
    assert_eq!(groups(&bank, pen)[0], ("Pen".to_owned(), 8));
    assert_eq!(groups(&bank, pen)[1], ("Marker".to_owned(), 4));
}

#[test]
fn locked_settings_hold_and_reset_finds_renamed_sub_tools() {
    let mut toolbox = Toolbox::default();
    toolbox.pick(Tool::Pen);
    toolbox.lock_settings(true);
    assert!(toolbox.settings_mut().is_none());
    assert!(!toolbox.reset_sub(Tool::Pen, 0), "a locked one stays");
    toolbox.lock_settings(false);
    toolbox.settings_mut().expect("unlocked").tip.size = 77.0;
    assert!(toolbox.reset_sub(Tool::Pen, 0));
    assert_eq!(toolbox.current().tip.size, 10.0);
    // A copy kept under an old name resets to the renamed original.
    toolbox.pick_sub(Tool::Pen, 1);
    toolbox.current_mut().name = "Real G-Pen 2".to_owned();
    toolbox.current_mut().tip.size = 50.0;
    assert!(toolbox.reset_sub(Tool::Pen, 1));
    assert_eq!(toolbox.current().name, "Real G-Pen 2", "keeping its name");
    assert_eq!(toolbox.current().tip.size, 10.0);
    // A copy is not locked even when its original is.
    toolbox.lock_settings(true);
    toolbox.duplicate_sub(Tool::Pen, 1);
    assert!(!toolbox.current().locked);
}

#[test]
fn the_eraser_end_goes_back_to_a_tool_made_from_a_sub_tool() {
    let mut toolbox = Toolbox::default();
    let mut end = EraserEnd::default();
    let liquify = slot_named(&toolbox, "Liquify");
    toolbox.pick_slot(liquify);
    assert!(end.follow(true, false, &mut toolbox));
    assert_eq!(toolbox.tool(), Tool::Eraser);
    assert!(end.follow(false, false, &mut toolbox));
    assert_eq!(toolbox.current_slot(), liquify, "not the Blend tool");
}

#[test]
fn an_added_sub_tool_joins_the_current_entry_of_its_tool() {
    let mut toolbox = Toolbox::default();
    let pen = slot_named(&toolbox, "Pen");
    let own = toolbox.promote_sub(pen, 0, 0).unwrap();
    toolbox.pick_slot(own);
    let tip = toolbox.current().tip;
    toolbox.add_sub(SubTool::new(Tool::Pen, "Mine", 0, tip));
    assert_eq!(toolbox.current_slot(), own, "the tool out, a pen too");
    assert_eq!(toolbox.current().name, "Mine");
    assert_eq!(toolbox.current_entry().subs().len(), 2);
    // Out of another tool's entry it goes to its tool's home entry.
    toolbox.pick(Tool::Fill);
    toolbox.add_sub(SubTool::new(Tool::Pen, "Also mine", 0, tip));
    let home = slot_named(&toolbox, "Pen");
    assert_eq!(toolbox.current_slot(), home);
    assert_eq!(toolbox.current().name, "Also mine");
    assert_ne!(home, own);
    // Picking the Pen picks the Pen tool's own button, not the pen
    // made into a tool before it.
    toolbox.pick(Tool::Fill);
    toolbox.pick(Tool::Pen);
    assert_eq!(toolbox.current_slot(), home);
}

#[test]
fn a_removed_tool_comes_back_where_it_was() {
    let mut toolbox = Toolbox::default();
    let fill = slot_named(&toolbox, "Fill");
    toolbox.pick(Tool::Pen);
    let pen = toolbox.current_slot();
    let before = toolbox.clone();
    let removed = toolbox.remove_slot(fill).unwrap();
    assert_eq!(removed.name, "Fill");
    assert_eq!(toolbox.slots().len(), before.slots().len() - 1);
    assert_eq!(toolbox.current_entry().name, "Pen", "the Pen stays out");
    assert_eq!(toolbox.insert_slot(fill, removed), fill);
    assert_eq!(toolbox, before);
    assert_eq!(toolbox.current_slot(), pen);
    // The current entry going leaves a neighbour current.
    toolbox.pick_slot(fill);
    toolbox.remove_slot(fill).unwrap();
    assert!(toolbox.current_slot() < toolbox.slots().len());
    // The last entry stays.
    let mut one = Toolbox::default();
    while one.slots().len() > 1 {
        one.remove_slot(0).unwrap();
    }
    assert!(one.remove_slot(0).is_none());
}

#[test]
fn a_new_sub_tool_hides_nothing_in_tool_property() {
    for slot in Toolbox::default().slots() {
        assert!(slot.subs().iter().all(|sub| sub.hidden.is_empty()));
    }
}

#[test]
fn an_added_sub_tool_lands_in_the_group_shown() {
    let mut toolbox = Toolbox::default();
    toolbox.pick(Tool::Pen);
    let pen = toolbox.current_slot();
    assert!(
        toolbox.current_entry().groups().len() > 1,
        "the Pen has groups"
    );
    // The first group is shown: the new sub tool ends it, not the last.
    toolbox.pick_sub(Tool::Pen, 0);
    let tip = toolbox.current().tip;
    toolbox.add_sub(SubTool::new(Tool::Pen, "Dropped", 0, tip));
    let entry = toolbox.current_entry();
    assert_eq!(toolbox.current_slot(), pen);
    assert_eq!(entry.subs()[entry.picked()].name, "Dropped");
    assert_eq!(entry.group_of(entry.picked()), 0);
    assert_eq!(entry.picked(), entry.group_range(0).end - 1);
}
