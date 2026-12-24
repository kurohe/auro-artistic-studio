use super::*;
use crate::doc::{NewPicture, create, layers, new_folder};
use sue_core::{ReversibleTransaction, UndoStack};

#[test]
fn palette_colors_go_on_every_picked_layer_and_come_off() {
    let mut arena = Arena::new();
    let mut history = UndoStack::new();
    let (edit, picture) = create(&NewPicture::default()).unwrap();
    history.apply(&mut arena, edit).unwrap();
    let layer = layers(&arena, picture).last().unwrap().id;
    let (edit, folder) = new_folder(&arena, picture, Some(layer), true);
    history.apply(&mut arena, edit).unwrap();
    let red = named_palette_color("red").unwrap();
    let edit = set_palette_color(&arena, &[layer, folder], Some(red)).unwrap();
    assert_eq!(edit.label(), "Change Palette Color");
    history.apply(&mut arena, edit).unwrap();
    assert_eq!(palette_color(&arena, layer), Some(red));
    assert_eq!(palette_color(&arena, folder), Some(red));
    assert!(set_palette_color(&arena, &[layer], Some(red)).is_none());
    let edit = set_palette_color(&arena, &[folder], None).unwrap();
    history.apply(&mut arena, edit).unwrap();
    assert_eq!(palette_color(&arena, folder), None);
    history.undo(&mut arena).unwrap();
    assert_eq!(palette_color(&arena, folder), Some(red));
    history.undo(&mut arena).unwrap();
    assert_eq!(palette_color(&arena, layer), None);
    assert!(named_palette_color("teal").is_none());
    let mut names: Vec<&str> = PALETTE_COLORS.iter().map(|(name, _)| *name).collect();
    names.dedup();
    assert_eq!(names.len(), 6);
}
