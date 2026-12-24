use super::*;

#[test]
fn selections_grow_shrink_and_paint() {
    let mut square = Selection::new(40, 40);
    square.rect([10, 10, 30, 30], Op::Replace);
    let grown = square.expanded(4.0);
    assert_eq!(grown.at(7, 20), 1.0, "three pixels out");
    assert_eq!(grown.at(3, 20), 0.0, "past the growth");
    assert!(grown.at(7, 7) < 1.0, "round at the corners");
    let shrunk = square.shrunk(4.0);
    assert_eq!(shrunk.at(15, 20), 1.0);
    assert_eq!(shrunk.at(11, 20), 0.0, "drawn in");
    assert!(!shrunk.is_empty());
    // The selection pen and its eraser.
    let mut painted = Selection::new(40, 40);
    painted.disc([20.0, 20.0], 5.0, true);
    assert_eq!(painted.at(20, 20), 1.0);
    assert_eq!(painted.at(30, 20), 0.0);
    painted.disc([20.0, 20.0], 2.0, false);
    assert_eq!(painted.at(20, 20), 0.0, "erased in the middle");
    assert_eq!(painted.at(23, 20), 1.0);
}

#[test]
fn shapes_combine_and_invert() {
    let mut selection = Selection::new(20, 10);
    assert!(selection.is_empty());
    assert_eq!(selection.bounds(), None);
    selection.rect([2, 2, 8, 6], Op::Replace);
    assert_eq!(selection.bounds(), Some([2, 2, 8, 6]));
    selection.rect([6, 4, 12, 8], Op::Add);
    assert_eq!(selection.bounds(), Some([2, 2, 12, 8]));
    selection.rect([0, 0, 4, 10], Op::Subtract);
    assert_eq!(selection.at(3, 3), 0.0);
    assert_eq!(selection.at(5, 3), 1.0);
    selection.rect([5, 0, 7, 10], Op::Intersect);
    assert_eq!(selection.bounds(), Some([5, 2, 7, 8]));
    selection.invert();
    assert_eq!(selection.at(0, 0), 1.0);
    assert_eq!(selection.at(5, 3), 0.0);
    assert_eq!(selection.at(99, 99), 0.0, "outside the picture");
}

#[test]
fn ellipses_and_lassos_fill_their_inside() {
    let mut selection = Selection::new(40, 40);
    selection.ellipse([0.0, 0.0, 40.0, 40.0], Op::Replace);
    assert_eq!(selection.at(20, 20), 1.0);
    assert_eq!(selection.at(1, 1), 0.0);
    let mut lasso = Selection::new(40, 40);
    lasso.polygon(&[[0.0, 0.0], [40.0, 0.0], [0.0, 40.0]], Op::Replace);
    assert_eq!(lasso.at(5, 5), 1.0);
    assert_eq!(lasso.at(35, 35), 0.0);
    assert_eq!(lasso.bounds().map(|b| b[0]), Some(0));
}

#[test]
fn outlines_follow_the_edge() {
    let mut selection = Selection::new(10, 10);
    selection.rect([2, 3, 6, 7], Op::Replace);
    let edges = selection.edges();
    assert_eq!(edges.len(), 4, "one run per side: {edges:?}");
    assert!(edges.contains(&[[2.0, 3.0], [6.0, 3.0]]));
    assert!(edges.contains(&[[6.0, 3.0], [6.0, 7.0]]));
    let alpha = RasterTile2D::from_bytes(
        2,
        1,
        sue_core::PixelFormat::Rgba8,
        vec![0, 0, 0, 255, 0, 0, 0, 0],
    )
    .unwrap();
    let from = Selection::from_alpha(&alpha);
    assert_eq!((from.at(0, 0), from.at(1, 0)), (1.0, 0.0));
}

#[test]
fn aspect_keeps_the_shape_of_a_drag() {
    assert_eq!(
        Aspect::Free.constrain([0.0, 0.0], [30.0, 10.0]),
        [30.0, 10.0]
    );
    assert_eq!(
        Aspect::Square.constrain([10.0, 10.0], [40.0, 20.0]),
        [40.0, 40.0],
        "the longer side rules"
    );
    assert_eq!(
        Aspect::Square.constrain([10.0, 10.0], [0.0, -30.0]),
        [-30.0, -30.0],
        "up and left stay up and left"
    );
    let wide = Aspect::Ratio {
        width: 16.0,
        height: 9.0,
    };
    let [x, y] = wide.constrain([0.0, 0.0], [32.0, 2.0]);
    assert_eq!((x, y), (32.0, 18.0));
    for aspect in [Aspect::Free, Aspect::Square, wide] {
        assert_eq!(Aspect::from_id(&aspect.id()), Some(aspect));
    }
    assert_eq!(Aspect::from_id("ratio 0 2"), None);
    assert_eq!(Aspect::from_id("round"), None);
}
