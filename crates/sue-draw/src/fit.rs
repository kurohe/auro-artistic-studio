//! Fitting the ghost stroke: one forward pass, constant work per dab.

use crate::geom::{Coverage, IRect, Vec2};
use crate::ghost::{Dab, GhostStroke};
use crate::line::{unit, FittedLine, Knot, Mode};
use crate::render::for_each_piece;
use crate::snap::{pixel_center, Snap};

/// Settings of the drawing tool (section 2.3).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub mode: Mode,
    /// Position tolerance in pixels.
    pub pos_tol: f32,
    /// Radius tolerance in pixels.
    pub rad_tol: f32,
    /// A knot is a corner when the cosine of the turn between its incoming
    /// and outgoing chords is below this. `0.5` is a turn of sixty degrees;
    /// the cosine is kept so that no trigonometry is needed.
    pub corner_cos: f32,
    /// How knobs snap when edited.
    pub snap: Snap,
    /// Pixel mode only: how many pixels per span the fitted line may differ
    /// from the ghost before the repair step adds a knot. `0` (the default)
    /// reproduces the ghost pixels exactly, at the price of more knots on a
    /// jagged stroke; a few pixels buys far fewer knots.
    pub pixel_slack: u32,
}

impl Settings {
    pub fn smooth() -> Self {
        Self { mode: Mode::Smooth, pos_tol: 0.25, rad_tol: 0.25, corner_cos: 0.5, snap: Snap::Off, pixel_slack: 0 }
    }
    pub fn pixel() -> Self {
        Self { mode: Mode::Pixel, snap: Snap::Pixel, ..Self::smooth() }
    }
}

/// The directions out of the anchor that pass within tolerance of every dab
/// of the span so far: from the clockwise-most unit vector `lo` to the
/// counter-clockwise-most `hi`.
#[derive(Clone, Copy, Debug)]
struct Cone {
    lo: Vec2,
    hi: Vec2,
}

const EPS: f32 = 1e-6;

/// Builds a ghost stroke dab by dab and keeps its fitted line up to date.
/// Only the open tail is ever re-fitted: a span that has closed keeps its
/// knots (the repair step may still add knots to the spans next to the
/// tail, and the tangent at the anchor follows the tail).
#[derive(Clone, Debug)]
pub struct Fitter {
    s: Settings,
    ghost: GhostStroke,
    line: FittedLine,
    /// The ghost dab each knot came from, parallel to the knots.
    knot_dab: Vec<u32>,
    /// The last closed knot. Any knot after it is the tentative end of the tail.
    anchor: usize,
    cone: Option<Cone>,
    slope: Option<(f32, f32)>,
}

impl Fitter {
    pub fn new(s: Settings) -> Self {
        Self {
            s,
            ghost: GhostStroke::new(),
            line: FittedLine::new(s.mode, s.pos_tol, s.rad_tol),
            knot_dab: Vec::new(),
            anchor: 0,
            cone: None,
            slope: None,
        }
    }

    pub fn settings(&self) -> &Settings {
        &self.s
    }
    pub fn ghost(&self) -> &GhostStroke {
        &self.ghost
    }
    pub fn line(&self) -> &FittedLine {
        &self.line
    }

    /// Ends the stroke: fits the last span, drops the ghost and returns the
    /// fitted line alone, which is all that is stored from here on.
    pub fn commit(mut self) -> FittedLine {
        self.finish();
        self.line
    }

    fn make_knot(&self, d: &Dab) -> Knot {
        match self.s.mode {
            Mode::Smooth => Knot::new(d.center, d.radius),
            Mode::Pixel => Knot::new(pixel_center(d.center), Snap::Pixel.radius(d.radius)),
        }
    }

