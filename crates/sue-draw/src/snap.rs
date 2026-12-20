//! Snapping: how knobs land on pixel centers (pixel art) or on a grid.

use crate::geom::Vec2;

/// Where a dragged knob lands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Snap {
    /// No snapping.
    Off,
    /// To the nearest pixel center; the radius to whole or half pixel steps.
    Pixel,
    /// To a grid of `step` pixels when within `attract` pixels of a grid point.
    /// The radius uses the same step and attraction.
    Grid { step: f32, attract: f32 },
}

/// The center of the pixel that holds `p`.
pub fn pixel_center(p: Vec2) -> Vec2 {
    Vec2::new(p.x.floor() + 0.5, p.y.floor() + 0.5)
}

impl Snap {
    pub fn point(&self, p: Vec2) -> Vec2 {
        match *self {
            Snap::Off => p,
            Snap::Pixel => pixel_center(p),
            Snap::Grid { step, attract } => {
                if step <= 0.0 {
                    return p;
                }
                let g = Vec2::new((p.x / step).round() * step, (p.y / step).round() * step);
                if (p - g).len2() <= attract * attract {
                    g
                } else {
                    p
                }
            }
        }
    }

    pub fn radius(&self, r: f32) -> f32 {
        match *self {
            Snap::Off => r.max(0.0),
            Snap::Pixel => ((r * 2.0).round() / 2.0).max(0.5),
            Snap::Grid { step, attract } => {
                if step <= 0.0 {
                    return r.max(0.0);
                }
                let g = (r / step).round() * step;
                (if (r - g).abs() <= attract { g } else { r }).max(0.0)
            }
        }
    }
}
