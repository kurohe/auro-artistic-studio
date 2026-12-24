use super::*;
use crate::doc::{NewPicture, create};

fn see(map: [f32; 6], [x, y]: [f32; 2]) -> [f32; 2] {
    [
        map[0] * x + map[1] * y + map[4],
        map[2] * x + map[3] * y + map[5],
    ]
}

fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-2
}

#[test]
fn a_camera_moves_zooms_and_turns_between_keyframes() {
    let size = [200, 100];
    let still = Camera::still(size).map(size);
    assert!(
        near(see(still, [30.0, 40.0]), [30.0, 40.0]),
        "it sees the canvas as it is"
    );
    // Zoomed in twice on a point: the canvas middle sees that point,
    // and its corner sees half way out.
    let zoomed = Camera {
        center: [50.0, 50.0],
        scale: 2.0,
        angle: 0.0,
    };
    assert!(near(see(zoomed.map(size), [100.0, 50.0]), [50.0, 50.0]));
    assert!(near(zoomed.frame(size)[0], [0.0, 25.0]));
    // A quarter turn.
    let turned = Camera {
        angle: std::f32::consts::FRAC_PI_2,
        ..Camera::still(size)
    };
    assert!(near(see(turned.map(size), [110.0, 50.0]), [100.0, 60.0]));

    // A camera folder keyed at frames 0 and 10 is half way at 5.
    let mut arena = Arena::new();
    let (mut edit, picture) = create(&NewPicture {
        width: 200,
        height: 100,
        ..NewPicture::default()
    })
    .unwrap();
    sue_core::ReversibleTransaction::apply(&mut edit, &mut arena).unwrap();
    let layer = doc::layers(&arena, picture).last().map(|info| info.id);
    let (mut edit, folder) = new_camera(&arena, picture, layer);
    sue_core::ReversibleTransaction::apply(&mut edit, &mut arena).unwrap();
    assert!(is_camera(&arena, folder));
    assert_eq!(
        doc::folder_of(&arena, layer.unwrap()),
        None,
        "it is made empty"
    );
    assert!(doc::members(&arena, picture, folder).is_empty());
    let mut into = doc::set_folder(&arena, layer.unwrap(), Some(folder)).unwrap();
    sue_core::ReversibleTransaction::apply(&mut into, &mut arena).unwrap();
    let rate = sue_core::Rate::new(10, 1);
    let mut first = key(&arena, folder, time_of(0, rate), Camera::still(size));
    sue_core::ReversibleTransaction::apply(&mut first, &mut arena).unwrap();
    let later = Camera {
        center: [150.0, 50.0],
        scale: 3.0,
        angle: 0.0,
    };
    let mut second = key(&arena, folder, time_of(10, rate), later);
    sue_core::ReversibleTransaction::apply(&mut second, &mut arena).unwrap();
    assert_eq!(keys(&arena, folder).len(), 2);
    let half = Camera::of(&arena, folder, Some(time_of(5, rate)), size);
    assert!(
        near(half.center, [125.0, 50.0]) && (half.scale - 2.0).abs() < 1e-3,
        "{half:?}"
    );
    let views = views(&arena, picture, Some(time_of(10, rate)), size);
    assert_eq!(views.len(), 1);
    assert!(near(see(views[0].1, [100.0, 50.0]), [150.0, 50.0]));
    // Deleting a key, and undoing that.
    let mut gone = delete_key(&arena, folder, time_of(10, rate)).unwrap();
    sue_core::ReversibleTransaction::apply(&mut gone, &mut arena).unwrap();
    assert_eq!(keys(&arena, folder).len(), 1);
    sue_core::ReversibleTransaction::revert(&mut gone, &mut arena).unwrap();
    assert_eq!(keys(&arena, folder).len(), 2);
}

