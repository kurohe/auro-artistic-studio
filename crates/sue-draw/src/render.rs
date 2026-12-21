//! Rendering a fitted line into a coverage buffer.

use crate::geom::{Coverage, IRect, Vec2};
use crate::line::{Cubic, FittedLine, Mode};

/// The most straight pieces one segment is cut into.
const MAX_STEPS: u32 = 1024;

/// Closed-form piece count (section 2.6, step 1). With `M` the larger length
/// of the two second differences of the control points, the second
/// derivative of the cubic is at most `6 M`, so `n` straight pieces stay
/// within `0.75 M / n^2` of the curve. One square root, no recursion.
pub(crate) fn step_count(c: &Cubic, tol: f32) -> u32 {
    let m1 = (c.p[0] - c.p[1] * 2.0 + c.p[2]).len();
    let m2 = (c.p[1] - c.p[2] * 2.0 + c.p[3]).len();
    let m = m1.max(m2);
    let n = (0.75 * m / tol.max(1e-6)).sqrt().ceil();
    (n as u32).clamp(1, MAX_STEPS)
}

/// Walks a segment by forward differences (additions only, in `f64` so the
/// sums do not drift) and calls `f(a, ra, b, rb, last)` for each straight
/// piece. The last piece ends exactly on the last control point.
pub(crate) fn for_each_piece(c: &Cubic, tol: f32, mut f: impl FnMut(Vec2, f32, Vec2, f32, bool)) {
    let n = step_count(c, tol);
    let h = 1.0 / f64::from(n);
    let axis = |p0: f32, p1: f32, p2: f32, p3: f32| {
        let (p0, p1, p2, p3) = (f64::from(p0), f64::from(p1), f64::from(p2), f64::from(p3));
        let a = -p0 + 3.0 * p1 - 3.0 * p2 + p3;
        let b = 3.0 * p0 - 6.0 * p1 + 3.0 * p2;
        let cc = -3.0 * p0 + 3.0 * p1;
        let (h2, h3) = (h * h, h * h * h);
        (p0, a * h3 + b * h2 + cc * h, 6.0 * a * h3 + 2.0 * b * h2, 6.0 * a * h3)
    };
    let (mut fx, mut d1x, mut d2x, d3x) = axis(c.p[0].x, c.p[1].x, c.p[2].x, c.p[3].x);
    let (mut fy, mut d1y, mut d2y, d3y) = axis(c.p[0].y, c.p[1].y, c.p[2].y, c.p[3].y);
    let mut prev = c.p[0];
    let mut r_prev = c.r[0];
    for i in 0..n {
        fx += d1x;
        d1x += d2x;
        d2x += d3x;
        fy += d1y;
        d1y += d2y;
        d2y += d3y;
        let last = i + 1 == n;
        let next = if last { c.p[3] } else { Vec2::new(fx as f32, fy as f32) };
        let r_next = if last { c.r[1] } else { c.r[0] + (c.r[1] - c.r[0]) * ((i + 1) as f32 * h as f32) };
        f(prev, r_prev, next, r_next, last);
        prev = next;
        r_prev = r_next;
    }
}

/// Paints one straight piece with its two radii (a capsule).
pub(crate) fn paint_piece(cov: &mut Coverage, clip: IRect, a: Vec2, ra: f32, b: Vec2, rb: f32, mode: Mode, closed_end: bool) {
    let rmax = ra.max(rb).max(0.0);
    if mode == Mode::Pixel && rmax <= 0.5 + 1e-4 {
        paint_thin(cov, clip, a, b, closed_end);
        return;
    }
    let lo = Vec2::new(a.x.min(b.x), a.y.min(b.y));
    let hi = Vec2::new(a.x.max(b.x), a.y.max(b.y));
    let bb = IRect::from_bounds(lo, hi, rmax + 1.0).intersect(clip).intersect(cov.rect());
    let d = b - a;
    let len2 = d.len2();
    let inv = if len2 > 1e-12 { 1.0 / len2 } else { 0.0 };
    for y in bb.y0..bb.y1 {
        let cy = y as f32 + 0.5;
        for x in bb.x0..bb.x1 {
            let c = Vec2::new(x as f32 + 0.5, cy);
            let t = ((c - a).dot(d) * inv).clamp(0.0, 1.0);
            let e = c - (a + d * t);
            let r = ra + (rb - ra) * t;
            let d2 = e.len2();
            match mode {
                Mode::Pixel => {
                    if d2 <= r * r {
                        cov.raise(x, y, 1.0);
                    }
                }
                Mode::Smooth => {
                    let v = (r - d2.sqrt() + 0.5).clamp(0.0, 1.0);
                    if v > 0.0 {
                        cov.raise(x, y, v);
                    }
                }
            }
        }
    }
}

/// The rule of the minor axis, for lines of one pixel width or less. A
/// mostly horizontal piece measures the vertical distance only, a mostly
/// vertical one the horizontal distance only, so each step along the major
/// axis lights exactly one pixel, as in a classic integer line. Pieces own
/// the half-open run of pixel centers from their start to their end, so a
/// join never lights a column twice; the end of the whole line is closed.
fn paint_thin(cov: &mut Coverage, clip: IRect, a: Vec2, b: Vec2, closed_end: bool) {
    thin_pixels(a, b, closed_end, |x, y| {
        if clip.contains(x, y) {
            cov.raise(x, y, 1.0);
        }
    });
}

/// The pixels [`paint_thin`] lights, given to `lit` one at a time.
pub(crate) fn thin_pixels(a: Vec2, b: Vec2, closed_end: bool, mut lit: impl FnMut(i32, i32)) {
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

impl FittedLine {
    /// Paints segments `first..last` (last exclusive) into `cov`, inside `clip`.
    pub fn render_segments(&self, first: usize, last: usize, clip: IRect, cov: &mut Coverage) {
        let n = self.segment_count();
        let clip = clip.intersect(cov.rect());
        if clip.is_empty() {
            return;
        }
        if self.knots.len() == 1 {
            let k = &self.knots[0];
            paint_piece(cov, clip, k.pos, k.radius, k.pos, k.radius, self.mode, true);
            return;
        }
        for i in first..last.min(n) {
            let c = self.cubic(i);
            if c.bounds().intersect(clip).is_empty() {
                continue;
            }
            let closed = i + 1 == n;
            for_each_piece(&c, self.pos_tol, |a, ra, b, rb, end| {
                paint_piece(cov, clip, a, ra, b, rb, self.mode, closed && end);
            });
        }
    }

    /// Paints the part of the line inside `rect` into `cov`. To redraw an
    /// edit, clear the dirty rectangle in `cov` and render it again.
    pub fn render(&self, rect: IRect, cov: &mut Coverage) {
        self.render_segments(0, self.segment_count(), rect, cov);
    }

    /// The line as straight pieces `(a, ra, b, rb)` within `tol` of the curve.
    pub fn polyline(&self, tol: f32) -> Vec<(Vec2, f32, Vec2, f32)> {
        let mut out = Vec::new();
        for i in 0..self.segment_count() {
            for_each_piece(&self.cubic(i), tol, |a, ra, b, rb, _| out.push((a, ra, b, rb)));
        }
        out
    }
}
