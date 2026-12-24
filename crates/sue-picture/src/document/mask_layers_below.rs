//! Mask layers: a layer in Mask mode masks the layers below it in its
//! folder by its alpha.

use sue_core::txn::{Relate, SetProperty, SpawnEntity, Unrelate};
use sue_core::{Arena, CHILD, Entity, EntityId, PixelFormat, RasterTile2D, Relation};
use sue_model::{BlendMode, class, picture};

use super::{Edit, MASKING, MEMBER, OPEN, folder_of, keys_above, size_of};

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
/// If `layer` is in no picture or the picture has no size.
pub fn mask_layer_over(
    arena: &Arena,
    layer: EntityId,
    show: impl Fn(i64, i64) -> f32,
) -> Result<Edit, String> {
    let entity = arena.get_by_id(layer).map_err(|error| error.to_string())?;
    let picture_id =
        picture::picture_of(arena, layer).ok_or(tr!("only-raster-layer-takes-mask"))?;
    let [width, height] = size_of(arena, picture_id)?;
    let mut rgba = vec![255_u8; (width * height * 4) as usize];
    for y in 0..height {
        for x in 0..width {
            let cover = show(i64::from(x), i64::from(y)).clamp(0.0, 1.0);
            rgba[((y * width + x) * 4 + 3) as usize] = (cover * 255.0).round() as u8;
        }
    }
    let tile = RasterTile2D::from_bytes(width, height, PixelFormat::Rgba8, rgba)
        .map_err(|error| error.to_string())?;
    let mask = Entity::new(tr!("mask"), tile)
        .with_class(class::LAYER)
        .with_property(MASKING, true);
    let mut folder = Entity::empty(entity.name().to_owned(), class::FOLDER)
        .with_property(OPEN, false)
        .with_property(picture::BLEND, BlendMode::Normal.name());
    let mut moved = Vec::new();
    for key in [picture::BLEND, picture::OPACITY, picture::CLIP] {
        if let Some(value) = entity.property(key) {
            folder = folder.with_property(key, value.clone());
            moved.push(key);
        }
    }
    let [mask_key, folder_key] =
        <[_; 2]>::try_from(keys_above(arena, picture_id, Some(layer), 2))
            .map_err(|_| tr!("only-raster-layer-takes-mask"))?;
    let (mask_id, folder_id) = (mask.id(), folder.id());
    let parent = folder_of(arena, layer);
    let mut spawn_folder = SpawnEntity::new(folder)
        .with_relation(Relation::new(picture_id, CHILD, folder_id).ordered(folder_key));
    if let Some(parent) = parent {
        spawn_folder = spawn_folder.with_relation(Relation::new(parent, MEMBER, folder_id));
    }
    let mut edit = Edit::new(tr!("new-layer-mask"))
        .then(
            SpawnEntity::new(mask)
                .with_relation(Relation::new(picture_id, CHILD, mask_id).ordered(mask_key)),
        )
        .then(spawn_folder);
    for key in moved {
        edit = edit.then(SetProperty::remove(layer, key));
    }
    if let Some(parent) = parent {
        edit = edit.then(Unrelate::new(parent, MEMBER, layer));
    }
    Ok(edit
        .then(Relate::new(Relation::new(folder_id, MEMBER, layer)))
        .then(Relate::new(Relation::new(folder_id, MEMBER, mask_id))))
}
