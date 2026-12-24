//! The Select menu's commands: one entry each, with its own `run` and
//! `state`, its label, default keys, icon and flags.

use sue_wm::{AppletContext, Call, Command, Facts, Flags, ItemState};

use super::when;
use crate::studio::SuePaint;

/// The commands of this group that Auto Actions may record: all of them.
/// Auto Actions keep the name and run it again later.
pub(super) const RECORDABLE: &[&str] = &[
    "select.from_layer",
    "select.all",
    "select.none",
    "select.again",
    "select.invert",
    "select.expand",
    "select.shrink",
    "select.feather",
    "select.gamut",
    "select.add_layer",
    "select.subtract_layer",
    "select.to_layer",
    "select.from_selection_layer",
    "select.quick_mask",
    "select.vectors_overlapping",
    "select.vectors_within",
];

/// The commands of this group that leave the canvas (quit, print, open a
/// system dialog or a browser): none. Expand, Shrink, Blur Border and
/// Color Gamut open a dialog of the studio's own, which Esc closes.
pub(super) const LEAVES_CANVAS: &[&str] = &[];

/// `true` when `a` and `b` are one name (a `const` comparison).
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

/// `true` when `list` holds `name`.
const fn holds(list: &[&str], name: &str) -> bool {
    let mut at = 0;
    while at < list.len() {
        if same(list[at], name) {
            return true;
        }
        at += 1;
    }
    false
}

/// The flags the lists above give `name`.
const fn flags_of(name: &str) -> Flags {
    let mut flags = Flags::NONE;
    if holds(RECORDABLE, name) {
        flags = flags.with(Flags::RECORDABLE);
    }
    if holds(LEAVES_CANVAS, name) {
        flags = flags.with(Flags::LEAVES_CANVAS);
    }
    flags
}

/// A command of this group: its name, label, icon, run and state, with
/// the flags of the lists above.
const fn c(
    name: &'static str,
    label: &'static str,
    icon: &'static str,
    run: fn(&mut SuePaint, &mut AppletContext<'_>, Call<'_>),
    state: fn(&SuePaint, &Facts<'_>, Call<'_>) -> ItemState,
) -> Command<SuePaint> {
    Command::new(name, label, "select", run)
        .icon(icon)
        .state(state)
        .with(flags_of(name))
}

pub(super) const COMMANDS: &[Command<SuePaint>] = &[
    c(
        "select.from_layer",
        "create-selection-from-layer",
        "layers",
        stub,
        unavailable,
    ),
    c("select.all", "select-all", "select-all", stub, unavailable).keys("Ctrl+A"),
    c("select.none", "deselect", "deselect", stub, unavailable).keys("Ctrl+D"),
    c("select.again", "reselect", "reload", stub, unavailable).keys("Ctrl+Shift+D"),
    c(
        "select.invert",
        "invert-selected-area-2",
        "select-invert",
        stub,
        unavailable,
    )
    .keys("Ctrl+Shift+I or Shift+F7"),
    c(
        "select.expand",
        "expand-selected-area-ellipsis",
        "select-expand",
        stub,
        unavailable,
    ),
    c(
        "select.shrink",
        "shrink-selected-area-ellipsis",
        "select-shrink",
        stub,
        unavailable,
    ),
    c(
        "select.feather",
        "blur-border-ellipsis",
        "tool-blend",
        stub,
        unavailable,
    ),
    c(
        "select.gamut",
        "select-color-gamut-ellipsis",
        "tool-auto-select",
        stub,
        unavailable,
    ),
    c(
        "select.add_layer",
        "add-selection",
        "plus",
        stub,
        unavailable,
    ),
    c(
        "select.subtract_layer",
        "remove-selection",
        "minus",
        stub,
        unavailable,
    ),
    c(
        "select.to_layer",
        "convert-to-selection-layer",
        "layer-new",
        stub,
        unavailable,
    ),
    c(
        "select.from_selection_layer",
        "convert-selection-layer-to-selection",
        "tool-select",
        stub,
        unavailable,
    ),
    c(
        "select.quick_mask",
        "quick-mask",
        "layer-mask",
        stub,
        unavailable,
    ),
    c(
        "select.vectors_overlapping",
        "select-overlapping-vectors",
        "tool-operation",
        stub,
        unavailable,
    ),
    c(
        "select.vectors_within",
        "select-vectors-within-area",
        "tool-operation",
        stub,
        unavailable,
    ),
];

// Stubs: the items stay, greyed out, and running one does nothing.

fn unavailable(_: &SuePaint, _: &Facts<'_>, _: Call<'_>) -> ItemState {
    when(false)
}

fn stub(_: &mut SuePaint, _: &mut AppletContext<'_>, _: Call<'_>) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lists_name_commands_of_this_group_and_set_their_flags() {
        let names: Vec<&str> = COMMANDS.iter().map(|command| command.name).collect();
        for name in RECORDABLE.iter().chain(LEAVES_CANVAS) {
            assert!(names.contains(name), "{name} is no Select command");
        }
        for command in COMMANDS {
            assert_eq!(
                command.flags.has(Flags::RECORDABLE),
                RECORDABLE.contains(&command.name),
                "{}",
                command.name
            );
            assert_eq!(
                command.flags.has(Flags::LEAVES_CANVAS),
                LEAVES_CANVAS.contains(&command.name),
                "{}",
                command.name
            );
            assert_eq!(command.group, "select");
        }
        assert!(!same("select.all", "select.al"));
        assert!(!same("select.all", "select.alm"));
        assert!(same("select.all", "select.all"));
    }

    #[test]
    fn every_entry_has_a_label_and_an_icon_of_the_shared_set() {
        let _english = sue_lang::scope(sue_lang::ENGLISH);
        for command in COMMANDS {
            assert!(
                sue_wm::icons::Icon::from_name(command.icon).is_some(),
                "{}: no icon {:?}",
                command.name,
                command.icon
            );
            assert!(
                sue_lang::has("paint", command.label),
                "{}: {}",
                command.name,
                command.label
            );
        }
        let label = |name: &str| super::super::registry().label(name);
        assert_eq!(
            label("select.vectors_overlapping").as_deref(),
            Some("Select Overlapping Vectors")
        );
        assert_eq!(
            label("select.vectors_within").as_deref(),
            Some("Select Vectors Within Area")
        );
    }

}
