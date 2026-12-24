use super::*;

/// A slanted first line, and an upright one that crosses it.
const SLANT: [[f32; 2]; 2] = [[0.0, 100.0], [100.0, 0.0]];
const UPRIGHT: [[f32; 2]; 2] = [[50.0, -50.0], [50.0, 50.0]];

fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
}

#[test]
fn quads_add_up_and_keep_their_own_corners() {
    let one = Omni::with_quad(None, [0.0, 0.0], [10.0, 10.0]);
    let two = Omni::with_quad(Some(&one), [100.0, 0.0], [110.0, 10.0]);
    let moved = two.end_moved(4, 0, [90.0, -5.0]);
    assert_eq!(moved.quads().len(), 2);
    assert_eq!(moved.quads()[0], one);
    assert_eq!(moved.lines[7][1], [90.0, -5.0]);
    assert_eq!(Omni::from_text(&moved.to_text()), Some(moved));
}

#[test]
fn a_quad_predicts_its_horizon_from_its_converging_edges() {
    let flat = Omni::with_quad(None, [0.0, 100.0], [100.0, 200.0]);
    assert_eq!(flat.predicted_horizon(), None);
    // Pull the top corners in: the sides now meet at (50, 0).
    let tipped = flat
        .end_moved(0, 0, [25.0, 100.0])
        .end_moved(0, 1, [75.0, 100.0]);
    let [a, b] = tipped.predicted_horizon().unwrap();
    assert!((a[1]).abs() < 1e-3 && (b[1]).abs() < 1e-3);
    assert_eq!(Omni::from_text(&tipped.to_text()), Some(tipped));
}

fn pair() -> Omni {
    let line = Omni::with_stroke(None, SLANT).unwrap();
    Omni::with_stroke(Some(&line), UPRIGHT).unwrap()
}

fn three() -> Omni {
    Omni::with_stroke(Some(&pair()), [[0.0, 0.0], [100.0, 60.0]]).unwrap()
}

#[test]
fn a_line_then_a_crossing_lays_the_horizon() {
    let line = Omni::with_stroke(None, SLANT).unwrap();
    assert_eq!(line.stage(), Stage::Line);
    let pair = pair();
    assert_eq!(pair.stage(), Stage::Perspective);
    assert_eq!(pair.horizon, Some(-50.0));
    assert!(near(pair.lines[0][0], [150.0, -50.0]));
    assert!(near(pair.lines[1][0], [50.0, -50.0]));
    let dots = pair.intersections();
    assert_eq!(dots.len(), 1);
    assert!(near(dots[0].2, [50.0, 50.0]));
}

#[test]
fn each_line_gets_its_own_intersection() {
    let three = three();
    assert_eq!(three.lines.len(), 3);
    let dots = three.intersections();
    assert_eq!(dots.len(), 3);
    assert!(near(dots[0].2, [50.0, 50.0]));
    assert!(near(dots[1].2, [62.5, 37.5]));
    assert!(near(dots[2].2, [50.0, 30.0]));
}

#[test]
fn a_dragged_intersection_turns_its_two_lines_to_meet_there() {
    let moved = pair().dot_moved(0, 1, [80.0, 10.0]);
    assert!(near(moved.intersections()[0].2, [80.0, 10.0]));    }

#[test]
fn a_vanishing_point_slides_along_the_horizon_and_turns_its_lines() {
    let moved = pair().vanishing_moved(0, 100.0, 0.0);
    assert!(near(moved.lines[0][0], [100.0, -50.0]));
    assert!(near(moved.lines[1][0], [50.0, -50.0]));
    assert!(near(moved.intersections()[0].2, [50.0, 25.0]));
}

#[test]
fn a_vanishing_point_dragged_onto_another_merges_with_it() {
    let merged = pair().vanishing_moved(0, 52.0, 5.0);
    assert!(near(merged.lines[0][0], [50.0, -50.0]));
    assert!(near(merged.lines[1][0], [50.0, -50.0]));
    // Let go out of reach, and it stays apart.
    let apart = pair().vanishing_moved(0, 62.0, 5.0);
    assert!(near(apart.lines[0][0], [62.0, -50.0]));
}

#[test]
fn a_merged_vanishing_point_is_not_an_intersection() {
    let merged = pair().vanishing_moved(0, 52.0, 5.0);
    assert!(
        merged.intersections().is_empty(),
        "{:?}",
        merged.intersections()
    );
}

#[test]
fn merged_vanishing_points_move_as_one() {
    let merged = pair()
        .vanishing_moved(0, 52.0, 5.0)
        .vanishing_moved(1, 80.0, 0.0);
    assert!(near(merged.lines[0][0], [80.0, -50.0]));
    assert!(near(merged.lines[1][0], [80.0, -50.0]));
}

