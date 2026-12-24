//! Remove dust on raster pixels.

/// Remove dust: every speck of `pixels` (RGBA8, `width` by `height`) no
/// wider or taller than `size` that lies inside `rect` (`[x0, y0, x1, y1]`)
/// is cleared. Returns how many went.
pub fn remove_dust(pixels: &mut [u8], width: u32, height: u32, rect: [u32; 4], size: u32) -> usize {
    let (specks, count) = dust(pixels, width, height, rect, size);
    for (index, speck) in specks.iter().enumerate() {
        if *speck {
            pixels[index * 4..index * 4 + 4].fill(0);
        }
    }
    count
}

/// The specks (inked pixels joined at sides or corners) no wider or
/// taller than `size` inside `rect`: which pixels they hold, and how many
/// there are.
fn dust(
    pixels: &[u8],
    width: u32,
    height: u32,
    rect: [u32; 4],
    size: u32,
) -> (Vec<bool>, usize) {
    let (w, h) = (width as usize, height as usize);
    let [x0, y0, x1, y1] = rect.map(|value| value as usize);
    let (x1, y1) = (x1.min(w), y1.min(h));
    let wanted: Vec<bool> = (0..w * h)
        .map(|index| pixels[index * 4 + 3] > 0)
        .collect();
    let mut found = vec![false; w * h];
    let mut seen = vec![false; w * h];
    let mut count = 0;
    let reach: &[(i64, i64)] = &[
        (-1, -1),
        (0, -1),
        (1, -1),
        (-1, 0),
        (1, 0),
        (-1, 1),
        (0, 1),
        (1, 1),
    ];
    for start in 0..w * h {
        if seen[start] || !wanted[start] {
            continue;
        }
        let mut speck = vec![start];
        seen[start] = true;
        let mut at = 0;
        while at < speck.len() {
            let index = speck[at];
            at += 1;
            let (x, y) = (index % w, index / w);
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
        if small && inside {
            for index in speck {
                found[index] = true;
            }
            count += 1;
        }
    }
    (found, count)
}
