use super::*;
use sue_core::ReversibleTransaction;
use sue_core::txn::SetProperty;

#[test]
fn a_picture_goes_out_as_psd_and_back_with_its_layers_and_folders() {
    let mut arena = Arena::new();
    let (mut edit, picture) = doc::create(&doc::NewPicture {
        name: "Page".to_owned(),
        width: 8,
        height: 6,
        ..doc::NewPicture::default()
    })
    .unwrap();
    edit.apply(&mut arena).unwrap();
    // An ink layer with a dot, multiplied, in a folder.
    let top = doc::layers(&arena, picture).last().map(|layer| layer.id);
    let mut pixels = vec![0_u8; 8 * 6 * 4];
    pixels[(2 * 8 + 3) * 4..][..4].copy_from_slice(&[10, 20, 30, 255]);
    let raster = RasterTile2D::from_bytes(8, 6, PixelFormat::Rgba8, pixels).unwrap();
    let (spawn, ink) =
        doc::add_layer_pixels(&arena, picture, top, "Ink".to_owned(), raster).unwrap();
    let mut edit = Edit::new("Ink")
        .then(spawn)
        .then(SetProperty::new(ink, picture::BLEND, "multiply"))
        .then(SetProperty::new(ink, picture::OPACITY, 0.5));
    edit.apply(&mut arena).unwrap();
    let (mut edit, _) = doc::new_folder(&arena, picture, Some(ink), true);
    edit.apply(&mut arena).unwrap();

    let psd = to_psd(&arena, picture).unwrap();
    let kinds: Vec<PsdKind> = psd.layers.iter().map(|layer| layer.kind).collect();
    assert!(kinds.contains(&PsdKind::FolderEnd));
    let dot = psd.layers.iter().find(|layer| layer.name == "Ink").unwrap();
    assert_eq!(
        (dot.left, dot.top, dot.width, dot.height),
        (3, 2, 1, 1),
        "cut to the dot"
    );
    assert_eq!(&dot.blend, b"mul ");
    assert_eq!(dot.opacity, 128);
    let bytes = sue_io::psd::encode_psd(&psd, false).unwrap();
    let back = sue_io::psd::decode_psd(&bytes).unwrap();

    // Into a fresh picture: the same layers, folder and style.
    let mut other = Arena::new();
    let (mut edit, fresh) = doc::create(&doc::NewPicture {
        name: "Fresh".to_owned(),
        width: 8,
        height: 6,
        ..doc::NewPicture::default()
    })
    .unwrap();
    edit.apply(&mut other).unwrap();
    let before = doc::layers(&other, fresh).len();
    let mut edit = import(&other, fresh, None, &back).unwrap();
    edit.apply(&mut other).unwrap();
    let after = doc::layers(&other, fresh);
    let ink = after.iter().find(|layer| layer.name == "Ink").unwrap();
    assert_eq!(ink.style.blend, BlendMode::Multiply);
    assert!((ink.style.opacity - 128.0 / 255.0).abs() < 1e-3);
    let folder = doc::folder_of(&other, ink.id).expect("in its folder");
    assert!(doc::is_folder(&other, folder));
    let pixels = doc::raster(&other, ink.id).unwrap().bytes().unwrap();
    assert_eq!(&pixels[(2 * 8 + 3) * 4..][..4], &[10, 20, 30, 255]);
    assert!(after.len() > before);
    edit.revert(&mut other).unwrap();
    assert_eq!(
        doc::layers(&other, fresh).len(),
        before,
        "undo takes them away"
    );
}

/// A fill and a gradient layer go out as they look; a correction,
/// which shows nothing of its own, is left out.
#[test]
fn fill_layers_go_out_as_they_look() {
    let mut arena = Arena::new();
    let (mut edit, picture) = doc::create(&doc::NewPicture {
        name: "Page".to_owned(),
        width: 8,
        height: 6,
        ..doc::NewPicture::default()
    })
    .unwrap();
    edit.apply(&mut arena).unwrap();
    let (mut edit, fill) = doc::new_fill_layer(
        &arena,
        picture,
        None,
        "Fill",
        sue_core::Color::srgb8(10, 200, 30),
    );
    edit.apply(&mut arena).unwrap();
    SetProperty::new(fill, picture::LOCKED, true)
        .apply(&mut arena)
        .unwrap();
    let (mut edit, _) = doc::new_correction(&arena, picture, None, "Invert", "invert");
    edit.apply(&mut arena).unwrap();
    let psd = to_psd(&arena, picture).unwrap();
    let names: Vec<&str> = psd.layers.iter().map(|layer| layer.name.as_str()).collect();
    assert!(!names.contains(&"Invert"), "{names:?}");
    let fill = psd
        .layers
        .iter()
        .find(|layer| layer.name == "Fill")
        .unwrap();
    assert_eq!((fill.width, fill.height), (8, 6), "locked, still drawn");
    assert!(
        fill.pixels
            .chunks(4)
            .all(|pixel| pixel == [10, 200, 30, 255])
    );
}

#[test]
fn blend_names_go_both_ways() {
    for mode in [
        BlendMode::Normal,
        BlendMode::ColorDodge,
        BlendMode::LinearLight,
        BlendMode::Luminosity,
    ] {
        assert_eq!(from_camel(&camel(mode)), mode);
    }
}