    /// Does dab `i` keep the open span going? If so the running cone and
    /// the radius slopes are narrowed to include it. The test is on the
    /// direction to the dab itself, so the chord from the anchor to the
    /// dab is within the chord tolerance of every dab before it. The chord
    /// gets half the position tolerance; the rest is the room that the
    /// curve and the repair step have.
    fn try_extend(&mut self, i: usize) -> bool {
        let a = self.ghost.dabs[self.knot_dab[self.anchor] as usize];
        let d = self.ghost.dabs[i];
        let v = d.center - a.center;
        let l2 = v.len2();
        let tol = 0.5 * self.s.pos_tol;
        if l2 <= tol * tol {
            return true;
        }
        let dist = l2.sqrt();
        let u = v * (1.0 / dist);
        if let Some(c) = self.cone {
            if c.lo.cross(u) < -EPS || u.cross(c.hi) < -EPS {
                return false;
            }
        }
        let slope = (d.radius - a.radius) / dist;
        let lo_s = (d.radius - self.s.rad_tol - a.radius) / dist;
        let hi_s = (d.radius + self.s.rad_tol - a.radius) / dist;
        if let Some((smin, smax)) = self.slope {
            if slope < smin || slope > smax {
                return false;
            }
        }
        // The half-angle `asin(s)` is used through its sine `s` and cosine.
        let s = tol / dist;
        let cs = (1.0 - s * s).sqrt();
        let lo = Vec2::new(u.x * cs + u.y * s, -u.x * s + u.y * cs);
        let hi = Vec2::new(u.x * cs - u.y * s, u.x * s + u.y * cs);
        self.cone = Some(match self.cone {
            None => Cone { lo, hi },
            Some(c) => Cone {
                lo: if c.lo.cross(lo) > 0.0 { lo } else { c.lo },
                hi: if c.hi.cross(hi) < 0.0 { hi } else { c.hi },
            },
        });
        self.slope = Some(match self.slope {
            None => (lo_s, hi_s),
            Some((a, b)) => (a.max(lo_s), b.min(hi_s)),
        });
        true
    }

    /// The corner test of knot `k`, from the chords on both sides.
    fn refresh_corner(&mut self, k: usize) {
        let n = self.line.knots.len();
        if k == 0 || k + 1 >= n {
            return;
        }
        let (u_in, l_in) = unit(self.line.knots[k].pos - self.line.knots[k - 1].pos);
        let (u_out, l_out) = unit(self.line.knots[k + 1].pos - self.line.knots[k].pos);
        // No corner flag: handles stay on one line through every knot. At
        // a sharp turn in the movement the in knob is turned to 0 and the
        // out knob follows the outgoing chord, so the turn stays sharp.
        // Elsewhere the knobs are automatic.
        let sharp = l_in > 0.0 && l_out > 0.0 && u_in.dot(u_out) < self.s.corner_cos;
        let pixel = self.s.mode == Mode::Pixel;
        let knot = &mut self.line.knots[k];
        knot.corner = false;
        if sharp {
            let mut out = u_out * (l_out / 3.0);
            if pixel {
                out = pixel_center(knot.pos + out) - knot.pos;
            }
            knot.tan_in = Some(Vec2::ZERO);
            knot.tan_out = Some(out);
        } else {
            knot.tan_in = None;
            knot.tan_out = None;
        }
    }

    fn bounds_from(&self, first_seg: usize) -> IRect {
        self.line.range_bounds(first_seg, usize::MAX - 1)
    }

    /// Adds one dab and re-fits the open tail only. Returns the rectangle
    /// of pixels whose fitted rendering may have changed.
    pub fn push(&mut self, dab: Dab) -> IRect {
        self.ghost.push(dab);
        let i = self.ghost.len() - 1;
        if i == 0 {
            let k = self.make_knot(&dab);
            self.line.knots.push(k);
            self.knot_dab.push(0);
            self.anchor = 0;
            return self.line.range_bounds(0, 0);
        }
        let old_anchor = self.anchor;
        let from = old_anchor.saturating_sub(2);
        let before = self.bounds_from(from);
        if self.try_extend(i) {
            let k = self.make_knot(&dab);
            if self.line.knots.len() > self.anchor + 1 {
                if let (Some(last), Some(d)) = (self.line.knots.last_mut(), self.knot_dab.last_mut()) {
                    *last = k;
                    *d = i as u32;
                }
            } else {
                self.line.knots.push(k);
                self.knot_dab.push(i as u32);
            }
        } else {
            // The span cannot reach dab `i`: the tentative end, the previous
            // dab, becomes a closed knot and the new anchor.
            self.anchor = self.line.knots.len() - 1;
            self.cone = None;
            self.slope = None;
            let _ = self.try_extend(i);
            let k = self.make_knot(&dab);
            self.line.knots.push(k);
            self.knot_dab.push(i as u32);
            let added = self.repair(old_anchor.saturating_sub(1), old_anchor);
            self.anchor += added;
        }
        self.refresh_corner(self.anchor);
        before.union(self.bounds_from(from))
    }

    /// Ends the stroke's last span (it always ends on the last dab) and
    /// repairs the spans of the tail. Returns the dirty rectangle.
    pub fn finish(&mut self) -> IRect {
        let n = self.line.knots.len();
        if n < 2 {
            return self.line.bounds();
        }
        let from = self.anchor.saturating_sub(2);
        let before = self.bounds_from(from);
        let added = self.repair(self.anchor.saturating_sub(1), n - 2);
        self.anchor += added;
        before.union(self.bounds_from(from))
    }

