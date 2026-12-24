use super::*;

#[test]
fn every_shape_is_drawn_and_registered_once() {
    for (name, inside) in SHAPES {
        let cover = coverage(inside);
        let filled = cover.iter().filter(|value| **value > 0.5).count();
        assert!(
            filled > 60 && filled < (SIDE * SIDE) as usize * 9 / 10,
            "{name}: {filled}"
        );
        let id = shape(name);
        assert_ne!(id, 0, "{name}");
        assert_eq!(shape(name), id, "{name} keeps its number");
    }
    // A flower is open in the middle, a chain link through its eye.
    assert!(!flower(0.0, 0.0) && flower(0.0, -0.7));
    assert!(!chain_link(0.0, 0.0) && chain_link(0.8, 0.0));
    assert_eq!(shape("nothing"), 0);
}
