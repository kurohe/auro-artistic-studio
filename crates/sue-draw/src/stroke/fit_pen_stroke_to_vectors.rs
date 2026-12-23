//! Dab, Settings, live_settings, Fitter.

use crate::{FittedLine, Knot, Mode, Vec2, for_each_piece, unit};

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
}

/// How closely a stroke is fitted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// Position tolerance in pixels.
    pub pos_tol: f32,
    /// Radius tolerance in pixels.
    pub rad_tol: f32,
    /// A knot is a corner when the cosine of the turn between its incoming
    /// and outgoing chords is below this. `0.5` is a turn of sixty degrees.
    pub corner_cos: f32,
}

impl Settings {
    pub fn smooth() -> Self {
        Self { pos_tol: 0.25, rad_tol: 0.25, corner_cos: 0.5 }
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

/// Fits a stroke dab by dab. Only the open tail is ever re-fitted: a span
/// that has closed keeps its knots (the repair step may still add knots to
/// the spans next to the tail).
#[derive(Clone, Debug)]
pub struct Fitter {
    s: Settings,
    /// The dabs as drawn.
    dabs: Vec<Dab>,
    line: FittedLine,
    /// The dab each knot came from, parallel to the knots.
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
            dabs: Vec::new(),
            line: FittedLine::new(Mode::Smooth, s.pos_tol),
            knot_dab: Vec::new(),
            anchor: 0,
            cone: None,
            slope: None,
        }
    }

    pub fn settings(&self) -> &Settings {
        &self.s
    }
    pub fn line(&self) -> &FittedLine {
        &self.line
    }

    /// Does dab `i` keep the open span going? If so the running cone and
    /// the radius slopes are narrowed to include it. The test is on the
    /// direction to the dab itself, so the chord from the anchor to the
    /// dab is within the chord tolerance of every dab before it. The chord
    /// gets half the position tolerance; the rest is the room that the
    /// curve and the repair step have.
    fn try_extend(&mut self, i: usize) -> bool {
        let a = self.dabs[self.knot_dab[self.anchor] as usize];
        let d = self.dabs[i];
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
        self.line.knots[k].turn = sharp.then(|| u_out * (l_out / 3.0));
    }

    /// Adds one dab and re-fits the open tail only.
    pub fn push(&mut self, dab: Dab) {
        self.dabs.push(dab);
        let i = self.dabs.len() - 1;
        if i == 0 {
            self.line.knots.push(Knot::new(dab.center, dab.radius));
            self.knot_dab.push(0);
            self.anchor = 0;
            return;
        }
        let old_anchor = self.anchor;
        if self.try_extend(i) {
            let k = Knot::new(dab.center, dab.radius);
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
            self.line.knots.push(Knot::new(dab.center, dab.radius));
            self.knot_dab.push(i as u32);
            let added = self.repair(old_anchor.saturating_sub(1), old_anchor);
            self.anchor += added;
        }
        self.refresh_corner(self.anchor);
    }

    /// Ends the stroke's last span (it always ends on the last dab) and
    /// repairs the spans of the tail.
    pub fn finish(&mut self) {
        let n = self.line.knots.len();
        if n < 2 {
            return;
        }
        let added = self.repair(self.anchor.saturating_sub(1), n - 2);
        self.anchor += added;
    }

    /// Repair step. For spans `lo..=hi` (span `k` runs from knot `k` to
    /// knot `k + 1`): where a dab lies outside the tolerances of the curve,
    /// put a knot at the worst one and look again. It ends: each knot uses
    /// up an interior dab. Returns how many knots it added.
    fn repair(&mut self, lo: usize, mut hi: usize) -> usize {
        let mut k = lo;
        let mut added = 0;
        while k <= hi && k + 1 < self.line.knots.len() {
            if let Some(j) = self.worst_dab(k) {
                let knot = Knot::new(self.dabs[j].center, self.dabs[j].radius);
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
        self.worst_smooth(k, d0, d1)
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
            let d = &self.dabs[j];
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

}

/// The fit's position and radius tolerance, as a share of the brush size.
const FIT_FLOOR: f32 = 0.01;
const FIT_LOOSE: f32 = 0.075;
/// The finest fit, in pixels.
const FIT_LEAST: f32 = 0.25;

/// The fit a stroke of a brush `size` across is drawn with: smooth mode, and position and radius may be off by a share of the brush's radius (never under the pixel accuracy a thin line needs).
pub fn live_settings(size: f32, steady: f32) -> Settings {
    // Every tolerance is a share of the brush, with a pixel's worth as the floor for thin brushes only: nothing is capped from above, so the centerline of a big brush has as few knots, per brush width, as a small one.
    let floor = (size * FIT_FLOOR).max(FIT_LEAST);
    let loose = (size * FIT_LOOSE).max(floor);
    let tol = floor + (loose - floor) * steady;
    Settings { pos_tol: tol, rad_tol: tol, ..Settings::smooth() }
}

#[cfg(test)]
mod brush_size_tests {
    use super::*;

    #[test]
    fn the_fit_is_the_same_share_of_any_brush() {
        let fit = |size: f32, steady| live_settings(size, steady).pos_tol / size;
        assert!((fit(200.0, 1.0) - fit(400.0, 1.0)).abs() < 1e-4);
        assert!((fit(200.0, 0.0) - fit(400.0, 0.0)).abs() < 1e-4);
        assert!(live_settings(400.0, 1.0).pos_tol > 10.0 * live_settings(20.0, 1.0).pos_tol);
    }

    #[test]
    fn a_thin_line_keeps_its_pixel_accuracy() {
        assert_eq!(live_settings(2.0, 0.0).pos_tol, FIT_LEAST);
    }
}
