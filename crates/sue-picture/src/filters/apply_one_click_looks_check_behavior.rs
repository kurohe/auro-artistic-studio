use super::*;

fn picture() -> Vec<u8> {
    // A left to right ramp, red to blue, fully covered.
    (0..32 * 24)
        .flat_map(|index| {
            let x = (index % 32) as u8 * 8;
            [255 - x, 80, x, 255]
        })
        .collect()
}

#[test]
fn every_look_changes_the_picture_and_strength_zero_keeps_it() {
    for effect in [false, true] {
        for index in 0..LOOKS {
            let mut pixels = picture();
            apply(&mut pixels, 32, 24, effect, index, 1.0);
            assert_ne!(pixels, picture(), "{} changes it", name(effect, index));
            let mut kept = picture();
            apply(&mut kept, 32, 24, effect, index, 0.0);
            assert_eq!(kept, picture(), "{} at 0 keeps it", name(effect, index));
        }
    }
    // Monochrome leaves no color.
    let mut gray = picture();
    apply(&mut gray, 32, 24, false, 5, 1.0);
    assert!(
        gray.as_chunks::<4>()
            .0
            .iter()
            .all(|p| p[0] == p[1] && p[1] == p[2])
    );
    // Colors keep the layer's coverage.
    let mut clear = vec![0_u8; 8 * 8 * 4];
    apply(&mut clear, 8, 8, false, 2, 1.0);
    assert!(clear.as_chunks::<4>().0.iter().all(|p| p[3] == 0));
}
