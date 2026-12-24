//! Add-ons for Sue's Home: your own Rust code, built into the program.
//!
//! An add-on is a small type that implements [`HubAddon`]. It either adds
//! buttons to the Start panel (the merged Welcome, New and Open panel) or
//! becomes a window of its own: a dockable panel on Home that tabs,
//! resizes and keeps its place like every other panel.
//!
//! This crate is only the interface: it does not know Sue's window. The
//! window names its own theme, requests and icons by implementing [`Host`]
//! (`sue_wm::HubHost`), and an add-on is written for that host:
//! `impl HubAddon<sue_wm::HubHost> for MyAddon`.
//!
//! Add-ons live in this crate, one folder each under `src/`, and are found
//! when it is built: one file in the folder has
//! `pub(crate) fn addon<H: WindowHost>() -> Box<dyn HubAddon<H>>`.
//! An add-on that is the Start panel ([`AddonPlace::StartPanel`], or the id
//! [`START_ID`]) replaces the whole Start panel, so the welcome area can be
//! yours.

/// How many window add-ons Home can hold (more are ignored).
pub const MAX_WINDOWS: usize = 8;

/// The id of the Start panel. An add-on with this id is the Start panel.
pub const START_ID: &str = "start";

// Core: the other folders (features) build on `core/`.
#[path = "core/describe_host_window.rs"]
mod describe_host_window;
pub use describe_host_window::{Host, WindowHost};

#[path = "core/collect_addon_requests.rs"]
mod collect_addon_requests;
pub use collect_addon_requests::{AddonCx, Asked, ShellButton};

#[path = "core/define_hub_addon.rs"]
mod define_hub_addon;
pub use define_hub_addon::{AddonPlace, HubAddon, is_start_panel};

#[path = "core/register_and_take_addons.rs"]
mod register_and_take_addons;
pub use register_and_take_addons::{register, take_registered};

// Every other folder of `src/` is an add-on, found by `build.rs`: add a
// folder to add one, delete it to remove it.
include!(concat!(env!("OUT_DIR"), "/addons.rs"));
