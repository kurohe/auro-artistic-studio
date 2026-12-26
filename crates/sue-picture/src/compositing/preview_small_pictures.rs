//! Small pictures: the whole picture, or one layer, over the
//! checkerboard, and the signature that says when they are out of date.

use std::hash::{Hash, Hasher};

use sue_core::{Document, EntityId, LayerContent};
use sue_model::picture::{self, LayerKind, LayerStyle};

use super::RenderOptions;
use super::gather::{Layer, Source, gather};
use super::rows::{checker, pixel, rows};

/// A number that changes whenever `layer`, in the folder `parent`, may
/// look different. Of a folder, its own settings and not its members.
pub(super) fn layer_stamp(layer: &sue_core::Layer, parent: EntityId) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    parent.hash(&mut hasher);
    format!("{:?}", layer.properties).hash(&mut hasher);
    std::mem::discriminant(&layer.content).hash(&mut hasher);
    match &layer.content {
        // Every write gives the tiles it touches a revision never used
        // before, so the pixels need not be read.
        LayerContent::Raster(raster) => {
            (raster.width(), raster.height(), raster.format()).hash(&mut hasher);
            raster.tile_revisions().hash(&mut hasher);
        }
        LayerContent::Vector(lines) => format!("{lines:?}").hash(&mut hasher),
        LayerContent::Text(text) => text.as_str().hash(&mut hasher),
        LayerContent::Paper | LayerContent::Folder(_) => {}
    }
    if let Some(mask) = &layer.mask {
        mask.tile_revisions().hash(&mut hasher);
    }
    hasher.finish()
}

fn stamp_layers(layers: &[sue_core::Layer], parent: EntityId, out: &mut Vec<(EntityId, u64)>) {
    for layer in layers {
        if let LayerContent::Folder(inside) = &layer.content {
            stamp_layers(inside, layer.id, out);
        }
        out.push((layer.id, layer_stamp(layer, parent)));
    }
}

/// A stamp of the picture's settings (under [`EntityId::NIL`]) and of each
/// layer, in stacking order: when this changes, the picture may look
/// different.
#[must_use]
pub fn signature(document: &Document) -> Vec<(EntityId, u64)> {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    format!("{:?}", document.properties).hash(&mut hasher);
    let mut seen = vec![(EntityId::NIL, hasher.finish())];
    stamp_layers(&document.layers, EntityId::NIL, &mut seen);
    seen
}

/// The whole picture at most `max` pixels a side (sampled, not filtered),
/// over the checkerboard: opaque RGBA8 pixels and their size.
#[must_use]
pub fn preview(document: &Document, max: [u32; 2]) -> Option<(Vec<u8>, [u32; 2])> {
    let size = picture::size(document)?;
    let scale = (max[0] as f32 / size[0] as f32)
        .min(max[1] as f32 / size[1] as f32)
        .min(1.0);
    let out = [
        ((size[0] as f32 * scale).round() as u32).max(1),
        ((size[1] as f32 * scale).round() as u32).max(1),
    ];
    let layers = gather(document, RenderOptions::default());
    let mut pixels = vec![0_u8; out[0] as usize * out[1] as usize * 4];
    rows(
        &mut pixels,
        out[0] as usize * 4,
        0,
        (out[0] * out[1]) as usize,
        |ty, row| {
            for (tx, slot) in (0..out[0]).zip(row.as_chunks_mut::<4>().0) {
                let x = (((tx as f32 + 0.5) / scale) as u32).min(size[0] - 1);
                let y = (((ty as f32 + 0.5) / scale) as u32).min(size[1] - 1);
                let color = pixel(&layers, x, y);
                let under = checker(tx, ty);
                for (channel, value) in slot.iter_mut().zip(color) {
                    let shown = value * color[3] + under * (1.0 - color[3]);
                    *channel = (shown.clamp(0.0, 1.0) * 255.0).round() as u8;
                }
                slot[3] = 255;
            }
        },
    );
    Some((pixels, out))
}

/// A small preview of one layer, `max` pixels at most a side, over the
/// checkerboard: RGBA8 pixels and their size.
#[must_use]
pub fn thumbnail(
    document: &Document,
    layer: EntityId,
    max: [u32; 2],
) -> Option<(Vec<u8>, [u32; 2])> {
    let layer = document.layer(layer)?;
    let picture_size = picture::size(document);
    let (source, size) = match LayerKind::of(layer) {
        LayerKind::Raster => {
            let LayerContent::Raster(raster) = &layer.content else {
                return None;
            };
            let size = picture_size.unwrap_or([raster.width(), raster.height()]);
            (
                Source::Raster {
                    raster,
                    offset: LayerStyle::of(layer).offset,
                },
                size,
            )
        }
        LayerKind::Paper => (
            Source::Paper(
                picture::paper_color(layer)
                    .to_space(sue_core::ColorSpace::Srgb)
                    .rgb,
            ),
            picture_size.unwrap_or([4, 3]),
        ),
        LayerKind::Other => return None,
    };
    let layer = Layer::new(source, LayerStyle::default());
    let scale = (max[0] as f32 / size[0].max(1) as f32).min(max[1] as f32 / size[1].max(1) as f32);
    let out = [
        ((size[0] as f32 * scale).round() as u32).max(1),
        ((size[1] as f32 * scale).round() as u32).max(1),
    ];
    let mut pixels = Vec::with_capacity(out[0] as usize * out[1] as usize * 4);
    for ty in 0..out[1] {
        for tx in 0..out[0] {
            let x = ((tx as f32 + 0.5) / scale) as u32;
            let y = ((ty as f32 + 0.5) / scale) as u32;
            let color = layer.sample(x.min(size[0] - 1), y.min(size[1] - 1));
            let under = if ((tx / 4) + (ty / 4)).is_multiple_of(2) {
                1.0
            } else {
                0.8
            };
            for value in &color[..3] {
                let shown = value * color[3] + under * (1.0 - color[3]);
                pixels.push((shown.clamp(0.0, 1.0) * 255.0).round() as u8);
            }
            pixels.push(255);
        }
    }
    Some((pixels, out))
}
