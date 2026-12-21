//! A fitted line as runs of pixels, worked out from its geometry: no
//! coverage buffer and no image. A pixel is in a run by the rules of
//! [`Mode::Pixel`] rendering.

use crate::geom::{IRect, Vec2};
use crate::line::FittedLine;
use crate::render::{for_each_piece, thin_pixels};

/// The pixels `x0..x1` of row `y`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Span {
    pub y: i32,
    pub x0: i32,
    pub x1: i32,
}

/// Curves are cut at least this finely, so a big brush shows no facets.
const TOL: f32 = 0.25;

impl FittedLine {
    /// The runs of pixels the line covers inside `clip`, sorted by row and
    /// never touching or overlapping.
    pub fn pixel_spans(&self, clip: IRect) -> Vec<Span> {
        let mut out = Vec::new();
        if clip.is_empty() {
            return out;
        }
        if self.knots.len() == 1 {
            let k = &self.knots[0];
            piece_spans(&mut out, clip, k.pos, k.radius, k.pos, k.radius, true);
        }
        let n = self.segment_count();
        for i in 0..n {
            let c = self.cubic(i);
            if c.bounds().intersect(clip).is_empty() {
                continue;
            }
            for_each_piece(&c, self.pos_tol.min(TOL), |a, ra, b, rb, end| {
                piece_spans(&mut out, clip, a, ra, b, rb, i + 1 == n && end);
            });
        }
        merge(&mut out);
        out
    }

    /// [`Self::pixel_spans`] of segment `i` alone, to be kept while the
    /// segment's [`FittedLine::cubic`] stays the same. Together the
    /// segments cover what the whole line does.
    pub fn segment_spans(&self, i: usize, clip: IRect) -> Vec<Span> {
        let mut out = Vec::new();
        let c = self.cubic(i);
        if !clip.is_empty() && !c.bounds().intersect(clip).is_empty() {
            let last = i + 1 == self.segment_count();
            for_each_piece(&c, self.pos_tol.min(TOL), |a, ra, b, rb, end| {
                piece_spans(&mut out, clip, a, ra, b, rb, last && end);
            });
        }
        merge(&mut out);
        out
    }
}

/// Sorts the runs by row and joins those that touch or overlap.
fn merge(out: &mut Vec<Span>) {
    out.sort_unstable();
    out.dedup_by(|next, kept| {
        let joins = next.y == kept.y && next.x0 <= kept.x1;
        if joins {
            kept.x1 = kept.x1.max(next.x1);
        }
        joins
    });
}

