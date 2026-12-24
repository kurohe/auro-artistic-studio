//! The brushes of the picture studios.
//!
//! The [`Tip`] a sub tool keeps its settings in (what the Tool Property
//! palette edits) lives in [`tip`]. Painting is to be rebuilt on `sue-draw`.

#[path = "keep_brush_settings.rs"]
pub mod tip;

pub use tip::{
    AntiAlias, Copy2D, Dynamics, Finish, Jitter, SAME, Sample, TAP_SECONDS, TILE,
    TILT_TURN_LEAST, TaperMode, Tip, TipShape, copied, register_shape, shape, shapes, symmetry,
    tilt_turn,
};
