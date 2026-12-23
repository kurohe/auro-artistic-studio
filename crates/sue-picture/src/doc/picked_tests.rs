//! The picture model's edits of several layers and of folders, each with
//! its undo pair: done, undone (the arena as before, ids included) and
//! redone (the arena as after).

use sue_core::{
    Arena, Color, ComponentKind, EntityId, PixelFormat, RasterTile2D, ReversibleTransaction,
    UndoStack, Value,
};
use sue_model::picture;

use super::*;
use crate::composite::{RenderOptions, render};

/// Everything an edit can change, in an order that does not depend on
/// where entities sit in the arena: each entity (id, name, class,
/// properties, pixels) and each relation.
fn state(arena: &Arena) -> (Vec<String>, Vec<String>) {
    let mut entities: Vec<String> = arena
        .iter()
        .map(|(_, entity)| {
            let mut properties: Vec<String> = entity
                .properties()
                .iter()
                .map(|(key, value)| format!("{key}={value:?}"))
                .collect();
            properties.sort();
            let pixels = entity
                .component(ComponentKind::RasterTile2D)
                .and_then(|component| component.as_raster())
                .map(|raster| {
                    (
                        raster.width(),
                        raster.height(),
                        raster.bytes().map(<[u8]>::to_vec),
                    )
                });
            format!(
                "{:?} {} {} {properties:?} {pixels:?}",
                entity.id(),
                entity.name(),
                entity.class()
            )
        })
        .collect();
    entities.sort();
    let mut relations: Vec<String> = arena
        .relations()
        .iter()
        .map(|relation| {
            format!(
                "{:?} {} {:?} {:?}",
                relation.from, relation.kind, relation.to, relation.order
            )
        })
        .collect();
    relations.sort();
    (entities, relations)
}

/// Applies `edit`, then checks its undo pair: undone, the arena is as
/// before; redone, as after.
fn undo_pair(arena: &mut Arena, history: &mut UndoStack<Arena>, edit: Edit) {
    let before = state(arena);
    history.apply(arena, edit).unwrap();
    let after = state(arena);
    assert_ne!(before, after, "the edit changes something");
    history.undo(arena).unwrap();
    assert_eq!(state(arena), before, "undo is exact");
    history.redo(arena).unwrap();
    assert_eq!(state(arena), after, "redo is exact");
}

fn picture_of(width: u32, height: u32) -> (Arena, EntityId, UndoStack<Arena>, EntityId) {
    let mut arena = Arena::new();
    let mut history = UndoStack::new();
    let (edit, picture) = create(&NewPicture {
        width,
        height,
        paper: Some(Color::srgb8(255, 255, 255)),
        ..NewPicture::default()
    })
    .unwrap();
    history.apply(&mut arena, edit).unwrap();
    let first = layers(&arena, picture).last().unwrap().id;
    (arena, picture, history, first)
}

fn ids(arena: &Arena, picture: EntityId) -> Vec<EntityId> {
    layers(arena, picture).iter().map(|info| info.id).collect()
}

fn fill(arena: &mut Arena, layer: EntityId, rgba: [u8; 4]) {
    for pixel in raster_mut(arena, layer)
        .unwrap()
        .bytes_mut()
        .unwrap()
        .as_chunks_mut::<4>()
        .0
    {
        *pixel = rgba;
    }
}

#[test]
fn picked_layers_show_hide_lock_and_go_together() {
    let (mut arena, picture, mut history, first) = picture_of(4, 2);
    let (spawn, second) =
        add_raster_layer(&arena, picture, Some(first), "Two".to_owned(), None).unwrap();
    history
        .apply(&mut arena, Edit::new("Add").then(spawn))
        .unwrap();
    let (edit, folder) = new_folder(&arena, picture, Some(second), true);
    history.apply(&mut arena, edit).unwrap();
    let picked = [first, folder];
    let edit = set_layers(&arena, &picked, picture::LOCKED, true).unwrap();
    assert_eq!(edit.label(), "Lock Layer");
    undo_pair(&mut arena, &mut history, edit);
    assert!(
        picked
            .iter()
            .all(|id| picture::is_locked(arena.get_by_id(*id).unwrap()))
    );
    assert!(set_layers(&arena, &picked, picture::LOCKED, true).is_none());
    let edit = set_layers(&arena, &picked, picture::VISIBLE, false).unwrap();
    undo_pair(&mut arena, &mut history, edit);
    // Deleting a folder takes what it holds; the paper keeps the picture.
    let edit = delete_layers(&arena, picture, &picked).unwrap();
    undo_pair(&mut arena, &mut history, edit);
    assert_eq!(layers(&arena, picture).len(), 1, "only the paper");
    assert!(arena.get_by_id(second).is_err());
    history.undo(&mut arena).unwrap();
    let paper = layers(&arena, picture)[0].id;
    assert!(
        delete_layers(&arena, picture, &[paper, first, folder]).is_err(),
        "something stays"
    );
}

