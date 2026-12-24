use super::*;

/// A white picture with a black square in its middle.
fn square() -> Vec<u8> {
    let mut pixels = vec![255; 60 * 60 * 4];
    for y in 25..35 {
        for x in 25..35 {
            pixels[(y * 60 + x) * 4..][..3].copy_from_slice(&[0, 0, 0]);
        }
    }
    pixels
}

fn gray(pixels: &[u8], x: usize, y: usize) -> u8 {
    pixels[(y * 60 + x) * 4]
}

#[test]
fn copy_stamp_paints_what_lies_at_the_source() {
    let source = square();
    let mut pixels = square();
    // The square's middle (30, 30) copied to (10, 10).
    stamp(
        &mut pixels,
        60,
        60,
        &source,
        [10.0, 10.0],
        4.0,
        1.0,
        [20.0, 20.0],
    )
    .unwrap();
    assert_eq!(gray(&pixels, 10, 10), 0);
    assert_eq!(gray(&pixels, 30, 30), 0);
    // Outside the dab nothing changes.
    assert_eq!(gray(&pixels, 20, 10), 255);
    // A source off the canvas leaves the pixel as it was.
    let mut edge = square();
    stamp(
        &mut edge,
        60,
        60,
        &source,
        [10.0, 10.0],
        4.0,
        1.0,
        [-40.0, 0.0],
    );
    assert_eq!(gray(&edge, 10, 10), 255);
}

#[test]
fn blend_dabs_liquify() {
    // Push moves black to the right of the square.
    let mut push = square();
    for step in 0..8 {
        let x = 30.0 + step as f32 * 2.0;
        dab(
            &mut push,
            60,
            60,
            BlendKind::Push,
            [x, 30.0],
            10.0,
            1.0,
            [2.0, 0.0],
        );
    }
    assert!(gray(&push, 37, 30) < 128, "dark pushed past the edge");
    // Expand swells the square; pinch shrinks it.
    let mut expand = square();
    let mut pinch = square();
    for _ in 0..5 {
        dab(
            &mut expand,
            60,
            60,
            BlendKind::Expand,
            [30.0, 30.0],
            14.0,
            1.0,
            [0.0, 0.0],
        );
        dab(
            &mut pinch,
            60,
            60,
            BlendKind::Pinch,
            [30.0, 30.0],
            14.0,
            1.0,
            [0.0, 0.0],
        );
    }
    let dark = |pixels: &[u8]| (0..60 * 60).filter(|index| pixels[index * 4] < 128).count();
    assert!(dark(&expand) > dark(&square()));
    assert!(dark(&pinch) < dark(&square()));
    // Twirl turns it: the square's corner moves.
    let mut twirl = square();
    for _ in 0..5 {
        dab(
            &mut twirl,
            60,
            60,
            BlendKind::Twirl,
            [30.0, 30.0],
            14.0,
            1.0,
            [0.0, 0.0],
        );
    }
    assert_ne!(twirl, square());
    // A dab off the picture changes nothing.
    let mut same = square();
    assert!(
        dab(
            &mut same,
            60,
            60,
            BlendKind::Push,
            [-100.0, -100.0],
            5.0,
            1.0,
            [0.0, 0.0]
        )
        .is_none()
    );
}

/// A white picture with a black dot of 3 by 3 around `(x, y)`.
fn dot(x: usize, y: usize) -> Vec<u8> {
    let mut pixels = vec![255; 60 * 60 * 4];
    for dy in 0..3 {
        for dx in 0..3 {
            pixels[((y + dy - 1) * 60 + x + dx - 1) * 4..][..3].copy_from_slice(&[0, 0, 0]);
        }
    }
    pixels
}

/// The middle of the dark pixels.
fn dark_middle(pixels: &[u8]) -> [f32; 2] {
    let (mut sum, mut count) = ([0.0_f32; 2], 0.0_f32);
    for y in 0..60 {
        for x in 0..60 {
            if gray(pixels, x, y) < 128 {
                sum[0] += x as f32;
                sum[1] += y as f32;
                count += 1.0;
            }
        }
    }
    [sum[0] / count, sum[1] / count]
}

fn liquify(pixels: &mut [u8], mode: LiquifyMode, motion: [f32; 2]) {
    for _ in 0..6 {
        dab(
            pixels,
            60,
            60,
            BlendKind::of_mode(mode.mode()).unwrap(),
            [30.0, 30.0],
            16.0,
            1.0,
            motion,
        );
    }
}

#[test]
fn liquify_has_five_modes_each_moving_the_picture_its_own_way() {
    // Every mode a mode of its own, by number and by name, and none
    // the Copy stamp's.
    let mut modes: Vec<u8> = LiquifyMode::ALL.iter().map(|mode| mode.mode()).collect();
    modes.sort_unstable();
    modes.dedup();
    assert_eq!(modes.len(), 7);
    assert!(!is_liquify(COPY_STAMP) && !is_liquify(0) && !is_liquify(1));
    for mode in LiquifyMode::ALL {
        assert!(is_liquify(mode.mode()));
        assert_eq!(LiquifyMode::of_mode(mode.mode()), Some(mode));
        assert!(!mode.label().is_empty());
    }
    // A dot right of the middle: the twirls carry it up or down.
    let start = dark_middle(&dot(38, 30));
    let mut counter = dot(38, 30);
    liquify(&mut counter, LiquifyMode::TwirlCounterclockwise, [0.0, 0.0]);
    let mut clockwise = dot(38, 30);
    liquify(&mut clockwise, LiquifyMode::TwirlClockwise, [0.0, 0.0]);
    assert!(dark_middle(&counter)[1] < start[1] - 0.5, "up the screen");
    assert!(
        dark_middle(&clockwise)[1] > start[1] + 0.5,
        "down the screen"
    );
    // A stroke going right: Push carries the dot to the right.
    let start = dark_middle(&dot(30, 30));
    let mut along = dot(30, 30);
    liquify(&mut along, LiquifyMode::Push, [2.0, 0.0]);
    assert!(dark_middle(&along)[0] > start[0] + 0.5);
    assert!((dark_middle(&along)[1] - start[1]).abs() < 0.5);
}

#[test]
fn hardness_keeps_a_dab_whole_further_out() {
    let soft_at = |hardness: f32| {
        let mut pixels = square();
        dab_hard(
            &mut pixels,
            60,
            60,
            BlendKind::Push,
            [30.0, 30.0],
            12.0,
            1.0,
            [1.0, 0.0],
            hardness,
        );
        pixels
    };
    // No hardness is the plain dab.
    let mut plain = square();
    dab(
        &mut plain,
        60,
        60,
        BlendKind::Push,
        [30.0, 30.0],
        12.0,
        1.0,
        [1.0, 0.0],
    );
    assert_eq!(soft_at(0.0), plain);
    // Halfway out (the square's edge) a hard dab does more.
    let change =
        |pixels: &[u8]| i32::from(gray(pixels, 25, 30)) - i32::from(gray(&square(), 25, 30));
    assert!(change(&soft_at(0.8)).abs() > change(&plain).abs());
    assert_eq!(falloff_sq(0.25, 0.6), 1.0);
    assert!(falloff_sq(0.25, 0.0) < 1.0);
    assert_eq!(falloff_sq(1.0, 0.9), 0.0);
}
