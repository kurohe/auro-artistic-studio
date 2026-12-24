use super::*;
use crate::composite::{RenderOptions, render};
use crate::doc::{
    NewPicture, create, delete_layers, duplicate, layers, new_folder, rasterize, set,
};
use sue_core::{PixelFormat, UndoStack};
use sue_model::picture;

fn shown(arena: &Arena, picture: EntityId, width: u32) -> Vec<[u8; 4]> {
    render(arena, picture, [0, 0, width, 1], RenderOptions::default())
        .as_chunks::<4>()
        .0
        .to_vec()
}

fn start(width: u32) -> (Arena, EntityId, UndoStack<Arena>, EntityId) {
    let mut arena = Arena::new();
    let mut history = UndoStack::new();
    let (edit, picture) = create(&NewPicture {
        width,
        height: 1,
        paper: Some(Color::srgb8(255, 255, 255)),
        ..NewPicture::default()
    })
    .unwrap();
    history.apply(&mut arena, edit).unwrap();
    let first = layers(&arena, picture).last().unwrap().id;
    (arena, picture, history, first)
}

#[test]
fn a_fill_layer_stays_one_color_with_a_mode_and_rasterizes() {
    let (mut arena, picture, mut history, first) = start(2);
    let (edit, fill) = new_fill_layer(
        &arena,
        picture,
        Some(first),
        "Fill",
        Color::srgb8(0, 0, 255),
    );
    history.apply(&mut arena, edit).unwrap();
    assert_eq!(shown(&arena, picture, 2), [[0, 0, 255, 255]; 2]);
    history
        .apply(&mut arena, set(fill, picture::BLEND, "multiply"))
        .unwrap();
    history
        .apply(&mut arena, set(fill, FILL_COLOR, Color::srgb8(255, 128, 0)))
        .unwrap();
    assert_eq!(shown(&arena, picture, 2), [[255, 128, 0, 255]; 2]);
    let before = shown(&arena, picture, 2);
    let (edit, flat) = rasterize(&arena, picture, fill).unwrap();
    history.apply(&mut arena, edit).unwrap();
    assert_eq!(shown(&arena, picture, 2), before);
    assert_eq!(
        arena.get_by_id(flat).unwrap().property(picture::BLEND),
        Some(&Value::from("multiply")),
        "its mode stays a mode"
    );
    history.undo(&mut arena).unwrap();
    assert!(arena.get_by_id(fill).is_ok());
}

#[test]
fn an_image_material_is_placed_scaled_turned_and_tiled() {
    let (mut arena, picture, mut history, first) = start(8);
    // Two pixels: red then blue.
    let image = RasterTile2D::from_bytes(
        2,
        1,
        PixelFormat::Rgba8,
        [[255, 0, 0, 255], [0, 0, 255, 255]].concat(),
    )
    .unwrap();
    let place = Placement {
        at: [2.0, 0.5],
        scale: 1.0,
        angle: 0.0,
        tile: false,
    };
    let (edit, layer) =
        new_material_layer(&arena, picture, Some(first), "Pattern", image, place);
    history.apply(&mut arena, edit).unwrap();
    let row = shown(&arena, picture, 8);
    assert_eq!(row[1], [255, 0, 0, 255]);
    assert_eq!(row[2], [0, 0, 255, 255]);
    assert_eq!(row[5], [255, 255, 255, 255], "off the image, the paper");
    // Tiled, it repeats across.
    history
        .apply(&mut arena, set(layer, MATERIAL_TILE, true))
        .unwrap();
    let row = shown(&arena, picture, 8);
    assert_eq!(row[5], [255, 0, 0, 255]);
    assert_eq!(row[6], [0, 0, 255, 255]);
    // Twice as large, from its middle, smoothed between its pixels: a
    // quarter of the way from red to blue, then three quarters.
    history
        .apply(&mut arena, set(layer, MATERIAL_TILE, false))
        .unwrap();
    history
        .apply(&mut arena, set(layer, MATERIAL_SCALE, 2.0))
        .unwrap();
    let row = shown(&arena, picture, 8);
    assert_eq!(row[1], [191, 0, 64, 255]);
    assert_eq!(row[2], [64, 0, 191, 255]);
    // Half a turn: blue first.
    history
        .apply(&mut arena, set(layer, MATERIAL_SCALE, 1.0))
        .unwrap();
    history
        .apply(&mut arena, set(layer, MATERIAL_ANGLE, 180.0))
        .unwrap();
    let row = shown(&arena, picture, 8);
    assert_eq!(row[1], [0, 0, 255, 255]);
    assert_eq!(row[2], [255, 0, 0, 255]);
    // A copy has an image of its own; deleting takes the image along.
    let image_of = |arena: &Arena, layer| {
        arena
            .relations()
            .targets(layer, MATERIAL_IMAGE)
            .into_iter()
            .next()
    };
    let (edit, copy) = duplicate(&arena, picture, layer).unwrap();
    history.apply(&mut arena, edit).unwrap();
    let (own, theirs) = (image_of(&arena, layer), image_of(&arena, copy));
    assert!(theirs.is_some() && own != theirs);
    let edit = delete_layers(&arena, picture, &[copy]).unwrap();
    history.apply(&mut arena, edit).unwrap();
    assert!(
        arena.get_by_id(theirs.unwrap()).is_err(),
        "no image left over"
    );
    history.undo(&mut arena).unwrap();
    assert!(arena.get_by_id(theirs.unwrap()).is_ok());
    // In a folder, rasterized, it looks the same.
    let (edit, folder) = new_folder(&arena, picture, Some(layer), true);
    history.apply(&mut arena, edit).unwrap();
    let before = shown(&arena, picture, 8);
    let (edit, _) = rasterize(&arena, picture, layer).unwrap();
    history.apply(&mut arena, edit).unwrap();
    assert_eq!(shown(&arena, picture, 8), before);
    assert!(
        arena.get_by_id(own.unwrap()).is_err(),
        "its image went with it"
    );
    assert!(crate::doc::members(&arena, picture, folder).len() == 1);
}
