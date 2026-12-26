//! # sue-paint: Sue Paint, the painting and illustration studio
//!
//! Sue Paint fills Sue's page with a painting workspace: its menus in Sue's
//! top bar after the Sue button, a command bar, the tool palette with sub tools and their properties, a
//! color wheel, color sets, brush size sliders, tabs of open canvases, a
//! navigator, a layer palette and a timeline. Menu items whose feature is
//! not built yet are grayed out, so the menus show where it is heading.
//!
//! It follows the backbone ([`sue_core`], [`sue_model`]):
//!
//! - A picture is the shared layered-picture shape of
//!   [`sue_model::picture`]: an entity in the arena with its layers as
//!   ordered children, so it saves inside the `.auro` project with
//!   everything else and other features can read it.
//! - Every change goes through the global undo history: brush strokes,
//!   fills and filters as [`sue_core::txn::RasterEdit`]s holding only the
//!   tiles they touched, layer changes as the backbone's generic edits.
//! - Layers blend with the shared [`sue_model::BlendMode`]s, so a picture
//!   looks the same wherever Sue shows it.
//! - Opening and exporting go through the format registry of `sue-io`.
//!
//! The brush engine ([`brush`]), compositing ([`composite`]), selections
//! ([`select`]), fills ([`fill`]) and filters ([`filters`]) are plain
//! functions over pixels with their own tests, in the picture engine
//! ([`sue_picture`], re-exported here); the studio ([`SuePaint`]) ties
//! them to the interface.

/// Text from the language database's `paint` namespace (Sue Paint).
macro_rules! tr {
    ($($arg:tt)*) => { sue_lang::tr!("paint", $($arg)*) };
}

/// `text`, kept in English in a table or in data (a tool's default name),
/// in the language in use; a name someone typed stays theirs.
pub(crate) fn localize(text: &str) -> String {
    sue_lang::translate("paint", text)
}

#[path = "automation/define_bar_items.rs"]
mod bar_items;
#[path = "canvas/define_the_canvas.rs"]
mod canvas;
#[path = "files/read_and_write_suepaint.rs"]
pub mod suepaint;
#[path = "files/read_and_write_sue_projects.rs"]
pub mod sue_project;
#[path = "files/exchange_clip_files.rs"]
pub mod clip_io;
#[path = "color/keep_color_sets.rs"]
mod colorsets;
#[path = "comic/make_comic_pages.rs"]
mod comic;
#[path = "workspace/register_commands.rs"]
mod commands;
#[path = "workspace/open_dialogs.rs"]
mod dialogs;
#[path = "workspace/arrange_docked_palettes.rs"]
mod dock;
#[path = "workspace/keep_extra_settings.rs"]
mod extras;
#[path = "color/edit_gradient_bar.rs"]
mod gradient_bar;
#[path = "rulers/draw_grid.rs"]
pub mod grid;
#[path = "workspace/show_in_hub.rs"]
pub mod hub;
#[path = "workspace/draw_icons.rs"]
mod icons;
#[path = "automation/look_up_keys.rs"]
mod key_lookup;
#[path = "automation/place_launcher_buttons.rs"]
mod launchers;
#[path = "workspace/style_the_layout.rs"]
mod layout_style;
#[path = "text/type_lettering.rs"]
mod lettering;
#[path = "materials/edit_material_properties.rs"]
mod material_props;
#[path = "materials/manage_materials.rs"]
pub mod materials;
#[path = "workspace/build_menus.rs"]
mod menus;
#[path = "workspace/adapt_to_mobile.rs"]
mod mobile;
#[path = "automation/set_modifier_keys.rs"]
mod modifier_keys;
#[path = "workspace/lay_out_panels.rs"]
mod panels;
#[path = "workspace/keep_preferences.rs"]
mod prefs;
#[path = "workspace/offer_simple_mode.rs"]
pub mod simple;
#[path = "workspace/define_the_studio.rs"]
mod studio;
#[path = "workspace/switch_studio_mode.rs"]
pub mod studio_mode;
#[path = "navigation/keep_sub_view.rs"]
mod subview;
#[path = "transform/transform_layers.rs"]
mod transform_ui;
#[path = "navigation/move_the_view.rs"]
pub mod view;

#[path = "layers/find_layers_by_id.rs"]
mod find_layers;

#[path = "three_d/pose_imported_models.rs"]
mod posing;

#[path = "three_d/bridge.rs"]
pub mod three_d;

// The studio's 3D implementation uses the short `crate::three` path.
// Keep `three_d` as the public boundary and expose the same bridge under
// the path used by the layer, rendering and tool code.
pub use three_d as three;


// The picture engine moved to `sue-picture`; these keep every
// `crate::brush::Tip` and `sue_paint::composite::flatten` path working.
// Timeline remains switched off. The 3D engine lives in the standalone sue-3d crate.
pub use sue_picture::{
    blend,
    brush,
    color,
    colorize,
    composite,
    correct,
    decoration,
    doc,
    effects,
    fill,
    filters,
    gradient_map,
    light_table,
    manga,
    print,
    proof,
    psd_io,
    quick,
    rulers,
    select,
    templates,
    timelapse,
    tools,
    warp,
};
// Private in Sue Paint before the move, so private here still.
use sue_picture::comps;

pub use bar_items::bar_button_rect;
pub use commands::registry;
pub use launchers::shown_buttons;
pub use menus::menus;
pub use studio::{
    ID, StrokeSeen, SuePaint, ViewSeen, canvas_probed, export_at_once,
    hold_export_starts, hold_exports_to, last_stroke, last_view, mirror, probe_canvas,
};

/// Makes the sample illustration the self-check and snapshots open.
///
/// PLACEHOLDER: the artwork is not written yet, so nothing is made and
/// this returns `None`.
pub fn sample_picture(
    _cx: &mut sue_wm::AppletContext<'_>,
    _width: u32,
    _height: u32,
) -> Option<sue_core::EntityId> {
    None
}

#[cfg(test)]
mod language_tests {

}
