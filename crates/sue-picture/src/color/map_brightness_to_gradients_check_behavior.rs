use super::*;

#[test]
fn a_gradient_reads_back_from_its_text() {
    let mut map = GradientMap::of(&[
        Stop::new(0.0, [10, 20, 30]),
        Stop {
            at: 0.4,
            rgb: [200, 100, 0],
            alpha: 128,
            color: StopColor::Main,
        },
        Stop::new(1.0, [250, 250, 240]),
    ])
    .unwrap();
    map.mix = Response::new(&[[0.0, 0.0], [0.5, 0.7], [1.0, 1.0]]);
    let text = map.to_text();
    assert_eq!(GradientMap::from_text(&text), Some(map), "{text}");
    // The drawing color as a source reads back, and is filled in.
    let drawing = GradientMap::sourced((StopColor::Drawing, 255), (StopColor::Drawing, 0));
    let text = drawing.to_text();
    assert!(text.contains("@d"), "{text}");
    assert_eq!(GradientMap::from_text(&text), Some(drawing));
    let used = drawing.with_drawing([1; 3], [2; 3], [3; 3]);
    assert_eq!(used.stops()[0].rgb, [3; 3]);
    assert_eq!((used.stops()[1].rgb, used.stops()[1].alpha), ([3; 3], 0));
    // Owned: the colors stay, the sources go.
    let owned = used.owned();
    assert!(
        owned
            .stops()
            .iter()
            .all(|stop| stop.color == StopColor::Own)
    );
    assert_eq!(owned.with_drawing([9; 3], [9; 3], [9; 3]), owned);
    assert_eq!(owned.stops()[0].rgb, [3; 3]);
    assert!(!map.is_two());
    assert!(GradientMap::two([1, 2, 3], [4, 5, 6]).is_two());
    // Not a gradient.
    assert_eq!(GradientMap::from_text("nonsense"), None);
    assert_eq!(GradientMap::from_text("0,0 1,1|0@000000ff@c"), None);
}

#[test]
fn stops_are_looked_up_in_order_and_mixed_through_the_curve() {
    let map = GradientMap::of(&[
        Stop::new(1.0, [255, 255, 255]),
        Stop::new(0.0, [0, 0, 0]),
        Stop::new(0.5, [255, 0, 0]),
    ])
    .unwrap();
    assert_eq!(map.stops()[1].rgb, [255, 0, 0], "sorted by place");
    assert_eq!(map.at(0.0), [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(map.at(0.5), [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(map.at(1.0), [1.0, 1.0, 1.0, 1.0]);
    let quarter = map.at(0.25);
    assert!((quarter[0] - 0.5).abs() < 1e-4 && quarter[1].abs() < 1e-4);
    // A curve that holds everything at the middle.
    let mut flat = map;
    flat.mix = Response::new(&[[0.0, 0.5], [1.0, 0.5]]);
    assert_eq!(flat.at(0.1), [1.0, 0.0, 0.0, 1.0]);
}

#[test]
fn stops_are_added_removed_and_take_the_drawing_colors() {
    let mut map = GradientMap::two([0, 0, 0], [255, 255, 255]);
    let index = map.add_at(0.5).unwrap();
    assert_eq!(index, 1);
    assert_eq!(
        map.stops()[1].rgb,
        [128, 128, 128],
        "the color it had there"
    );
    for _ in 3..MAX_STOPS {
        assert!(map.add_at(0.7).is_some());
    }
    assert_eq!(map.add_at(0.2), None, "full");
    while map.remove(0) {}
    assert_eq!(map.stops().len(), 2, "two stay");
    let mut drawing = GradientMap::two([9, 9, 9], [8, 8, 8]);
    drawing.stop_mut(0).unwrap().color = StopColor::Main;
    drawing.stop_mut(1).unwrap().color = StopColor::Sub;
    let used = drawing.with_colors([1, 2, 3], [4, 5, 6]);
    assert_eq!(used.stops()[0].rgb, [1, 2, 3]);
    assert_eq!(used.stops()[1].rgb, [4, 5, 6]);
    // Moving a stop past another keeps track of it.
    let mut moved = GradientMap::of(&[
        Stop::new(0.0, [0; 3]),
        Stop::new(0.5, [1; 3]),
        Stop::new(1.0, [2; 3]),
    ])
    .unwrap();
    moved.stop_mut(0).unwrap().at = 0.75;
    assert_eq!(moved.sort_keeping(0), 1);
    assert_eq!(moved.stops()[1].rgb, [0; 3]);
}
