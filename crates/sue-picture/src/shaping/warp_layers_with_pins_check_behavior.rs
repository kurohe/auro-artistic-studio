use super::*;

fn close(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
}

#[test]
fn pins_carry_the_picture_rigidly() {
    // No pins and unmoved pins change nothing; one pin translates.
    assert_eq!(deform([3.0, 4.0], &[]), [3.0, 4.0]);
    assert!(close(
        forward([3.0, 4.0], &[Pin::at([0.0, 0.0])]),
        [3.0, 4.0]
    ));
    let moved = Pin::at([0.0, 0.0]).dragged([5.0, -2.0]);
    assert!(close(forward([3.0, 4.0], &[moved]), [8.0, 2.0]));
    // Two pins turned a quarter around the first: everything turns.
    let turn = [
        Pin::at([0.0, 0.0]),
        Pin::at([10.0, 0.0]).dragged([0.0, 10.0]),
    ];
    assert!(close(forward([5.0, 5.0], &turn), [-5.0, 5.0]));
    assert!(
        close(forward([10.0, 0.0], &turn), [0.0, 10.0]),
        "a pin lands where it was dragged"
    );
    // A point between still and dragged pins moves part way, smoothly.
    let bend = [
        Pin::at([0.0, 0.0]),
        Pin::at([100.0, 0.0]),
        Pin::at([50.0, 0.0]).dragged([50.0, 30.0]),
    ];
    let near = forward([45.0, 0.0], &bend);
    let far = forward([5.0, 0.0], &bend);
    assert!(
        near[1] > far[1] && near[1] > 10.0 && far[1] < 5.0,
        "{near:?} {far:?}"
    );
}

#[test]
fn a_warped_layer_moves_its_pixels_and_keeps_pinned_ones() {
    let (width, height) = (64, 64);
    let mut source = vec![0; (width * height * 4) as usize];
    // A red square at 8..16, a blue one at 44..52.
    for y in 8..16 {
        for x in 8..16 {
            source[((y * width + x) * 4) as usize..][..4].copy_from_slice(&[255, 0, 0, 255]);
        }
    }
    for y in 44..52 {
        for x in 44..52 {
            source[((y * width + x) * 4) as usize..][..4].copy_from_slice(&[0, 0, 255, 255]);
        }
    }
    let still = [Pin::at([12.0, 12.0]), Pin::at([48.0, 48.0])];
    assert_eq!(warp(&source, width, height, &still, 8), source);
    // Hold the red square, drag the blue one up by 20.
    let pins = [
        Pin::at([12.0, 12.0]),
        Pin::at([48.0, 48.0]).dragged([48.0, 28.0]),
    ];
    let bent = warp(&source, width, height, &pins, 4);
    let pixel = |buffer: &[u8], x: u32, y: u32| {
        let index = ((y * width + x) * 4) as usize;
        [
            buffer[index],
            buffer[index + 1],
            buffer[index + 2],
            buffer[index + 3],
        ]
    };
    assert_eq!(
        pixel(&bent, 12, 12),
        [255, 0, 0, 255],
        "the held square stays"
    );
    assert_eq!(
        pixel(&bent, 48, 28)[2],
        255,
        "the dragged square came along"
    );
    assert!(pixel(&bent, 48, 48)[3] < 128, "and left its old place");
    assert_eq!(bounds(&source, width, height), Some([8, 8, 52, 52]));
}

/// A 64 by 64 clear picture with a red square at 8..16 and a blue
/// one at 44..52, apart.
fn two_squares() -> Vec<u8> {
    let width = 64;
    let mut source = vec![0; 64 * 64 * 4];
    for y in 8..16 {
        for x in 8..16 {
            source[(y * width + x) * 4..][..4].copy_from_slice(&[255, 0, 0, 255]);
        }
    }
    for y in 44..52 {
        for x in 44..52 {
            source[(y * width + x) * 4..][..4].copy_from_slice(&[0, 0, 255, 255]);
        }
    }
    source
}

fn pixel(buffer: &[u8], x: u32, y: u32) -> [u8; 4] {
    let index = ((y * 64 + x) * 4) as usize;
    [
        buffer[index],
        buffer[index + 1],
        buffer[index + 2],
        buffer[index + 3],
    ]
}

#[test]
fn the_puppet_mesh_lies_on_the_silhouette_in_separate_parts() {
    let source = two_squares();
    let mesh = PuppetMesh::build(&source, 64, 64, 8, 0.0);
    assert_eq!(mesh.parts(), 2, "the two squares are apart");
    // The red square fills one square of the grid, the blue one (off
    // the grid) four; two triangles each.
    assert_eq!(mesh.triangles().len(), 10);
    assert!(mesh.part_at([12.0, 12.0]).is_some());
    assert_ne!(mesh.part_at([12.0, 12.0]), mesh.part_at([48.0, 48.0]));
    assert_eq!(mesh.part_at([28.0, 28.0]), None, "nothing drawn near");
    // Expansion reaches further, and joins what comes close.
    let wide = PuppetMesh::build(&source, 64, 64, 8, 4.0);
    assert!(wide.triangles().len() > 4);
    let joined = PuppetMesh::build(&source, 64, 64, 8, 20.0);
    assert_eq!(joined.parts(), 1);
}

