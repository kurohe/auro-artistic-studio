//! A fitted line with fewer knots.

use crate::{FittedLine, Knot, Mode, pixel_center, unit};

/// A kept knot is a sharp turn when the cosine of the turn between its
/// chords is below this (the fitter's default, sixty degrees).
const SIMPLIFY_CORNER_COS: f32 = 0.5;

impl FittedLine {
    /// A copy with fewer knots (Douglas-Peucker over the knots, worked with
    /// a stack so a long stroke cannot overflow it), sharp turns kept: a
    /// knot may be dropped when it is within `pos_frac` of its own
    /// radius from the kept line, and its radius within `rad_frac` of its
    /// own radius from the kept line's (a radius counts as at least half a
    /// pixel). A thick stroke is simplified by more pixels than a thin one,
    /// and the thick part of a pressure stroke by more than its thin part,
    /// so the loss is the same share of what is drawn wherever it is.
    pub fn simplified_relative(&self, pos_frac: f32, rad_frac: f32) -> FittedLine {
        if pos_frac <= 0.0 || rad_frac <= 0.0 {
            return self.clone();
        }
        self.simplify_by(|radius| {
            let r = radius.max(0.5);
            (pos_frac * r, rad_frac * r)
        })
    }

    /// The simplifier: `tol(radius)` gives the position and radius
    /// tolerance of a knot of that radius, both above zero.
    fn simplify_by(&self, tol: impl Fn(f32) -> (f32, f32)) -> FittedLine {
        let n = self.knots.len();
        if n < 3 {
            return self.clone();
        }
        let mut keep = vec![false; n];
        keep[0] = true;
        keep[n - 1] = true;
        let mut stack = vec![(0usize, n - 1)];
        while let Some((a, b)) = stack.pop() {
            if b <= a + 1 {
                continue;
            }
            let (pa, pb) = (self.knots[a].pos, self.knots[b].pos);
            let (ra, rb) = (self.knots[a].radius, self.knots[b].radius);
            let ab = pb - pa;
            let l2 = ab.len2();
            let mut worst = (1.0_f32, None);
            for (i, k) in self.knots.iter().enumerate().take(b).skip(a + 1) {
                let t = if l2 > 1e-12 { ((k.pos - pa).dot(ab) / l2).clamp(0.0, 1.0) } else { 0.0 };
                let off = (k.pos - (pa + ab * t)).len();
                let (pos_tol, rad_tol) = tol(k.radius);
                let err = (off / pos_tol).max((k.radius - (ra + (rb - ra) * t)).abs() / rad_tol);
                if err > worst.0 {
                    worst = (err, Some(i));
                }
            }
            if let Some(i) = worst.1 {
                keep[i] = true;
                stack.push((a, i));
                stack.push((i, b));
            }
        }
        let mut knots: Vec<Knot> = Vec::with_capacity(n);
        for (i, k) in self.knots.iter().enumerate() {
            if keep[i] {
                knots.push(Knot::new(k.pos, k.radius));
            }
        }
        for k in 1..knots.len().saturating_sub(1) {
            let (p0, p1, p2) = (knots[k - 1].pos, knots[k].pos, knots[k + 1].pos);
            let (u_in, l_in) = unit(p1 - p0);
            let (u_out, l_out) = unit(p2 - p1);
            if l_in > 0.0 && l_out > 0.0 && u_in.dot(u_out) < SIMPLIFY_CORNER_COS {
                let mut out = u_out * (l_out / 3.0);
                if self.mode == Mode::Pixel {
                    out = pixel_center(p1 + out) - p1;
                }
                knots[k].turn = Some(out);
            }
        }
        FittedLine { mode: self.mode, pos_tol: self.pos_tol, knots }
    }
}

#[cfg(test)]
mod simplify_tests {
    use super::*;
    use crate::Vec2;

    fn line(points: &[(f32, f32)]) -> FittedLine {
        let mut l = FittedLine::new(Mode::Smooth, 0.25);
        for &(x, y) in points {
            l.knots.push(Knot::new(Vec2::new(x, y), 2.0));
        }
        l
    }

    #[test]
    fn a_straight_run_keeps_its_two_ends() {
        let pts: Vec<(f32, f32)> = (0..50).map(|i| (i as f32, 0.01 * (i % 2) as f32)).collect();
        assert_eq!(line(&pts).simplified_relative(0.25, 0.25).knots().len(), 2);
    }

    #[test]
    fn a_sharp_turn_is_kept_and_marked() {
        let pts = [(0.0, 0.0), (10.0, 0.0), (20.0, 0.0), (20.0, 10.0), (20.0, 20.0)];
        let out = line(&pts).simplified_relative(0.25, 0.25);
        assert_eq!(out.knots().len(), 3);
        assert!(out.knots()[1].turn.is_some());
    }

    #[test]
    fn a_pixel_line_keeps_its_knots_on_pixel_centers() {
        let mut l = FittedLine::new(Mode::Pixel, 0.25);
        for &(x, y) in &[(0.5, 0.5), (10.5, 0.5), (20.5, 0.5), (20.5, 10.5), (20.5, 20.5)] {
            l.knots.push(Knot::new(Vec2::new(x, y), 1.5));
        }
        let out = l.simplified_relative(0.25, 0.25);
        assert_eq!(out.knots().len(), 3);
        for k in out.knots() {
            assert_eq!(k.pos, pixel_center(k.pos));
        }
        let knob = out.knots()[1].turn.unwrap();
        let end = out.knots()[1].pos + knob;
        assert_eq!(end, pixel_center(end));
    }

    #[test]
    fn a_thick_stroke_is_simplified_by_more_pixels_than_a_thin_one() {
        // A wobble of 1.5 pixels along a straight run.
        let wobble: Vec<(f32, f32)> = (0..40).map(|i| (i as f32 * 2.0, if i % 2 == 0 { 0.0 } else { 1.5 })).collect();
        let mut thin = line(&wobble);
        let mut thick = line(&wobble);
        for k in &mut thin.knots {
            k.radius = 1.0;
        }
        for k in &mut thick.knots {
            k.radius = 10.0;
        }
        assert!(thin.simplified_relative(0.6, 0.3).knots().len() > 2);
        assert_eq!(thick.simplified_relative(0.6, 0.3).knots().len(), 2);
    }

    #[test]
    fn no_relative_tolerance_changes_nothing() {
        let l = line(&[(0.0, 0.0), (5.0, 1.0), (9.0, 0.0)]);
        assert_eq!(l.simplified_relative(0.0, 0.3), l);
    }
}
