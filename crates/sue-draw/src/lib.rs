//! # sue-draw: ghost strokes that become fitted lines
//!
//! A stroke is pixels while the pen is down and an editable, vector-like
//! line afterward.
//!
//! - The **ghost stroke** ([`GhostStroke`]) is the raw truth of what the pen
//!   did: an ordered list of dabs ([`Dab`]), stamped on the canvas as
//!   ordinary pixels while drawing.
//! - The **fitted line** ([`FittedLine`]) is a short list of knots
//!   ([`Knot`]) with one cubic curve between neighbors. It is what gets
//!   edited, saved and re-rendered. Once a stroke is committed only the
//!   fitted line is kept, and every display is rendered from it, so the
//!   screen and the file always agree.
//!
//! The crate stands on the standard library alone: no window, no platform
//! code, no Sue crate. It is separate from the vector tool and the brush
//! engine, which it does not touch.
//!
//! - [`Fitter`]: builds the ghost stroke dab by dab and fits it in one
//!   forward pass, re-fitting only the open tail ([`fit`] does a whole
//!   stroke at once).
//! - [`FittedLine::render`]: forward-difference rendering into a
//!   [`Coverage`] buffer, smooth or pixel.
//! - [`FittedLine::handles`], [`FittedLine::pick`],
//!   [`FittedLine::move_handle`]: the knobs, with snapping ([`Snap`]) and
//!   the dirty rectangle of every edit.
//! - [`FittedLine::save`], [`FittedLine::load`]: storage.

mod fit;
mod geom;
mod ghost;
mod handles;
mod line;
mod options_engine;
mod render;
mod snap;
mod spans;
mod store;

pub use fit::{fit, Fitter, Settings};
pub use geom::{Coverage, IRect, Vec2};
pub use ghost::{Dab, GhostStroke};
pub use handles::{Handle, HandleId, HandleKind};
pub use line::{Cubic, FittedLine, Knot, Mode};
pub use options_engine::{BrushOption, Section, SectionKind, PIXTOR};
pub use snap::{pixel_center, Snap};
pub use spans::Span;
pub use store::LoadError;
