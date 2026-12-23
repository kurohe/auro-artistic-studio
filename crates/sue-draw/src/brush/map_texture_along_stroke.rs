//! Where each covered pixel lies along and beside a stroke.

use crate::{FittedLine, Vec2};

/// `(along, aside, squared distance)` of each covered pixel of `area` (`x0, y0, w, h`).
pub fn map_texture(
    line: &FittedLine,
    area: [usize; 4],
    mask: &[f32],
) -> Vec<(f32, f32, f32)> {
    let [x0, y0, w, h] = area;
    let (ox, oy) = (x0 as f32, y0 as f32);
    let mut spots = vec![(0.0, 0.0, f32::INFINITY); w * h];
    let mut walked = 0.0_f32;
    let mut pieces = line.polyline(0.25);
    if pieces.is_empty() {
        // A dot: one piece of no length at its knot.
        if let Some(k) = line.knots().first() {
            pieces.push((k.pos, k.radius, k.pos, k.radius));
        }
    }
    for (a, ra, b, rb) in pieces {
        let d = b - a;
        let len2 = d.len2();
        let len = len2.sqrt();
        let reach = ra.max(rb) + 2.0;
        let lo = |v: f32, o: f32| (v - reach - o).floor().max(0.0) as usize;
        let hi = |v: f32, o: f32, max: usize| ((v + reach - o).ceil().max(0.0) as usize + 1).min(max);
        let (px0, px1) = (lo(a.x.min(b.x), ox), hi(a.x.max(b.x), ox, w));
        let (py0, py1) = (lo(a.y.min(b.y), oy), hi(a.y.max(b.y), oy, h));
        for py in py0..py1 {
            for px in px0..px1 {
                let i = py * w + px;
                if mask[i] <= 1e-3 {
                    continue;
                }
                let p = Vec2::new(ox + px as f32 + 0.5, oy + py as f32 + 0.5);
                let t = if len2 > 1e-8 { (d.dot(p - a) / len2).clamp(0.0, 1.0) } else { 0.0 };
                let near = a + d * t;
                let gap = p - near;
                let d2 = gap.len2();
                if d2 >= spots[i].2 {
                    continue;
                }
                // Which side of the line: the sign of the cross product.
                let side = if len > 1e-4 && d.x * (p.y - a.y) - d.y * (p.x - a.x) < 0.0 {
                    -1.0
                } else {
                    1.0
                };
                spots[i] = (walked + t * len, side * d2.sqrt(), d2);
            }
        }
        walked += len;
    }
    spots
}
