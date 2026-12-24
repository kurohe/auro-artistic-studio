use super::*;

/// A 30 by 20 picture: a black line down the middle, a hint stroke
/// of red on the left and of blue on the right.
fn two_areas() -> (Vec<u8>, Vec<u8>, u32, u32) {
    let (w, h) = (30_u32, 20_u32);
    let mut lines = vec![0_u8; (w * h * 4) as usize];
    let mut hints = vec![0_u8; (w * h * 4) as usize];
    for y in 0..h {
        let at = ((y * w + 15) * 4) as usize;
        lines[at..at + 4].copy_from_slice(&[0, 0, 0, 255]);
    }
    for y in 8..12 {
        for (x, rgb) in [(4, [255, 0, 0]), (25, [0, 0, 255])] {
            let at = ((y * w + x) * 4) as usize;
            hints[at..at + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
    }
    (lines, hints, w, h)
}

#[test]
fn each_area_takes_the_color_of_its_own_hint() {
    let (lines, hints, w, h) = two_areas();
    let out = colorize(&lines, &hints, w, h, 0.0).unwrap();
    let at = |x: u32, y: u32| {
        let index = ((y * w + x) * 4) as usize;
        [out[index], out[index + 1], out[index + 2], out[index + 3]]
    };
    // Far corners, past the hints, keep to their side of the line.
    assert_eq!(at(0, 0), [255, 0, 0, 255]);
    assert_eq!(at(14, 19), [255, 0, 0, 255]);
    assert_eq!(at(16, 0), [0, 0, 255, 255]);
    assert_eq!(at(29, 19), [0, 0, 255, 255]);
}

#[test]
fn an_area_without_a_hint_takes_the_nearest_through_a_gap() {
    let (mut lines, mut hints, w, h) = two_areas();
    // No blue hint; a gap in the line at the top.
    for pixel in hints.as_chunks_mut::<4>().0 {
        if pixel[2] == 255 {
            *pixel = [0, 0, 0, 0];
        }
    }
    let gap = (15 * 4) as usize;
    lines[gap..gap + 4].fill(0);
    let out = colorize(&lines, &hints, w, h, 0.0).unwrap();
    let right = ((10 * w + 28) * 4) as usize;
    assert_eq!(&out[right..right + 3], &[255, 0, 0]);
    // No hint at all: nothing to color from.
    let empty = vec![0_u8; hints.len()];
    assert_eq!(colorize(&lines, &empty, w, h, 0.0), None);
    // A picture of the wrong size.
    assert_eq!(colorize(&lines[..8], &hints, w, h, 0.0), None);
}

#[test]
fn blur_softens_where_the_areas_meet() {
    let (lines, hints, w, h) = two_areas();
    let sharp = colorize(&lines, &hints, w, h, 0.0).unwrap();
    let soft = colorize(&lines, &hints, w, h, 3.0).unwrap();
    let at = ((10 * w + 14) * 4) as usize;
    assert_eq!(sharp[at + 2], 0);
    assert!(soft[at + 2] > 0, "blue reaches across the line");
}
