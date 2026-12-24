//! # sue-type: the text a studio draws into pictures
//!
//! - [`raster`]: text drawn into pixels, across or in columns, with its
//!   caret places.
//! - [`caret`]: how a caret moves: it glides to its new place instead of
//!   jumping, and blinks only at rest.

#[path = "editor/glide_the_caret.rs"]
pub mod glide_the_caret;
#[path = "raster/draw_text_into_pixels.rs"]
pub mod draw_text_into_pixels;

// The short names other crates use.
pub use glide_the_caret as caret;
pub use draw_text_into_pixels as raster;