#[test]
fn the_compositor_shows_a_camera_folder_through_its_camera() {
    let size = [200, 100];
    let mut arena = Arena::new();
    let (mut edit, picture) = create(&NewPicture {
        width: 200,
        height: 100,
        ..NewPicture::default()
    })
    .unwrap();
    sue_core::ReversibleTransaction::apply(&mut edit, &mut arena).unwrap();
    // A dark dot at (50, 50) on the layer in the camera folder.
    let layer = doc::layers(&arena, picture).last().unwrap().id;
    let raster = doc::raster_mut(&mut arena, layer).unwrap();
    let width = raster.width();
    let bytes = raster.bytes_mut().unwrap();
    for y in 48..52 {
        for x in 48..52 {
            bytes[((y * width + x) * 4) as usize..][..4].copy_from_slice(&[0, 0, 0, 255]);
        }
    }
    let (mut edit, folder) = new_camera(&arena, picture, Some(layer));
    sue_core::ReversibleTransaction::apply(&mut edit, &mut arena).unwrap();
    let mut into = doc::set_folder(&arena, layer, Some(folder)).unwrap();
    sue_core::ReversibleTransaction::apply(&mut into, &mut arena).unwrap();
    let shown = |camera: Camera| {
        let view = crate::composite::FrameView {
            cameras: vec![(folder, camera.map(size))],
            ..crate::composite::FrameView::default()
        };
        let options = crate::composite::RenderOptions {
            paper: true,
            drafts: false,
        };
        crate::composite::flatten_view(&arena, picture, options, Some(&view)).unwrap()
    };
    let gray = |tile: &sue_core::RasterTile2D, x: u32, y: u32| {
        tile.bytes().unwrap()[((y * 200 + x) * 4) as usize]
    };
    let still = shown(Camera::still(size));
    assert!(gray(&still, 50, 50) < 50 && gray(&still, 100, 50) > 200);
    // Looking at the dot, zoomed four times: it fills the middle.
    let close = shown(Camera {
        center: [50.0, 50.0],
        scale: 4.0,
        angle: 0.0,
    });
    assert!(
        gray(&close, 100, 50) < 50 && gray(&close, 106, 50) < 80,
        "the dot, four times bigger"
    );
    assert!(gray(&close, 50, 50) > 200, "where it was is paper now");
}

#[test]
fn a_new_camera_is_an_empty_track_and_a_cel_stays_in_its_folder() {
    let mut arena = Arena::new();
    let (mut edit, picture) = create(&NewPicture::default()).unwrap();
    sue_core::ReversibleTransaction::apply(&mut edit, &mut arena).unwrap();
    let mut timeline = crate::anim::new_timeline(&arena, picture, 12, 12);
    sue_core::ReversibleTransaction::apply(&mut timeline, &mut arena).unwrap();
    let sequence = crate::anim::timeline(&arena, picture).unwrap();
    let animation = crate::anim::track_folder(&sequence.tracks[0]).unwrap();
    let (mut made, cel) = crate::anim::new_cel(&arena, picture, animation, 0).unwrap();
    sue_core::ReversibleTransaction::apply(&mut made, &mut arena).unwrap();
    let before = format!("{:?}", crate::anim::timeline(&arena, picture));
    // The cel is current: the camera goes beside its folder (H-6).
    let (mut edit, camera) = new_camera(&arena, picture, Some(cel));
    sue_core::ReversibleTransaction::apply(&mut edit, &mut arena).unwrap();
    assert_eq!(crate::anim::cel_folder(&arena, cel), Some(animation));
    assert_eq!(doc::folder_of(&arena, camera), None);
    assert!(
        doc::members(&arena, picture, camera).is_empty(),
        "empty when made"
    );
    assert_eq!(arena.get_by_id(camera).unwrap().name(), "Camera 1");
    let sequence = crate::anim::timeline(&arena, picture).unwrap();
    let track = crate::anim::setup::track_of_layer(sequence, camera).expect("a camera track");
    assert_eq!(sequence.tracks[track].kind, crate::anim::setup::CAMERA);
    let stack: Vec<EntityId> = doc::layers(&arena, picture)
        .into_iter()
        .map(|info| info.id)
        .collect();
    let at = |id: EntityId| stack.iter().position(|known| *known == id).unwrap();
    assert_eq!(
        at(camera),
        at(animation) + 1,
        "right above the animation folder"
    );
    // Deleting the folder takes its track.
    let mut gone = crate::anim::delete_folder(&arena, picture, camera);
    sue_core::ReversibleTransaction::apply(&mut gone, &mut arena).unwrap();
    let sequence = crate::anim::timeline(&arena, picture).unwrap();
    assert!(crate::anim::setup::track_of_layer(sequence, camera).is_none());
    sue_core::ReversibleTransaction::revert(&mut gone, &mut arena).unwrap();
    sue_core::ReversibleTransaction::revert(&mut edit, &mut arena).unwrap();
    assert!(arena.get_by_id(camera).is_err());
    assert_eq!(
        format!("{:?}", crate::anim::timeline(&arena, picture)),
        before
    );
}