#[test]
fn the_horizon_moves_the_vanishing_points_only_up_and_down_and_the_intersections_stay() {
    let moved = pair().horizon_dragged(0.0);
    assert_eq!(moved.horizon, Some(0.0));
    assert!(near(moved.lines[0][0], [150.0, 0.0]));
    assert!(near(moved.lines[1][0], [50.0, 0.0]));
    assert!(near(moved.intersections()[0].2, [50.0, 50.0]));
    // A far end cannot sit on the horizon: that move is refused.
    assert_eq!(pair().horizon_dragged(50.0), pair());
}

#[test]
fn free_strokes_are_lines_with_two_ends_and_no_horizon() {
    let one = Omni::with_free_stroke(None, SLANT, 1, CopyKind::Parallel);
    let two = Omni::with_free_stroke(Some(&one), UPRIGHT, 1, CopyKind::Parallel);
    assert!(two.free);
    assert_eq!(two.horizon, None);
    assert_eq!(two.lines, vec![SLANT, UPRIGHT]);
    // They cross, but a free ruler shows no intersection.
    assert!(two.intersections().is_empty());
    assert_eq!(Omni::from_text(&two.to_text()), Some(two));
}

#[test]
fn changing_between_free_and_perspective_starts_over() {
    let free = Omni::with_free_stroke(None, SLANT, 1, CopyKind::Parallel);
    let perspective = Omni::with_stroke(Some(&free), UPRIGHT).unwrap();
    assert!(!perspective.free);
    assert_eq!(perspective.lines, vec![UPRIGHT]);
    let back = Omni::with_free_stroke(Some(&pair()), SLANT, 1, CopyKind::Parallel);
    assert!(back.free);
    assert_eq!(back.lines, vec![SLANT]);
}

/// A horizontal line 100 long, from (0, 0) to (100, 0).
const LEVEL: [[f32; 2]; 2] = [[0.0, 0.0], [100.0, 0.0]];

fn line(instance: Instance) -> [[f32; 2]; 2] {
    match instance {
        Instance::Line(line) => line,
        other => panic!("expected a line, got {other:?}"),
    }
}

#[test]
fn parallel_copies_lie_across_the_line_one_length_apart() {
    let omni = Omni::with_free_stroke(None, LEVEL, 3, CopyKind::Parallel);
    assert_eq!(omni.copies, 3);
    let lines: Vec<_> = omni.instances().into_iter().map(line).collect();
    assert_eq!(lines.len(), 3);
    // The laid line is the middle copy; the others sit one length to
    // either side of it.
    let ys: Vec<f32> = lines.iter().map(|l| l[0][1]).collect();
    assert_eq!(ys, [-100.0, 0.0, 100.0]);
    assert!(lines.iter().all(|l| l[1][1] == l[0][1]));
    assert!(lines.iter().all(|l| l[1][0] - l[0][0] == 100.0));
}

#[test]
fn radial_copies_turn_about_the_first_end() {
    let omni = Omni::with_free_stroke(None, LEVEL, 3, CopyKind::Radial);
    let lines: Vec<_> = omni.instances().into_iter().map(line).collect();
    assert_eq!(lines.len(), 3);
    // Every copy starts at the first end and keeps the line's length.
    for l in &lines {
        assert_eq!(l[0], [0.0, 0.0]);
        let length = (l[1][0] * l[1][0] + l[1][1] * l[1][1]).sqrt();
        assert!((length - 100.0).abs() < 1e-3, "{length}");
    }
    // The laid line is first; the others are turned a third of a half
    // turn more each.
    assert!(near(lines[0][1], [100.0, 0.0]));
    let turn = std::f32::consts::PI / 3.0;
    assert!(near(lines[1][1], [100.0 * turn.cos(), 100.0 * turn.sin()]));
    assert!(near(lines[2][1], [100.0 * (2.0 * turn).cos(), 100.0 * (2.0 * turn).sin()]));
}

#[test]
fn concentric_copies_are_circles_about_the_first_end_the_stroke_first() {
    let omni = Omni::with_free_stroke(None, LEVEL, 3, CopyKind::Concentric);
    let circles = omni.instances();
    assert_eq!(
        circles,
        vec![
            Instance::Circle { center: [0.0, 0.0], radius: 100.0 },
            Instance::Circle { center: [0.0, 0.0], radius: 200.0 },
            Instance::Circle { center: [0.0, 0.0], radius: 300.0 },
        ]
    );
}

#[test]
fn one_copy_is_just_the_line_and_perspective_has_none() {
    let one = Omni::with_free_stroke(None, LEVEL, 1, CopyKind::Concentric);
    assert_eq!(one.instances(), vec![Instance::Line(LEVEL)]);
    let mut perspective = pair();
    perspective.copies = 5;
    assert_eq!(
        perspective.instances(),
        perspective.lines.iter().map(|&l| Instance::Line(l)).collect::<Vec<_>>()
    );
}

