//! What follows from brush size: size on screen, dab spacing, preview.

/// The brush size in picture pixels: a screen-sized tip keeps its size on screen at any `zoom`.
pub fn size_across(size: f32, screen_size: bool, zoom: f32) -> f32 {
    if screen_size { size / zoom.max(0.01) } else { size }
}

/// The distance between dabs as a share of the brush size, and the least it goes down to (one picture pixel).
const STEP_PER_SIZE: f32 = 0.05;

/// The distance between the dabs laid along a move for a brush `size` across, in picture pixels.
pub fn dab_step(size: f32) -> f32 {
    (size * STEP_PER_SIZE).max(1.0)
}

/// The share of the brush size the preview's flat pieces may stray from the curve, and the least of that, in pixels.
const PREVIEW_PER_SIZE: f32 = 0.02;
const PREVIEW_LEAST: f32 = 0.5;

/// Brushes under this size across are previewed through the pixel filter; from it up the preview is the plain vector.
const PIXEL_FILTER_BELOW: f32 = 50.0;

/// A small brush, and every see-through stroke, is previewed by its pixels.
pub fn previews_as_pixels(size: f32, opacity: f32) -> bool {
    size < PIXEL_FILTER_BELOW || opacity < 1.0
}

/// How far the preview's flat pieces may stray from the curve, in pixels.
pub fn preview_tolerance(size: f32) -> f32 {
    (size * PREVIEW_PER_SIZE).max(PREVIEW_LEAST)
}

#[cfg(test)]
mod brush_size_tests {
    use super::*;

    #[test]
    fn dabs_are_spaced_by_the_brush() {
        assert_eq!(dab_step(2.0), 1.0);
        assert!(dab_step(200.0) >= 10.0);
    }
}
