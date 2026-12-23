//! Span, pixel_spans, segment_spans.

use crate::{FittedLine, IRect, Vec2, for_each_piece};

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

/// The rule of the minor axis, for lines of one pixel width or less: each
/// step along the major axis lights exactly one pixel, given to `lit`.
/// Pieces own the half-open run of pixel centers from their start to their
/// end, so a join never lights a column twice; `closed_end` closes the run.
fn thin_pixels(a: Vec2, b: Vec2, closed_end: bool, mut lit: impl FnMut(i32, i32)) {
    let d = b - a;
    let steep = d.y.abs() > d.x.abs();
    let (au, av, bu, bv) = if steep { (a.y, a.x, b.y, b.x) } else { (a.x, a.y, b.x, b.y) };
    let (du, dv) = (bu - au, bv - av);
    let mut put = |u: i32, v: i32| {
        let (x, y) = if steep { (v, u) } else { (u, v) };
        lit(x, y);
    };
    if du.abs() < 1e-9 {
        put(au.floor() as i32, av.floor() as i32);
        return;
    }
    let (k0, k1) = if du > 0.0 {
        let hi = if closed_end { (bu - 0.5).floor() } else { (bu - 0.5).ceil() - 1.0 };
        ((au - 0.5).ceil() as i32, hi as i32)
    } else {
        let lo = if closed_end { (bu - 0.5).ceil() } else { (bu - 0.5).floor() + 1.0 };
        (lo as i32, (au - 0.5).floor() as i32)
    };
    let slope = dv / du;
    for k in k0..=k1 {
        let v = av + (k as f32 + 0.5 - au) * slope;
        put(k, v.floor() as i32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Knot, Mode};

    #[test]
    fn spans_are_the_pixels_within_the_stroke() {
        let mut line = FittedLine::new(Mode::Pixel, TOL);
        line.knots.push(Knot::new(Vec2::new(5.0, 10.0), 3.0));
        line.knots.push(Knot::new(Vec2::new(25.0, 10.0), 3.0));
        let spans = line.pixel_spans(IRect::new(0, 0, 40, 20));
        for y in 0..20 {
            for x in 0..40 {
                let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
                let near = Vec2::new(cx.clamp(5.0, 25.0), 10.0);
                let inside = (Vec2::new(cx, cy) - near).len() <= 3.0;
                let lit = spans.iter().any(|s| s.y == y && x >= s.x0 && x < s.x1);
                assert_eq!(lit, inside, "pixel ({x}, {y})");
            }
        }
    }
}