#[test]
fn camera_values_key_one_by_one_turn_about_a_centre_and_fade() {
    let size = [100, 100];
    let mut arena = Arena::new();
    let (mut edit, picture) = create(&NewPicture {
        width: 100,
        height: 100,
        ..NewPicture::default()
    })
    .unwrap();
    sue_core::ReversibleTransaction::apply(&mut edit, &mut arena).unwrap();
    let (mut edit, folder) = new_camera(&arena, picture, None);
    sue_core::ReversibleTransaction::apply(&mut edit, &mut arena).unwrap();
    let rate = sue_core::Rate::new(10, 1);
    let at = |frame: u32| time_of(frame, rate);
    // Only the angle and the opacity are keyed.
    let quarter = f64::from(std::f32::consts::FRAC_PI_2);
    for (channel, frame, value, ease) in [
        (ANGLE, 0, 0.0, Ease::Linear),
        (ANGLE, 10, quarter, Ease::Linear),
        (OPACITY, 0, 1.0, Ease::Hold),
        (OPACITY, 10, 0.0, Ease::Hold),
    ] {
        let mut edit = key_value(&arena, folder, channel, at(frame), value, ease);
        sue_core::ReversibleTransaction::apply(&mut edit, &mut arena).unwrap();
    }
    let animation = arena.get_by_id(folder).unwrap().ext::<Animation>().unwrap();
    assert!(animation.channel(X).is_none(), "the position was not keyed");
    assert_eq!(Camera::opacity(&arena, folder, at(5)), Some(1.0), "held");
    assert_eq!(Camera::opacity(&arena, folder, at(10)), Some(0.0));
    assert_eq!(opacities(&arena, picture, at(10)), vec![(folder, 0.0)]);
    // Turned about the canvas corner a quarter: the view's middle
    // swings from (50, 50) to (50, -50)... about (0, 0) it goes to
    // (-50, 50).
    let mut pivot = Edit::new("Pivot")
        .then(sue_core::txn::SetProperty::new(folder, PIVOT_X, 0.0))
        .then(sue_core::txn::SetProperty::new(folder, PIVOT_Y, 0.0));
    sue_core::ReversibleTransaction::apply(&mut pivot, &mut arena).unwrap();
    let turned = Camera::of(&arena, folder, Some(at(10)), size);
    assert!(near(turned.center, [-50.0, 50.0]), "{turned:?}");
    sue_core::ReversibleTransaction::revert(&mut pivot, &mut arena).unwrap();
    let middle = Camera::of(&arena, folder, Some(at(10)), size);
    assert!(
        near(middle.center, [50.0, 50.0]),
        "its own middle: {middle:?}"
    );
    // Switching the angle keys to Smooth, and back by undo.
    let mut smooth = set_ease(&arena, folder, at(0), Ease::Smooth).unwrap();
    sue_core::ReversibleTransaction::apply(&mut smooth, &mut arena).unwrap();
    let early = Camera::of(&arena, folder, Some(at(2)), size).angle;
    assert!(
        early < 0.2 * std::f32::consts::FRAC_PI_2,
        "eases out: {early}"
    );
    sue_core::ReversibleTransaction::revert(&mut smooth, &mut arena).unwrap();
    let linear = Camera::of(&arena, folder, Some(at(2)), size).angle;
    assert!((linear - 0.2 * std::f32::consts::FRAC_PI_2).abs() < 1e-4);
}

