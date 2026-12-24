use super::COMMANDS;
use sue_wm::Flags;

#[test]
fn every_layer_command_has_an_icon_of_the_shared_set() {
    for command in COMMANDS {
        assert!(
            sue_wm::icons::Icon::from_name(command.icon).is_some(),
            "{}: no icon {:?}",
            command.name,
            command.icon
        );
    }
}

#[test]
fn the_flags_say_what_auto_actions_and_the_canvas_test_did() {
    // Auto Actions record every Layer command, as `recordable()`
    // let every `layer.` name through, and the test that runs every
    // command skips nothing of this group. The names are checked
    // here, not through `recordable()`, which P3-14 deletes.
    for command in COMMANDS {
        assert_eq!(command.group, "layer", "{}", command.name);
        assert!(command.name.starts_with("layer."), "{}", command.name);
        assert!(command.flags.has(Flags::RECORDABLE), "{}", command.name);
        assert!(!command.flags.has(Flags::LEAVES_CANVAS), "{}", command.name);
        assert!(!command.is_family(), "{}", command.name);
    }
}