#[test]
fn create_folder_and_insert_layer_takes_every_picked_layer() {
    let (mut arena, picture, mut history, first) = picture_of(4, 2);
    let mut made = vec![first];
    for name in ["Two", "Three", "Four"] {
        let (spawn, id) =
            add_raster_layer(&arena, picture, made.last().copied(), name.to_owned(), None).unwrap();
        history
            .apply(&mut arena, Edit::new("Add").then(spawn))
            .unwrap();
        made.push(id);
    }
    // Pick One and Three: they go into a new folder above Three, in their
    // order; Two stays where it is.
    let (edit, folder) = folder_insert(&arena, picture, &[made[2], made[0]]).unwrap();
    undo_pair(&mut arena, &mut history, edit);
    let paper = layers(&arena, picture)[0].id;
    assert_eq!(
        ids(&arena, picture),
        vec![paper, made[1], made[0], made[2], folder, made[3]]
    );
    assert_eq!(members(&arena, picture, folder), vec![made[0], made[2]]);
    // Again with the folder and Four: a folder inside a new folder.
    let (edit, outer) = folder_insert(&arena, picture, &[folder, made[3]]).unwrap();
    undo_pair(&mut arena, &mut history, edit);
    assert_eq!(folders_around(&arena, made[0]), vec![folder, outer]);
    assert_eq!(folder_of(&arena, made[3]), Some(outer));
    assert_eq!(ids(&arena, picture).last(), Some(&outer));
}

#[test]
fn move_layer_moves_every_picked_layer_and_what_folders_hold() {
    let (mut arena, picture, mut history, first) = picture_of(4, 2);
    let (spawn, second) =
        add_raster_layer(&arena, picture, Some(first), "Two".to_owned(), None).unwrap();
    history
        .apply(&mut arena, Edit::new("Add").then(spawn))
        .unwrap();
    let (edit, folder) = new_folder(&arena, picture, Some(second), true);
    history.apply(&mut arena, edit).unwrap();
    let edit = move_layers(&arena, picture, &[first, folder], [3, -1]).unwrap();
    undo_pair(&mut arena, &mut history, edit);
    for id in [first, second] {
        assert_eq!(
            sue_model::picture::LayerStyle::of(arena.get_by_id(id).unwrap()).offset,
            [3, -1]
        );
    }
    assert!(move_layers(&arena, picture, &[first], [0, 0]).is_none());
}

#[test]
fn rasterize_bakes_the_effects_of_any_layer() {
    let (mut arena, picture, mut history, first) = picture_of(5, 1);
    raster_mut(&mut arena, first).unwrap().bytes_mut().unwrap()[8..12]
        .copy_from_slice(&[0, 0, 0, 255]);
    // A white border round the one black pixel, and half opacity.
    history
        .apply(&mut arena, set(first, crate::effects::BORDER, true))
        .unwrap();
    history
        .apply(&mut arena, set(first, crate::effects::BORDER_WIDTH, 1.0))
        .unwrap();
    history
        .apply(
            &mut arena,
            set(first, crate::effects::BORDER_COLOR, Color::srgb8(255, 0, 0)),
        )
        .unwrap();
    history
        .apply(&mut arena, set(first, picture::OPACITY, 0.5))
        .unwrap();
    assert!(rasterizes(&arena, first));
    let before = render(&arena, picture, [0, 0, 5, 1], RenderOptions::default());
    let (edit, flat) = rasterize(&arena, picture, first).unwrap();
    undo_pair(&mut arena, &mut history, edit);
    let entity = arena.get_by_id(flat).unwrap();
    assert!(
        entity
            .properties()
            .iter()
            .all(|(key, _)| !key.starts_with("effect.")),
        "the effects are in the pixels"
    );
    assert_eq!(entity.property(picture::OPACITY), Some(&Value::from(0.5)));
    assert!(!rasterizes(&arena, flat));
    let pixels = raster(&arena, flat).unwrap().bytes().unwrap().to_vec();
    assert_eq!(&pixels[8..12], &[0, 0, 0, 255], "the layer's own pixel");
    assert!(
        pixels[4] == 255 && pixels[5] == 0 && pixels[7] > 0,
        "the border, red: {pixels:?}"
    );
    assert_eq!(
        render(&arena, picture, [0, 0, 5, 1], RenderOptions::default()),
        before,
        "it looks the same"
    );
    // A folder rasterizes into one layer of what it shows.
    let (edit, folder) = new_folder(&arena, picture, Some(flat), true);
    history.apply(&mut arena, edit).unwrap();
    let (edit, whole) = rasterize(&arena, picture, folder).unwrap();
    undo_pair(&mut arena, &mut history, edit);
    assert!(arena.get_by_id(folder).is_err() && arena.get_by_id(flat).is_err());
    // The folder's composite holds the layer's half opacity now: the same
    // picture, give or take the rounding of one more step.
    let now = render(&arena, picture, [0, 0, 5, 1], RenderOptions::default());
    assert!(
        now.iter().zip(&before).all(|(a, b)| a.abs_diff(*b) <= 1),
        "{now:?} against {before:?}"
    );
    assert_eq!(arena.get_by_id(whole).unwrap().name(), "Folder 1");
}

