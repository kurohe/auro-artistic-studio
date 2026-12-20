//! The ghost stroke: the raw truth of what the pen did.

use crate::geom::{Coverage, IRect, Vec2};
use crate::line::Mode;
use std::ops::Range;

/// One stamp of the brush.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dab {
    pub center: Vec2,
    pub radius: f32,
}

impl Dab {
    /// A dab from the brush diameter and the pen pressure (`0.0..=1.0`).
    pub fn from_pen(center: Vec2, brush_size: f32, pressure: f32) -> Self {
        Self { center, radius: 0.5 * brush_size * pressure.clamp(0.0, 1.0) }
    }

    pub fn bounds(&self, grow: f32) -> IRect {
        let r = Vec2::new(self.radius, self.radius);
        IRect::from_bounds(self.center - r, self.center + r, grow)
    }
}

/// An ordered list of dabs. While drawing, the studio stamps them as
/// ordinary pixels (the ghost pixels); [`GhostStroke::stamp`] gives the
/// same pixels for tests and for the pixel-mode repair step.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GhostStroke {
    pub(crate) dabs: Vec<Dab>,
}

impl GhostStroke {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn push(&mut self, d: Dab) {
        self.dabs.push(d);
    }
    pub fn len(&self) -> usize {
        self.dabs.len()
    }
    pub fn is_empty(&self) -> bool {
        self.dabs.is_empty()
    }
    pub fn dabs(&self) -> &[Dab] {
        &self.dabs
    }

    /// Bounds of the dabs in `range`, grown by `grow`.
    pub fn bounds(&self, range: Range<usize>, grow: f32) -> IRect {
        self.dabs[range].iter().fold(IRect::EMPTY, |acc, d| acc.union(d.bounds(grow)))
    }

    /// Stamps the dabs in `range` into `cov` (clipped to `cov`'s rectangle).
    ///
    /// Pixel mode: a pixel is on when its center is within the radius; a dab
    /// of half a pixel or less turns on only the pixel that holds its center.
    /// Smooth mode: coverage is the radius minus the distance plus one half.
    pub fn stamp(&self, range: Range<usize>, mode: Mode, cov: &mut Coverage) {
        let rect = cov.rect();
        for d in &self.dabs[range] {
            if mode == Mode::Pixel && d.radius <= 0.5 {
                cov.raise(d.center.x.floor() as i32, d.center.y.floor() as i32, 1.0);
                continue;
            }
            let b = d.bounds(1.0).intersect(rect);
            for y in b.y0..b.y1 {
                for x in b.x0..b.x1 {
                    let e = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - d.center;
                    let d2 = e.len2();
                    match mode {
                        Mode::Pixel => {
                            if d2 <= d.radius * d.radius {
                                cov.raise(x, y, 1.0);
                            }
                        }
                        Mode::Smooth => {
                            let v = (d.radius - d2.sqrt() + 0.5).clamp(0.0, 1.0);
                            if v > 0.0 {
                                cov.raise(x, y, v);
                            }
                        }
                    }
                }
            }
        }
    }
}
