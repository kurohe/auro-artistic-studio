use super::*;

fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    distance(a, b) < 1e-2
}

#[test]
fn strokes_near_a_grid_line_follow_it() {
    let mut snap = Snap::grid([62.0, 10.0], [0.0, 0.0], 64.0, 4.0).unwrap();
    assert_eq!(
        snap.follow([70.0, 40.0], 2.0),
        Some([64.0, 40.0]),
        "down the line at x 64"
    );
    assert!(
        Snap::grid([30.0, 30.0], [0.0, 0.0], 64.0, 4.0).is_none(),
        "far from every line"
    );
    // Near a crossing, the way the pen goes picks the line.
    let mut snap = Snap::grid([63.0, 65.0], [0.0, 0.0], 64.0, 4.0).unwrap();
    assert_eq!(snap.follow([90.0, 66.0], 2.0), Some([90.0, 64.0]));
}

#[test]
fn rulers_read_back_from_their_text() {
    let rulers = Rulers {
        symmetry: Some(([5.0, 6.0], 1.5)),
        ..Rulers::default()
    };
    let mut arena = Arena::new();
    let picture = sue_core::Entity::empty("Picture", "sue.image");
    let id = picture.id();
    arena.insert_keep_id(picture).unwrap();
    for key in ALL {
        if let Some(text) = rulers.text(key) {
            let mut set = edit(id, key, Some(text), "Ruler");
            sue_core::ReversibleTransaction::apply(&mut set, &mut arena).unwrap();
        }
    }
    assert_eq!(Rulers::of(&arena, id), rulers);
    let mut gone = edit(id, SYMMETRY, None, "Delete Ruler");
    sue_core::ReversibleTransaction::apply(&mut gone, &mut arena).unwrap();
    assert_eq!(Rulers::of(&arena, id).symmetry, None);
    sue_core::ReversibleTransaction::revert(&mut gone, &mut arena).unwrap();
    assert_eq!(Rulers::of(&arena, id), rulers, "and back on undo");
}

#[test]
fn curve_figure_and_pen_rulers_hold_strokes_that_start_on_them() {
    let curve = Path::curve(&[[0.0, 0.0], [50.0, 30.0], [100.0, 0.0]]);
    assert!(curve.points.len() > 20);
    assert!(near(*curve.points.last().unwrap(), [100.0, 0.0]));
    let rulers = Rulers {
        paths: vec![curve, Path::figure([200.0, 200.0], [300.0, 260.0], false)],
        ..Rulers::default()
    };
    let mut arena = Arena::new();
    let picture = sue_core::Entity::empty("Picture", "sue.image");
    let id = picture.id();
    arena.insert_keep_id(picture).unwrap();
    let mut set = edit(id, PATHS, rulers.text(PATHS), "Ruler");
    sue_core::ReversibleTransaction::apply(&mut set, &mut arena).unwrap();
    let back = Rulers::of(&arena, id);
    assert_eq!(back.paths.len(), 2);
    assert!(back.paths[1].closed);
    // A stroke starting on the curve stays on it.
    let mut snap = Snap::begin(&back, [50.0, 31.0], true, 5.0).unwrap();
    let p = snap.follow([52.0, 60.0], 2.0).unwrap();
    assert!((p[1] - 30.0).abs() < 2.0, "{p:?}");
    // One on the rectangle's edge follows the edge round the corner.
    let mut snap = Snap::begin(&back, [250.0, 201.0], true, 5.0).unwrap();
    assert!(near(
        snap.follow([320.0, 230.0], 2.0).unwrap(),
        [300.0, 230.0]
    ));
    // Far from every ruler, or with Snap to Ruler off: free.
    assert_eq!(Snap::begin(&back, [150.0, 150.0], true, 5.0), None);
    assert_eq!(Snap::begin(&back, [50.0, 31.0], false, 5.0), None);
}

