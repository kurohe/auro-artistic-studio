//! Photoshop documents in and out of a picture with their layers kept:
//! Export as `.psd` / `.psb` and File, Import, Image as Separate Layers.

use sue_core::txn::AddLayer;
use sue_core::{
    Document, EntityId, Layer, LayerContent, PixelFormat, RasterTile2D, ReversibleTransaction,
};
use sue_io::psd::{Psd, PsdKind, PsdLayer, PsdMask, blend_key, blend_name};
use sue_model::BlendMode;
use sue_model::picture::{self, LayerKind, LayerStyle};

use crate::composite::{RenderOptions, flatten};
use crate::doc::{self, Edit};

/// `document` as a Photoshop document: every layer and folder as it stacks
/// (drafts left out, masks laid into each layer's alpha, paper as a
/// filled layer), each cut to where it has pixels.
#[must_use]
pub fn to_psd(document: &Document) -> Option<Psd> {
    let [width, height] = picture::size(document)?;
    let options = RenderOptions {
        paper: true,
        drafts: false,
    };
    let merged = flatten(document, options)?.bytes()?.to_vec();
    let stack = doc::layers(document);
    let mut layers = Vec::new();
    emit(document, &stack, None, [width, height], &mut layers);
    Some(Psd {
        width,
        height,
        layers,
        merged,
    })
}

/// The records of the layers whose folder is `parent`, bottom first.
fn emit(
    document: &Document,
    stack: &[doc::LayerInfo],
    parent: Option<EntityId>,
    size: [u32; 2],
    out: &mut Vec<PsdLayer>,
) {
    for info in stack.iter().filter(|info| info.parent == parent) {
        if info.style.draft {
            continue;
        }
        if doc::is_folder(document, info.id) {
            out.push(PsdLayer::folder("</Layer group>", PsdKind::FolderEnd));
            emit(document, stack, Some(info.id), size, out);
            let mut folder = PsdLayer::folder(
                &info.name,
                PsdKind::FolderOpen {
                    open: doc::is_open(document, info.id),
                },
            );
            folder.opacity = unit_byte(info.style.opacity);
            folder.visible = info.style.visible;
            out.push(folder);
            continue;
        }
        let Some(mut layer) = pixels_of(document, info, size) else {
            continue;
        };
        layer.opacity = unit_byte(info.style.opacity);
        layer.visible = info.style.visible;
        layer.clip = info.style.clip;
        layer.blend = blend_key(&camel(info.style.blend));
        out.push(layer);
    }
}

/// Lays the Mask layers that mask `info` (those above it, or above a
/// folder around it, in the same folder) into the alpha of its pixels,
/// whose top left sits at picture pixel `at`.
fn masked(document: &Document, info: &doc::LayerInfo, pixels: &mut [u8], width: u32, at: [i64; 2]) {
    let stack = doc::layers(document);
    let mut chain = vec![info.id];
    chain.extend(doc::folders_around(document, info.id));
    for node in chain {
        let Some(index) = stack.iter().position(|other| other.id == node) else {
            continue;
        };
        let parent = doc::folder_of(document, node);
        for other in &stack[index + 1..] {
            if other.parent != parent
                || !doc::is_masking(document, other.id)
                || !other.style.visible
            {
                continue;
            }
            let Some(mask) = doc::raster(document, other.id) else {
                continue;
            };
            let place = other.style.offset;
            for (index, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let x = at[0] + (index % width as usize) as i64 - place[0];
                let y = at[1] + (index / width as usize) as i64 - place[1];
                let shown = doc::cover(mask, x, y);
                pixel[3] = (f32::from(pixel[3]) * shown).round() as u8;
            }
        }
    }
}

/// What `layer` of `document`, a layer of no pixels of its own (a fill,
/// a gradient, an image material), shows by itself as pixels, and where
/// their top left corner sits; its opacity, mode and mask are left to
/// the caller. `None` for one that shows nothing (a correction) or
/// cannot be drawn. Shared by the `.psd` and `.clip` exports.
#[must_use]
pub fn shown_alone(document: &Document, layer: EntityId) -> Option<(RasterTile2D, [i64; 2])> {
    let mut alone = document.clone();
    // Rasterize refuses a locked layer; its look does not depend on it.
    alone
        .layer_mut(layer)?
        .properties
        .set(picture::LOCKED, false);
    let (mut edit, id) = doc::rasterize_any(&alone, layer).ok()?;
    edit.apply(&mut alone).ok()?;
    let drawn = alone.layer(id)?;
    let at = [picture::X, picture::Y].map(|key| {
        drawn
            .properties
            .get(key)
            .and_then(sue_core::Value::as_i64)
            .unwrap_or(0)
    });
    Some((doc::raster(&alone, id)?.clone(), at))
}

