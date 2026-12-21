//! # sue-draw: strokes fitted as lines
//!
//! - [`Fitter`] takes a stroke dab by dab ([`Dab`]) and keeps a short
//!   [`FittedLine`] of it, re-fitting only the open tail.
//! - [`FittedLine::pixel_spans`] gives the pixels the line covers.
//!
//! The crate stands on the standard library alone: no window, no platform
//! code, no Sue crate.

mod fit;
mod geom;
mod line;
mod options_engine;
mod render;
mod spans;

pub use fit::{Dab, Fitter, Settings};
pub use geom::{IRect, Vec2};
pub use line::{Cubic, FittedLine, Knot, Mode};
pub use options_engine::{BrushOption, Section, SectionKind, PIXTOR};
pub use spans::Span;
