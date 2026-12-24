//! # sue-rice: the introspective theme and settings engine
//!
//! Parses the rice TOML file and turns every setting into a typed
//! [`RiceParameter`], inferring sliders, toggles, color pickers, dropdowns,
//! keybind recorders and shader pickers from the values and from each table's
//! `range`, `choices` and `kind`. [`SettingsTree::build`] produces the
//! Settings GUI descriptors, edits flow back through [`SetRiceValue`] (an
//! undoable transaction), and [`RiceSchema::to_toml`] writes the file back
//! with every untouched byte preserved.
//!
//! [`HardwareProfile`] lives here too, so the frame and shader budget is itself
//! riceable.
//!
//! Specification: `HUMANZ.md` §4.

#[path = "errors/report_rice_problems.rs"]
mod report_rice_problems;
#[path = "files/read_rice_lines.rs"]
mod read_rice_lines;
#[path = "settings/define_value_types.rs"]
mod define_value_types;
#[path = "settings/infer_setting_types.rs"]
mod infer_setting_types;
#[path = "settings/store_and_save_settings.rs"]
mod store_and_save_settings;
#[path = "screen/describe_settings_screen.rs"]
mod describe_settings_screen;
#[path = "hardware/set_frame_budgets.rs"]
mod set_frame_budgets;

pub use report_rice_problems::{RiceDiagnostic, RiceError};
pub use describe_settings_screen::{Control, SettingsSection, SettingsTree, SettingsWidget};
pub use infer_setting_types::{RiceDeclaration, RiceParameter};
pub use set_frame_budgets::{FrameBudget, HardwareProfile};
pub use store_and_save_settings::{RegisterOutcome, RiceEntry, RiceSchema, SetRiceValue, SetRiceValues};
pub use define_value_types::{Keybind, Keybinds, Rgba, RiceValue};

/// The rice Sue ships with. Its keys match the declarations of the engine
/// crates (tested in `sue-wm`).
pub const DEFAULT_RICE: &str = include_str!("../rice/default.toml");

/// File extensions recognised as shader sources.
pub const SHADER_EXTENSIONS: &[&str] = &[
    ".wgsl", ".glsl", ".hlsl", ".spv", ".metal", ".frag", ".vert", ".comp",
];
