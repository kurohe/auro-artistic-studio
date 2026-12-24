use super::*;

/// A hand's wobble: points along `path` nudged a little either way.
fn wobbly(path: &[[f32; 2]]) -> Vec<[f32; 2]> {
    path.iter()
        .enumerate()
        .map(|(index, p)| {
            let nudge = ((index * 7919) % 13) as f32 / 13.0 - 0.5;
            [p[0] + nudge * 2.0, p[1] - nudge * 2.0]
        })
        .collect()
}

fn kind(points: &[[f32; 2]]) -> &'static str {
    let Some(shape) = recognize(points, 2.0) else {
        return "none";
    };
    let corners = simplify(&shape, 1.0).len();
    if distance(shape[0], shape[shape.len() - 1]) < 3.0 {
        if corners > 8 { "ellipse" } else { "polygon" }
    } else if corners == 2 {
        "line"
    } else if corners > 8 {
        "arc"
    } else {
        "polyline"
    }
}

/// A hand that slips once still drew the shape: a line with a spike
/// 40 pixels high is read as the line, and an arc with a bite out of
/// it as the arc, on the circle it was drawn on.
#[test]
fn a_spike_in_a_line_and_a_bite_in_an_arc_are_read_past() {
    let mut line: Vec<[f32; 2]> = (0..=100)
        .map(|i| [i as f32 * 4.0, i as f32 * 1.5])
        .collect();
    for (index, up) in [(48, 20.0), (49, 40.0), (50, 40.0), (51, 20.0)] {
        line[index][1] -= up;
    }
    let read = recognize(&line, 2.0).expect("a line");
    assert_eq!(kind(&line), "line");
    let (first, last) = (read[0], read[read.len() - 1]);
    assert!(distance(first, [0.0, 0.0]) < 1.0 && distance(last, [400.0, 150.0]) < 1.0);

    let mut arc: Vec<[f32; 2]> = (0..=80)
        .map(|i| {
            let a = std::f32::consts::PI * (1.0 + i as f32 / 80.0 * 0.7);
            [100.0 + 80.0 * a.cos(), 100.0 + 80.0 * a.sin()]
        })
        .collect();
    for point in &mut arc[38..43] {
        // A bite toward the middle of the circle.
        point[0] += (100.0 - point[0]) * 0.2;
        point[1] += (100.0 - point[1]) * 0.2;
    }
    assert_eq!(kind(&arc), "arc");
    let read = recognize(&arc, 2.0).expect("an arc");
    for point in &read {
        let off = (distance(*point, [100.0, 100.0]) - 80.0).abs();
        assert!(off < 2.0, "the arc lies on its circle: {off}");
    }
}

#[test]
fn the_best_circle_through_samples_is_found() {
    let circle: Vec<[f32; 2]> = (0..30)
        .map(|i| {
            let a = i as f32 / 30.0 * 2.0;
            [40.0 + 25.0 * a.cos(), -10.0 + 25.0 * a.sin()]
        })
        .collect();
    let (center, radius) = circle_fit(&circle).expect("a circle");
    assert!(distance(center, [40.0, -10.0]) < 0.05 && (radius - 25.0).abs() < 0.05);
    let line: Vec<[f32; 2]> = (0..30).map(|i| [i as f32, i as f32 * 2.0]).collect();
    assert_eq!(circle_fit(&line), None);
}

#[test]
fn strokes_become_the_shapes_they_were_meant_to_be() {
    let line: Vec<[f32; 2]> = (0..=50).map(|i| [i as f32 * 4.0, i as f32 * 1.5]).collect();
    assert_eq!(kind(&wobbly(&line)), "line");
    let circle: Vec<[f32; 2]> = (0..=60)
        .map(|i| {
            let a = i as f32 / 60.0 * std::f32::consts::TAU;
            [100.0 + 60.0 * a.cos(), 100.0 + 40.0 * a.sin()]
        })
        .collect();
    assert_eq!(kind(&wobbly(&circle)), "ellipse");
    let square = densify(
        &[[0.0, 0.0], [120.0, 0.0], [120.0, 90.0], [0.0, 90.0]],
        4.0,
        true,
    );
    assert_eq!(kind(&wobbly(&square)), "polygon");
    let triangle = densify(&[[0.0, 100.0], [60.0, 0.0], [120.0, 100.0]], 4.0, true);
    assert_eq!(kind(&wobbly(&triangle)), "polygon");
    let arc: Vec<[f32; 2]> = (0..=40)
        .map(|i| {
            let a = std::f32::consts::PI * (1.0 + i as f32 / 40.0 * 0.7);
            [100.0 + 80.0 * a.cos(), 100.0 + 80.0 * a.sin()]
        })
        .collect();
    assert_eq!(kind(&wobbly(&arc)), "arc");
    let zigzag = densify(
        &[[0.0, 0.0], [50.0, 60.0], [100.0, 0.0], [150.0, 60.0]],
        4.0,
        false,
    );
    assert_eq!(kind(&wobbly(&zigzag)), "polyline");
    // A scribble stays as drawn.
    let scribble: Vec<[f32; 2]> = (0..80)
        .map(|i| {
            let t = i as f32 * 0.37;
            [
                t * 9.0 + (t * 3.1).sin() * 30.0,
                (t * 1.7).cos() * 40.0 + (t * 5.3).sin() * 25.0,
            ]
        })
        .collect();
    assert_eq!(kind(&scribble), "none");
    assert_eq!(recognize(&[[0.0, 0.0], [1.0, 1.0]], 2.0), None);
}