    /// Repair step. For spans `lo..=hi` (span `k` runs from knot `k` to
    /// knot `k + 1`): where the fitted line disagrees with the ghost, put a
    /// knot at the worst interior dab and look again. Smooth mode asks that
    /// every dab lies within both tolerances of the curve; pixel mode asks
    /// that the rendered pixels equal the ghost pixels. It ends: each knot
    /// uses up an interior dab, and a span with none left is accepted.
    /// Returns how many knots it added.
    fn repair(&mut self, lo: usize, mut hi: usize) -> usize {
        let mut k = lo;
        let mut added = 0;
        while k <= hi && k + 1 < self.line.knots.len() {
            if let Some(j) = self.worst_dab(k) {
                let knot = self.make_knot(&self.ghost.dabs[j]);
                self.line.knots.insert(k + 1, knot);
                self.knot_dab.insert(k + 1, j as u32);
                self.refresh_corner(k);
                self.refresh_corner(k + 1);
                added += 1;
                hi += 1;
            } else {
                k += 1;
            }
        }
        added
    }

    fn worst_dab(&self, k: usize) -> Option<usize> {
        let d0 = self.knot_dab[k] as usize;
        let d1 = self.knot_dab[k + 1] as usize;
        if d1 <= d0 + 1 {
            return None;
        }
        match self.s.mode {
            Mode::Smooth => self.worst_smooth(k, d0, d1),
            Mode::Pixel => self.worst_pixel(k, d0, d1),
        }
    }

    /// The segments that the span's dabs may be nearest to: `k - 1..=k + 1`.
    fn window(&self, k: usize) -> (usize, usize) {
        (k.saturating_sub(1), (k + 2).min(self.line.segment_count()))
    }

    fn worst_smooth(&self, k: usize, d0: usize, d1: usize) -> Option<usize> {
        let (s0, s1) = self.window(k);
        let tol = 0.1 * self.s.pos_tol;
        let mut pieces: Vec<(Vec2, f32, Vec2, f32)> = Vec::new();
        for s in s0..s1 {
            for_each_piece(&self.line.cubic(s), tol, |a, ra, b, rb, _| pieces.push((a, ra, b, rb)));
        }
        let mut worst = (1.0_f32, None);
        for j in d0 + 1..d1 {
            let d = &self.ghost.dabs[j];
            let mut best = (f32::MAX, 0.0_f32);
            for &(a, ra, b, rb) in &pieces {
                let ab = b - a;
                let l2 = ab.len2();
                let t = if l2 > 1e-12 { ((d.center - a).dot(ab) / l2).clamp(0.0, 1.0) } else { 0.0 };
                let d2 = (d.center - (a + ab * t)).len2();
                if d2 < best.0 {
                    best = (d2, ra + (rb - ra) * t);
                }
            }
            let err = (best.0.sqrt() / self.s.pos_tol).max((best.1 - d.radius).abs() / self.s.rad_tol);
            if err > worst.0 {
                worst = (err, Some(j));
            }
        }
        worst.1
    }

    fn worst_pixel(&self, k: usize, d0: usize, d1: usize) -> Option<usize> {
        let (s0, s1) = self.window(k);
        let rect = self.ghost.bounds(d0..d1 + 1, 1.0);
        let mut fitted = Coverage::new(rect);
        let mut ghost = Coverage::new(rect);
        self.line.render_segments(s0, s1, rect, &mut fitted);
        let g0 = self.knot_dab[s0] as usize;
        let g1 = self.knot_dab[(s1).min(self.knot_dab.len() - 1)] as usize;
        self.ghost.stamp(g0..g1 + 1, Mode::Pixel, &mut ghost);
        let mut first = None;
        let mut count = 0u32;
        for y in rect.y0..rect.y1 {
            for x in rect.x0..rect.x1 {
                if (fitted.get(x, y) > 0.5) != (ghost.get(x, y) > 0.5) {
                    count += 1;
                    first.get_or_insert((x, y));
                }
            }
        }
        let (x, y) = first?;
        if count <= self.s.pixel_slack {
            return None;
        }
        // The worst dab of the span: the one nearest the first pixel that differs.
        let c = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
        let mut best = (f32::MAX, d0 + 1);
        for j in d0 + 1..d1 {
            let e = (self.ghost.dabs[j].center - c).len2();
            if e < best.0 {
                best = (e, j);
            }
        }
        Some(best.1)
    }
}

/// Fits a whole ghost stroke in one go.
pub fn fit(ghost: &GhostStroke, s: Settings) -> FittedLine {
    let mut f = Fitter::new(s);
    for d in ghost.dabs() {
        f.push(*d);
    }
    f.commit()
}
