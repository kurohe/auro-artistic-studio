//! Folders in the compositor: Through and every other mode, folder masks,
//! nested folders, corrections inside a folder, mask formats and links,
//! and layer color passed down, each against pixels worked out by hand.

use super::gather::{Layer, gather};
use super::rows::{RowSource, pixel, pixel_plain};
use super::{RenderOptions, render};
use crate::doc::{self, NewPicture};
use sue_core::txn::ReplaceComponent;
use sue_core::{Arena, Color, EntityId, PixelFormat, RasterTile2D, UndoStack};
use sue_model::picture;

/// A picture `width` by 1 with no paper and no layer, and an undo stack.
fn blank(width: u32, paper: Option<Color>) -> (Arena, EntityId, UndoStack<Arena>) {
    let mut arena = Arena::new();
    let mut history = UndoStack::new();
    let (edit, picture) = doc::create(&NewPicture {
        width,
        height: 1,
        paper,
        ..NewPicture::default()
    })
    .unwrap();
    history.apply(&mut arena, edit).unwrap();
    // The one layer a new picture has goes: each test makes its own.
    let first = doc::layers(&arena, picture)
        .into_iter()
        .find(|info| info.kind == picture::LayerKind::Raster)
        .unwrap()
        .id;
    history
        .apply(
            &mut arena,
            doc::Edit::new("Delete").then(doc::delete(first)),
        )
        .unwrap();
    (arena, picture, history)
}

/// A raster layer on top of the picture, in no folder, holding `pixels`
/// (straight RGBA, one a column).
fn layer(
    arena: &mut Arena,
    history: &mut UndoStack<Arena>,
    picture: EntityId,
    pixels: &[[u8; 4]],
) -> EntityId {
    let raster =
        RasterTile2D::from_bytes(pixels.len() as u32, 1, PixelFormat::Rgba8, pixels.concat())
            .unwrap();
    let (spawn, id) =
        doc::add_layer_pixels(arena, picture, None, format!("L{}", pixels.len()), raster).unwrap();
    history
        .apply(arena, doc::Edit::new("Add").then(spawn))
        .unwrap();
    id
}

/// A folder right above `member`, holding it.
fn folder_around(
    arena: &mut Arena,
    history: &mut UndoStack<Arena>,
    picture: EntityId,
    member: EntityId,
) -> EntityId {
    let (edit, folder) = doc::new_folder(arena, picture, Some(member), true);
    history.apply(arena, edit).unwrap();
    folder
}

fn set(
    arena: &mut Arena,
    history: &mut UndoStack<Arena>,
    id: EntityId,
    key: &str,
    value: impl Into<sue_core::Value>,
) {
    history.apply(arena, doc::set(id, key, value)).unwrap();
}

fn shown(arena: &Arena, picture: EntityId, width: u32) -> Vec<[u8; 4]> {
    render(arena, picture, [0, 0, width, 1], RenderOptions::default())
        .as_chunks::<4>()
        .0
        .to_vec()
}

fn byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[test]
fn a_folder_is_through_until_it_takes_a_mode_of_its_own() {
    let (mut arena, picture, mut history) = blank(1, None);
    layer(&mut arena, &mut history, picture, &[[255, 0, 0, 255]]);
    let blue = layer(&mut arena, &mut history, picture, &[[0, 0, 255, 255]]);
    set(&mut arena, &mut history, blue, picture::BLEND, "multiply");
    let folder = folder_around(&mut arena, &mut history, picture, blue);
    set(&mut arena, &mut history, folder, picture::OPACITY, 0.5);
    assert_eq!(
        doc::folder_blend(&arena, folder),
        sue_model::BlendMode::Through
    );
    // Through: blue multiplies the red under the folder (black), at half:
    // half red.
    assert_eq!(shown(&arena, picture, 1), [[128, 0, 0, 255]]);
    // Normal: blue multiplies nothing inside the folder, so the folder is
    // plain blue, laid on at half: purple.
    set(&mut arena, &mut history, folder, picture::BLEND, "normal");
    assert_eq!(shown(&arena, picture, 1), [[128, 0, 128, 255]]);
    // The folder's own mode: Screen of blue over red is magenta.
    set(&mut arena, &mut history, folder, picture::OPACITY, 1.0);
    set(&mut arena, &mut history, folder, picture::BLEND, "screen");
    assert_eq!(shown(&arena, picture, 1), [[255, 0, 255, 255]]);
    // Hidden, nothing of it shows; undo brings each step back.
    set(&mut arena, &mut history, folder, picture::VISIBLE, false);
    assert_eq!(shown(&arena, picture, 1), [[255, 0, 0, 255]]);
    for _ in 0..4 {
        history.undo(&mut arena).unwrap();
    }
    assert_eq!(shown(&arena, picture, 1), [[128, 0, 0, 255]]);
}

