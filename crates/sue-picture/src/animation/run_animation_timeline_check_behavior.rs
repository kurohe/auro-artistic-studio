use super::*;
use sue_core::{Entity, ReversibleTransaction};

#[test]
fn the_exposure_sheet_shows_keys_holds_and_blanks() {
    let picture = EntityId::new();
    let (a, b) = (EntityId::new(), EntityId::new());
    let mut sequence = Sequence::new(Rate::new(12, 1), MIX_RATE);
    sequence = with_folder(&sequence, "A");
    let track = folders(&sequence)[0];
    sequence = assign(&sequence, track, 0, Some(a), picture, 6);
    sequence = assign(&sequence, track, 2, None, picture, 6);
    sequence = assign(&sequence, track, 4, Some(b), picture, 6);
    let column = sheet(&sequence.tracks[track], sequence.rate, 6);
    assert_eq!(
        column,
        vec![Some(Some(a)), None, Some(None), None, Some(Some(b)), None]
    );
}

#[test]
fn exposure_sheets_write_and_read_as_csv() {
    let picture = EntityId::new();
    let (a, b) = (EntityId::new(), EntityId::new());
    let mut sequence = Sequence::new(Rate::new(12, 1), MIX_RATE);
    sequence = with_folder(&sequence, "Body, front");
    let track = folders(&sequence)[0];
    sequence = assign(&sequence, track, 0, Some(a), picture, 5);
    sequence = assign(&sequence, track, 2, None, picture, 5);
    sequence = assign(&sequence, track, 3, Some(b), picture, 5);
    let name = |cel: EntityId| {
        if cel == a {
            "1".to_owned()
        } else {
            "2".to_owned()
        }
    };
    let text = sheet_csv(&sequence, 5, name);
    assert_eq!(text, "Frame,\"Body, front\"\n1,1\n2,\n3,x\n4,2\n5,\n");
    // Read back onto an empty folder: the same keys.
    let mut empty = Sequence::new(Rate::new(12, 1), MIX_RATE);
    empty = with_folder(&empty, "Body, front");
    let find = |_: usize, name: &str| match name {
        "1" => Some(a),
        "2" => Some(b),
        _ => None,
    };
    let (read, length) = from_sheet_csv(&empty, 5, &text, picture, find);
    assert_eq!(length, 5);
    assert_eq!(
        sheet(&read.tracks[track], read.rate, 5),
        sheet(&sequence.tracks[track], sequence.rate, 5)
    );
    // A longer sheet makes the timeline longer.
    let (_, longer) = from_sheet_csv(&empty, 2, &text, picture, find);
    assert_eq!(longer, 5);
}

#[test]
fn a_movie_comes_in_as_cels_one_frame_each() {
    let mut arena = Arena::new();
    let (mut edit, picture) = crate::doc::create(&crate::doc::NewPicture {
        name: "Walk".to_owned(),
        width: 8,
        height: 8,
        ..crate::doc::NewPicture::default()
    })
    .unwrap();
    edit.apply(&mut arena).unwrap();
    // Three frames, the last a different size (fitted in).
    let frame = |w: u32, h: u32, shade: u8| {
        sue_core::RasterTile2D::from_bytes(
            w,
            h,
            sue_core::PixelFormat::Rgba8,
            [shade, 0, 0, 255].repeat((w * h) as usize),
        )
        .unwrap()
    };
    let frames = [frame(8, 8, 10), frame(8, 8, 20), frame(16, 8, 30)];
    let (mut edit, track) =
        import_frames(&arena, picture, None, "Clip", &frames, 12.0).unwrap();
    edit.apply(&mut arena).unwrap();
    let sequence = timeline(&arena, picture).unwrap().clone();
    assert_eq!(fps(&sequence), 12.0);
    assert_eq!(length(&arena, picture), 3);
    let cels: Vec<EntityId> = (0..3)
        .filter_map(|f| cel_at(&sequence.tracks[track], sequence.rate, f))
        .collect();
    assert_eq!(cels.len(), 3);
    let folder = track_folder(&sequence.tracks[track]).expect("a folder of its own");
    assert_eq!(
        self::cels(&arena, picture, folder),
        cels,
        "the frames are in it"
    );
    let shade = |cel: EntityId, y: usize| {
        crate::doc::raster(&arena, cel).unwrap().bytes().unwrap()[y * 8 * 4]
    };
    assert_eq!(shade(cels[1], 4), 20);
    assert_eq!(shade(cels[2], 0), 0, "the wide frame is letterboxed");
    assert_eq!(shade(cels[2], 4), 30);
    edit.revert(&mut arena).unwrap();
    assert!(
        timeline(&arena, picture).is_none(),
        "undo takes it all away"
    );
}

