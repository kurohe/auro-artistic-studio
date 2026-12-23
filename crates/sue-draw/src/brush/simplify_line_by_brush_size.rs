//! How much Simplify a brush size gets, and applying it.

use crate::FittedLine;

/// The most a simplified line may stray from the drawn one, as a share of the brush width at that knot (its radius, for the width of the stroke).
const MAX_DRIFT: f32 = 0.30;

/// The most Simplify can be, in percent.
const SIMPLIFY_MAX: f32 = 100.0;

/// Simplify percent for each pixel of brush size.
const SIMPLIFY_PER_PIXEL: f32 = 0.75;
/// The least and the most Simplify a brush size gives, in percent.
const SIMPLIFY_RANGE: (f32, f32) = (15.0, 70.0);

/// The Simplify (percent) for a brush `size` across: it grows with the size, within [`SIMPLIFY_RANGE`].
pub fn dynamic_amount(size: f32) -> f32 {
    (size * SIMPLIFY_PER_PIXEL).clamp(SIMPLIFY_RANGE.0, SIMPLIFY_RANGE.1)
}

/// `source` with fewer knots.
pub fn simplify_line(source: &FittedLine, amount: f32) -> FittedLine {
    let strength = (amount / SIMPLIFY_MAX).clamp(0.0, 1.0);
    if strength <= 0.0 {
        return source.clone();
    }
    let drift = MAX_DRIFT * strength.sqrt();
    // The share of the radius: a share of the width is twice a share of the radius for position, one for the radius itself.
    source.simplified_relative(2.0 * drift, drift)
}
