use super::*;
use crate::{CHILD, UndoStack};

#[test]
fn a_replaced_component_comes_back_exactly_under_the_same_id() {
    let mut arena = Arena::new();
    let wide = RasterTile2D::new(4, 2, PixelFormat::Rgba8).unwrap();
    let handle = arena.spawn("photo", wide.clone());
    let id = arena.get(handle).unwrap().id();
    let tall = RasterTile2D::new(2, 4, PixelFormat::Rgba8).unwrap();
    let mut history = UndoStack::new();
    history
        .apply(&mut arena, ReplaceComponent::new(id, tall, "Rotate"))
        .unwrap();
    let size = |arena: &Arena| {
        let raster = arena
            .get(handle)
            .unwrap()
            .component(ComponentKind::RasterTile2D)
            .and_then(ComponentData::as_raster)
            .unwrap();
        (raster.width(), raster.height())
    };
    assert_eq!(size(&arena), (2, 4));
    history.undo(&mut arena).unwrap();
    assert_eq!(size(&arena), (4, 2));
    assert_eq!(arena.handle_of(id), Some(handle));
    history.redo(&mut arena).unwrap();
    assert_eq!(size(&arena), (2, 4));
    // An entity without that kind refuses, and nothing changes.
    let text = arena.spawn("note", StringBuffer::from("hi".to_owned()));
    let text_id = arena.get(text).unwrap().id();
    assert!(
        history
            .apply(&mut arena, ReplaceComponent::new(text_id, wide, "Oops"))
            .is_err()
    );
}

#[test]
fn raster_edits_store_only_their_rectangles_and_undo_exactly() {
    let mut arena = Arena::new();
    let pixels = (0..8 * 6 * 4).map(|byte| byte as u8).collect::<Vec<_>>();
    let raster = RasterTile2D::from_bytes(8, 6, PixelFormat::Rgba8, pixels.clone()).unwrap();
    let layer = arena.spawn("layer", raster);
    let id = arena.get(layer).unwrap().id();
    let bytes = |arena: &Arena| {
        arena
            .get(layer)
            .unwrap()
            .component(ComponentKind::RasterTile2D)
            .unwrap()
            .as_raster()
            .unwrap()
            .bytes()
            .unwrap()
            .to_vec()
    };
    // Paint a 3 by 2 rectangle in place, keeping what was there.
    let before = {
        let tile = arena.get(layer).unwrap();
        let raster = tile.component(ComponentKind::RasterTile2D).unwrap();
        RasterPatch::read(raster.as_raster().unwrap(), 2, 1, 3, 2).unwrap()
    };
    let patch = {
        let entity = arena.get_mut(layer).unwrap();
        let Some(ComponentData::RasterTile2D(raster)) =
            entity.component_mut(ComponentKind::RasterTile2D)
        else {
            panic!("no raster");
        };
        let bytes = raster.bytes_mut().unwrap();
        for y in 1..3 {
            for x in 2..5 {
                bytes[(y * 8 + x) * 4..(y * 8 + x) * 4 + 4].copy_from_slice(&[9, 9, 9, 9]);
            }
        }
        RasterPatch::capture(raster, [2, 1, 3, 2], before).unwrap()
    };
    assert_eq!(patch.after.len(), 3 * 2 * 4);
    let painted = bytes(&arena);
    let mut history = UndoStack::new();
    history.record(RasterEdit::new(id, "Stroke", vec![patch]));
    history.undo(&mut arena).unwrap();
    assert_eq!(bytes(&arena), pixels, "undo restores every byte");
    history.redo(&mut arena).unwrap();
    assert_eq!(bytes(&arena), painted, "redo paints it again");
    assert_eq!(history.history(), vec!["Stroke"]);

    // A patch outside the raster is refused and changes nothing.
    let wild = RasterPatch {
        x: 6,
        y: 0,
        width: 4,
        height: 1,
        before: vec![0; 16],
        after: vec![1; 16],
    };
    let mut edit = RasterEdit::new(id, "Bad", vec![wild]);
    assert!(edit.apply(&mut arena).is_err());
    assert_eq!(bytes(&arena), painted);
    assert!(
        RasterPatch::read(
            &RasterTile2D::new(2, 2, PixelFormat::RgbaF32).unwrap(),
            0,
            0,
            1,
            1
        )
        .is_none()
    );
}

