use super::*;

#[test]
fn hsv_round_trips_through_rgb() {
    for rgb in [
        [255, 0, 0],
        [0, 128, 255],
        [12, 200, 90],
        [255, 255, 255],
        [0, 0, 0],
    ] {
        let back = bytes(Hsv::from_rgb(unit(rgb)).to_rgb());
        assert_eq!(back, rgb);
    }
    let red = Hsv::from_rgb([1.0, 0.0, 0.0]);
    assert_eq!((red.h, red.s, red.v), (0.0, 1.0, 1.0));
    let blue = Hsv::from_rgb([0.0, 0.0, 1.0]);
    assert!((blue.h - 240.0).abs() < 1e-3);
}

#[test]
fn hex_text_reads_and_writes() {
    assert_eq!(hex([255, 16, 0]), "#ff1000");
    assert_eq!(parse_hex("#FF1000"), Some([255, 16, 0]));
    assert_eq!(parse_hex("ff1000"), Some([255, 16, 0]));
    assert_eq!(parse_hex("#ff10"), None);
    assert_eq!(parse_hex("#gg0000"), None);
}

#[test]
fn history_keeps_the_newest_once() {
    let mut history = History::default();
    history.push([1, 1, 1]);
    history.push([2, 2, 2]);
    history.push([1, 1, 1]);
    assert_eq!(history.colors(), &[[1, 1, 1], [2, 2, 2]]);
    for value in 0..100 {
        history.push([value, 0, 0]);
    }
    assert_eq!(history.colors().len(), History::LIMIT);
}
