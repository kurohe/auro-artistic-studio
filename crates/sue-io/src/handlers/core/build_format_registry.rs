//! Format handlers behind the kernel's one [`FormatRegistry`]. Importers
//! turn bytes into a [`Bundle`] of layers, and exporters write a layer of a
//! [`Document`] back into bytes.

use sue_core::{
    Bundle, ComponentRegistry, Document, EntityId, FormatError, FormatHandler, FormatInfo,
    FormatRegistry, Layer, LayerContent, PixelFormat, Properties, PropertyDef, RasterTile2D,
};

use crate::picture_ops::{PictureOptions, transform_picture, write_picture};
use crate::{
    IngestRoute, JxlPipeline, NativeFormat, NativeJxlPipeline, PictureFormat, ProgressiveTarget, decode_jpeg,
    decode_picture, decode_png, encode_jpeg, encode_png, sniff_stream,
};

pub(crate) fn native(head: &[u8]) -> Option<NativeFormat> {
    match sniff_stream(head) {
        IngestRoute::Native(format) => Some(format),
        _ => None,
    }
}

/// An opened picture: one raster layer named after its file.
pub(crate) fn picture_bundle(name: &str, tile: RasterTile2D) -> Bundle {
    Bundle {
        layers: vec![Layer::new(name, LayerContent::Raster(tile))],
    }
}

/// The pixels of a raster layer.
pub(crate) fn pixels(layer: &Layer) -> Option<&RasterTile2D> {
    match &layer.content {
        LayerContent::Raster(tile) => Some(tile),
        _ => None,
    }
}

pub(crate) fn raster_of<'a>(
    document: &'a Document,
    ids: &[EntityId],
) -> Result<&'a RasterTile2D, FormatError> {
    let id = ids
        .first()
        .ok_or_else(|| FormatError::new("nothing to export"))?;
    document
        .layer(*id)
        .and_then(pixels)
        .ok_or_else(|| FormatError::new("only pictures export to this format"))
}

pub(crate) fn has_8bit_raster(layer: &Layer) -> bool {
    pixels(layer).is_some_and(|tile| tile.format() != PixelFormat::RgbaF32)
}

include!(concat!(env!("OUT_DIR"), "/handlers.rs"));

#[cfg(test)]
#[path = "test_round_trips.rs"]
mod tests;