#[test]
fn shapes_are_dense_enough_to_draw() {
    let line: Vec<[f32; 2]> = (0..=20).map(|i| [i as f32 * 10.0, 0.0]).collect();
    let shape = recognize(&line, 2.0).unwrap();
    assert!(
        shape
            .windows(2)
            .all(|pair| distance(pair[0], pair[1]) <= 2.0 + 1e-3)
    );
    assert_eq!(shape[0], [0.0, 0.0]);
    assert_eq!(*shape.last().unwrap(), [200.0, 0.0]);
}

/// A drag while the pen is still down, after the correction: a line's
/// far end follows the pen, and a shape turns and grows about its
/// middle, the way Clip Studio Paint does it.
#[test]
fn a_drag_after_the_correction_moves_the_end_or_whole_shape() {
    // A corrected line: its far end is what a drag carries.
    let line = vec![[0.0, 0.0], [25.0, 0.0], [50.0, 0.0], [100.0, 0.0]];
    assert_eq!(pivot(&line), [0.0, 0.0]);
    let far = dragged(&line, pivot(&line), [100.0, 0.0], [200.0, 0.0]);
    assert_eq!(
        far,
        vec![[0.0, 0.0], [50.0, 0.0], [100.0, 0.0], [200.0, 0.0]]
    );
    // Pulled the same distance up, it stands on end.
    let up = dragged(&line, pivot(&line), [100.0, 0.0], [0.0, 100.0]);
    assert!(distance(up[0], [0.0, 0.0]) < 0.01, "{:?}", up[0]);
    assert!(distance(up[3], [0.0, 100.0]) < 0.01, "{:?}", up[3]);
    assert!(
        distance(up[1], [0.0, 25.0]) < 0.01,
        "the line stays straight"
    );
    // Dragging back to where it was leaves the line as corrected.
    let back = dragged(&line, pivot(&line), [100.0, 0.0], [100.0, 0.0]);
    assert!(back.iter().zip(&line).all(|(a, b)| distance(*a, *b) < 0.01));

    // A corrected circle: the whole shape turns and grows about its
    // middle, and stays a circle.
    let round: Vec<[f32; 2]> = (0..=32)
        .map(|i| {
            let a = i as f32 / 32.0 * std::f32::consts::TAU;
            [100.0 + 50.0 * a.cos(), 100.0 + 50.0 * a.sin()]
        })
        .collect();
    let middle = pivot(&round);
    assert!(distance(middle, [100.0, 100.0]) < 0.01, "{middle:?}");
    let grabbed = round[8];
    let twice = dragged(&round, middle, grabbed, [middle[0] + 100.0, middle[1]]);
    for point in &twice {
        assert!(
            (distance(*point, middle) - 100.0).abs() < 0.5,
            "not twice as far: {:?}",
            distance(*point, middle)
        );
    }
    // And the same shape read off a stroke as people draw it: a rough
    // line's pivot is its first point, a rough circle's its middle.
    let rough: Vec<[f32; 2]> = (0..=20).map(|i| [i as f32 * 5.0, 0.0]).collect();
    let corrected = recognize(&wobbly(&rough), 2.0).expect("a corrected line");
    assert!(distance(pivot(&corrected), corrected[0]) < 0.01);
    let drawn: Vec<[f32; 2]> = (0..=60)
        .map(|i| {
            let a = i as f32 / 60.0 * std::f32::consts::TAU;
            [100.0 + 60.0 * a.cos(), 100.0 + 40.0 * a.sin()]
        })
        .collect();
    let corrected = recognize(&wobbly(&drawn), 2.0).expect("a corrected ellipse");
    assert!(distance(pivot(&corrected), [100.0, 100.0]) < 2.0);
}
