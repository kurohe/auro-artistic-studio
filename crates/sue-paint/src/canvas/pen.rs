//! A mouse stroke sized as a pen's would be: the Pictor's own, with no
//! brush engine behind it.
//!
//! A mouse has no pressure, so nothing thins the ends of its line. This
//! thins them by arc length, the way pen brushes always did (`1 - (1 - x)^2`):
//! the stroke grows from a point over the starting length and thins to one
//! over the ending length, both longer the quicker the mouse moves. A
//! stroke too short for both shrinks them to four fifths of it; a stroke
//! shorter than a pixel is a dot with neither.

use sue_draw::Vec2;

const TAPER: f32 = 20.0;
const BY_SPEED: f32 = 0.7;
const FULL_SPEED: f32 = 2000.0;
const START_TIME: f64 = 0.025;
const FIT: f32 = 0.8;

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    1.0 - (1.0 - x) * (1.0 - x)
}

/// One mouse stroke's samples, sized as a pen would.
#[derive(Clone, Debug)]
pub(crate) struct PenSim {
    size: f32,
    samples: Vec<(Vec2, f64, f32)>,
}

impl PenSim {
    pub(crate) fn new(size: f32) -> Self {
        Self {
            size,
            samples: Vec::new(),
        }
    }

    pub(crate) fn push(&mut self, at: Vec2, time: f64) {
        let arc = match self.samples.last() {
            Some(&(last, _, arc)) => {
                let step = (at - last).len();
                if step < 1e-3 {
                    return;
                }
                arc + step
            }
            None => 0.0,
        };
        self.samples.push((at, time, arc));
    }

    fn share(&self, a: usize, b: usize) -> f32 {
        let (_, ta, aa) = self.samples[a];
        let (_, tb, ab) = self.samples[b];
        let dt = (tb - ta) as f32;
        if dt <= 1e-6 {
            return 0.0;
        }
        ((ab - aa) / dt / FULL_SPEED).clamp(0.0, 1.0)
    }

    fn lengths(&self, total: f32) -> (f32, f32) {
        let n = self.samples.len();
        let t0 = self.samples[0].1;
        let mut upto = 1;
        while upto + 1 < n && self.samples[upto].1 - t0 < START_TIME {
            upto += 1;
        }
        let start_share = self.share(0, upto);
        let end_share = self.share(n.saturating_sub(2).min(n - 1), n - 1);
        let mut start = TAPER * (1.0 + BY_SPEED * start_share);
        let mut end = TAPER * (1.0 + BY_SPEED * end_share);
        if start + end > FIT * total {
            let k = FIT * total / (start + end);
            start *= k;
            end *= k;
        }
        (start, end)
    }

    /// Each sample's place and diameter.
    pub(crate) fn points(&self) -> Vec<(Vec2, f32)> {
        let n = self.samples.len();
        if n == 0 {
            return Vec::new();
        }
        let total = self.samples[n - 1].2;
        if n < 2 || total < 1.0 {
            return self.samples.iter().map(|&(p, _, _)| (p, self.size)).collect();
        }
        let (start, end) = self.lengths(total);
        self.samples
            .iter()
            .map(|&(p, _, arc)| {
                let up = if start > 0.0 { ease(arc / start) } else { 1.0 };
                let down = if end > 0.0 {
                    ease((total - arc) / end)
                } else {
                    1.0
                };
                (p, self.size * up.min(down))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stroke(len: f32, time: f64) -> PenSim {
        let mut pen = PenSim::new(10.0);
        for i in 0..=100 {
            let t = i as f32 / 100.0;
            pen.push(Vec2::new(len * t, 0.0), time * f64::from(t));
        }
        pen
    }

    #[test]
    fn both_ends_come_to_a_point_and_the_middle_is_whole() {
        let points = stroke(400.0, 1.0).points();
        assert_eq!(points.first().unwrap().1, 0.0);
        assert_eq!(points.last().unwrap().1, 0.0);
        assert_eq!(points[50].1, 10.0);
    }

    #[test]
    fn a_dot_keeps_its_size() {
        let mut pen = PenSim::new(10.0);
        pen.push(Vec2::new(3.0, 3.0), 0.0);
        assert_eq!(pen.points(), vec![(Vec2::new(3.0, 3.0), 10.0)]);
    }

    #[test]
    fn a_quick_stroke_tapers_longer_than_a_slow_one() {
        let thin_at = |pen: &PenSim| pen.points().iter().take_while(|p| p.1 < 10.0).count();
        assert!(thin_at(&stroke(400.0, 0.05)) > thin_at(&stroke(400.0, 5.0)));
    }
}