/// [`shown_alone`] as straight RGBA8 bytes, their width and height.
fn drawn(document: &Document, layer: EntityId) -> Option<(Vec<u8>, u32, u32, [i64; 2])> {
    let (raster, at) = shown_alone(document, layer)?;
    if raster.format() != PixelFormat::Rgba8 {
        return None;
    }
    Some((
        raster.bytes()?.to_vec(),
        raster.width(),
        raster.height(),
        at,
    ))
}

/// A layer's pixels, cut to where it is not clear.
fn pixels_of(document: &Document, info: &doc::LayerInfo, size: [u32; 2]) -> Option<PsdLayer> {
    if doc::is_masking(document, info.id) {
        return None;
    }
    let entry = document.layer(info.id)?;
    let (mut pixels, width, height, [x, y]) = match info.kind {
        LayerKind::Raster => {
            let raster = doc::raster(document, info.id)?;
            if raster.format() != PixelFormat::Rgba8 {
                return None;
            }
            let mut pixels = raster.bytes()?.to_vec();
            masked(
                document,
                info,
                &mut pixels,
                raster.width(),
                info.style.offset,
            );
            (pixels, raster.width(), raster.height(), info.style.offset)
        }
        LayerKind::Paper => {
            let rgb = picture::paper_color(entry)
                .to_space(sue_core::ColorSpace::Srgb)
                .rgb;
            let [r, g, b] = rgb.map(unit_byte);
            let pixels = [r, g, b, 255].repeat((size[0] * size[1]) as usize);
            (pixels, size[0], size[1], [0, 0])
        }
        // A fill, a gradient or an image material: as it looks. A
        // correction shows nothing of its own and is left out.
        LayerKind::Other => {
            let (mut pixels, width, height, at) = drawn(document, info.id)?;
            masked(document, info, &mut pixels, width, at);
            (pixels, width, height, at)
        }
    };
    // Cut to the pixels that show.
    let (mut x0, mut y0, mut x1, mut y1) = (width, height, 0, 0);
    for row in 0..height {
        for column in 0..width {
            if pixels[((row * width + column) * 4 + 3) as usize] > 0 {
                x0 = x0.min(column);
                y0 = y0.min(row);
                x1 = x1.max(column + 1);
                y1 = y1.max(row + 1);
            }
        }
    }
    if x1 <= x0 || y1 <= y0 {
        return Some(PsdLayer::pixels(&info.name, 0, 0, 0, 0, Vec::new()));
    }
    if [x0, y0, x1, y1] != [0, 0, width, height] {
        let mut cut = Vec::with_capacity(((x1 - x0) * (y1 - y0) * 4) as usize);
        for row in y0..y1 {
            let start = ((row * width + x0) * 4) as usize;
            cut.extend_from_slice(&pixels[start..start + ((x1 - x0) * 4) as usize]);
        }
        pixels = cut;
    }
    Some(PsdLayer::pixels(
        &info.name,
        (x + i64::from(x0)) as i32,
        (y + i64::from(y0)) as i32,
        x1 - x0,
        y1 - y0,
        pixels,
    ))
}

