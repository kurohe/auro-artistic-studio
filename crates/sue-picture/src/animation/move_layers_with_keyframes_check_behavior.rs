use super::*;
use crate::doc::{NewPicture, create};
use sue_core::ReversibleTransaction;

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

#[test]
fn eases_read_back_by_name_and_map_to_interpolations() {
    for ease in Ease::ALL {
        assert_eq!(Ease::from_name(ease.name()), Some(ease));
        assert_eq!(Ease::of(ease.interpolation()), ease);
    }
    assert_eq!(Ease::from_name("bounce"), None);
}

#[test]
fn a_tween_between_two_keys_stands_as_its_ease_says_at_the_middle() {
    let size = [100, 100];
    let rate = Rate::new(10, 1);
    let at = |frame: i64| Time::from_frames(frame, rate);
    for (ease, middle, quarter) in [
        (Ease::Hold, 0.0, 0.0),
        (Ease::Linear, 20.0, 10.0),
        // Smooth eases out of the first key: the middle is half way
        // (it is symmetric), a quarter of the way is behind linear.
        (Ease::Smooth, 20.0, f32::NAN),
    ] {
        let mut arena = Arena::new();
        let (mut made, picture) = create(&NewPicture {
            width: 100,
            height: 100,
            ..NewPicture::default()
        })
        .unwrap();
        made.apply(&mut arena).unwrap();
        let layer = crate::doc::layers(&arena, picture).last().unwrap().id;
        let before = arena.get_by_id(layer).unwrap().clone();
        let mut first = key(
            &arena,
            layer,
            at(0),
            &[(POSITION_X, 0.0), (OPACITY, 1.0)],
            ease,
        );
        first.apply(&mut arena).unwrap();
        let mut second = key(
            &arena,
            layer,
            at(8),
            &[(POSITION_X, 40.0), (OPACITY, 0.0)],
            ease,
        );
        second.apply(&mut arena).unwrap();
        let now = pose(&arena, layer, at(4), size).expect("keyframes are on");
        assert!(near(now.position[0], middle), "{ease:?}: {now:?}");
        let fourth = pose(&arena, layer, at(2), size).unwrap();
        if quarter.is_nan() {
            assert!(
                fourth.position[0] > 0.0 && fourth.position[0] < 10.0,
                "smooth starts slowly: {fourth:?}"
            );
        } else {
            assert!(near(fourth.position[0], quarter), "{ease:?}: {fourth:?}");
        }
        // The composite shows it: a pixel at the left edge is seen
        // 20 pixels on in the middle of a linear tween.
        let map = now.map();
        if ease != Ease::Hold {
            assert!(near(map[4], -20.0), "{map:?}");
        }
        // Undo, both keys: the layer is as it was.
        second.revert(&mut arena).unwrap();
        first.revert(&mut arena).unwrap();
        assert_eq!(arena.get_by_id(layer).unwrap(), &before);
    }
}

#[test]
fn a_key_moved_along_its_track_takes_every_value_and_undoes() {
    let mut arena = Arena::new();
    let (mut made, picture) = create(&NewPicture::default()).unwrap();
    made.apply(&mut arena).unwrap();
    let layer = crate::doc::layers(&arena, picture).last().unwrap().id;
    let rate = Rate::new(12, 1);
    let at = |frame: i64| Time::from_frames(frame, rate);
    let mut first = key(
        &arena,
        layer,
        at(0),
        &[(POSITION_X, 0.0), (OPACITY, 1.0)],
        Ease::Linear,
    );
    first.apply(&mut arena).unwrap();
    let mut second = key(
        &arena,
        layer,
        at(4),
        &[(POSITION_X, 40.0), (OPACITY, 0.5)],
        Ease::Hold,
    );
    second.apply(&mut arena).unwrap();
    let before = arena.get_by_id(layer).unwrap().clone();
    assert!(move_key(&arena, layer, at(4), at(4)).is_none(), "no move");
    assert!(move_key(&arena, layer, at(2), at(6)).is_none(), "no key");
    let mut moved = move_key(&arena, layer, at(4), at(10)).expect("a key on 4");
    moved.apply(&mut arena).unwrap();
    assert_eq!(key_times(&arena, layer), [at(0), at(10)]);
    assert_eq!(ease_at(&arena, layer, at(10)), Some(Ease::Hold));
    let late = pose(&arena, layer, at(10), [64, 64]).unwrap();
    assert!(near(late.position[0], 40.0) && late.opacity.is_some_and(|o| near(o, 0.5)));
    // Onto the other key: that one gives way.
    let mut onto = move_key(&arena, layer, at(10), at(0)).unwrap();
    onto.apply(&mut arena).unwrap();
    assert_eq!(key_times(&arena, layer), [at(0)]);
    assert!(near(
        pose(&arena, layer, at(0), [64, 64]).unwrap().position[0],
        40.0
    ));
    onto.revert(&mut arena).unwrap();
    moved.revert(&mut arena).unwrap();
    assert_eq!(arena.get_by_id(layer).unwrap(), &before);
}

