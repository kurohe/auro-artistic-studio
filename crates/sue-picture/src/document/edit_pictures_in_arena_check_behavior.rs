use super::convert::move_shapes;
use super::*;
use crate::composite::{RenderOptions, render};
use sue_core::{ReversibleTransaction, UndoStack};

#[test]
fn a_quarter_turn_swaps_the_sides_and_four_come_back() {
    let mut arena = Arena::new();
    let (mut edit, picture) = create(&NewPicture {
        name: "Turn".to_owned(),
        width: 4,
        height: 2,
        ..NewPicture::default()
    })
    .unwrap();
    edit.apply(&mut arena).unwrap();
    let mut pixels = vec![0_u8; 4 * 2 * 4];
    pixels[..4].copy_from_slice(&[9, 9, 9, 255]);
    let raster = RasterTile2D::from_bytes(4, 2, PixelFormat::Rgba8, pixels).unwrap();
    let (mut spawn, layer) =
        add_layer_pixels(&arena, picture, None, "Dot".to_owned(), raster).unwrap();
    spawn.apply(&mut arena).unwrap();
    let before = raster_of(&arena, layer);
    let mut turn = rotate_canvas(&arena, picture, true).unwrap();
    turn.apply(&mut arena).unwrap();
    assert_eq!(size_of(&arena, picture).unwrap(), [2, 4]);
    // The top left corner lands top right.
    assert_eq!(&raster_of(&arena, layer)[4..8], &[9, 9, 9, 255]);
    for _ in 0..3 {
        rotate_canvas(&arena, picture, true)
            .unwrap()
            .apply(&mut arena)
            .unwrap();
    }
    assert_eq!(raster_of(&arena, layer), before, "four turns are none");
    let mut back = rotate_canvas(&arena, picture, false).unwrap();
    back.apply(&mut arena).unwrap();
    back.revert(&mut arena).unwrap();
    assert_eq!(size_of(&arena, picture).unwrap(), [4, 2]);
}

fn raster_of(arena: &Arena, layer: EntityId) -> Vec<u8> {
    raster(arena, layer).unwrap().bytes().unwrap().to_vec()
}

#[test]
fn merging_selected_layers_keeps_the_lowest_and_its_look() {
    let mut arena = Arena::new();
    let (mut edit, picture) = create(&NewPicture {
        name: "Merge".to_owned(),
        width: 2,
        height: 1,
        ..NewPicture::default()
    })
    .unwrap();
    edit.apply(&mut arena).unwrap();
    let layer = |arena: &mut Arena, rgba: [u8; 4], name: &str| {
        let raster =
            RasterTile2D::from_bytes(2, 1, PixelFormat::Rgba8, rgba.repeat(2)).unwrap();
        let top = layers(arena, picture).last().map(|info| info.id);
        let (mut spawn, id) =
            add_layer_pixels(arena, picture, top, name.to_owned(), raster).unwrap();
        spawn.apply(arena).unwrap();
        id
    };
    let low = layer(&mut arena, [255, 0, 0, 255], "Red");
    let high = layer(&mut arena, [0, 0, 255, 255], "Blue");
    SetProperty::new(high, picture::OPACITY, 0.5)
        .apply(&mut arena)
        .unwrap();
    assert!(
        merge_layers(&arena, picture, &[low]).is_err(),
        "two at least"
    );
    let (mut edit, into) = merge_layers(&arena, picture, &[low, high]).unwrap();
    edit.apply(&mut arena).unwrap();
    assert_eq!(into, low);
    assert!(arena.get_by_id(high).is_err());
    let merged = raster_of(&arena, low);
    assert!(
        merged[0] > 100 && merged[2] > 100 && merged[3] == 255,
        "half blue over red"
    );
    edit.revert(&mut arena).unwrap();
    assert!(arena.get_by_id(high).is_ok());
}

#[test]
fn a_photo_becomes_a_picture_of_itself() {
    let mut arena = Arena::new();
    let photo = RasterTile2D::new(6, 4, PixelFormat::Rgba8).unwrap();
    let handle = arena.spawn("photo.png", photo);
    let layer = arena.get(handle).unwrap().id();
    let (mut edit, picture) = adopt(&arena, layer, "photo").unwrap();
    edit.apply(&mut arena).unwrap();
    assert_eq!(
        layers(&arena, picture)
            .iter()
            .map(|info| info.id)
            .collect::<Vec<_>>(),
        vec![layer]
    );
    assert_eq!(
        picture::size(arena.get_by_id(picture).unwrap()),
        Some([6, 4])
    );
    assert!(
        adopt(&arena, layer, "again").is_err(),
        "one picture at a time"
    );
    edit.revert(&mut arena).unwrap();
    assert!(arena.get_by_id(picture).is_err());
    assert!(arena.get_by_id(layer).is_ok(), "the photo stays");
}

