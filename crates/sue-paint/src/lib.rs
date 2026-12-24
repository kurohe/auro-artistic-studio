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
//!   ordered children, so it saves inside the `.sue` project with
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
#[path = "comic/type_lettering.rs"]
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

// The picture engine moved to `sue-picture`; these keep every
// `crate::brush::Tip` and `sue_paint::composite::flatten` path working.
pub use sue_picture::{
    anim, blend, brush, camera, color, colorize, composite, correct, decoration, doc, effects,
    figure, fill, filters, gradient_map, manga, model3d, print, proof, psd_io,
    quick, rulers, select, templates, three, timelapse, tools, warp,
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

use sue_core::EntityId;
use sue_wm::{AppletContext, ArenaEdit};

use crate::brush::Tip;
use crate::doc::NewPicture;

/// Would paint a stroke through `points`: nothing until painting is
/// rebuilt on `sue-draw`.
fn paint_path(
    _cx: &mut AppletContext<'_>,
    _layer: EntityId,
    _tip: Tip,
    _rgb: [f32; 3],
    _points: &[[f32; 2]],
    _label: &str,
) {
}

/// Creates a sample illustration of `width` by `height` (a soft colored
/// layer under an inked one), painted with the real brushes, every step
/// undoable. Used by the snapshots and the self-check. Returns the picture.
pub fn sample_picture(cx: &mut AppletContext<'_>, width: u32, height: u32) -> Option<EntityId> {
    let (edit, picture) = doc::create(&NewPicture {
        name: "Sample".to_owned(),
        width,
        height,
        ..NewPicture::default()
    })
    .ok()?;
    cx.apply(ArenaEdit(edit)).ok()?;
    let ink = doc::layers(&cx.world.arena, picture).last()?.id;
    let (spawn, color_layer) =
        doc::add_raster_layer(&cx.world.arena, picture, None, "Color".to_owned(), None).ok()?;
    cx.apply(ArenaEdit(spawn)).ok()?;
    // Keep the ink on top.
    if let Some(order) = doc::reorder(&cx.world.arena, picture, color_layer, 1) {
        cx.apply(ArenaEdit(order)).ok()?;
    }
    let (w, h) = (width as f32, height as f32);
    // The circles the ink draws (center, and radius as a share of the
    // width), each filled with flat color up to the middle of its ring:
    // a hard round brush a little over half the circle across, led once
    // around a path a little under half the circle out, covers it from
    // the middle to the ink's center line, so the color meets the line
    // with no pale gap inside it and no halo outside it.
    let circles = [
        ([0.34, 0.45], 0.1, [0.95, 0.55, 0.35]),
        ([0.62, 0.38], 0.08, [0.35, 0.6, 0.95]),
        ([0.5, 0.66], 0.09, [0.55, 0.85, 0.45]),
    ];
    for (center, radius, rgb) in circles {
        let radius = w * radius;
        let fill = Tip {
            size: radius * 1.08,
            hardness: 1.0,
            size_by: crate::brush::Dynamics::NONE,
            opacity_by: crate::brush::Dynamics::NONE,
            ..Tip::default()
        };
        let orbit = radius * 0.46;
        let points: Vec<[f32; 2]> = (0..=48)
            .map(|step| {
                let t = step as f32 / 48.0 * std::f32::consts::TAU;
                [
                    w * center[0] + t.cos() * orbit,
                    h * center[1] + t.sin() * orbit,
                ]
            })
            .collect();
        paint_path(cx, color_layer, fill, rgb, &points, "Fill");
    }
    let pen = Tip {
        size: (w / 160.0).max(2.0),
        ..Tip::default()
    };
    let wave: Vec<[f32; 2]> = (0..=96)
        .map(|step| {
            let t = step as f32 / 96.0;
            [
                w * (0.12 + 0.76 * t),
                h * (0.8 - 0.06 * (t * std::f32::consts::TAU * 2.0).sin()),
            ]
        })
        .collect();
    paint_path(cx, ink, pen, [0.08, 0.08, 0.1], &wave, "G-pen");
    for (center, radius) in [
        ([0.34, 0.45], 0.1),
        ([0.62, 0.38], 0.08),
        ([0.5, 0.66], 0.09),
    ] {
        let ring: Vec<[f32; 2]> = (0..=72)
            .map(|step| {
                let t = step as f32 / 72.0 * std::f32::consts::TAU;
                [
                    w * center[0] + t.cos() * w * radius,
                    h * center[1] + t.sin() * w * radius,
                ]
            })
            .collect();
        paint_path(cx, ink, pen, [0.08, 0.08, 0.1], &ring, "G-pen");
    }
    Some(picture)
}

#[cfg(test)]
mod language_tests {

}