#[test]
fn three_smooth_keys_pass_smoothly_through_the_middle_one() {
    let rate = Rate::new(10, 1);
    let mut curve = Curve::new();
    for (frame, value) in [(0, 0.0), (10, 10.0), (20, 20.0)] {
        curve.insert(Key {
            time: Time::from_frames(frame, rate),
            value,
            interpolation: Ease::Smooth.interpolation(),
        });
    }
    let curve = smoothed(&curve);
    // On a straight run the middle key keeps the run's slope.
    let near_middle = curve.sample(Time::from_frames(11, rate)).unwrap();
    assert!((near_middle - 11.0).abs() < 0.3, "{near_middle}");
}

#[test]
fn keys_switch_ease_go_and_turn_off_with_undo() {
    let mut arena = Arena::new();
    let (mut made, picture) = create(&NewPicture::default()).unwrap();
    made.apply(&mut arena).unwrap();
    let layer = crate::doc::layers(&arena, picture).last().unwrap().id;
    let rate = Rate::new(24, 1);
    let at = |frame: i64| Time::from_frames(frame, rate);
    let mut pose_now = Pose::still([64, 64]);
    let mut one = key_pose(&arena, layer, at(0), &pose_now, Ease::Linear);
    one.apply(&mut arena).unwrap();
    pose_now.rotation = 90.0;
    let mut two = key_pose(&arena, layer, at(12), &pose_now, Ease::Linear);
    two.apply(&mut arena).unwrap();
    assert_eq!(key_times(&arena, layer), vec![at(0), at(12)]);
    let snapshot = arena.get_by_id(layer).unwrap().clone();
    let mut hold = set_ease(&arena, layer, &[at(0)], Ease::Hold).unwrap();
    hold.apply(&mut arena).unwrap();
    assert_eq!(ease_at(&arena, layer, at(0)), Some(Ease::Hold));
    assert!(near(
        pose(&arena, layer, at(6), [64, 64]).unwrap().rotation,
        0.0
    ));
    assert!(
        set_ease(&arena, layer, &[at(0)], Ease::Hold).is_none(),
        "nothing to change"
    );
    hold.revert(&mut arena).unwrap();
    assert_eq!(arena.get_by_id(layer).unwrap(), &snapshot);
    // Off keeps the keys but they no longer count.
    let mut off = enable_keyframes(layer, false);
    off.apply(&mut arena).unwrap();
    assert!(pose(&arena, layer, at(6), [64, 64]).is_none());
    assert_eq!(key_times(&arena, layer).len(), 2);
    off.revert(&mut arena).unwrap();
    let mut gone = delete_key(&arena, layer, at(12), Some(ROTATION)).unwrap();
    gone.apply(&mut arena).unwrap();
    assert_eq!(key_times(&arena, layer).len(), 2, "the other values stay");
    gone.revert(&mut arena).unwrap();
    let mut all = delete_all_keys(&arena, layer).unwrap();
    all.apply(&mut arena).unwrap();
    assert!(key_times(&arena, layer).is_empty());
    all.revert(&mut arena).unwrap();
    assert_eq!(arena.get_by_id(layer).unwrap(), &snapshot);
}
