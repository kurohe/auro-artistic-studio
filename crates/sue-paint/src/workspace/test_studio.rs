use super::*;

#[test]
fn mirroring_flips_rows_and_columns() {
    let mut pixels: Vec<u8> = (0..2 * 2 * 4).map(|value| value as u8).collect();
    mirror(&mut pixels, 2, 2, true, false);
    assert_eq!(&pixels[..4], &[4, 5, 6, 7]);
    mirror(&mut pixels, 2, 2, true, true);
    assert_eq!(&pixels[..4], &[8, 9, 10, 11]);
}
