//! The add-ons that come with Sue, written as plain Rust in this folder and
//! built into it. To add one: write a file here that implements
//! [`HubAddon`](crate::HubAddon) and put one line in [`start`].
//! There is no loader, no protocol and no second program.

mod welcome;

/// Registers the add-ons of this folder (once per run).
pub(crate) fn start_once() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(start);
}

fn start() {
    crate::addon::register(Box::new(welcome::Welcome::default()));
}