fn fresh() -> (Arena, EntityId) {
    let mut arena = Arena::new();
    let (mut edit, picture) = create(&NewPicture {
        width: 16,
        height: 8,
        ..NewPicture::default()
    })
    .unwrap();
    edit.apply(&mut arena).unwrap();
    (arena, picture)
}

#[test]
fn a_new_picture_has_paper_and_one_layer_and_undoes_whole() {
    let mut arena = Arena::new();
    let (edit, picture) = create(&NewPicture::default()).unwrap();
    let mut history = UndoStack::new();
    history.apply(&mut arena, edit).unwrap();
    let stack = layers(&arena, picture);
    assert_eq!(
        stack
            .iter()
            .map(|layer| layer.name.as_str())
            .collect::<Vec<_>>(),
        ["Paper", "Layer 1"]
    );
    assert_eq!(stack[0].kind, LayerKind::Paper);
    assert!(picture::is_picture(arena.get_by_id(picture).unwrap()));
    history.undo(&mut arena).unwrap();
    assert!(arena.is_empty());
    history.redo(&mut arena).unwrap();
    assert_eq!(layers(&arena, picture).len(), 2);
    assert!(
        create(&NewPicture {
            width: 0,
            ..NewPicture::default()
        })
        .is_err()
    );
}

#[test]
fn canvas_size_crop_and_resolution_keep_the_drawing() {
    let mut arena = Arena::new();
    let mut history: sue_core::UndoStack<Arena> = sue_core::UndoStack::new();
    let (edit, picture) = create(&NewPicture {
        width: 20,
        height: 10,
        paper: None,
        ..NewPicture::default()
    })
    .unwrap();
    history.apply(&mut arena, edit).unwrap();
    let layer = layers(&arena, picture)[0].id;
    if let Some(bytes) = raster_mut(&mut arena, layer).and_then(RasterTile2D::bytes_mut) {
        // One red pixel at (2, 3).
        bytes[(3 * 20 + 2) * 4..][..4].copy_from_slice(&[255, 0, 0, 255]);
    }
    let red_at = |arena: &Arena| {
        let tile = raster(arena, layer).unwrap();
        let bytes = tile.bytes().unwrap();
        (0..tile.width() * tile.height())
            .find(|index| bytes[(*index * 4) as usize] == 255)
            .map(|index| [index % tile.width(), index / tile.width()])
    };
    // A bigger canvas anchored in the middle: everything moves 5, 5.
    let edit = resize_canvas(&arena, picture, [30, 20], [5, 5]).unwrap();
    history.apply(&mut arena, edit).unwrap();
    assert_eq!(
        picture::size(arena.get_by_id(picture).unwrap()),
        Some([30, 20])
    );
    assert_eq!(red_at(&arena), Some([7, 8]));
    // Crop to a box around it.
    let edit = resize_canvas(&arena, picture, [4, 4], [-6, -7]).unwrap();
    history.apply(&mut arena, edit).unwrap();
    assert_eq!(red_at(&arena), Some([1, 1]));
    // Twice the resolution.
    let edit = resample(&arena, picture, [8, 8], 144.0).unwrap();
    history.apply(&mut arena, edit).unwrap();
    let tile = raster(&arena, layer).unwrap();
    assert_eq!(tile.width(), 8);
    let strongest = (0..64_u32)
        .max_by_key(|index| tile.bytes().unwrap()[(*index * 4 + 3) as usize])
        .unwrap();
    assert!(
        (2..=3).contains(&(strongest % 8)) && (2..=3).contains(&(strongest / 8)),
        "{strongest}"
    );
    // Undo all three: back to the start.
    for _ in 0..3 {
        history.undo(&mut arena).unwrap();
    }
    assert_eq!(red_at(&arena), Some([2, 3]));
    assert_eq!(
        picture::size(arena.get_by_id(picture).unwrap()),
        Some([20, 10])
    );
    assert_eq!(
        move_shapes("10,20 30,40;e:1,2,3,4", [5.0, -5.0], [2.0, 2.0]),
        "30,30 70,70;e:12,-6,16,-2"
    );
}

