//! # sue-picture: the picture engine
//!
//! Everything that works on a layered picture without a window: the
//! picture document over [`sue_model::picture`] ([`doc`]), compositing
//! ([`composite`]), the brush engine ([`brush`]), selections ([`select`]),
//! fills ([`fill`]), filters ([`filters`]), transforms and warps, vector
//! lines, rulers, comic frames and balloons, animation and the camera,
//! 3D layers, print and proof settings, PSD files and time-lapse. They
//! are plain functions over the arena and its pixels with their own
//! tests.
//!
//! Sue Paint is the studio on top of it and re-exports these modules, so
//! `sue_paint::composite` and `sue_picture::composite` are the same.
//! Other studios use the engine directly: Sue Writer shows a picture
//! through [`composite::preview`] without depending on Sue Paint.
//!
//! The engine has no interface code of its own (it calls neither `egui`
//! nor `sue-wm`) and depends on no studio. Its messages stay in the
//! language database's `paint` namespace, where they were before the
//! engine left Sue Paint.

/// Text from the language database's `paint` namespace (Sue Paint).
macro_rules! tr {
    ($($arg:tt)*) => { sue_lang::tr!("paint", $($arg)*) };
}

/// `text`, kept in English in a table or in data (a tool's default name),
/// in the language in use; a name someone typed stays theirs.
pub(crate) fn localize(text: &str) -> String {
    sue_lang::translate("paint", text)
}

#[path = "animation/run_animation_timeline.rs"]
pub mod anim;
#[path = "brushes/blend_painted_pixels.rs"]
pub mod blend;
#[path = "brushes/group_brush_modules.rs"]
pub mod brush;
#[path = "animation/frame_shots_with_camera.rs"]
pub mod camera;
#[path = "color/pick_drawing_colors.rs"]
pub mod color;
#[path = "color/colorize_from_hints.rs"]
pub mod colorize;
#[path = "compositing/composite_picture_layers.rs"]
pub mod composite;
#[path = "document/save_layer_comps.rs"]
pub mod comps;
#[path = "filters/remove_dust.rs"]
pub mod correct;
#[path = "brushes/lay_decoration_shapes.rs"]
pub mod decoration;
#[path = "document/edit_pictures_in_arena.rs"]
pub mod doc;
#[path = "filters/apply_layer_effects.rs"]
pub mod effects;
#[path = "figures/pose_drawing_figures.rs"]
pub mod figure;
#[path = "selection/flood_fill_areas.rs"]
pub mod fill;
#[path = "filters/correct_tones_and_filter_pixels.rs"]
pub mod filters;
#[path = "color/map_brightness_to_gradients.rs"]
pub mod gradient_map;
#[path = "manga/build_comic_pages.rs"]
pub mod manga;
#[path = "three_d/load_3d_model_files.rs"]
pub mod model3d;
#[path = "files/lay_out_pages_for_print.rs"]
pub mod print;
#[path = "color/preview_color_profiles.rs"]
pub mod proof;
#[path = "files/exchange_photoshop_documents.rs"]
pub mod psd_io;
#[path = "filters/apply_one_click_looks.rs"]
pub mod quick;
#[path = "rulers/guide_strokes_with_rulers.rs"]
pub mod rulers;
#[path = "selection/mask_selected_areas.rs"]
pub mod select;
#[path = "shaping/snap_strokes_to_shapes.rs"]
pub mod smart;
#[path = "document/offer_canvas_templates.rs"]
pub mod templates;
#[path = "three_d/render_3d_layers.rs"]
pub mod three;
#[path = "animation/record_painting_timelapse.rs"]
pub mod timelapse;
#[path = "tools/define_tools_and_sub_tools.rs"]
pub mod tools;
#[path = "shaping/transform_layers_and_selections.rs"]
pub mod transform;
#[path = "shaping/warp_layers_with_pins.rs"]
pub mod warp;
