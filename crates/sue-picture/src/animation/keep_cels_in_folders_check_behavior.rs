use sue_core::{Arena, ReversibleTransaction, UndoStack};

use super::*;
use crate::doc::{NewPicture, create};

#[test]
fn a_cel_wrapped_in_a_folder_hands_the_folder_its_name_and_frames() {
    let mut arena = Arena::new();
    let (mut made, picture) = create(&NewPicture {
        width: 8,
        height: 8,
        ..NewPicture::default()
    })
    .unwrap();
    made.apply(&mut arena).unwrap();
    let mut timeline_edit = super::super::new_timeline(&arena, picture, 10, 6);
    timeline_edit.apply(&mut arena).unwrap();
    let sequence = timeline(&arena, picture).unwrap();
    let folder = super::super::track_folder(&sequence.tracks[0]).unwrap();
    let mut history: UndoStack<Arena> = UndoStack::new();
    let (edit, cel) = new_cel(&arena, picture, folder, 0).unwrap();
    history.apply(&mut arena, edit).unwrap();
    let (wrap, wrapper) = crate::doc::new_folder(&arena, picture, Some(cel), true);
    let kept = wrap_cel(&arena, picture, cel, wrapper).expect("a cel");
    let before = crate::doc::layers(&arena, picture);
    history.apply(&mut arena, wrap.then(kept)).unwrap();
    assert_eq!(arena.get_by_id(wrapper).unwrap().name(), "1");
    let sequence = timeline(&arena, picture).unwrap();
    assert_eq!(cel_at(&sequence.tracks[0], sequence.rate, 0), Some(wrapper));
    assert_eq!(cels(&arena, picture, folder), [wrapper]);
    history.undo(&mut arena).unwrap();
    let sequence = timeline(&arena, picture).unwrap();
    assert_eq!(cel_at(&sequence.tracks[0], sequence.rate, 0), Some(cel));
    assert_eq!(crate::doc::layers(&arena, picture).len(), before.len());
    // A layer outside any animation folder is no cel.
    let outside = before
        .iter()
        .find(|info| info.id != folder && crate::doc::folder_of(&arena, info.id).is_none())
        .expect("a layer outside the folder")
        .id;
    assert!(wrap_cel(&arena, picture, outside, wrapper).is_none());
}