#[test]
fn correction_layers_change_the_picture_below_them() {
    let mut arena = Arena::new();
    let (mut edit, picture) = create(&NewPicture {
        width: 2,
        height: 1,
        paper: Some(Color::srgb8(200, 200, 200)),
        ..NewPicture::default()
    })
    .unwrap();
    sue_core::ReversibleTransaction::apply(&mut edit, &mut arena).unwrap();
    let shown =
        |arena: &Arena| render(arena, picture, [0, 0, 1, 1], RenderOptions::default())[0];
    assert_eq!(shown(&arena), 200);
    let top = layers(&arena, picture).last().map(|info| info.id);
    let (mut edit, correction) =
        new_correction(&arena, picture, top, "Reverse Gradient", "invert");
    sue_core::ReversibleTransaction::apply(&mut edit, &mut arena).unwrap();
    assert_eq!(shown(&arena), 55, "inverted below it");
    let mut half = set(correction, picture::OPACITY, 0.5);
    sue_core::ReversibleTransaction::apply(&mut half, &mut arena).unwrap();
    assert_eq!(shown(&arena), 128, "halfway at half opacity");
}

#[test]
fn folders_hold_layers_hide_them_and_go_with_them() {
    let mut arena = Arena::new();
    let mut history: sue_core::UndoStack<Arena> = sue_core::UndoStack::new();
    let (edit, picture) = create(&NewPicture {
        width: 4,
        height: 4,
        paper: None,
        ..NewPicture::default()
    })
    .unwrap();
    history.apply(&mut arena, edit).unwrap();
    let layer = layers(&arena, picture)[0].id;
    if let Some(bytes) = raster_mut(&mut arena, layer).and_then(RasterTile2D::bytes_mut) {
        bytes.fill(255);
    }
    // Ctrl+G: a folder right above the layer, with the layer in it.
    let (edit, folder) = new_folder(&arena, picture, Some(layer), true);
    history.apply(&mut arena, edit).unwrap();
    assert!(is_folder(&arena, folder));
    assert_eq!(folder_of(&arena, layer), Some(folder));
    assert_eq!(members(&arena, picture, folder), vec![layer]);
    let stack: Vec<EntityId> = layers(&arena, picture).iter().map(|info| info.id).collect();
    assert_eq!(
        stack,
        vec![layer, folder],
        "the folder sits above its layer"
    );
    // A folder inside it: the layer is in both.
    let (edit, inner) = new_folder(&arena, picture, Some(layer), true);
    history.apply(&mut arena, edit).unwrap();
    assert_eq!(folders_around(&arena, layer), vec![inner, folder]);
    // Hiding or fading the folder hides or fades what is in it.
    let shown =
        |arena: &Arena| render(arena, picture, [0, 0, 1, 1], RenderOptions::default())[3];
    assert_eq!(shown(&arena), 255);
    history
        .apply(&mut arena, set(folder, picture::OPACITY, 0.5))
        .unwrap();
    assert_eq!(shown(&arena), 128);
    history
        .apply(&mut arena, set(folder, picture::VISIBLE, false))
        .unwrap();
    assert_eq!(shown(&arena), 0);
    // Out of the folders, then the outer folder goes with its layers.
    let out = set_folder(&arena, layer, None).unwrap();
    history.apply(&mut arena, out).unwrap();
    assert_eq!(folders_around(&arena, layer), Vec::<EntityId>::new());
    history.undo(&mut arena).unwrap();
    let edit = delete_folder(&arena, picture, folder);
    history.apply(&mut arena, edit).unwrap();
    assert!(arena.get_by_id(layer).is_err() && arena.get_by_id(inner).is_err());
    history.undo(&mut arena).unwrap();
    assert_eq!(
        folders_around(&arena, layer),
        vec![inner, folder],
        "undo brings it all back"
    );
}

