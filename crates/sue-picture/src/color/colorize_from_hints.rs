//! Edit, Colorize with a hint image: the areas the line art closes are
//! filled from the colors of a hint layer's strokes, here on the device
//! with no model and nothing sent anywhere.
//!
//! Each pixel takes the color of the hint stroke it can reach most
//! cheaply, where crossing a line costs much more than a step through an
//! open area: a stroke inside an area fills that area, and an area with
//! no stroke of its own takes the nearest one through the gaps of its
//! lines. The result is softened by the blur strength, and lies under
//! the line art.
//!
//! Colorize everything without hints (Clip Studio Paint's "Colorize
//! all", which needs a trained model) is not built (Q5 of the v0.0.8
//! plan).

/// What a step into a pixel costs: 1 in the open, and this much more on
/// a line of full ink.
const LINE_COST: f32 = 400.0;

/// The most one step costs: a step onto a line of full ink.
const MAX_STEP: u32 = 1 + LINE_COST as u32;

/// How much of a line a pixel of `line` (straight RGBA) is, 0 to 1: dark
/// and opaque is a line, light or clear is not.
fn ink(line: [u8; 4]) -> f32 {
    let alpha = f32::from(line[3]) / 255.0;
    let light =
        (0.299 * f32::from(line[0]) + 0.587 * f32::from(line[1]) + 0.114 * f32::from(line[2]))
            / 255.0;
    (alpha * (1.0 - light) * 1.6).clamp(0.0, 1.0)
}

/// Colors `lines` (the line art, straight RGBA, `width` by `height`)
/// from the strokes of `hints` (the same size): an opaque picture of
/// flat colors, softened by `blur` pixels. `None` when the hint layer
/// has no stroke.
#[must_use]
pub fn colorize(lines: &[u8], hints: &[u8], width: u32, height: u32, blur: f32) -> Option<Vec<u8>> {
    let (w, h) = (width as usize, height as usize);
    let count = w * h;
    if lines.len() < count * 4
        || hints.len() < count * 4
        || count == 0
        || u32::try_from(count).is_err()
    {
        return None;
    }
    let step: Vec<u32> = lines
        .as_chunks::<4>()
        .0
        .iter()
        .take(count)
        .map(|pixel| ((1.0 + ink(*pixel) * LINE_COST).round() as u32).clamp(1, MAX_STEP))
        .collect();
    let mut cost = vec![u32::MAX; count];
    let mut color = vec![[0_u8; 3]; count];
    // Every step costs 1 to MAX_STEP, so the cheapest pixel left is
    // always within MAX_STEP of the last one: a ring of buckets, one per
    // cost (Dial's way), finds it without sorting, in four bytes a
    // waiting pixel, which keeps a large canvas quick and small.
    let ring = MAX_STEP as usize + 1;
    let mut buckets: Vec<Vec<u32>> = vec![Vec::new(); ring];
    let mut waiting = 0_usize;
    for (index, pixel) in hints.as_chunks::<4>().0.iter().take(count).enumerate() {
        if pixel[3] >= 128 {
            cost[index] = 0;
            color[index] = [pixel[0], pixel[1], pixel[2]];
            buckets[0].push(index as u32);
            waiting += 1;
        }
    }
    if waiting == 0 {
        return None;
    }
    let mut spent = 0_u32;
    while waiting > 0 {
        let Some(index) = buckets[spent as usize % ring].pop() else {
            spent += 1;
            continue;
        };
        waiting -= 1;
        let index = index as usize;
        if cost[index] != spent {
            // Reached more cheaply since it was put here.
            continue;
        }
        let (x, y) = (index % w, index / w);
        let neighbours = [
            (x > 0).then(|| index - 1),
            (x + 1 < w).then(|| index + 1),
            (y > 0).then(|| index - w),
            (y + 1 < h).then(|| index + w),
        ];
        for next in neighbours.into_iter().flatten() {
            let reach = spent + step[next];
            if reach < cost[next] {
                cost[next] = reach;
                color[next] = color[index];
                buckets[reach as usize % ring].push(next as u32);
                waiting += 1;
            }
        }
    }
    let mut out: Vec<u8> = color
        .iter()
        .flat_map(|[r, g, b]| [*r, *g, *b, 255])
        .collect();
    if blur > 0.05 {
        crate::filters::blur_pixels(&mut out, width, height, blur);
    }
    Some(out)
}

#[cfg(test)]
#[path = "colorize_from_hints_check_behavior.rs"]
mod tests;