#[test]
fn puppet_warp_moves_only_the_part_a_pin_is_on() {
    let source = two_squares();
    let settings = PuppetSettings::default();
    // Unmoved pins change nothing.
    let still = [Pin::at([12.0, 12.0]), Pin::at([48.0, 48.0])];
    assert_eq!(puppet(&source, 64, 64, &still, &settings), source);
    // One pin on the blue square, dragged up by 20: the red square,
    // with no pin of its own, stays where it is. (The one-piece bend
    // carries everything along with a single pin.)
    let pins = [Pin::at([48.0, 48.0]).dragged([48.0, 28.0])];
    let bent = puppet(&source, 64, 64, &pins, &settings);
    assert_eq!(pixel(&bent, 12, 12), [255, 0, 0, 255], "the red stays");
    assert_eq!(pixel(&bent, 48, 28), [0, 0, 255, 255], "the blue came");
    assert_eq!(pixel(&bent, 48, 48)[3], 0, "and left its old place");
    let whole = warp(&source, 64, 64, &pins, 4);
    assert_eq!(pixel(&whole, 12, 12)[3], 0, "the one-piece bend moves red");
    // Keep original image: the old place keeps the picture.
    let kept = puppet(
        &source,
        64,
        64,
        &pins,
        &PuppetSettings {
            keep_original: true,
            ..settings
        },
    );
    assert_eq!(pixel(&kept, 48, 48), [0, 0, 255, 255]);
    assert_eq!(pixel(&kept, 48, 28), [0, 0, 255, 255]);
}

#[test]
fn a_pin_turns_its_part() {
    // A long bar across the picture, one pin in its middle turned a
    // quarter: the bar stands up.
    let mut source = vec![0_u8; 64 * 64 * 4];
    for y in 30..34 {
        for x in 8..56 {
            source[(y * 64 + x) * 4..][..4].copy_from_slice(&[0, 0, 0, 255]);
        }
    }
    let mut pin = Pin::at([32.0, 32.0]);
    pin.angle = std::f32::consts::FRAC_PI_2;
    let settings = PuppetSettings::default();
    let turned = puppet(&source, 64, 64, &[pin], &settings);
    assert_eq!(pixel(&turned, 32, 12)[3], 255, "the bar stands up");
    assert_eq!(pixel(&turned, 12, 32)[3], 0, "and left across");
    // With Correct pin rotation off, an unturned pin holds its angle;
    // still it changes nothing on its own.
    let held = puppet(
        &source,
        64,
        64,
        &[Pin::at([32.0, 32.0])],
        &PuppetSettings {
            correct_pin_rotation: false,
            ..settings
        },
    );
    assert_eq!(held, source);
    // Nearest pixel sampling keeps hard colors.
    let hard = puppet(
        &two_squares(),
        64,
        64,
        &[Pin::at([48.0, 48.0]).dragged([48.5, 28.3])],
        &PuppetSettings {
            interpolation: Interpolation::Nearest,
            ..settings
        },
    );
    assert!(hard.chunks(4).all(|pixel| pixel[3] == 0 || pixel[3] == 255));
}

#[test]
fn pins_are_picked_one_by_one_or_together() {
    let mut pins = vec![
        Pin::at([0.0, 0.0]),
        Pin::at([10.0, 0.0]),
        Pin::at([20.0, 0.0]),
    ];
    pick(&mut pins, 0, false);
    pick(&mut pins, 2, true);
    let picked: Vec<bool> = pins.iter().map(|pin| pin.picked).collect();
    assert_eq!(picked, [true, false, true], "Shift adds");
    pick(&mut pins, 2, true);
    assert!(!pins[2].picked, "Shift on a picked one takes it out");
    pick(&mut pins, 1, false);
    assert_eq!(
        pins.iter().filter(|pin| pin.picked).count(),
        1,
        "a plain click picks one"
    );
    pick_inside(&mut pins, [5.0, -1.0, 25.0, 1.0], false);
    let picked: Vec<bool> = pins.iter().map(|pin| pin.picked).collect();
    assert_eq!(picked, [false, true, true]);
    move_picked(&mut pins, [0.0, 5.0]);
    assert_eq!(pins[0].to, [0.0, 0.0]);
    assert_eq!(pins[1].to, [10.0, 5.0]);
    turn_picked(&mut pins, [10.0, 5.0], std::f32::consts::FRAC_PI_2);
    assert!(close(pins[1].to, [10.0, 5.0]));
    assert!(close(pins[2].to, [10.0, 15.0]));
    assert!((pins[2].angle - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
    assert_eq!(pins[0].angle, 0.0, "only the picked turn");
}
