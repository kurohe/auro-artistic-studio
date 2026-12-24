//! Format handlers: every codec Sue has, behind the kernel's one
//! [`FormatRegistry`]. Importers turn bytes into entities of a well-known
//! class (`sue.image`, `sue.audio`, `sue.sheet`, `sue.model`, ...), and
//! exporters turn entities back into bytes, so any feature can open and
//! save any of these formats. Formats Sue cannot decode yet (video, PDF,
//! fonts, MIDI, layered and camera files) still open: the original bytes
//! ride along as [`Encoded`] and export unchanged.

use sue_core::{
    Arena, Bundle, ComponentKind, ComponentRegistry, Entity, EntityId, FormatError, FormatHandler,
    FormatInfo, FormatRegistry, PixelFormat, Properties, PropertyDef, StringBuffer, SueFile, Value,
};
use sue_model::{Encoded, Table, class};

use crate::picture_ops::{PictureOptions, transform_picture, write_picture};
use crate::{
    IngestRoute, JxlPipeline, NativeFormat, NativeJxlPipeline, PictureFormat, ProgressiveTarget,
    SampleDepth, decode_audio, decode_jpeg, decode_picture, decode_png, encode_jpeg, encode_png,
    encode_wav, meta, sniff_stream, write_sound,
};

pub(crate) fn native(head: &[u8]) -> Option<NativeFormat> {
    match sniff_stream(head) {
        IngestRoute::Native(format) => Some(format),
        _ => None,
    }
}

pub(crate) fn image_entity(name: &str, tile: sue_core::RasterTile2D, format: &str, bytes: usize) -> Entity {
    let (width, height) = (tile.width(), tile.height());
    Entity::new(name, tile)
        .with_class(class::IMAGE)
        .with_meta(meta::FORMAT, format)
        .with_meta(meta::BYTES, bytes.to_string())
        .with_meta(meta::WIDTH, width.to_string())
        .with_meta(meta::HEIGHT, height.to_string())
}

pub(crate) fn raster_of<'a>(
    arena: &'a Arena,
    ids: &[EntityId],
) -> Result<&'a sue_core::RasterTile2D, FormatError> {
    let id = ids
        .first()
        .ok_or_else(|| FormatError::new("nothing to export"))?;
    arena
        .get_by_id(*id)?
        .component(ComponentKind::RasterTile2D)
        .and_then(|component| component.as_raster())
        .ok_or_else(|| FormatError::new("only pictures export to this format"))
}

pub(crate) fn has_8bit_raster(entity: &Entity) -> bool {
    entity
        .component(ComponentKind::RasterTile2D)
        .and_then(|component| component.as_raster())
        .is_some_and(|tile| tile.format() != PixelFormat::RgbaF32)
}

include!(concat!(env!("OUT_DIR"), "/handlers.rs"));

#[cfg(test)]
#[path = "test_round_trips.rs"]
mod tests;
