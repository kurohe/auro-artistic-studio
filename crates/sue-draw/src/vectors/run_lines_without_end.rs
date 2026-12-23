//! A straight line with no ends.

use crate::Vec2;

/// A straight line that runs on both ways for ever: no knot ends it. Only
/// what shows it cuts it, with [`EndlessLine::within`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EndlessLine {
    /// A point on the line.
    pub through: Vec2,
    /// The way it runs, of any length but zero.
    pub direction: Vec2,
}

impl EndlessLine {
    /// The line through `a` and `b`; `None` if they are one point.
    pub fn joining(a: Vec2, b: Vec2) -> Option<Self> {
        let direction = b - a;
        (direction.len2() > 0.0).then_some(Self { through: a, direction })
    }

    /// The part of the line inside the box from `lo` to `hi`, however far
    /// away [`Self::through`] is; `None` if the line misses the box.
    pub fn within(&self, lo: Vec2, hi: Vec2) -> Option<(Vec2, Vec2)> {
        // Worked in `f64`: the point the line goes through (a vanishing
        // point) may lie very far from the box.
        let at = [f64::from(self.through.x), f64::from(self.through.y)];
        let way = [f64::from(self.direction.x), f64::from(self.direction.y)];
        let lo = [f64::from(lo.x), f64::from(lo.y)];
        let hi = [f64::from(hi.x), f64::from(hi.y)];
        let (mut first, mut last) = (f64::NEG_INFINITY, f64::INFINITY);
        for axis in 0..2 {
            if way[axis] == 0.0 {
                if at[axis] < lo[axis] || at[axis] > hi[axis] {
                    return None;
                }
                continue;
            }
            let a = (lo[axis] - at[axis]) / way[axis];
            let b = (hi[axis] - at[axis]) / way[axis];
            first = first.max(a.min(b));
            last = last.min(a.max(b));
        }
        if !(first <= last && first.is_finite() && last.is_finite()) {
            return None;
        }
        let point = |t: f64| Vec2::new((at[0] + way[0] * t) as f32, (at[1] + way[1] * t) as f32);
        Some((point(first), point(last)))
    }
}

#[cfg(test)]
mod endless_line_tests {
    use super::*;

    #[test]
    fn a_line_crosses_the_box_however_far_its_points_are() {
        let line = EndlessLine::joining(Vec2::new(-100_000.0, 5.0), Vec2::new(-99_999.0, 5.0)).unwrap();
        let (a, b) = line.within(Vec2::ZERO, Vec2::new(10.0, 10.0)).unwrap();
        assert_eq!((a, b), (Vec2::new(0.0, 5.0), Vec2::new(10.0, 5.0)));
    }

    #[test]
    fn a_line_that_misses_the_box_shows_nothing() {
        let line = EndlessLine::joining(Vec2::new(0.0, 20.0), Vec2::new(1.0, 20.0)).unwrap();
        assert!(line.within(Vec2::ZERO, Vec2::new(10.0, 10.0)).is_none());
        assert!(EndlessLine::joining(Vec2::ZERO, Vec2::ZERO).is_none());
    }
}