#[test]
fn layers_are_added_duplicated_reordered_and_deleted() {
    let (mut arena, picture) = fresh();
    let first = layers(&arena, picture)[1].id;
    assert_eq!(new_layer_name(&arena, picture), "Layer 2");
    let (mut spawn, second) =
        add_raster_layer(&arena, picture, Some(first), "Layer 2".to_owned(), None).unwrap();
    spawn.apply(&mut arena).unwrap();
    // A layer added above the first lands between it and the top.
    let (mut middle, between) =
        add_raster_layer(&arena, picture, Some(first), "Between".to_owned(), None).unwrap();
    middle.apply(&mut arena).unwrap();
    let names = |arena: &Arena| {
        layers(arena, picture)
            .into_iter()
            .map(|layer| layer.name)
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&arena), ["Paper", "Layer 1", "Between", "Layer 2"]);
    let (mut copy, _) = duplicate(&arena, picture, second).unwrap();
    copy.apply(&mut arena).unwrap();
    assert_eq!(names(&arena)[4], "Layer 2 Copy");
    let mut down = reorder(&arena, picture, second, 1).unwrap();
    down.apply(&mut arena).unwrap();
    assert_eq!(
        names(&arena),
        ["Paper", "Layer 2", "Layer 1", "Between", "Layer 2 Copy"]
    );
    down.revert(&mut arena).unwrap();
    assert_eq!(names(&arena)[3], "Layer 2");
    assert!(
        reorder(&arena, picture, second, 3).is_none(),
        "already there"
    );
    assert_eq!(label(picture::VISIBLE, &false.into()), "Hide Layer");
    assert_eq!(set(second, picture::OPACITY, 0.5).label(), "Layer Opacity");
    let mut gone = delete(between);
    gone.apply(&mut arena).unwrap();
    assert_eq!(names(&arena).len(), 4);
    gone.revert(&mut arena).unwrap();
    assert_eq!(names(&arena)[2], "Between");
}

#[test]
fn merging_down_lays_the_layer_over_the_one_below() {
    let (mut arena, picture) = fresh();
    let base = layers(&arena, picture)[1].id;
    let (mut spawn, top) =
        add_raster_layer(&arena, picture, Some(base), "Top".to_owned(), None).unwrap();
    spawn.apply(&mut arena).unwrap();
    raster_mut(&mut arena, base).unwrap().bytes_mut().unwrap()[..4]
        .copy_from_slice(&[0, 0, 255, 255]);
    raster_mut(&mut arena, top).unwrap().bytes_mut().unwrap()[..8]
        .copy_from_slice(&[255, 0, 0, 255, 255, 0, 0, 128]);
    let (edit, into) = merge_down(&arena, picture, top).unwrap();
    assert_eq!(into, base);
    let mut history = UndoStack::new();
    history.apply(&mut arena, edit).unwrap();
    assert_eq!(layers(&arena, picture).len(), 2);
    let pixels = raster(&arena, base).unwrap().bytes().unwrap();
    assert_eq!(&pixels[..8], &[255, 0, 0, 255, 255, 0, 0, 128]);
    history.undo(&mut arena).unwrap();
    assert_eq!(layers(&arena, picture).len(), 3);
    assert_eq!(
        &raster(&arena, base).unwrap().bytes().unwrap()[..4],
        &[0, 0, 255, 255]
    );
    // The paper takes no merge.
    assert!(merge_down(&arena, picture, base).is_err());
}

#[test]
fn flattening_and_rewrites_keep_only_what_changed() {
    let (mut arena, picture) = fresh();
    let layer = layers(&arena, picture)[1].id;
    let edit = rewrite(&arena, layer, "Fill", |pixels, width, _| {
        let at = ((2 * width + 3) * 4) as usize;
        pixels[at..at + 4].copy_from_slice(&[1, 2, 3, 255]);
    })
    .unwrap()
    .unwrap();
    assert_eq!(
        (
            edit.patches()[0].x,
            edit.patches()[0].y,
            edit.patches()[0].width
        ),
        (3, 2, 1)
    );
    assert!(
        rewrite(&arena, layer, "Nothing", |_, _, _| {})
            .unwrap()
            .is_none()
    );
    let (mut flat, merged) = merge_visible(&arena, picture, true).unwrap();
    flat.apply(&mut arena).unwrap();
    let stack = layers(&arena, picture);
    assert_eq!(stack.len(), 1);
    assert_eq!(stack[0].id, merged);
    assert_eq!(
        &raster(&arena, merged).unwrap().bytes().unwrap()[..4],
        &[255, 255, 255, 255],
        "the paper is in the flattened layer"
    );
    flat.revert(&mut arena).unwrap();
    assert_eq!(layers(&arena, picture).len(), 2);
}
