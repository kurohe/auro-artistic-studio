//! # sue-wm: Sue's shell
//!
//! Every studio, tool and window is a [`SueApplet`] registered at runtime
//! with the [`Launchpad`]. The [`Shell`] draws Sue's window with egui: a top
//! bar with the Sue button in its corner (the Sue menu, a
//! [`MenuBar::dropdown`]) followed by the open studio's or tool's menus,
//! the page under it (the Hub, a box for every studio and tool with a pin
//! that opens one at launch, or the studio or tool itself), a status bar,
//! a fuzzy command [`Palette`] and the Settings window.
//!
//! Every moving part is a [`SpringDamper`] (`F = -kx - cv`) stepped with the
//! real frame time; [`solve_layout`] places the bars and the page for every
//! form factor, and [`FrameScheduler`] keeps the frame cap of the hardware
//! profile. The [`Theme`] binds the rice palette into egui's style. Text
//! fields edit the arena in place through [`ArenaText`] and become undo
//! steps through [`Typing`] (backbone rule 2).
//!
//! Every string the shell shows comes from the language database
//! (`sue-lang`, namespace `wm`), in the language [`lang`] picks for Sue or
//! for the studio or tool being drawn.
//!
//! Specification: `HUMANZ.md` §3.2 to §3.6.

/// Text from the language database's `wm` namespace.
macro_rules! tr {
    ($($arg:tt)*) => { sue_lang::tr!("wm", $($arg)*) };
}

#[path = "applets/define_the_applet_contract.rs"]
mod applet;
#[path = "applets/describe_the_running_system.rs"]
mod catalog;
#[path = "widgets/pick_colors.rs"]
mod color_pick;
#[path = "commands/register_studio_commands.rs"]
pub mod commands;
#[path = "settings/read_window_settings.rs"]
mod config;
#[path = "window_layout/track_what_covers_what.rs"]
pub mod cover;
#[path = "appearance/adjust_interface_density.rs"]
mod density;
#[path = "docking/dock_studio_palettes.rs"]
pub mod dock;
#[path = "errors/list_shell_errors.rs"]
mod error;
#[path = "export/show_export_settings.rs"]
pub mod export;
#[path = "files/list_the_files_browser.rs"]
pub mod files;
#[path = "fonts/keep_the_font_library.rs"]
pub mod fonts;
#[path = "icons/define_the_icon_set.rs"]
pub mod icons;
#[path = "export/convert_files_in_batches.rs"]
pub mod job_list;
#[path = "commands/match_riced_keybinds.rs"]
pub mod keys;
#[path = "language/pick_each_language.rs"]
mod lang;
#[path = "applets/register_and_launch_applets.rs"]
mod launchpad;
#[path = "window_layout/place_bars_and_page.rs"]
mod layout;
#[path = "menus/draw_menu_bars.rs"]
mod menubar;
#[path = "packages/show_optional_packages.rs"]
pub mod packages;
#[path = "command_palette/search_actions_fuzzily.rs"]
mod palette;
#[path = "window_layout/draw_only_dirty_frames.rs"]
mod scheduler;
#[path = "shell/run_the_sue_window.rs"]
mod shell;
#[path = "commands/offer_shortcuts_as_settings.rs"]
pub mod shortcuts;
#[path = "window_layout/step_spring_physics.rs"]
mod spring;
#[path = "start_page/draw_start_pages.rs"]
pub mod start;
#[path = "editing/edit_text_in_the_arena.rs"]
mod text;
#[path = "appearance/bind_the_theme_to_egui.rs"]
mod theme;
#[path = "transfers/track_data_transfers.rs"]
mod transfers;
#[path = "audio/play_shared_audio.rs"]
mod transport;
#[path = "ui/list_the_design_system.rs"]
pub mod ui;
#[path = "widgets/draw_shared_widgets.rs"]
pub mod widgets;
#[path = "editing/remember_recent_work.rs"]
mod work;
#[path = "editing/undo_world_changes.rs"]
mod world;

pub use applet::HubPlace;
pub use applet::{
    AppletContext, AppletError, AppletId, AppletManifest, AppletRole, FilePick, FileTemplate,
    FileType, PaletteEntry, ShellRequest, ShellView, SueAction, SueApplet, Tick, sue_menu,
};
pub use catalog::{
    Catalog, Choice, CommandButton, InfoTable, KeyCommand, KeyGroup, KeyMap, Property,
    PropertyGroup, SettingsGroup, SettingsItem, SettingsPage,
};
pub use color_pick::{
    ColorPick, ColorPopup, PopupClose, alpha_bar, checker_fill, color_button, color_popup_at,
    color_square, color_wheel, color_wheel_sized, hsv_of, rgb_of, swatch,
};
pub use commands::{Call, Command, CommandRegistry, Facts, Flags};
pub use config::{
    CARET_GLIDE_KEY, Keymap, SMOOTH_CARET_KEY, WmConfig, register_rice, rice_declarations,
};
pub use error::WmError;
pub use export::{ExportDialog, ExportPage, PictureSettings, SizeMode, SoundSettings};
pub use job_list::{JobList, JobListRequest, JobOutput, RunSummary, Start};
pub use lang::{
    LANGUAGE_KEY, applet_language, applet_language_choices, language_declaration, language_key,
    rice_section, sue_language, sue_language_choices,
};
pub use launchpad::{AppletFactory, Applets, Launchpad};
pub use layout::{
    LayoutMetrics, LayoutRequest, LayoutSolution, bar_height, sheet_rect, solve_layout,
};
pub use menubar::{ItemState, Menu, MenuBar, MenuItem, context_items};
pub use menubar::{Skeleton, Slot, note_coming_later, note_needs_selection};
pub use palette::{Palette, PaletteOutcome, fuzzy_score};
pub use scheduler::{Damage, FrameScheduler, FrameTicket, RenderDemand};
pub use shell::view_key;
pub use shell::{
    HUB_HOME, HUB_LAYOUT_KEY, HUB_ORDER_KEY, HubButton, HubHost, HubRow, INTERFACE_KEY, PHONE_FRAME_KEY, PIN_KEY,
    Shell, ShellIo, pinned, profile_label,
};
pub use spring::{SpringDamper, SpringMode, SpringParams};
pub use text::{ArenaText, TYPING_PAUSE, Typing};
pub use theme::{COLOR_KEYS, Theme};
pub use transfers::{Transfer, TransferKind, TransferState, Transfers};
pub use transport::{Clip, ClipSource, Transport, pcm_of};
pub use work::{Autosave, Kept, LabelEdit, RecentFile, WorkList, ago, unix_now};
pub use world::{ArenaEdit, Batch, RiceEdit, World};
