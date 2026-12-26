//! Selection layers: the Selection mode of a layer.
//!
//! A layer set to Selection works as a mask does inside its folder, but it
//! takes ("absorbs") what it covers: every raster layer below it in its
//! folder gives up the part the selection layer's alpha covers, and those
//! parts, laid one over another, become the selection layer's own pixels.
//! Being an ordinary raster from then on, they can be moved, mesh
//! transformed, liquified or painted with any tool.
//!
//! What was taken is kept on the selection layer, untouched
//! ([`Layer::absorbed`](sue_core::Layer)): one piece per layer taken from,
//! and one holding the selection layer's own shape.
//! Leaving Selection mode or deleting the layer ([`release`]) gives every
//! layer back what it gave and the selection layer back its shape. Merge
//! Down keeps the edited pixels instead: the layers below stay cut.
//!
//! The cut is exact: a pixel of alpha `a` under cover `m` keeps
//! `a - round(a * m)` and gives `round(a * m)`, so the two add back to `a`.

use sue_core::txn::{RasterEdit, RasterPatch, SetAbsorbed, SetProperty};
use sue_core::{Absorbed, Document, EntityId, PixelFormat, RasterTile2D, Value};
use sue_model::picture::{self, LayerKind};

use super::{
    Edit, HIDDEN_GROUP, folder_insert, folder_of, folders_around, is_folder, is_hidden_group,
    is_masking, layers, raster,
};

/// The Selection mode of a layer (`Bool`).
pub const SELECTING: &str = "layer.selecting";