fn text(arena: &Arena, handle: AssetHandle) -> &str {
    arena.get(handle).unwrap().string_buffer().unwrap().as_str()
}

#[test]
fn text_edits_round_trip_through_the_undo_tree() {
    let mut arena = Arena::new();
    let doc = arena.spawn("doc", StringBuffer::from("Faust"));
    let mut history = UndoStack::new();
    history
        .apply(&mut arena, InsertText::new(doc, 5, "ian"))
        .unwrap();
    history.undo(&mut arena).unwrap();
    assert_eq!(text(&arena, doc), "Faust");
    history.redo(&mut arena).unwrap();
    assert_eq!(text(&arena, doc), "Faustian");
    assert_eq!(history.history(), vec!["Insert 3 character(s)"]);
}

#[test]
fn grouped_typing_undoes_and_redoes_as_one_step() {
    let mut arena = Arena::new();
    let note = arena.spawn("note", StringBuffer::from("ab".to_owned()));
    // The editor already typed "X" at 1 and deleted "b" (now at 2).
    arena
        .get_mut(note)
        .unwrap()
        .string_buffer_mut()
        .unwrap()
        .insert(1, "X")
        .unwrap();
    arena
        .get_mut(note)
        .unwrap()
        .string_buffer_mut()
        .unwrap()
        .remove(2..3)
        .unwrap();
    let mut group = TextEdits::new(note);
    group.push(TextOp::Insert {
        offset: 1,
        text: "X".to_owned(),
    });
    group.push(TextOp::Delete {
        offset: 2,
        text: "b".to_owned(),
    });
    let mut history: UndoStack<Arena> = UndoStack::new();
    history.record(group);
    assert_eq!(text(&arena, note), "aX");
    history.undo(&mut arena).unwrap();
    assert_eq!(text(&arena, note), "ab");
    history.redo(&mut arena).unwrap();
    assert_eq!(text(&arena, note), "aX");
}

#[test]
fn invalid_edits_leave_text_untouched() {
    let mut arena = Arena::new();
    let doc = arena.spawn("doc", StringBuffer::from("é"));
    let mut history = UndoStack::new();
    assert!(
        history
            .apply(&mut arena, InsertText::new(doc, 1, "x"))
            .is_err()
    );
    assert_eq!(text(&arena, doc), "é");
    assert!(history.is_empty());
}

#[test]
fn relations_and_batches_are_atomic() {
    let mut arena = Arena::new();
    let a = arena.insert(Entity::empty("a", "sue.group"));
    let b = arena.insert(Entity::empty("b", "sue.group"));
    let (a, b) = (arena.get(a).unwrap().id(), arena.get(b).unwrap().id());
    let mut history = UndoStack::new();
    history
        .apply(&mut arena, Relate::new(Relation::new(a, CHILD, b)))
        .unwrap();
    // The second step would make a cycle, so the whole batch fails.
    let batch = Batch::new("Bad")
        .then(SetProperty::new(a, "k", 1))
        .then(Relate::new(Relation::new(b, CHILD, a)));
    assert!(history.apply(&mut arena, batch).is_err());
    assert!(arena.get_by_id(a).unwrap().property("k").is_none());
    history
        .apply(&mut arena, Unrelate::new(a, CHILD, b))
        .unwrap();
    assert!(arena.relations().is_empty());
    history.undo(&mut arena).unwrap();
    history.undo(&mut arena).unwrap();
    assert!(arena.relations().is_empty());
    assert!(
        history
            .apply(&mut arena, Unrelate::new(a, CHILD, b))
            .is_err()
    );
}

#[test]
fn mismatched_projection_is_rejected_without_losing_the_component() {
    let mut arena = Arena::new();
    let doc = arena.spawn("doc", StringBuffer::new());
    let mut txn = AttachProjection::new(doc, Projection::Audio, StringBuffer::new());
    assert!(txn.apply(&mut arena).is_err());
    assert!(txn.component.is_some());
}