#[test]
fn audio_tracks_import_move_mix_and_go() {
    let mut arena = Arena::new();
    let entity = Entity::empty("Walk", sue_model::class::IMAGE);
    let id = entity.id();
    arena.insert(entity);
    let mut edit = new_timeline(&arena, id, 24, 48);
    edit.apply(&mut arena).unwrap();
    let sequence = timeline(&arena, id).unwrap().clone();
    // Half a second of a steady tone at 24 kHz, from frame 12.
    let tone = sue_core::PCMFloat1D::new(24_000, 1, vec![0.25; 12_000]).unwrap();
    let (mut edit, sound) = add_audio(id, &sequence, "Tone", tone, 12);
    edit.apply(&mut arena).unwrap();
    let sequence = timeline(&arena, id).unwrap().clone();
    assert_eq!(audio_tracks(&sequence).len(), 1);
    assert_eq!(folders(&sequence).len(), 1, "the folders stay");
    assert!(arena.get_by_id(sound).is_ok(), "the sound is an entity");
    let mixed = mix(&arena, &sequence).unwrap();
    assert_eq!((mixed.sample_rate(), mixed.channels()), (MIX_RATE, 2));
    let at = |pcm: &sue_core::PCMFloat1D, seconds: f64| {
        pcm.samples()[(seconds * f64::from(MIX_RATE)) as usize * 2]
    };
    assert_eq!(at(&mixed, 0.25), 0.0, "silent before frame 12");
    assert!(
        (at(&mixed, 0.75) - 0.25).abs() < 1e-3,
        "the tone from half a second"
    );
    // Moved to frame 0 it starts at once; muted or gone, silence.
    let track = audio_tracks(&sequence)[0];
    let moved = audio_moved(&sequence, track, 0);
    assert!((at(&mix(&arena, &moved).unwrap(), 0.25) - 0.25).abs() < 1e-3);
    let gone = without_track(&sequence, track);
    assert!(mix(&arena, &gone).is_none());
    edit.revert(&mut arena).unwrap();
    assert!(arena.get_by_id(sound).is_err(), "undo takes it away");
}

#[test]
fn edit_timeline_keeps_keys_on_their_frames() {
    let mut arena = Arena::new();
    let entity = Entity::empty("Walk", sue_model::class::IMAGE);
    let id = entity.id();
    arena.insert(entity);
    let mut edit = new_timeline(&arena, id, 12, 24);
    edit.apply(&mut arena).unwrap();
    let mut sequence = timeline(&arena, id).unwrap().clone();
    let (one, two, three) = (EntityId::new(), EntityId::new(), EntityId::new());
    sequence = assign(&sequence, 0, 0, Some(one), id, 24);
    sequence = assign(&sequence, 0, 6, Some(two), id, 24);
    sequence = assign(&sequence, 0, 20, Some(three), id, 24);
    let mut set_it = set(id, sequence, "Keys");
    set_it.apply(&mut arena).unwrap();
    // 24 frames a second, 12 frames long: the keys stay at frames 0
    // and 6; the one at 20 is past the end.
    let mut edit = edit_timeline(&arena, id, 24, 12).unwrap();
    edit.apply(&mut arena).unwrap();
    let sequence = timeline(&arena, id).unwrap();
    assert_eq!(fps(sequence), 24.0);
    assert_eq!(length(&arena, id), 12);
    assert_eq!(
        keys(&sequence.tracks[0], sequence.rate),
        vec![(0, Some(one)), (6, Some(two))]
    );
    edit.revert(&mut arena).unwrap();
    assert_eq!(length(&arena, id), 24, "undone");
}