#[test]
fn vanishing_points_come_from_two_lines() {
    let point = crossing([[0.0, 0.0], [10.0, 5.0]], [[0.0, 20.0], [10.0, 15.0]]).unwrap();
    assert!(near(point, [20.0, 10.0]));
    assert_eq!(
        crossing([[0.0, 0.0], [10.0, 0.0]], [[0.0, 5.0], [10.0, 5.0]]),
        None
    );
}

#[test]
fn an_omni_ruler_takes_its_vanishing_points_and_horizon_by_their_handles() {
    let line = Omni::with_stroke(None, [[0.0, 100.0], [100.0, 0.0]]).unwrap();
    let omni = Omni::with_stroke(Some(&line), [[50.0, -50.0], [50.0, 50.0]]).unwrap();
    let rulers = Rulers {
        omni: Some(omni),
        ..Rulers::default()
    };
    // The vanishing points are the handles on the horizon; the
    // intersection where the lines cross can be dragged too.
    assert_eq!(rulers.handle_at([150.0, -50.0], 6.0), Some(Handle::OmniHorizon(0)));
    assert_eq!(rulers.handle_at([50.0, 50.0], 6.0), Some(Handle::OmniDot(0, 1)));
    assert_eq!(rulers.horizon_at([300.0, -48.0], 6.0), Some(Handle::Horizon));
    assert_eq!(rulers.horizon_at([300.0, 0.0], 6.0), None);
    let raised = rulers.moved(Handle::Horizon, [300.0, 10.0], 0.0);
    let raised = raised.omni.as_ref().unwrap();
    assert_eq!(raised.horizon, Some(10.0));
    assert!(near(raised.intersections()[0].2, [50.0, 50.0]));
    let merged = rulers.moved(Handle::OmniHorizon(0), [52.0, 0.0], 5.0);
    assert!(near(merged.omni.as_ref().unwrap().lines[0][0], [50.0, -50.0]));
}

#[test]
fn the_ruler_show_range_follows_the_layer_being_edited_and_undoes() {
    use sue_core::{ReversibleTransaction, UndoStack};
    let mut arena = Arena::new();
    let (mut make, picture) = crate::doc::create(&crate::doc::NewPicture {
        name: "Rulers".to_owned(),
        width: 8,
        height: 8,
        dpi: 72.0,
        paper: None,
        timelapse: false,
    })
    .unwrap();
    make.apply(&mut arena).unwrap();
    let first = crate::doc::layers(&arena, picture).last().unwrap().id;
    let (mut spawn, second) =
        crate::doc::add_raster_layer(&arena, picture, Some(first), "B".to_owned(), None)
            .unwrap();
    spawn.apply(&mut arena).unwrap();
    // A picture from before the show range shows its rulers everywhere.
    assert_eq!(ShowRange::of(&arena, picture), ShowRange::AllLayers);
    assert!(shown(&arena, picture, Some(second)));
    // The picture as it stands: its rulers' properties.
    let state = |arena: &Arena| {
        let entity = arena.get_by_id(picture).unwrap();
        (
            entity.property(RANGE).cloned(),
            entity.property(LAYER).cloned(),
        )
    };
    let before = state(&arena);
    let mut stack = UndoStack::new();
    let only_first =
        ShowRange::EditingLayer.edit(picture, Some(first), "Show only when editing");
    stack.apply(&mut arena, only_first).unwrap();
    let after = state(&arena);
    assert!(shown(&arena, picture, Some(first)));
    assert!(!shown(&arena, picture, Some(second)));
    assert!(!shown(&arena, picture, None));
    // Both layers are outside folders: the same folder shows on both.
    let same = ShowRange::SameFolder.edit(picture, Some(first), "Same folder");
    stack.apply(&mut arena, same).unwrap();
    assert!(shown(&arena, picture, Some(second)));
    // Undo and redo, exactly (rule 7).
    stack.undo(&mut arena).unwrap();
    assert_eq!(state(&arena), after);
    stack.undo(&mut arena).unwrap();
    assert_eq!(state(&arena), before);
    assert_eq!(before, (None, None), "nothing written before");
    stack.redo(&mut arena).unwrap();
    assert_eq!(state(&arena), after);
    for range in ShowRange::ALL {
        assert_eq!(ShowRange::from_id(range.id()), Some(range));
        assert!(!range.label().is_empty());
    }
}

