use super::*;

#[test]
fn an_open_curve_passes_through_its_points_and_keeps_its_ends() {
    let points = [[0.0, 0.0], [10.0, 10.0], [20.0, 0.0]];
    let curve = smooth_open(&points, 8);
    assert_eq!(curve.first(), Some(&[0.0, 0.0]));
    assert_eq!(curve.last(), Some(&[20.0, 0.0]));
    assert!(curve.contains(&[10.0, 10.0]), "through the middle point");
    assert_eq!(smooth_open(&points[..2], 8), points[..2].to_vec());
}

fn alpha(pixels: &[u8], width: u32, x: u32, y: u32) -> u8 {
    pixels[((y * width + x) * 4 + 3) as usize]
}

#[test]
fn frames_lay_out_divide_and_draw_with_gutters() {
    let panels = layout(&[2, 1], 200.0, 300.0, 10.0, 8.0, 12.0);
    assert_eq!(panels.len(), 3);
    assert_eq!(panels[0][0], [10.0, 10.0]);
    // Divide the bottom panel down the middle with a 10 pixel gutter.
    let divided = divide(&panels, [100.0, 150.0], [100.0, 295.0], 10.0).unwrap();
    assert_eq!(divided.len(), 4);
    assert!(signed_distance(&divided[2], [90.0, 250.0]) < 0.0);
    assert!(signed_distance(&divided[3], [110.0, 250.0]) < 0.0);
    assert!(
        signed_distance(&divided[2], [100.0, 250.0]) > 0.0,
        "the gutter is open"
    );
    assert!(divide(&panels, [-50.0, -50.0], [-40.0, -40.0], 10.0).is_none());
    // Clear inside, inked edges, paper in the gutters.
    let pixels = render_frames(&divided, 200, 300, 3.0, [255, 255, 255]);
    assert_eq!(alpha(&pixels, 200, 50, 60), 0, "inside a panel");
    assert_eq!(
        &pixels[((60 * 200 + 11) * 4) as usize..][..4],
        &[0, 0, 0, 255],
        "the border"
    );
    assert_eq!(
        &pixels[((60 * 200 + 100) * 4) as usize..][..4],
        &[255, 255, 255, 255],
        "a gutter"
    );
    assert_eq!(decode_panels(&encode_panels(&divided)).len(), 4);
}

#[test]
fn balloons_merge_into_one_outlined_shape() {
    let shapes = vec![
        Shape::Ellipse([20.0, 20.0, 120.0, 80.0]),
        Shape::Tail([[60.0, 70.0], [80.0, 70.0], [100.0, 130.0]]),
    ];
    let pixels = render_balloons(&shapes, 160, 160, 3.0);
    let pixel = |x: u32, y: u32| &pixels[((y * 160 + x) * 4) as usize..][..4];
    assert_eq!(pixel(70, 50), &[255, 255, 255, 255], "white inside");
    assert_eq!(pixel(70, 18)[0], 0, "a black outline just outside");
    assert_eq!(
        pixel(70, 81),
        &[255, 255, 255, 255],
        "no line where the tail joins"
    );
    assert_eq!(pixel(5, 5)[3], 0, "clear outside");
    assert_eq!(decode_shapes(&encode_shapes(&shapes)).len(), 2);
}

#[test]
fn focus_and_speed_lines_and_tone_paint() {
    let (width, height) = (120, 90);
    let mut pixels = vec![0; (width * height * 4) as usize];
    focus_lines(
        &mut pixels,
        width,
        height,
        [60.0, 45.0],
        40,
        0.5,
        4.0,
        0.3,
        7,
        [0, 0, 0],
    );
    assert_eq!(alpha(&pixels, width, 60, 45), 0, "the middle stays clear");
    let inked = (0..width)
        .filter(|&x| alpha(&pixels, width, x, 2) > 128)
        .count();
    assert!(inked > 5, "lines reach the edges: {inked}");
    let mut lines = vec![0; (width * height * 4) as usize];
    speed_lines(&mut lines, width, height, 30, 0.0, 3.0, 0.2, 3, [0, 0, 0]);
    assert!(
        lines
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel[3] > 128)
            .count()
            > 100
    );
    let mut toned = vec![0; (width * height * 4) as usize];
    tone(&mut toned, width, height, 0.3, 8.0, 45.0, [0, 0, 0]);
    let covered = toned
        .as_chunks::<4>()
        .0
        .iter()
        .map(|pixel| f32::from(pixel[3]) / 255.0)
        .sum::<f32>()
        / (width * height) as f32;
    assert!((covered - 0.3).abs() < 0.06, "about 30% covered: {covered}");
}

#[test]
fn effect_lines_keep_their_settings() {
    let lines = EffectLines {
        speed: false,
        a: [10.5, 20.0],
        b: [300.0, 200.25],
        count: 77,
        line: 3.5,
        seed: 12_345,
        rgb: [10, 20, 30],
        style: EffectStyle {
            count: 77,
            ..EffectStyle::default()
        },
    };
    assert_eq!(EffectLines::decode(&lines.encode()), Some(lines));
    let speed = EffectLines {
        speed: true,
        style: EffectStyle {
            count: 77,
            ..EffectStyle::speed()
        },
        ..lines
    };
    assert_eq!(EffectLines::decode(&speed.encode()), Some(speed));
    assert_eq!(EffectLines::decode("s;1,2;3"), None);
    let drawn = lines.draw(320, 240);
    assert!(drawn.as_chunks::<4>().0.iter().any(|pixel| pixel[3] > 200));
}