#[test]
fn onion_skin_settings_show_as_many_cels_as_asked_fading_away() {
    let mut arena = Arena::new();
    let entity = Entity::empty("Walk", sue_model::class::IMAGE);
    let id = entity.id();
    arena.insert(entity);
    let mut edit = new_timeline(&arena, id, 12, 12);
    edit.apply(&mut arena).unwrap();
    let mut sequence = timeline(&arena, id).unwrap().clone();
    let layer = |arena: &mut Arena| {
        let entity = Entity::empty("Cel", "sue.layer");
        let id = entity.id();
        arena.insert_keep_id(entity).unwrap();
        id
    };
    let cels: Vec<EntityId> = (0..6).map(|_| layer(&mut arena)).collect();
    for (index, cel) in cels.iter().enumerate() {
        sequence = assign(&sequence, 0, index as u32 * 2, Some(*cel), id, 12);
    }
    // At cel 3 (frame 6): two before and one after, fading by a step.
    let onion = Onion {
        before: 2,
        after: 1,
        mode: 1,
        opacity: Some((0.6, 0.2)),
        ..Onion::default()
    };
    let at = view(&sequence, 6, Some(&onion));
    let shown: Vec<(EntityId, f32)> = at
        .onion
        .iter()
        .map(|skin| (skin.cel, skin.opacity))
        .collect();
    assert_eq!(shown.len(), 3);
    assert_eq!(shown[0].0, cels[2]);
    assert!((shown[0].1 - 0.6).abs() < 1e-6);
    assert_eq!(shown[1].0, cels[1]);
    assert!((shown[1].1 - 0.4).abs() < 1e-6, "one step fainter");
    assert_eq!(shown[2].0, cels[4]);
    assert!(
        at.onion.iter().all(|skin| (skin.tint - 0.5).abs() < 1e-6),
        "half color"
    );
    // The settings read back from their text, and none shows fully.
    assert_eq!(Onion::from_text(&onion.to_text()), Some(onion));
    let full = Onion {
        opacity: None,
        ..onion
    };
    assert_eq!(Onion::from_text(&full.to_text()), Some(full));
    assert_eq!(full.opacity_at(3), 1.0);
    // A light table shows its layers in their own colors.
    let reference = layer(&mut arena);
    let traced = view(&sequence, 6, None).with_light_table(
        &[Traced {
            layer: reference,
            place: None,
            only: false,
            opacity: 1.0,
            mode: EntryMode::Table,
        }],
        0.5,
        None,
    );
    assert_eq!(traced.onion.len(), 1);
    assert_eq!(traced.onion[0].tint, 0.0);
    let mut put = register(cels[3], reference);
    put.apply(&mut arena).unwrap();
    assert_eq!(light_table(&arena, cels[3]), vec![reference]);
    let mut off = deregister(cels[3], &[reference]);
    off.apply(&mut arena).unwrap();
    assert!(light_table(&arena, cels[3]).is_empty());
    off.revert(&mut arena).unwrap();
    assert_eq!(
        light_table(&arena, cels[3]),
        vec![reference],
        "and back on undo"
    );
}

#[test]
fn folders_show_one_cel_at_a_time_with_onion_skin() {
    let mut arena = Arena::new();
    let picture = Entity::empty("Walk", sue_model::class::IMAGE);
    let id = picture.id();
    arena.insert(picture);
    let mut edit = new_timeline(&arena, id, 12, 8);
    edit.apply(&mut arena).unwrap();
    let sequence = timeline(&arena, id).unwrap().clone();
    assert_eq!(fps(&sequence), 12.0);
    assert_eq!(length(&arena, id), 8);
    assert_eq!(folders(&sequence), vec![0]);
    // Cels 1 at frame 0, 2 at frame 3, blank at frame 6.
    let (one, two) = (EntityId::new(), EntityId::new());
    let sequence = assign(&sequence, 0, 0, Some(one), id, 8);
    let sequence = assign(&sequence, 0, 3, Some(two), id, 8);
    let sequence = assign(&sequence, 0, 6, None, id, 8);
    let track = &sequence.tracks[0];
    assert_eq!(cel_at(track, sequence.rate, 2), Some(one));
    assert_eq!(cel_at(track, sequence.rate, 3), Some(two));
    assert_eq!(cel_at(track, sequence.rate, 7), None, "blank");
    assert_eq!(
        track.clips()[0].duration,
        Time::from_frames(3, sequence.rate)
    );
    let at = view(&sequence, 1, None);
    assert!(at.hidden.contains(&two) && !at.hidden.contains(&one));
    // Onion skin: the next cel shows faintly in green.
    let onion = Onion::default();
    let at = view(&sequence, 1, Some(&onion));
    assert_eq!(at.onion.len(), 1);
    assert_eq!(at.onion[0].cel, two);
    assert_eq!(at.onion[0].color, [0.0, 1.0, 0.0]);
    assert!((at.onion[0].opacity - 0.8).abs() < 1e-6);
    // Insert a frame at 1: later keys move one on; deleting moves back.
    let longer = shift(&sequence, 1, 1, 9);
    assert_eq!(cel_at(&longer.tracks[0], longer.rate, 3), Some(one));
    assert_eq!(cel_at(&longer.tracks[0], longer.rate, 4), Some(two));
    let back = shift(&longer, 1, -1, 8);
    assert_eq!(
        keys(&back.tracks[0], back.rate),
        keys(&sequence.tracks[0], sequence.rate)
    );
    let fewer = unassign(&sequence, 0, 3, 8);
    assert_eq!(cel_at(&fewer.tracks[0], fewer.rate, 4), Some(one));
    // A second folder.
    assert_eq!(folders(&with_folder(&sequence, "Folder 2")).len(), 2);
}