/// `true` if `layer` is in Selection mode.
#[must_use]
pub fn is_selecting(document: &Document, layer: EntityId) -> bool {
    document
        .layer(layer)
        .and_then(|layer| layer.properties.get(SELECTING))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// The pieces kept for `layer`.
#[must_use]
pub fn absorbed_of(document: &Document, layer: EntityId) -> &[Absorbed] {
    document
        .layer(layer)
        .map_or(&[][..], |layer| layer.absorbed.as_slice())
}

/// The layers selection layer `layer` took pixels from.
#[must_use]
pub fn taken_from(document: &Document, layer: EntityId) -> Vec<EntityId> {
    absorbed_of(document, layer)
        .iter()
        .map(|piece| piece.from)
        // The piece holding its own shape is not one taken.
        .filter(|from| *from != layer)
        .collect()
}

/// The raster layers below `layer` in its folder (nested folders' layers
/// included), nearest first.
fn below_in_folder(document: &Document, layer: EntityId) -> Vec<Source> {
    let stack = layers(document);
    let Some(index) = stack.iter().position(|info| info.id == layer) else {
        return Vec::new();
    };
    let folder = folders_around(document, layer).first().copied();
    let mut out = Vec::new();
    for info in stack[..index].iter().rev() {
        if let Some(folder) = folder
            && !folders_around(document, info.id).contains(&folder)
        {
            break;
        }
        if info.kind != LayerKind::Raster
            || is_folder(document, info.id)
            || info.locked
            || is_masking(document, info.id)
            || is_selecting(document, info.id)
        {
            continue;
        }
        out.push(Source {
            id: info.id,
            offset: info.style.offset,
        });
    }
    out
}

/// A layer to take from and where it sits.
struct Source {
    id: EntityId,
    offset: [i64; 2],
}

fn piece(
    from: EntityId,
    [x, y]: [u32; 2],
    [width, height]: [u32; 2],
    pixels: Vec<u8>,
) -> Result<Absorbed, String> {
    Ok(Absorbed {
        from,
        x,
        y,
        pixels: RasterTile2D::from_bytes(width, height, PixelFormat::Rgba8, pixels)
            .map_err(|error| error.to_string())?,
    })
}

/// The edit that puts `layer` in Selection mode: the layers below it in
/// its folder give up what its alpha covers, which becomes its pixels.
///
/// # Errors
/// If `layer` is not an `Rgba8` raster layer.
pub fn absorb(document: &Document, layer: EntityId) -> Result<Edit, String> {
    absorb_from(document, layer, None)
}

/// [`absorb`], taking only from the layers of `only` (a folder in it stands
/// for what it holds). `None` takes from every layer below.
fn absorb_from(document: &Document, layer: EntityId, only: Option<&[EntityId]>) -> Result<Edit, String> {
    let shape = raster(document, layer)
        .filter(|tile| tile.format() == PixelFormat::Rgba8)
        .ok_or(tr!("only-rgba-layers-merge"))?;
    let shape_bytes = shape.bytes().ok_or(tr!("only-rgba-layers-merge"))?.to_vec();
    let (sw, sh) = (shape.width(), shape.height());
    let entry = document.layer(layer).ok_or(tr!("layer-not-picture"))?;
    let at = picture::LayerStyle::of(entry).offset;

    let mut edit = Edit::new(tr!("set-as-selection-layer"));
    // The shape, to give back.
    let mut pieces = vec![piece(layer, [0, 0], [sw, sh], shape_bytes.clone())?];

    // What each layer gives, in the selection layer's pixels, nearest first.
    let mut taken: Vec<Vec<u8>> = Vec::new();
    for source in below_in_folder(document, layer) {
        if let Some(only) = only
            && !only.contains(&source.id)
            && !folders_around(document, source.id)
                .iter()
                .any(|folder| only.contains(folder))
        {
            continue;
        }
        let Some(tile) = raster(document, source.id).filter(|t| t.format() == PixelFormat::Rgba8)
        else {
            continue;
        };
        let (lw, lh) = (i64::from(tile.width()), i64::from(tile.height()));
        // The selection layer's rectangle in the source's pixels.
        let shift = [at[0] - source.offset[0], at[1] - source.offset[1]];
        let x0 = shift[0].max(0);
        let y0 = shift[1].max(0);
        let x1 = (shift[0] + i64::from(sw)).min(lw);
        let y1 = (shift[1] + i64::from(sh)).min(lh);
        if x0 >= x1 || y0 >= y1 {
            continue;
        }
        let (w, h) = ((x1 - x0) as u32, (y1 - y0) as u32);
        let before = RasterPatch::read(tile, x0 as u32, y0 as u32, w, h)
            .ok_or(tr!("only-rgba-layers-merge"))?;
        let mut after = before.clone();
        let mut cut = vec![0u8; before.len()];
        let mut gave = vec![0u8; (sw * sh * 4) as usize];
        let mut any = false;
        for y in 0..h as i64 {
            for x in 0..w as i64 {
                let (sx, sy) = (x0 + x - shift[0], y0 + y - shift[1]);
                let cover = u32::from(shape_bytes[((sy * i64::from(sw) + sx) * 4 + 3) as usize]);
                let here = ((y * i64::from(w) + x) * 4) as usize;
                let alpha = u32::from(before[here + 3]);
                let give = ((alpha * cover + 127) / 255) as u8;
                if give == 0 {
                    continue;
                }
                any = true;
                after[here + 3] = before[here + 3] - give;
                cut[here..here + 3].copy_from_slice(&before[here..here + 3]);
                cut[here + 3] = give;
                let there = ((sy * i64::from(sw) + sx) * 4) as usize;
                gave[there..there + 3].copy_from_slice(&before[here..here + 3]);
                gave[there + 3] = give;
            }
        }
        if !any {
            continue;
        }
        let (x0, y0) = (x0 as u32, y0 as u32);
        pieces.push(piece(source.id, [x0, y0], [w, h], cut)?);
        edit = edit.then(RasterEdit::new(
            source.id,
            tr!("selection-absorbed"),
            vec![RasterPatch {
                x: x0,
                y: y0,
                width: w,
                height: h,
                before,
                after,
            }],
        ));
        taken.push(gave);
    }

    // The pieces laid one over another, farthest first.
    let mut content = vec![0u8; (sw * sh * 4) as usize];
    for gave in taken.iter().rev() {
        for (dst, src) in content
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(gave.as_chunks::<4>().0)
        {
            over(dst, src);
        }
    }
    if sw > 0 && sh > 0 {
        edit = edit.then(RasterEdit::new(
            layer,
            tr!("set-as-selection-layer"),
            vec![RasterPatch {
                x: 0,
                y: 0,
                width: sw,
                height: sh,
                before: shape_bytes,
                after: content,
            }],
        ));
    }
    Ok(edit
        .then(SetAbsorbed::new(layer, pieces))
        .then(SetProperty::new(layer, SELECTING, true)))
}

/// The edit behind Confirm selection, one undo step: `layer`, drawn with
/// the Figure or a brush tool, goes into Selection mode, takes only from the
/// selected layers below it ([`absorb`]), and
/// the selected layers (`picked`) of its folder are grouped with it in a
/// folder the Layer palette does not list ([`HIDDEN_GROUP`]). With no other
/// layer selected, or when `layer` is already inside such a folder,
/// nothing is grouped.
///
/// # Errors
/// If `layer` is not an `Rgba8` raster layer.
pub fn confirm_selection(
    document: &Document,
    layer: EntityId,
    picked: &[EntityId],
) -> Result<Edit, String> {
    let around = folders_around(document, layer);
    let only: Vec<EntityId> = picked
        .iter()
        .copied()
        .filter(|id| !around.contains(id))
        .collect();
    let taking = absorb_from(document, layer, Some(&only))?;
    let mut edit = Edit::new(tr!("confirm-selection"));
    let inside = folder_of(document, layer).is_some_and(|folder| is_hidden_group(document, folder));
    if !inside {
        let parent = folder_of(document, layer);
        let ids: Vec<EntityId> = layers(document)
            .iter()
            .map(|info| info.id)
            .filter(|id| *id == layer || picked.contains(id))
            .filter(|id| folder_of(document, *id) == parent)
            .collect();
        if ids.len() > 1
            && let Some((group, folder)) = folder_insert(document, &ids)
        {
            edit = edit
                .then(group)
                .then(SetProperty::new(folder, HIDDEN_GROUP, true));
        }
    }
    Ok(edit.then(taking))
}

/// `src` laid over `dst`, straight (not premultiplied) 8-bit RGBA.
fn over(dst: &mut [u8], src: &[u8]) {
    let sa = f32::from(src[3]) / 255.0;
    if sa <= 0.0 {
        return;
    }
    let da = f32::from(dst[3]) / 255.0;
    let out = sa + da * (1.0 - sa);
    for c in 0..3 {
        let s = f32::from(src[c]) * sa;
        let d = f32::from(dst[c]) * da * (1.0 - sa);
        dst[c] = ((s + d) / out).round().clamp(0.0, 255.0) as u8;
    }
    dst[3] = (out * 255.0).round().clamp(0.0, 255.0) as u8;
}

/// The edit that takes `layer` out of Selection mode: every layer gets back
/// what it gave, `layer` gets back its shape, and the kept pieces go.
/// Also what deleting a selection layer does first. `None` when `layer`
/// is not a selection layer.
#[must_use]
pub fn release(document: &Document, layer: EntityId) -> Option<Edit> {
    if !is_selecting(document, layer) {
        return None;
    }
    let mut edit = Edit::new(tr!("unset-selection-layer"));
    for piece in absorbed_of(document, layer) {
        if let Some(patch) = give_back(document, layer, piece) {
            edit = edit.then(RasterEdit::new(
                piece.from,
                tr!("unset-selection-layer"),
                vec![patch],
            ));
        }
    }
    Some(
        edit.then(SetAbsorbed::new(layer, Vec::new()))
            .then(SetProperty::new(layer, SELECTING, false)),
    )
}

/// The patch that gives `kept` back where it came from: the shape is
/// written over the selection layer as it was; a taken piece's alpha is
/// added back to what its layer kept.
fn give_back(document: &Document, layer: EntityId, kept: &Absorbed) -> Option<RasterPatch> {
    let (from, x, y) = (kept.from, kept.x, kept.y);
    let tile = raster(document, from).filter(|t| t.format() == PixelFormat::Rgba8)?;
    let piece = kept.pixels.bytes()?;
    let (w, h) = (kept.pixels.width(), kept.pixels.height());
    let before = RasterPatch::read(tile, x, y, w, h)?;
    if before.len() != piece.len() {
        return None;
    }
    let after = if from == layer {
        piece.to_vec()
    } else {
        let mut after = before.clone();
        for (now, back) in after
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(piece.as_chunks::<4>().0)
        {
            if back[3] == 0 {
                continue;
            }
            if now[3] == 0 {
                now[..3].copy_from_slice(&back[..3]);
            }
            now[3] = now[3].saturating_add(back[3]);
        }
        after
    };
    (after != before).then_some(RasterPatch {
        x,
        y,
        width: w,
        height: h,
        before,
        after,
    })
}