#[test]
fn a_correction_in_a_folder_corrects_only_the_folder() {
    let gray = Some(Color::srgb8(200, 200, 200));
    let (mut arena, picture, mut history) = blank(2, gray);
    let ink = layer(
        &mut arena,
        &mut history,
        picture,
        &[[0, 0, 0, 255], [0, 0, 0, 0]],
    );
    let (edit, invert) = doc::new_correction(&arena, picture, Some(ink), "Invert", "invert");
    history.apply(&mut arena, edit).unwrap();
    let (edit, folder) = doc::new_folder(&arena, picture, Some(invert), true);
    history.apply(&mut arena, edit).unwrap();
    let into = doc::set_folder(&arena, ink, Some(folder)).unwrap();
    history.apply(&mut arena, into).unwrap();
    assert_eq!(doc::members(&arena, picture, folder), vec![ink, invert]);
    // Through: the correction turns the black ink white and the paper
    // under the clear pixel from 200 to 55.
    assert_eq!(
        shown(&arena, picture, 2),
        [[255, 255, 255, 255], [55, 55, 55, 255]]
    );
    // Normal: it sees only the folder's ink; the paper stays.
    set(&mut arena, &mut history, folder, picture::BLEND, "normal");
    assert_eq!(
        shown(&arena, picture, 2),
        [[255, 255, 255, 255], [200, 200, 200, 255]]
    );
}

#[test]
fn a_layer_clipped_to_a_folder_clips_to_all_of_it() {
    let (mut arena, picture, mut history) = blank(3, None);
    let left = layer(
        &mut arena,
        &mut history,
        picture,
        &[[0, 0, 0, 255], [0, 0, 0, 0], [0, 0, 0, 0]],
    );
    let folder = folder_around(&mut arena, &mut history, picture, left);
    set(&mut arena, &mut history, folder, picture::BLEND, "normal");
    let (spawn, middle) = doc::add_layer_pixels(
        &arena,
        picture,
        Some(left),
        "Middle".to_owned(),
        RasterTile2D::from_bytes(
            3,
            1,
            PixelFormat::Rgba8,
            [[0, 0, 0, 0], [0, 0, 0, 255], [0, 0, 0, 0]].concat(),
        )
        .unwrap(),
    )
    .unwrap();
    history
        .apply(&mut arena, doc::Edit::new("Add").then(spawn))
        .unwrap();
    if doc::folder_of(&arena, middle) != Some(folder) {
        let into = doc::set_folder(&arena, middle, Some(folder)).unwrap();
        history.apply(&mut arena, into).unwrap();
    }
    let red = layer(&mut arena, &mut history, picture, &[[255, 0, 0, 255]; 3]);
    set(&mut arena, &mut history, red, picture::CLIP, true);
    assert_eq!(
        shown(&arena, picture, 3),
        [[255, 0, 0, 255], [255, 0, 0, 255], [0, 0, 0, 0]]
    );
}

#[test]
fn a_folders_layer_color_and_sub_color_reach_its_layers() {
    let (mut arena, picture, mut history) = blank(3, None);
    let ink = layer(
        &mut arena,
        &mut history,
        picture,
        &[[0, 0, 0, 255], [255, 255, 255, 255], [128, 128, 128, 255]],
    );
    let folder = folder_around(&mut arena, &mut history, picture, ink);
    set(
        &mut arena,
        &mut history,
        folder,
        crate::effects::COLOR,
        true,
    );
    set(
        &mut arena,
        &mut history,
        folder,
        crate::effects::COLOR_VALUE,
        Color::srgb8(0, 0, 255),
    );
    // Without a sub color everything is the layer color.
    assert_eq!(shown(&arena, picture, 3), [[0, 0, 255, 255]; 3]);
    // With one, the light parts take it and the dark the layer color.
    set(
        &mut arena,
        &mut history,
        folder,
        crate::effects::COLOR_SUB,
        Color::srgb8(255, 255, 0),
    );
    let mid = 128.0 / 255.0;
    assert_eq!(
        shown(&arena, picture, 3),
        [
            [0, 0, 255, 255],
            [255, 255, 0, 255],
            [byte(mid), byte(mid), byte(1.0 - mid), 255]
        ]
    );
    // A layer's own layer color wins over its folder's.
    set(&mut arena, &mut history, ink, crate::effects::COLOR, true);
    set(
        &mut arena,
        &mut history,
        ink,
        crate::effects::COLOR_VALUE,
        Color::srgb8(255, 0, 0),
    );
    assert_eq!(shown(&arena, picture, 3), [[255, 0, 0, 255]; 3]);
}