#[test]
fn a_timeline_saves_with_its_picture() {
    let mut arena = Arena::new();
    let picture = Entity::empty("Walk", sue_model::class::IMAGE);
    let id = picture.id();
    arena.insert(picture);
    let mut edit = new_timeline(&arena, id, 24, 12);
    edit.apply(&mut arena).unwrap();
    let cel = EntityId::new();
    let sequence = assign(timeline(&arena, id).unwrap(), 0, 5, Some(cel), id, 12);
    let mut edit = set(id, sequence.clone(), "Assign");
    edit.apply(&mut arena).unwrap();
    let mut file = sue_core::SueFile::new();
    file.set_arena(&arena);
    let loaded = sue_core::SueFile::from_bytes(&file.to_bytes())
        .unwrap()
        .arena(&sue_model::registry())
        .unwrap();
    assert_eq!(timeline(&loaded, id), Some(&sequence));
}

/// A small picture (paper and one layer) in a fresh arena.
fn small_picture() -> (Arena, EntityId) {
    let mut arena = Arena::new();
    let (mut edit, picture) = crate::doc::create(&crate::doc::NewPicture {
        name: "Walk".to_owned(),
        width: 4,
        height: 4,
        ..crate::doc::NewPicture::default()
    })
    .unwrap();
    edit.apply(&mut arena).unwrap();
    (arena, picture)
}

/// What undo must bring back: the stack, every folder membership and
/// the timeline.
fn state(arena: &Arena, picture: EntityId) -> (Vec<(EntityId, String)>, Vec<Relation>, String) {
    let stack = crate::doc::layers(arena, picture)
        .into_iter()
        .map(|info| (info.id, info.order.as_str().to_owned()))
        .collect();
    let mut members: Vec<Relation> = arena
        .relations()
        .iter()
        .filter(|relation| relation.kind == MEMBER)
        .collect();
    members.sort_by_key(|relation| (relation.from, relation.to));
    (stack, members, format!("{:?}", timeline(arena, picture)))
}