/// The edit that adds the layers and folders of `psd` to `document` right
/// above `below` (or on top), each layer the picture's size with its
/// pixels where the Photoshop document put them.
///
/// # Errors
/// If a layer cannot be made or the picture has no size.
pub fn import(document: &Document, below: Option<EntityId>, psd: &Psd) -> Result<Edit, String> {
    // A picture being made in the same edit takes the document's size.
    let [width, height] = picture::size(document).unwrap_or([psd.width, psd.height]);
    if width == 0 || height == 0 {
        return Err(tr!("the-picture-has-no-size"));
    }
    let mut records = psd.layers.clone();
    if records.is_empty() {
        // A document with only its merged picture.
        records.push(PsdLayer::pixels(
            "Background",
            0,
            0,
            psd.width,
            psd.height,
            psd.merged.clone(),
        ));
    }
    // The folders open while walking up: their members so far.
    let mut open: Vec<Vec<Layer>> = vec![Vec::new()];
    for record in &records {
        match record.kind {
            PsdKind::FolderEnd => open.push(Vec::new()),
            PsdKind::FolderOpen { open: shown } => {
                let mut members = if open.len() > 1 {
                    open.pop().unwrap_or_default()
                } else {
                    Vec::new()
                };
                let mut folder = Layer::new(record.name.clone(), LayerContent::Folder(Vec::new()));
                let properties = &mut folder.properties;
                properties.set(doc::OPEN, shown);
                properties.set(picture::OPACITY, f64::from(record.opacity) / 255.0);
                properties.set(picture::VISIBLE, record.visible);
                if let Some(mask) = &record.mask {
                    // A Through folder would pass the masked group outside it.
                    properties.set(picture::BLEND, BlendMode::Normal.name());
                    members.push(mask_layer(mask, [width, height])?);
                }
                folder.content = LayerContent::Folder(members);
                if let Some(list) = open.last_mut() {
                    list.push(folder);
                }
            }
            PsdKind::Pixels => {
                let mut pixels = vec![0_u8; (width * height * 4) as usize];
                for row in 0..record.height {
                    let ty = i64::from(record.top) + i64::from(row);
                    if ty < 0 || ty >= i64::from(height) {
                        continue;
                    }
                    for column in 0..record.width {
                        let tx = i64::from(record.left) + i64::from(column);
                        if tx < 0 || tx >= i64::from(width) {
                            continue;
                        }
                        let from = ((row * record.width + column) * 4) as usize;
                        let to = ((ty as u32 * width + tx as u32) * 4) as usize;
                        pixels[to..to + 4].copy_from_slice(&record.pixels[from..from + 4]);
                    }
                }
                let raster = RasterTile2D::from_bytes(width, height, PixelFormat::Rgba8, pixels)
                    .map_err(|error| error.to_string())?;
                let name = if record.name.is_empty() {
                    "Layer"
                } else {
                    &record.name
                };
                let blend = from_camel(blend_name(record.blend));
                let mut layer = Layer::new(name, LayerContent::Raster(raster));
                let style = LayerStyle::default();
                if record.opacity != 255 {
                    layer
                        .properties
                        .set(picture::OPACITY, f64::from(record.opacity) / 255.0);
                }
                if record.visible != style.visible {
                    layer.properties.set(picture::VISIBLE, record.visible);
                }
                if record.clip {
                    layer.properties.set(picture::CLIP, true);
                }
                if blend != BlendMode::Normal {
                    layer.properties.set(picture::BLEND, blend.name());
                }
                if let Some(mask) = &record.mask {
                    // The layer and its Mask layer go in a folder of their
                    // own, which takes over how they meet what is below.
                    let mut folder =
                        Layer::new(layer.name.clone(), LayerContent::Folder(Vec::new()));
                    folder.properties.set(doc::OPEN, false);
                    folder
                        .properties
                        .set(picture::BLEND, BlendMode::Normal.name());
                    for key in [picture::BLEND, picture::OPACITY, picture::CLIP] {
                        if let Some(value) = layer.properties.remove(key) {
                            folder.properties.set(key, value);
                        }
                    }
                    folder.content =
                        LayerContent::Folder(vec![layer, mask_layer(mask, [width, height])?]);
                    layer = folder;
                }
                if let Some(list) = open.last_mut() {
                    list.push(layer);
                }
            }
        }
    }
    let (parent, index) = below
        .and_then(|below| document.position(below))
        .map_or((None, document.layers.len()), |(parent, index)| {
            (parent, index + 1)
        });
    let mut edit = Edit::new(tr!("import-layers"));
    for (offset, layer) in open.into_iter().flatten().enumerate() {
        edit = edit.then(AddLayer::new(parent, index + offset, layer));
    }
    Ok(edit)
}

/// A PSD layer mask as a Mask layer over the canvas, hidden when the mask
/// is switched off.
fn mask_layer(mask: &PsdMask, [width, height]: [u32; 2]) -> Result<Layer, String> {
    let mut rgba = vec![255_u8; (width * height * 4) as usize];
    for y in 0..height {
        for x in 0..width {
            let (mx, my) = (
                i64::from(x) - i64::from(mask.left),
                i64::from(y) - i64::from(mask.top),
            );
            let inside =
                mx >= 0 && my >= 0 && mx < i64::from(mask.width) && my < i64::from(mask.height);
            rgba[((y * width + x) * 4 + 3) as usize] = if inside {
                mask.pixels[(my * i64::from(mask.width) + mx) as usize]
            } else {
                mask.outside
            };
        }
    }
    let raster = RasterTile2D::from_bytes(width, height, PixelFormat::Rgba8, rgba)
        .map_err(|error| error.to_string())?;
    let mut layer = Layer::new(tr!("mask"), LayerContent::Raster(raster));
    layer.properties.set(doc::MASKING, true);
    if !mask.enabled {
        layer.properties.set(picture::VISIBLE, false);
    }
    Ok(layer)
}

/// 0 to 1 as 0 to 255.
fn unit_byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// A blend mode as `ColorDodge` (Photoshop keys are looked up this way).
fn camel(mode: BlendMode) -> String {
    mode.name()
        .split('-')
        .map(|part| {
            let mut chars = part.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_ascii_uppercase().to_string() + chars.as_str()
            })
        })
        .collect()
}

/// `ColorDodge` as a blend mode (`Normal` for names Sue has no mode for).
fn from_camel(name: &str) -> BlendMode {
    let mut kebab = String::new();
    for (index, c) in name.chars().enumerate() {
        if c.is_ascii_uppercase() && index > 0 {
            kebab.push('-');
        }
        kebab.push(c.to_ascii_lowercase());
    }
    BlendMode::from_name_or_normal(&kebab)
}

#[cfg(test)]
#[path = "exchange_photoshop_documents_check_behavior.rs"]
mod tests;