#[test]
fn linked_rulers_move_with_their_layer() {
    use sue_core::{ReversibleTransaction, UndoStack};
    let mut arena = Arena::new();
    let (mut make, picture) = crate::doc::create(&crate::doc::NewPicture {
        name: "Rulers".to_owned(),
        width: 64,
        height: 64,
        dpi: 72.0,
        paper: None,
        timelapse: false,
    })
    .unwrap();
    make.apply(&mut arena).unwrap();
    let layer = crate::doc::layers(&arena, picture).last().unwrap().id;
    let mut stack = UndoStack::new();
    let ruler = Rulers {
        symmetry: Some(([0.0, 0.0], 0.0)),
        ..Rulers::default()
    };
    stack
        .apply(
            &mut arena,
            edit(picture, SYMMETRY, ruler.text(SYMMETRY), "Ruler"),
        )
        .unwrap();
    let link = link_layer_edit(&arena, picture, true, Some(layer), "Link").unwrap();
    stack.apply(&mut arena, link).unwrap();
    assert!(layer_linked(&arena, picture));
    stack
        .apply(
            &mut arena,
            Edit::new("Move")
                .then(SetProperty::new(layer, sue_model::picture::X, 5_i64))
                .then(SetProperty::new(layer, sue_model::picture::Y, 3_i64)),
        )
        .unwrap();
    assert_eq!(link_shift(&arena, picture), [5.0, 3.0]);
    assert_eq!(
        Rulers::of(&arena, picture).symmetry,
        Some(([5.0, 3.0], 0.0))
    );
    assert_eq!(
        Rulers::stored(&arena, picture).symmetry,
        Some(([0.0, 0.0], 0.0))
    );
    // A ruler laid where it shows is kept where that is before the move.
    let kept = kept_text(&arena, picture, SYMMETRY, Some("5,3,0".to_owned()));
    assert_eq!(kept.as_deref(), Some("0,0,0"));
    // Unlinked, the rulers stay where they show; undo puts all back.
    let before = arena.get_by_id(picture).unwrap().clone();
    let unlink = link_layer_edit(&arena, picture, false, None, "Unlink").unwrap();
    stack.apply(&mut arena, unlink).unwrap();
    assert!(!layer_linked(&arena, picture));
    assert_eq!(
        Rulers::of(&arena, picture).symmetry,
        Some(([5.0, 3.0], 0.0))
    );
    stack.undo(&mut arena).unwrap();
    assert_eq!(*arena.get_by_id(picture).unwrap(), before);
    // Rulers on a layer show only while that layer is edited.
    let elsewhere = ShowRange::EditingLayer.edit(picture, Some(layer), "Only");
    stack.apply(&mut arena, elsewhere).unwrap();
    assert!(Rulers::seen(&arena, picture, None).symmetry.is_none());
    assert!(Rulers::seen(&arena, picture, Some(layer)).symmetry.is_some());
}

#[test]
fn a_merged_vanishing_point_on_the_horizon_is_grabbed_not_a_dot() {
    let line = Omni::with_stroke(None, [[0.0, 100.0], [100.0, 0.0]]).unwrap();
    let pair = Omni::with_stroke(Some(&line), [[50.0, -50.0], [50.0, 50.0]]).unwrap();
    let merged = pair.vanishing_moved(0, 52.0, 5.0);
    let rulers = Rulers {
        omni: Some(merged),
        ..Rulers::default()
    };
    assert_eq!(
        rulers.handle_at([50.0, -50.0], 6.0),
        Some(Handle::OmniHorizon(0))
    );
    // Dragged away, the point moves, and both its lines move with it.
    let moved = rulers.moved(Handle::OmniHorizon(0), [120.0, -50.0], 0.0);
    let omni = moved.omni.as_ref().unwrap();
    assert!(near(omni.lines[0][0], [120.0, -50.0]));
    assert!(near(omni.lines[1][0], [120.0, -50.0]));
}
