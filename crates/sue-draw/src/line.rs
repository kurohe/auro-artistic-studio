//! The fitted line: a short list of knots with one cubic between neighbors.

use crate::geom::{IRect, Vec2};
use crate::snap::pixel_center;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Smooth,
    Pixel,
}

/// One knot of a fitted line. Tangent offsets are relative to the knot:
/// `tan_out` points forward (it is the first handle of the next segment),
/// `tan_in` points backward (it is the second handle of the previous one).
/// `None` means automatic. A stored offset is always the snapped number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knot {
    pub pos: Vec2,
    pub radius: f32,
    pub corner: bool,
    pub tan_in: Option<Vec2>,
    pub tan_out: Option<Vec2>,
}

impl Knot {
    pub fn new(pos: Vec2, radius: f32) -> Self {
        Self { pos, radius, corner: false, tan_in: None, tan_out: None }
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
    pub(crate) rad_tol: f32,
    pub(crate) knots: Vec<Knot>,
}

impl FittedLine {
    pub fn new(mode: Mode, pos_tol: f32, rad_tol: f32) -> Self {
        Self { mode, pos_tol, rad_tol, knots: Vec::new() }
    }
    pub fn mode(&self) -> Mode {
        self.mode
    }
    pub fn pos_tol(&self) -> f32 {
        self.pos_tol
    }
    pub fn rad_tol(&self) -> f32 {
        self.rad_tol
    }
    pub fn knots(&self) -> &[Knot] {
        &self.knots
    }
    pub fn segment_count(&self) -> usize {
        self.knots.len().saturating_sub(1)
    }

    /// The handle offsets of knot `i` as drawn: `(in, out)`. Automatic ones
    /// follow section 2.5 of the plan: at a smooth knot the tangent is the
    /// normalized sum of the unit incoming and outgoing chords, at a corner
    /// or an end each side follows its own chord, and each handle is a third
    /// of its chord. In pixel mode the handle's end point snaps to a pixel
    /// center, so all four control points of every segment lie on centers.
    pub fn offsets(&self, i: usize) -> (Vec2, Vec2) {
        let n = self.knots.len();
        let k = &self.knots[i];
        let (u_in, l_in) = if i > 0 { unit(k.pos - self.knots[i - 1].pos) } else { (Vec2::ZERO, 0.0) };
        let (u_out, l_out) = if i + 1 < n { unit(self.knots[i + 1].pos - k.pos) } else { (Vec2::ZERO, 0.0) };
        let (t_in, t_out) = if l_in > 0.0 && l_out > 0.0 {
            if k.corner {
                (u_in, u_out)
            } else {
                let s = u_in + u_out;
                let l = s.len();
                if l < 1e-4 {
                    (u_in, u_out)
                } else {
                    let t = s * (1.0 / l);
                    (t, t)
                }
            }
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
        (k.tan_in.unwrap_or(o_in), k.tan_out.unwrap_or(o_out))
    }

    /// Segment `i`, between knots `i` and `i + 1`.
    pub fn cubic(&self, i: usize) -> Cubic {
        let (a, b) = (&self.knots[i], &self.knots[i + 1]);
        let (_, out_a) = self.offsets(i);
        let (in_b, _) = self.offsets(i + 1);
        Cubic { p: [a.pos, a.pos + out_a, b.pos + in_b, b.pos], r: [a.radius, b.radius] }
    }

    /// Bounds of the paint of segments `first..=last` (clamped); for a line
    /// of one knot, of its dab.
    pub fn range_bounds(&self, first: usize, last: usize) -> IRect {
        if self.knots.len() == 1 {
            let k = &self.knots[0];
            let r = Vec2::new(k.radius, k.radius);
            return IRect::from_bounds(k.pos - r, k.pos + r, 1.0);
        }
        let n = self.segment_count();
        let mut out = IRect::EMPTY;
        let mut i = first;
        while i <= last && i < n {
            out = out.union(self.cubic(i).bounds());
            i += 1;
        }
        out
    }

    pub fn bounds(&self) -> IRect {
        self.range_bounds(0, usize::MAX - 1)
    }
}