#[test]
fn animation_folders_are_layer_folders_holding_their_cels() {
    let (mut arena, picture) = small_picture();
    let before = state(&arena, picture);
    let mut made = new_timeline(&arena, picture, 12, 6);
    made.apply(&mut arena).unwrap();
    let sequence = timeline(&arena, picture).unwrap().clone();
    let one = track_folder(&sequence.tracks[0]).expect("the track names its folder");
    assert!(is_animation_folder(&arena, one));
    assert_eq!(track_of(&sequence, one), Some(0));
    let stack = crate::doc::layers(&arena, picture);
    assert_eq!(stack.last().map(|info| info.id), Some(one), "on top");
    // New Animation Cel: a layer inside the folder, shown from the
    // frame it was made on.
    let (mut first, a) = new_cel(&arena, picture, one, 0).unwrap();
    first.apply(&mut arena).unwrap();
    let (mut second, b) = new_cel(&arena, picture, one, 3).unwrap();
    second.apply(&mut arena).unwrap();
    assert_eq!(cels(&arena, picture, one), vec![a, b], "bottom first");
    assert_eq!(cel_folder(&arena, a), Some(one));
    assert_eq!(arena.get_by_id(b).unwrap().name(), "2");
    let stack: Vec<EntityId> = crate::doc::layers(&arena, picture)
        .into_iter()
        .map(|info| info.id)
        .collect();
    assert_eq!(
        &stack[stack.len() - 3..],
        &[a, b, one],
        "under their folder"
    );
    let sequence = timeline(&arena, picture).unwrap().clone();
    assert_eq!(cel_at(&sequence.tracks[0], sequence.rate, 1), Some(a));
    assert_eq!(cel_at(&sequence.tracks[0], sequence.rate, 4), Some(b));
    // A second folder: its own track and its own cels.
    let (mut folder, two, track) = add_folder(&arena, picture, Some(a));
    folder.apply(&mut arena).unwrap();
    assert_eq!(track, 1);
    let stack: Vec<EntityId> = crate::doc::layers(&arena, picture)
        .into_iter()
        .map(|info| info.id)
        .collect();
    assert_eq!(
        stack.last(),
        Some(&two),
        "above the first folder, not among its cels"
    );
    let (mut third, c) = new_cel(&arena, picture, two, 0).unwrap();
    third.apply(&mut arena).unwrap();
    assert_eq!(
        arena.get_by_id(c).unwrap().name(),
        "1",
        "each folder counts its own"
    );
    let sequence = timeline(&arena, picture).unwrap().clone();
    assert_eq!(track_for_layer(&arena, &sequence, c), Some(1));
    assert_eq!(track_for_layer(&arena, &sequence, one), Some(0));
    assert!(may_show(&arena, &sequence, 1, c) && !may_show(&arena, &sequence, 1, a));
    // A cel in a folder that its track does not show at the frame is
    // hidden, even one the timeline never showed.
    let (spawn, d) =
        crate::doc::add_raster_layer(&arena, picture, None, "4".into(), None).unwrap();
    let mut loose = Edit::new("Loose")
        .then(spawn)
        .then(Relate::new(Relation::new(one, MEMBER, d)));
    loose.apply(&mut arena).unwrap();
    let at = view_in(&arena, picture, &sequence, 1, None);
    assert!(!at.hidden.contains(&a) && at.hidden.contains(&b) && at.hidden.contains(&d));
    assert!(!at.hidden.contains(&c));
    // Deleting a folder takes its track; undo, all of it, step by step.
    let mut gone = delete_folder(&arena, picture, two);
    gone.apply(&mut arena).unwrap();
    assert_eq!(folders(timeline(&arena, picture).unwrap()).len(), 1);
    for edit in [
        &mut gone,
        &mut loose,
        &mut third,
        &mut folder,
        &mut second,
        &mut first,
        &mut made,
    ] {
        edit.revert(&mut arena).unwrap();
    }
    assert_eq!(state(&arena, picture), before);
}

#[test]
fn cels_dragged_in_and_out_of_animation_folders() {
    let (mut arena, picture) = small_picture();
    let mut made = new_timeline(&arena, picture, 12, 6);
    made.apply(&mut arena).unwrap();
    let folder = track_folder(&timeline(&arena, picture).unwrap().tracks[0]).unwrap();
    let (mut edit, cel) = new_cel(&arena, picture, folder, 0).unwrap();
    edit.apply(&mut arena).unwrap();
    let layer = crate::doc::layers(&arena, picture)
        .into_iter()
        .find(|info| info.kind == sue_model::picture::LayerKind::Raster && info.id != cel)
        .unwrap()
        .id;
    let before = state(&arena, picture);
    // Out onto the plain layer: out of the folder, its key blank.
    let mut out = drop_layer(&arena, picture, cel, layer).unwrap();
    out.apply(&mut arena).unwrap();
    assert_eq!(crate::doc::folder_of(&arena, cel), None);
    let sequence = timeline(&arena, picture).unwrap();
    assert_eq!(keys(&sequence.tracks[0], sequence.rate), vec![(0, None)]);
    let stack: Vec<EntityId> = crate::doc::layers(&arena, picture)
        .into_iter()
        .map(|info| info.id)
        .collect();
    let at = |id: EntityId| stack.iter().position(|known| *known == id).unwrap();
    assert_eq!(at(cel), at(layer) + 1, "right above the layer");
    out.revert(&mut arena).unwrap();
    assert_eq!(state(&arena, picture), before, "undo puts it back");
    // The plain layer onto the folder: in, as its top layer.
    let mut into = drop_layer(&arena, picture, layer, folder).unwrap();
    into.apply(&mut arena).unwrap();
    assert_eq!(cels(&arena, picture, folder), vec![cel, layer]);
    // A folder never goes inside itself.
    assert!(drop_layer(&arena, picture, folder, layer).is_none());
    into.revert(&mut arena).unwrap();
    assert_eq!(state(&arena, picture), before);
}
