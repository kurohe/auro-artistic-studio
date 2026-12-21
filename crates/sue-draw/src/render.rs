//! Cutting curves into straight pieces and one-pixel lines into pixels.

use crate::geom::Vec2;
use crate::line::Cubic;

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

/// The rule of the minor axis, for lines of one pixel width or less: each
/// step along the major axis lights exactly one pixel, given to `lit`.
/// Pieces own the half-open run of pixel centers from their start to their
/// end, so a join never lights a column twice; `closed_end` closes the run.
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
