use super::*;

#[test]
fn sets_round_trip_with_their_ids_and_switches() {
    let _english = sue_lang::scope(sue_lang::ENGLISH);
    let mut off = AutoAction::new("Ink Prep", &["layer.new", "view.fit", "select.none"]);
    off.set_step(1, false);
    off.off = true;
    let sets = vec![
        ActionSet {
            name: "Auro Artistic Studio Paint Actions".to_owned(),
            actions: AutoActions::builtin(),
        },
        ActionSet {
            name: "Mine".to_owned(),
            actions: vec![off.clone()],
        },
    ];
    let text = AutoActions::write_sets(&sets, 1);
    assert!(text.starts_with(HEADER));
    assert!(text.contains("step off view.fit"));
    // A step whose dialog shows keeps the mark on a line of its own.
    let mut shown = sets.clone();
    shown[1].actions[0].set_dialog(2, true);
    // And the settings its dialog had when it was recorded, too.
    shown[1].actions[0].set_settings(0, "filter:gaussian=12.5");
    let with_dialog = AutoActions::write_sets(&shown, 1);
    assert!(with_dialog.contains("step select.none\ndialog\n"));
    assert!(with_dialog.contains("step layer.new\nsettings filter:gaussian=12.5\n"));
    assert_eq!(AutoActions::read_sets(&with_dialog), (shown.clone(), 1));
    let step = |command: &str, dialog: bool, settings: Option<&str>| Step {
        command: command.to_owned(),
        dialog,
        settings: settings.map(str::to_owned),
    };
    assert_eq!(
        shown[1].actions[0].playing_steps(),
        [
            step("layer.new", false, Some("filter:gaussian=12.5")),
            step("select.none", true, None)
        ]
    );
    // Taking a step out takes its settings with it.
    shown[1].actions[0].remove_step(0);
    assert!(shown[1].actions[0].steps_settings.is_empty());
    let (back, in_use) = AutoActions::read_sets(&text);
    assert_eq!(back, sets);
    assert_eq!(in_use, 1);
    assert_eq!(back[1].actions[0].playing(), ["layer.new", "select.none"]);
    // Taken in, the set in use is Mine; every set comes back in order.
    let mut auto = AutoActions::default();
    auto.load(Some(&text));
    assert_eq!(auto.set_name, "Mine");
    assert_eq!(auto.sets, [off]);
    assert_eq!(auto.all_sets(), sets);
    assert_eq!(AutoActions::read_sets(&auto.to_text()), (sets, 1));
}

#[test]
fn a_file_of_0_0_75_reads_as_one_set() {
    let _english = sue_lang::scope(sue_lang::ENGLISH);
    let text =
        "[Flip Canvas and Fit]\ncanvas.flip_h\nview.fit\n[Fit]\nview.fit\n[Fit]\nview.fit\n";
    let (sets, in_use) = AutoActions::read_sets(text);
    assert_eq!((sets.len(), in_use), (1, 0));
    let ids: Vec<&str> = sets[0].actions.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ids, ["flip-canvas-and-fit", "fit", "fit-2"]);
    assert_eq!(sets[0].actions[0].steps, ["canvas.flip_h", "view.fit"]);
}

#[test]
fn the_nine_actions_of_sue_paint_play_recordable_commands() {
    let _english = sue_lang::scope(sue_lang::ENGLISH);
    let actions = AutoActions::builtin();
    assert_eq!(actions.len(), 9);
    let registry = crate::commands::registry();
    for action in &actions {
        assert!(!action.steps.is_empty(), "{}", action.name);
        for step in &action.steps {
            assert!(registry.has(step), "{step} of {}", action.name);
            assert!(
                registry.flags(step).has(sue_wm::Flags::RECORDABLE),
                "{step} of {} is recordable",
                action.name
            );
        }
        assert!(
            sue_wm::shortcuts::SparseKeys::holds(&format!("{RUN_PREFIX}{}", action.id)),
            "{} can be given a key",
            action.id
        );
    }
}

#[test]
fn steps_turned_off_are_skipped_and_ids_stay_apart() {
    let mut action = AutoAction::new("A", &["a.one", "a.two", "a.three"]);
    action.set_step(2, false);
    action.set_step(2, true);
    assert!(action.steps_off.is_empty(), "all on again: no marks left");
    action.set_step(0, false);
    action.remove_step(0);
    assert_eq!(action.playing(), ["a.two", "a.three"]);
    assert_eq!(slug("Flip Canvas & Fit!"), "flip-canvas-fit");
    assert_eq!(slug("線画"), "action");
    let mut auto = AutoActions::default();
    auto.take_sets(Vec::new(), 0);
    let id = auto.fresh_id(&tr!("flip-canvas-and-fit"));
    assert_ne!(id, auto.sets[0].id);
}
