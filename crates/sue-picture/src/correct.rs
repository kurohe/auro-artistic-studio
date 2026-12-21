//! Remove dust on raster pixels, and curve simplifying.

use crate::brush::Sample;

/// Remove dust: every speck of `pixels` (RGBA8, `width` by `height`) no
/// wider or taller than `size` that lies inside `rect` (`[x0, y0, x1, y1]`)
/// is cleared. Returns how many went.
pub fn remove_dust(pixels: &mut [u8], width: u32, height: u32, rect: [u32; 4], size: u32) -> usize {
    let (specks, count) = dust(pixels, width, height, rect, size, true);
    for (index, speck) in specks.iter().enumerate() {
        if *speck {
            pixels[index * 4..index * 4 + 4].fill(0);
        }
    }
    count
}

/// Fill leftover: every hole of `pixels` (a clear patch no wider or
/// taller than `size` inside `rect`, ink all round it) is filled with
/// `rgba`, so specks of paper left inside inked or painted areas go.
/// Returns how many were filled.
pub fn fill_leftover(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    rect: [u32; 4],
    size: u32,
    rgba: [u8; 4],
) -> usize {
    let (holes, count) = dust(pixels, width, height, rect, size, false);
    for (index, hole) in holes.iter().enumerate() {
        if *hole {
            pixels[index * 4..index * 4 + 4].copy_from_slice(&rgba);
        }
    }
    count
}

/// Select garbage: the specks Remove dust would clear (or, not `ink`, the
/// holes Fill leftover would fill), as a mask of 255 for each of their
/// pixels and 0 elsewhere, and how many there are.
#[must_use]
pub fn dust_mask(
    pixels: &[u8],
    width: u32,
    height: u32,
    rect: [u32; 4],
    size: u32,
    ink: bool,
) -> (Vec<u8>, usize) {
    let (found, count) = dust(pixels, width, height, rect, size, ink);
    (
        found
            .into_iter()
            .map(|on| if on { 255 } else { 0 })
            .collect(),
        count,
    )
}

/// The specks (with `ink`: inked pixels joined at sides or corners; else
/// clear pixels joined at their sides, not touching the picture's edge)
/// no wider or taller than `size` inside `rect`: which pixels they hold,
/// and how many there are.
fn dust(
    pixels: &[u8],
    width: u32,
    height: u32,
    rect: [u32; 4],
    size: u32,
    ink: bool,
) -> (Vec<bool>, usize) {
    let (w, h) = (width as usize, height as usize);
    let [x0, y0, x1, y1] = rect.map(|value| value as usize);
    let (x1, y1) = (x1.min(w), y1.min(h));
    let wanted: Vec<bool> = (0..w * h)
        .map(|index| (pixels[index * 4 + 3] > 0) == ink)
        .collect();
    let mut found = vec![false; w * h];
    let mut seen = vec![false; w * h];
    let mut count = 0;
    let reach: &[(i64, i64)] = if ink {
        &[
            (-1, -1),
            (0, -1),
            (1, -1),
            (-1, 0),
            (1, 0),
            (-1, 1),
            (0, 1),
            (1, 1),
        ]
    } else {
        &[(0, -1), (-1, 0), (1, 0), (0, 1)]
    };
    for start in 0..w * h {
        if seen[start] || !wanted[start] {
            continue;
        }
        let mut speck = vec![start];
        seen[start] = true;
        let mut at = 0;
        let mut edge = false;
        while at < speck.len() {
            let index = speck[at];
            at += 1;
            let (x, y) = (index % w, index / w);
            edge |= x == 0 || y == 0 || x + 1 == w || y + 1 == h;
            for (dx, dy) in reach {
                let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                    continue;
                }
                let next = ny as usize * w + nx as usize;
                if !seen[next] && wanted[next] {
                    seen[next] = true;
                    speck.push(next);
                }
            }
        }
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (usize::MAX, usize::MAX, 0, 0);
        for index in &speck {
            let (x, y) = (index % w, index / w);
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
        let small = max_x - min_x < size as usize && max_y - min_y < size as usize;
        let inside = min_x >= x0 && min_y >= y0 && max_x < x1 && max_y < y1;
        if small && inside && (ink || !edge) {
            for index in speck {
                found[index] = true;
            }
            count += 1;
        }
    }
    (found, count)
}

fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// How far `p` is from the segment `a` to `b`.
fn segment_distance(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx * dx + dy * dy;
    let t = if length > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    distance(p, [a[0] + dx * t, a[1] + dy * t])
}

/// The indices of `samples` a copy simplified within `tolerance` pixels
/// keeps (Douglas and Peucker), the first and last always.
#[must_use]
pub fn simplified(samples: &[Sample], tolerance: f32) -> Vec<usize> {
    if samples.len() <= 2 {
        return (0..samples.len()).collect();
    }
    let last = samples.len() - 1;
    let mut keep = vec![false; samples.len()];
    keep[0] = true;
    keep[last] = true;
    let mut stack = vec![(0, last)];
    while let Some((a, b)) = stack.pop() {
        if b <= a + 1 {
            continue;
        }
        let (mut far, mut index) = (0.0, a);
        for (k, sample) in samples.iter().enumerate().take(b).skip(a + 1) {
            let away = segment_distance(sample.at, samples[a].at, samples[b].at);
            if away > far {
                far = away;
                index = k;
            }
        }
        if far > tolerance {
            keep[index] = true;
            stack.push((a, index));
            stack.push((index, b));
        }
    }
    (0..samples.len()).filter(|index| keep[*index]).collect()
}

/// `points` simplified within `tolerance` pixels.
#[must_use]
pub fn simplified_points(points: &[[f32; 2]], tolerance: f32) -> Vec<[f32; 2]> {
    let samples: Vec<Sample> = points
        .iter()
        .map(|at| Sample {
            at: *at,
            pressure: 1.0,
            speed: 0.0,
            tilt: 0.0,
            lean: [0.0, 0.0],
            width: 1.0,
            alpha: 1.0,
        })
        .collect();
    simplified(&samples, tolerance)
        .into_iter()
        .map(|index| points[index])
        .collect()
}
