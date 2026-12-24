use super::COMMANDS;
use sue_wm::Flags;

#[test]
fn every_entry_is_of_the_group_with_a_real_icon() {
    for command in COMMANDS {
        assert_eq!(command.group, "anim", "{}", command.name);
        assert!(command.name.starts_with("anim."), "{}", command.name);
        assert!(
            sue_wm::icons::Icon::from_name(command.icon).is_some(),
            "{}: no icon called {:?}",
            command.name,
            command.icon
        );
    }
}

#[test]
fn auto_actions_record_what_they_recorded() {
    // Every Animation command is recorded, as before the flags.
    for command in COMMANDS {
        assert!(command.flags.has(Flags::RECORDABLE), "{}", command.name);
        assert!(!command.flags.has(Flags::LEAVES_CANVAS), "{}", command.name);
    }
}

#[test]
fn the_studio_finds_each_entry_by_its_name() {
    // `anim_command` runs an entry by its name before the registry
    // does; every name is the registry's too, with the same entry.
    let registry = super::super::registry();
    for command in COMMANDS {
        // A family is found by a name that goes past its prefix.
        let name = if command.flags.has(Flags::FAMILY) {
            format!("{}x", command.name)
        } else {
            command.name.to_owned()
        };
        let (found, _) = registry.find(&name).expect("registered");
        assert_eq!(found.label, command.label, "{}", command.name);
        assert!(
            std::ptr::fn_addr_eq(found.run, command.run),
            "{}",
            command.name
        );
    }
}