#[test]
fn the_tools_copies_and_kind_apply_to_a_laid_free_ruler_at_once() {
    // Laid as one parallel line, then changed to three radial copies.
    let laid = Omni::with_free_stroke(None, LEVEL, 1, CopyKind::Parallel);
    assert_eq!(laid.instances().len(), 1);
    let changed = laid.with_copies(3, CopyKind::Radial);
    let lines: Vec<_> = changed.instances().into_iter().map(line).collect();
    assert_eq!(lines.len(), 3);
    assert!(near(lines[0][1], [100.0, 0.0]));
    // Perspective rulers are not instanced.
    let perspective = pair();
    assert_eq!(perspective.with_copies(9, CopyKind::Concentric), perspective);
}

#[test]
fn radial_lines_give_the_symmetry_axis_of_the_nearest_line() {
    let near_origin = [[0.0, 0.0], [100.0, 0.0]];
    let far = [[500.0, 500.0], [500.0, 600.0]];
    let omni = Omni::with_free_stroke(None, near_origin, 4, CopyKind::Radial);
    let omni = Omni::with_free_stroke(Some(&omni), far, 4, CopyKind::Radial);
    let (center, angle) = omni.symmetry_axis([10.0, 10.0]).unwrap();
    assert_eq!(center, [0.0, 0.0]);
    assert!(angle.abs() < 1e-6);
    let (center, angle) = omni.symmetry_axis([480.0, 490.0]).unwrap();
    assert_eq!(center, [500.0, 500.0]);
    assert!((angle - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
    // Only radial free lines have one.
    let parallel = Omni::with_free_stroke(None, near_origin, 4, CopyKind::Parallel);
    assert_eq!(parallel.symmetry_axis([0.0, 0.0]), None);
    assert_eq!(pair().symmetry_axis([0.0, 0.0]), None);
}

#[test]
fn the_count_is_kept_to_one_to_thirty_two() {
    assert_eq!(Omni::with_free_stroke(None, LEVEL, 0, CopyKind::Parallel).copies, 1);
    assert_eq!(
        Omni::with_free_stroke(None, LEVEL, 99, CopyKind::Parallel).copies,
        MAX_COPIES
    );
}

#[test]
fn a_stroke_follows_the_instance_nearest_where_it_begins() {
    // Parallel: the copy at y = 100 is nearest a point below the middle.
    let parallel = Omni::with_free_stroke(None, LEVEL, 3, CopyKind::Parallel);
    assert_eq!(
        line(parallel.nearest_instance([40.0, 80.0]).unwrap())[0][1],
        100.0
    );
    // Far from every copy it still takes the nearest: there is always one.
    assert_eq!(
        line(parallel.nearest_instance([40.0, 900.0]).unwrap())[0][1],
        100.0
    );
    // Concentric: a point 180 out is nearest the circle of radius 200.
    let concentric = Omni::with_free_stroke(None, LEVEL, 3, CopyKind::Concentric);
    assert_eq!(
        concentric.nearest_instance([180.0, 0.0]),
        Some(Instance::Circle { center: [0.0, 0.0], radius: 200.0 })
    );
    assert_eq!(
        Omni::with_stroke(None, SLANT).unwrap().nearest_instance([0.0, 0.0]),
        None
    );
}

#[test]
fn copies_and_kind_read_back_from_their_text() {
    let laid = Omni::with_free_stroke(None, LEVEL, 13, CopyKind::Radial);
    assert!(laid.to_text().contains("n:13,1"));
    assert_eq!(Omni::from_text(&laid.to_text()), Some(laid));
    let concentric = Omni::with_free_stroke(None, LEVEL, 4, CopyKind::Concentric);
    assert!(concentric.to_text().contains("n:4,2"));
    assert_eq!(Omni::from_text(&concentric.to_text()), Some(concentric));
    // A single parallel line keeps its text as it was before copies.
    let single = Omni::with_free_stroke(None, LEVEL, 1, CopyKind::Parallel);
    assert!(!single.to_text().contains("n:"));
    assert_eq!(Omni::from_text(&single.to_text()), Some(single));
    // Bad counts and kinds are not a ruler.
    assert_eq!(Omni::from_text("l:0,0,100,0|free|n:0,0"), None);
    assert_eq!(Omni::from_text("l:0,0,100,0|free|n:3,7"), None);
}

#[test]
fn parallel_lines_do_not_lay_the_horizon() {
    let line = Omni::with_stroke(None, SLANT).unwrap();
    assert!(Omni::with_stroke(Some(&line), [[0.0, 150.0], [100.0, 50.0]]).is_err());
}

#[test]
fn a_level_line_cannot_meet_the_horizon() {
    let level = Omni::with_stroke(None, [[0.0, 0.0], [100.0, 0.0]]).unwrap();
    assert!(Omni::with_stroke(Some(&level), UPRIGHT).is_err());
    assert!(Omni::with_stroke(Some(&pair()), [[0.0, 0.0], [100.0, 0.0]]).is_err());
}

#[test]
fn the_text_reads_back() {
    let many = three();
    assert_eq!(Omni::from_text(&many.to_text()), Some(many));
}
