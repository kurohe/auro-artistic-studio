//! Lifting a layer's pixels for a drag and putting them back, shared by
//! the transform and pose tools.

use sue_core::{Document, EntityId, RasterTile2D};

use crate::doc;

/// A copy of `layer`'s pixels, taken before a drag changes them.
#[allow(dead_code)]
pub(crate) fn lift(arena: &Document, layer: EntityId) -> Option<Vec<u8>> {
    doc::raster(arena, layer)
        .and_then(|raster| raster.bytes())
        .map(<[u8]>::to_vec)
}

/// Puts lifted pixels back, when the layer is still their size.
pub(crate) fn put_down(arena: &mut Document, layer: EntityId, before: &[u8]) {
    if let Some(into) = doc::raster_mut(arena, layer).and_then(RasterTile2D::bytes_mut)
        && into.len() == before.len()
    {
        into.copy_from_slice(before);
    }
}
