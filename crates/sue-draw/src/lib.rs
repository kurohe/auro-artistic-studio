//! # sue-draw: strokes fitted as lines
//!
//! - [`Fitter`] takes a stroke dab by dab ([`Dab`]) and keeps a short
//!   [`FittedLine`] of it, re-fitting only the open tail.
//! - [`PenSim`] sizes a mouse stroke as a pen's pressure would.
//! - [`FittedLine::pixel_spans`] gives the pixels the line covers.
//!
//! The crate stands on the standard library alone: no window, no platform
//! code, no Sue crate.

// Core: the other folders build on these two.
#[path = "geometry/define_points_and_rects.rs"]
mod define_points_and_rects;
pub use define_points_and_rects::{IRect, Vec2};
pub(crate) use define_points_and_rects::pixel_center;
#[path = "vectors/shape_curves_from_knots.rs"]
mod shape_curves_from_knots;
pub use shape_curves_from_knots::{Cubic, FittedLine, Knot, Mode};
pub(crate) use shape_curves_from_knots::{for_each_piece, unit};

#[path = "vectors/run_lines_without_end.rs"]
mod run_lines_without_end;
pub use run_lines_without_end::EndlessLine;

#[path = "vectors/fit_and_fill_outlines.rs"]
mod fit_and_fill_outlines;
pub use fit_and_fill_outlines::{fill_outlines, fit_trace, fit_trace_line};

#[path = "vectors/trace_areas_as_vectors.rs"]
mod trace_areas_as_vectors;
pub use trace_areas_as_vectors::{vector_area, vector_outlines};

#[path = "vectors/remove_extra_knots.rs"]
mod remove_extra_knots;
#[path = "stroke/fit_pen_stroke_to_vectors.rs"]
mod fit_pen_stroke_to_vectors;
pub use fit_pen_stroke_to_vectors::{Dab, Fitter, Settings, live_settings};
#[path = "stroke/size_mouse_stroke_like_pen.rs"]
mod size_mouse_stroke_like_pen;
pub use size_mouse_stroke_like_pen::PenSim;

#[path = "pixels/fill_pixels_from_vectors.rs"]
mod fill_pixels_from_vectors;
pub use fill_pixels_from_vectors::Span;

#[path = "effects/choose_blend_mode.rs"]
mod choose_blend_mode;
pub use choose_blend_mode::BlendChoice;

#[path = "brush/list_brush_options.rs"]
mod list_brush_options;
pub use list_brush_options::{
    AUTO_SELECT, BLEND, BrushOption, CLOSE_FILL, ERASER, FILL, PICTOR, Section, SectionKind,
};
#[path = "brush/scale_settings_by_brush_size.rs"]
mod scale_settings_by_brush_size;
pub use scale_settings_by_brush_size::{dab_step, preview_tolerance, previews_as_pixels, size_across};
#[path = "brush/simplify_line_by_brush_size.rs"]
mod simplify_line_by_brush_size;
pub use simplify_line_by_brush_size::{dynamic_amount, simplify_line};
#[path = "brush/map_texture_along_stroke.rs"]
mod map_texture_along_stroke;
pub use map_texture_along_stroke::map_texture;

#[path = "pixels/store_sparse_chunks.rs"]
mod store_sparse_chunks;
pub use store_sparse_chunks::{CHUNK, ChunkAt, LEVELS, Plane, Rgba, level_for};
