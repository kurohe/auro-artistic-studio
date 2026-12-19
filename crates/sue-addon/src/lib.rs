//! Sue's own add-ons for Home, in plain Rust.
//!
//! Each is a type that implements [`sue_wm::HubAddon`], in a file of its
//! own here. To add one: write the file, add `mod yourthing;` below and one
//! line to [`register_all`]. The `sue` program calls [`register_all`] once
//! before its window opens. There is no loader, no protocol and no second
//! program.

/// Text from the language database's `wm` namespace.
macro_rules! tr {
    ($($arg:tt)*) => { sue_lang::tr!("wm", $($arg)*) };
}

mod welcome;

/// Registers every add-on of this crate. Call it once, before the window
/// opens.
pub fn register_all() {
    sue_wm::register_hub_addon(Box::new(welcome::Welcome::default()));
}
