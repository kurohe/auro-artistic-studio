//! Traced points as a vector line, and the pixels inside outlines.

use crate::{Dab, FittedLine, Fitter, Settings, Vec2};

/// `points`, as a pointer traced them, fitted as the Pictor fits a stroke,
/// kept as the line: a few knots. `tol` is how far (pixels) it may stray
/// from them.
pub fn fit_trace_line(points: &[Vec2], tol: f32) -> FittedLine {
    let mut fitter = Fitter::new(Settings {
        pos_tol: tol,
        ..Settings::smooth()
    });
    let mut last: Option<Vec2> = None;
    for &to in points {
        // A dab every pixel of the way.
        let from = last.unwrap_or(to);
        let count = (to - from).len().ceil().max(1.0) as u32;
        for n in 1..=count {
            fitter.push(Dab {
                center: from + (to - from) * (n as f32 / count as f32),
                radius: 0.0,
            });
        }
        last = Some(to);
    }
    fitter.finish();
    fitter.line().clone()
}

/// [`fit_trace_line`] as points along the line, the first one first.
pub fn fit_trace(points: &[Vec2], tol: f32) -> Vec<Vec2> {
    let line = fit_trace_line(points, tol);
    let first = line.knots().first().map(|knot| knot.pos);
    let rest = line.polyline(0.05).into_iter().map(|(_, _, b, _)| b);
    first.into_iter().chain(rest).collect()
}

/// One flag a pixel (rows of `width`): whether its center is inside
/// `rings`, each closed from its last point to its first, by the even-odd
/// rule.
pub fn fill_outlines(rings: &[Vec<Vec2>], width: usize, height: usize) -> Vec<bool> {
    // Where the outlines cross each row of pixel centers.
    let mut crossings: Vec<Vec<f32>> = vec![Vec::new(); height];
    for ring in rings {
        for (index, a) in ring.iter().enumerate() {
            let b = ring[(index + 1) % ring.len()];
            let (top, bottom) = (a.y.min(b.y), a.y.max(b.y));
            // Rows with `top <= center < bottom`, so a join counts once.
            let first = (top - 0.5).ceil().max(0.0) as usize;
            let end = ((bottom - 0.5).ceil().max(0.0) as usize).min(height);
            for (y, row) in crossings.iter_mut().enumerate().take(end).skip(first) {
                let t = (y as f32 + 0.5 - a.y) / (b.y - a.y);
                row.push(a.x + (b.x - a.x) * t);
            }
        }
    }
    let mut out = vec![false; width * height];
    for (y, row) in crossings.iter_mut().enumerate() {
        row.sort_by(f32::total_cmp);
        for &[left, right] in row.as_chunks::<2>().0 {
            let from = (left - 0.5).ceil().max(0.0) as usize;
            let to = ((right - 0.5).floor() + 1.0).max(0.0) as usize;
            for x in from..to.min(width) {
                out[y * width + x] = true;
            }
        }
    }
    out
}