/// The runs of one straight piece with its two radii.
fn piece_spans(out: &mut Vec<Span>, clip: IRect, a: Vec2, ra: f32, b: Vec2, rb: f32, closed_end: bool) {
    let rmax = ra.max(rb).max(0.0);
    if rmax <= 0.5 + 1e-4 {
        thin_pixels(a, b, closed_end, |x, y| {
            if clip.contains(x, y) {
                out.push(Span { y, x0: x, x1: x + 1 });
            }
        });
        return;
    }
    let (ax, ay, bx, by) = (f64::from(a.x), f64::from(a.y), f64::from(b.x), f64::from(b.y));
    let (ra, rb) = (f64::from(ra), f64::from(rb));
    let (dx, dy, dr) = (bx - ax, by - ay, rb - ra);
    let len2 = dx * dx + dy * dy;
    let reach = f64::from(rmax) + 1.0;
    let first = ((ay.min(by) - reach).floor() as i32).max(clip.y0);
    let last = ((ay.max(by) + reach).ceil() as i32).min(clip.y1);
    for y in first..last {
        let cy = f64::from(y) + 0.5;
        // Pushes the pixels whose centers are in `lo..=hi`.
        let mut put = |lo: f64, hi: f64| {
            if lo > hi {
                return;
            }
            let x0 = ((lo - 0.5 - 1e-6).ceil() as i32).max(clip.x0);
            let x1 = ((hi - 0.5 + 1e-6).floor() as i32 + 1).min(clip.x1);
            if x0 < x1 {
                out.push(Span { y, x0, x1 });
            }
        };
        // The disc of radius `r` at (`px`, `py`), kept within `lo..=hi`.
        let mut disc = |px: f64, py: f64, r: f64, lo: f64, hi: f64| {
            let h2 = r * r - (cy - py) * (cy - py);
            if h2 >= 0.0 {
                put(lo.max(px - h2.sqrt()), hi.min(px + h2.sqrt()));
            }
        };
        let inf = f64::INFINITY;
        if len2 <= 1e-12 {
            disc(ax, ay, ra, -inf, inf);
            continue;
        }
        // The place along the piece is s = s0 + sx * (x - ax).
        let q = cy - ay;
        let (s0, sx) = (q * dy / len2, dx / len2);
        // Where s is 0 and where it is 1.
        let (at0, at1) = (ax - s0 / sx, ax + (1.0 - s0) / sx);
        let (lo, hi) = if sx > 0.0 {
            disc(ax, ay, ra, -inf, at0);
            disc(bx, by, rb, at1, inf);
            (at0, at1)
        } else if sx < 0.0 {
            disc(ax, ay, ra, at0, inf);
            disc(bx, by, rb, -inf, at1);
            (at1, at0)
        } else if s0 < 0.0 {
            disc(ax, ay, ra, -inf, inf);
            continue;
        } else if s0 > 1.0 {
            disc(bx, by, rb, -inf, inf);
            continue;
        } else {
            (-inf, inf)
        };
        // Between the ends: A X^2 + B X + C <= 0, with X = x - ax.
        let k = len2 + dr * dr;
        let qa = 1.0 - sx * sx * k;
        let qb = -2.0 * sx * (s0 * k + ra * dr);
        let qc = q * q - s0 * s0 * k - 2.0 * ra * dr * s0 - ra * ra;
        let mut within = |from: f64, to: f64| put(lo.max(ax + from), hi.min(ax + to));
        if qa.abs() < 1e-9 {
            if qb > 0.0 {
                within(-inf, -qc / qb);
            } else if qb < 0.0 {
                within(-qc / qb, inf);
            } else if qc <= 0.0 {
                within(-inf, inf);
            }
            continue;
        }
        let det = qb * qb - 4.0 * qa * qc;
        if det < 0.0 {
            if qa < 0.0 {
                within(-inf, inf);
            }
            continue;
        }
        let one = (-qb - det.sqrt()) / (2.0 * qa);
        let two = (-qb + det.sqrt()) / (2.0 * qa);
        if qa > 0.0 {
            within(one, two);
        } else {
            // A steep taper: outside the roots.
            within(-inf, two);
            within(one, inf);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Coverage;
    use crate::line::{Knot, Mode};

    #[test]
    fn spans_are_the_pixels_the_renderer_lights() {
        let mut seed = 7u32;
        let mut next = move |most: f32| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 16) as f32 / 65_536.0 * most
        };
        let clip = IRect::new(0, 0, 120, 90);
        let (mut differ, mut lit) = (0, 0);
        for round in 0..400 {
            let mut line = FittedLine::new(Mode::Pixel, TOL, TOL);
            let most = [0.5, 2.0, 8.0, 30.0][round % 4];
            for _ in 0..1 + round % 5 {
                let at = Vec2::new(next(120.0), next(90.0));
                line.knots.push(Knot::new(at, 0.3 + next(most)));
            }
            let mut cov = Coverage::new(clip);
            line.render(clip, &mut cov);
            let spans = line.pixel_spans(clip);
            for y in clip.y0..clip.y1 {
                for x in clip.x0..clip.x1 {
                    let ours = spans.iter().any(|s| s.y == y && x >= s.x0 && x < s.x1);
                    let theirs = cov.get(x, y) > 0.5;
                    lit += usize::from(theirs);
                    differ += usize::from(ours != theirs);
                }
            }
        }
        // Only centers that sit on the very edge may round apart.
        assert!(differ * 10_000 <= lit, "{differ} of {lit} differ");
    }
}
