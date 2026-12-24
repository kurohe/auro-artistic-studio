//! FittedLine, Knot, Cubic and straight pieces.

use crate::{IRect, Vec2, pixel_center};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Smooth,
    Pixel,
}

/// One knot of a fitted line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knot {
    pub pos: Vec2,
    pub radius: f32,
    /// Set at a sharp turn: the outgoing knob, relative to the knot (the
    /// incoming one then has no length). `None` means both are automatic.
    pub turn: Option<Vec2>,
}

impl Knot {
    pub fn new(pos: Vec2, radius: f32) -> Self {
        Self { pos, radius, turn: None }
    }
}

/// One segment: four control points and the radius at each end. The radius
/// changes in a straight line with the curve parameter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cubic {
    pub p: [Vec2; 4],
    pub r: [f32; 2],
}

impl Cubic {
    pub fn bounds(&self) -> IRect {
        let (mut lo, mut hi) = (self.p[0], self.p[0]);
        for q in &self.p[1..] {
            lo = Vec2::new(lo.x.min(q.x), lo.y.min(q.y));
            hi = Vec2::new(hi.x.max(q.x), hi.y.max(q.y));
        }
        IRect::from_bounds(lo, hi, self.r[0].max(self.r[1]).max(0.0) + 1.0)
    }

    /// The points that follow [`Self::p`]`[0]` along the curve, within
    /// `tol` of it; the last is `p[3]`.
    pub fn trace(&self, tol: f32) -> Vec<Vec2> {
        let mut out = Vec::new();
        for_each_piece(self, tol, |_, _, b, _, _| out.push(b));
        out
    }
}

/// The unit direction and the length of `v`; a zero vector gives zeros.
/// This is the one square root of a chord.
pub(crate) fn unit(v: Vec2) -> (Vec2, f32) {
    let l = v.len();
    if l < 1e-9 {
        (Vec2::ZERO, 0.0)
    } else {
        (v * (1.0 / l), l)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FittedLine {
    pub(crate) mode: Mode,
    pub(crate) pos_tol: f32,
    pub(crate) knots: Vec<Knot>,
}

impl FittedLine {
    pub fn new(mode: Mode, pos_tol: f32) -> Self {
        Self { mode, pos_tol, knots: Vec::new() }
    }
    /// The smooth line through `points`, one knot at each, for a line that
    /// is placed rather than drawn (a curve ruler).
    pub fn through(points: impl IntoIterator<Item = Vec2>) -> Self {
        let mut line = Self::new(Mode::Smooth, 0.25);
        line.knots.extend(points.into_iter().map(|pos| Knot::new(pos, 0.5)));
        line
    }
    /// Straight sides from each of `points` to the next, `radius` thick,
    /// with sharp corners. Repeat the first point to close the shape.
    pub fn polygon(points: impl IntoIterator<Item = Vec2>, radius: f32) -> Self {
        let mut line = Self::new(Mode::Smooth, 0.25);
        line.knots.extend(points.into_iter().map(|pos| Knot {
            pos,
            radius,
            turn: Some(Vec2::ZERO),
        }));
        line
    }
    pub fn knots(&self) -> &[Knot] {
        &self.knots
    }
    pub fn segment_count(&self) -> usize {
        self.knots.len().saturating_sub(1)
    }

    /// The handle offsets of knot `i` as drawn: `(in, out)`. At a smooth
    /// knot the tangent is the normalized sum of the unit incoming and
    /// outgoing chords, at an end it follows its own chord, and each handle
    /// is a third of its chord. In pixel mode the handle's end point snaps
    /// to a pixel center.
    fn offsets(&self, i: usize) -> (Vec2, Vec2) {
        let n = self.knots.len();
        let k = &self.knots[i];
        if let Some(out) = k.turn {
            return (Vec2::ZERO, out);
        }
        let (u_in, l_in) = if i > 0 { unit(k.pos - self.knots[i - 1].pos) } else { (Vec2::ZERO, 0.0) };
        let (u_out, l_out) = if i + 1 < n { unit(self.knots[i + 1].pos - k.pos) } else { (Vec2::ZERO, 0.0) };
        // Both handles lie on one line through the knot (the tangent).
        let (t_in, t_out) = if l_in > 0.0 && l_out > 0.0 {
            let s = u_in + u_out;
            let l = s.len();
            let t = if l < 1e-4 {
                // A full reversal has no average direction: go across it.
                Vec2::new(-u_in.y, u_in.x)
            } else {
                s * (1.0 / l)
            };
            (t, t)
        } else if l_out > 0.0 {
            (u_out, u_out)
        } else {
            (u_in, u_in)
        };
        let mut o_in = -t_in * (l_in / 3.0);
        let mut o_out = t_out * (l_out / 3.0);
        if self.mode == Mode::Pixel {
            o_in = pixel_center(k.pos + o_in) - k.pos;
            o_out = pixel_center(k.pos + o_out) - k.pos;
        }
        (o_in, o_out)
    }

    /// The same line rendered by the rules of `mode`. A line fitted in
    /// smooth mode (cheap to fit, whatever the brush) can be written as the
    /// pixels of pixel mode: a pixel is on when its center is within the
    /// stroke, and a line a pixel thick or less is a classic one-pixel line.
    pub fn with_mode(&self, mode: Mode) -> FittedLine {
        FittedLine { mode, ..self.clone() }
    }

    /// Segment `i`, between knots `i` and `i + 1`.
    pub fn cubic(&self, i: usize) -> Cubic {
        let (a, b) = (&self.knots[i], &self.knots[i + 1]);
        let (_, out_a) = self.offsets(i);
        let (in_b, _) = self.offsets(i + 1);
        Cubic { p: [a.pos, a.pos + out_a, b.pos + in_b, b.pos], r: [a.radius, b.radius] }
    }

}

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

impl FittedLine {
    /// The line as straight pieces `(a, ra, b, rb)` within `tol` of the curve.
    pub fn polyline(&self, tol: f32) -> Vec<(Vec2, f32, Vec2, f32)> {
        let mut out = Vec::new();
        for i in 0..self.segment_count() {
            for_each_piece(&self.cubic(i), tol, |a, ra, b, rb, _| out.push((a, ra, b, rb)));
        }
        out
    }
}