#[test]
fn a_camera_keyed_about_a_centre_stands_where_it_was_shown() {
    let size = [100, 100];
    let mut arena = Arena::new();
    let (mut edit, picture) = create(&NewPicture {
        width: 100,
        height: 100,
        ..NewPicture::default()
    })
    .unwrap();
    sue_core::ReversibleTransaction::apply(&mut edit, &mut arena).unwrap();
    let (mut edit, folder) = new_camera(&arena, picture, None);
    sue_core::ReversibleTransaction::apply(&mut edit, &mut arena).unwrap();
    let rate = sue_core::Rate::new(10, 1);
    let at = time_of(4, rate);
    // Nothing set: the canvas as it is, turning about its middle.
    assert_eq!(
        values(&arena, folder, Some(at), size),
        [50.0, 50.0, 1.0, 0.0, 50.0, 50.0, 1.0]
    );
    for (channel, value) in [(PIVOT_X, 10.0), (PIVOT_Y, 20.0)] {
        let mut edit = key_value(&arena, folder, channel, at, value, Ease::Linear);
        sue_core::ReversibleTransaction::apply(&mut edit, &mut arena).unwrap();
    }
    assert!(keyed(&arena, folder, PIVOT_X, at));
    assert!(!keyed(&arena, folder, X, at));
    // Keyed turned and moved: shown again exactly so.
    let shown = Camera {
        center: [70.0, 35.0],
        scale: 1.5,
        angle: 0.6,
    };
    let mut edit = key(&arena, folder, at, shown);
    sue_core::ReversibleTransaction::apply(&mut edit, &mut arena).unwrap();
    let again = Camera::of(&arena, folder, Some(at), size);
    assert!(near(again.center, shown.center), "{again:?}");
    assert!((again.angle - 0.6).abs() < 1e-5 && (again.scale - 1.5).abs() < 1e-5);
    // One value's key goes, the others stay; undo brings it back with
    // the arena as it was.
    let before = format!("{:?}", arena.get_by_id(folder).unwrap().ext::<Animation>());
    let mut gone = delete_value_key(&arena, folder, PIVOT_Y, at).unwrap();
    sue_core::ReversibleTransaction::apply(&mut gone, &mut arena).unwrap();
    assert!(!keyed(&arena, folder, PIVOT_Y, at));
    assert!(keyed(&arena, folder, PIVOT_X, at) && keyed(&arena, folder, ANGLE, at));
    assert!(delete_value_key(&arena, folder, PIVOT_Y, at).is_none());
    let after = format!("{:?}", arena.get_by_id(folder).unwrap().ext::<Animation>());
    sue_core::ReversibleTransaction::revert(&mut gone, &mut arena).unwrap();
    assert_eq!(
        format!("{:?}", arena.get_by_id(folder).unwrap().ext::<Animation>()),
        before
    );
    sue_core::ReversibleTransaction::apply(&mut gone, &mut arena).unwrap();
    assert_eq!(
        format!("{:?}", arena.get_by_id(folder).unwrap().ext::<Animation>()),
        after
    );
}

#[test]
fn a_camera_keyed_with_its_centre_set_on_one_axis_stands_where_it_was_shown() {
    let size = [100, 100];
    let rate = sue_core::Rate::new(10, 1);
    let at = time_of(2, rate);
    for (channel, value) in [(PIVOT_X, 10.0), (PIVOT_Y, 80.0)] {
        for angle in [0.6_f32, -2.2, std::f32::consts::FRAC_PI_2] {
            let mut arena = Arena::new();
            let (mut edit, picture) = create(&NewPicture {
                width: 100,
                height: 100,
                ..NewPicture::default()
            })
            .unwrap();
            sue_core::ReversibleTransaction::apply(&mut edit, &mut arena).unwrap();
            let (mut edit, folder) = new_camera(&arena, picture, None);
            sue_core::ReversibleTransaction::apply(&mut edit, &mut arena).unwrap();
            // One axis of the centre keyed alone, as its key button
            // in Tool Property does.
            let mut edit = key_value(&arena, folder, channel, at, value, Ease::Linear);
            sue_core::ReversibleTransaction::apply(&mut edit, &mut arena).unwrap();
            let shown = Camera {
                center: [64.0, 27.0],
                scale: 1.25,
                angle,
            };
            let mut edit = key(&arena, folder, at, shown);
            sue_core::ReversibleTransaction::apply(&mut edit, &mut arena).unwrap();
            let again = Camera::of(&arena, folder, Some(at), size);
            // A quarter turn pins the view's middle to the centre on
            // that axis: only the other axis can be kept.
            let steep = (angle.cos()).abs() < 1e-3;
            let kept = if steep {
                let axis = usize::from(channel == PIVOT_Y);
                (again.center[1 - axis] - shown.center[1 - axis]).abs() < 1e-2
            } else {
                near(again.center, shown.center)
            };
            assert!(kept, "{channel} {angle}: {again:?} against {shown:?}");
            assert!((again.angle - angle).abs() < 1e-5);
        }
    }
}
