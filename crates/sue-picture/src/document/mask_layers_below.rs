//! Mask layers: a layer in Mask mode masks the layers below it in its
//! folder by its alpha.

use sue_core::txn::{AddLayer, RemoveLayer};
use sue_core::{Document, EntityId, Layer, LayerContent, PixelFormat, RasterTile2D};
use sue_model::{BlendMode, picture};

use super::{Edit, MASKING, OPEN, size_of};

/// How much a mask raster shows at its pixel `(x, y)`, 0 to 1: 0 outside
/// it.
#[must_use]
pub fn cover(mask: &RasterTile2D, x: i64, y: i64) -> f32 {
    if x < 0 || y < 0 || x >= i64::from(mask.width()) || y >= i64::from(mask.height()) {
        return 0.0;
    }
    let index = y as usize * mask.width() as usize + x as usize;
    match mask.format() {
        PixelFormat::Gray8 => mask
            .bytes()
            .map_or(1.0, |bytes| f32::from(bytes[index]) / 255.0),
        PixelFormat::Rgba8 => mask
            .bytes()
            .map_or(1.0, |bytes| f32::from(bytes[index * 4 + 3]) / 255.0),
        PixelFormat::RgbaF32 => mask
            .f32_samples()
            .map_or(1.0, |samples| samples[index * 4 + 3].clamp(0.0, 1.0)),
    }
}

/// The edit that shows `layer` only where `show` (picture pixels, 0 to 1)
/// says: a new folder in its place holding it and a Mask layer above it.
/// The folder takes over the layer's mode, opacity and clipping.
///
/// # Errors
/// If `layer` is not in the picture or the picture has no size.
pub fn mask_layer_over(
    document: &Document,
    layer: EntityId,
    show: impl Fn(i64, i64) -> f32,
) -> Result<Edit, String> {
    let missing = || tr!("only-raster-layer-takes-mask");
    let mut inside = document.layer(layer).ok_or_else(missing)?.clone();
    let (parent, index) = document.position(layer).ok_or_else(missing)?;
    let [width, height] = size_of(document)?;
    let mut rgba = vec![255_u8; width as usize * height as usize * 4];
    for y in 0..height {
        for x in 0..width {
            let cover = show(i64::from(x), i64::from(y)).clamp(0.0, 1.0);
            let at = (y as usize * width as usize + x as usize) * 4 + 3;
            rgba[at] = (cover * 255.0).round() as u8;
        }
    }
    let tile = RasterTile2D::from_bytes(width, height, PixelFormat::Rgba8, rgba)
        .map_err(|error| error.to_string())?;
    let mut mask = Layer::new(tr!("mask"), LayerContent::Raster(tile));
    mask.properties.set(MASKING, true);
    let mut folder = Layer::new(inside.name.clone(), LayerContent::Folder(Vec::new()));
    folder.properties.set(OPEN, false);
    folder
        .properties
        .set(picture::BLEND, BlendMode::Normal.name());
    for key in [picture::BLEND, picture::OPACITY, picture::CLIP] {
        if let Some(value) = inside.properties.remove(key) {
            folder.properties.set(key, value);
        }
    }
    folder.content = LayerContent::Folder(vec![inside, mask]);
    Ok(Edit::new(tr!("new-layer-mask"))
        .then(RemoveLayer::new(layer))
        .then(AddLayer::new(parent, index, folder)))
}