#[test]
fn a_3d_layer_lands_in_the_picked_folder() {
    let (mut arena, picture, mut history, first) = picture_of(4, 2);
    let (edit, folder) = new_folder(&arena, picture, Some(first), true);
    history.apply(&mut arena, edit).unwrap();
    let model =
        sue_core::Entity::empty("Cube", sue_model::class::MODEL).with_ext(crate::three::shape(0));
    let (edit, layer) =
        crate::three::new_layer(&arena, picture, Some(folder), "Cube", model).unwrap();
    undo_pair(&mut arena, &mut history, edit);
    assert_eq!(folder_of(&arena, layer), Some(folder));
    assert_eq!(&ids(&arena, picture)[1..], &[first, layer, folder]);
}

#[test]
fn merging_layers_clipped_to_an_unpicked_layer_keeps_the_clip() {
    // A base with ink at its left half, two layers clipped to it filled
    // all over; the two are merged, the base is not: the merged layer
    // stays clipped to the base and the picture looks the same.
    let (mut arena, picture, mut history, base) = picture_of(4, 1);
    for (x, pixel) in raster_mut(&mut arena, base)
        .unwrap()
        .bytes_mut()
        .unwrap()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .enumerate()
    {
        *pixel = if x < 2 { [0, 0, 0, 255] } else { [0; 4] };
    }
    let mut clipped = Vec::new();
    let mut below = base;
    for rgba in [[200, 0, 0, 255], [0, 200, 0, 128]] {
        let (spawn, id) =
            add_raster_layer(&arena, picture, Some(below), "Clipped".to_owned(), None).unwrap();
        history
            .apply(&mut arena, Edit::new("Add").then(spawn))
            .unwrap();
        fill(&mut arena, id, rgba);
        history
            .apply(&mut arena, set(id, picture::CLIP, true))
            .unwrap();
        clipped.push(id);
        below = id;
    }
    let before = render(&arena, picture, [0, 0, 4, 1], RenderOptions::default());
    let (edit, merged) = merge_layers(&arena, picture, &clipped).unwrap();
    undo_pair(&mut arena, &mut history, edit);
    assert_eq!(merged, clipped[0], "the lowest takes the pixels in");
    assert!(layers(&arena, picture).last().unwrap().style.clip);
    let alpha: Vec<u8> = raster(&arena, merged)
        .unwrap()
        .bytes()
        .unwrap()
        .iter()
        .skip(3)
        .step_by(4)
        .copied()
        .collect();
    assert_eq!(alpha, [255; 4], "its own pixels went in whole");
    assert_eq!(
        render(&arena, picture, [0, 0, 4, 1], RenderOptions::default()),
        before,
        "it looks the same"
    );
}

#[test]
fn change_image_resolution_resamples_through_the_shared_resampler() {
    // Change Image Resolution and every export resample alike: the
    // layer's pixels come out as `sue_io::picture_ops::resize` makes
    // them, bicubic, and undo and redo are exact.
    let (mut arena, picture, mut history, first) = picture_of(6, 4);
    for (index, pixel) in raster_mut(&mut arena, first)
        .unwrap()
        .bytes_mut()
        .unwrap()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .enumerate()
    {
        let shade = (index * 40 % 256) as u8;
        *pixel = [shade, 255 - shade, 90, 255];
    }
    let before = raster(&arena, first).unwrap().bytes().unwrap().to_vec();
    let expected = sue_io::picture_ops::resize(
        &before,
        (6, 4),
        (15, 10),
        sue_io::picture_ops::Filter::Bicubic,
    );
    let edit = resample(&arena, picture, [15, 10], 180.0).unwrap();
    undo_pair(&mut arena, &mut history, edit);
    let after = raster(&arena, first).unwrap();
    assert_eq!((after.width(), after.height()), (15, 10));
    assert_eq!(after.bytes().unwrap(), expected.as_slice());
}
