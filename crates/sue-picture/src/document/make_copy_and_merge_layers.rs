//! Making, copying, merging and removing layers: raster, vector, paper,
//! text and correction layers, and reference layers.

use sue_core::txn::{AddLayer, RasterEdit, RasterPatch, RemoveLayer};
use sue_core::{
    Color, Document, EntityId, Layer, LayerContent, PixelFormat, RasterTile2D, Value,
};
use sue_model::picture::{self, LayerKind, LayerStyle};

use super::{Edit, bytes, is_folder, landing, layers, raster, size_of, unit};
use crate::composite::{RenderOptions, render};

// ----- Text layers -------------------------------------------------------------------

/// The class of a text layer.
pub const TEXT: &str = "sue.paint.text";

// ----- Correction layers -------------------------------------------------------------

/// The class of a correction layer: it changes the picture below it.
pub const CORRECTION: &str = "sue.paint.correction";

/// A correction layer's correction (`Text`, `Filter::to_text`).
pub const CORRECTION_FILTER: &str = "correction.filter";

/// The content of a layer that is drawn live and holds no pixels.
///
/// # Errors
/// If a tile cannot be made.
pub(super) fn no_pixels() -> Result<RasterTile2D, String> {
    RasterTile2D::blank(1, 1, PixelFormat::Rgba8).map_err(|error| error.to_string())
}

/// The edit that puts a correction layer named `name` doing `text` right
/// above `layer` (or on top), and its id.
///
/// # Errors
/// If the layer cannot be made.
pub fn new_correction(
    document: &Document,
    layer: Option<EntityId>,
    name: &str,
    text: &str,
) -> Result<(Edit, EntityId), String> {
    let mut correction = Layer::new(name, LayerContent::Raster(no_pixels()?));
    correction.properties.set(picture::KIND, CORRECTION);
    correction.properties.set(CORRECTION_FILTER, text);
    let id = correction.id;
    let edit = Edit::new(tr!("new", name = name)).then(landed(document, layer, correction));
    Ok((edit, id))
}

/// The step that adds `layer` where a new layer goes with `current` picked
/// (see [`landing`]). Every maker of a new layer adds it through this.
#[must_use]
pub fn landed(document: &Document, current: Option<EntityId>, layer: Layer) -> AddLayer {
    let (parent, index) = landing(document, current);
    AddLayer::new(parent, index, layer)
}

/// A new raster layer right above `below` (or at the top), clear or filled
/// with `fill` (straight RGBA).
///
/// # Errors
/// If the picture has no size.
pub fn add_raster_layer(
    document: &Document,
    below: Option<EntityId>,
    name: String,
    fill: Option<[u8; 4]>,
) -> Result<(AddLayer, EntityId), String> {
    let (parent, index) = landing(document, below);
    add_raster_layer_at(document, parent, index, name, fill)
}

/// A new raster layer at `index` in the folder `parent`, clear or filled
/// with `fill` (straight RGBA).
///
/// # Errors
/// If the picture has no size.
pub fn add_raster_layer_at(
    document: &Document,
    parent: Option<EntityId>,
    index: usize,
    name: String,
    fill: Option<[u8; 4]>,
) -> Result<(AddLayer, EntityId), String> {
    let [width, height] = size_of(document)?;
    let raster = match fill {
        Some(rgba) => RasterTile2D::from_bytes(
            width,
            height,
            PixelFormat::Rgba8,
            rgba.repeat(width as usize * height as usize),
        ),
        None => RasterTile2D::blank(width, height, PixelFormat::Rgba8),
    }
    .map_err(|error| error.to_string())?;
    let layer = Layer::new(name, LayerContent::Raster(raster));
    let id = layer.id;
    Ok((AddLayer::new(parent, index, layer), id))
}

/// A new raster layer named `name` right above `below` (or at the top),
/// holding `raster` (the picture's size).
///
/// # Errors
/// If `raster` is not the picture's size.
pub fn add_layer_pixels(
    document: &Document,
    below: Option<EntityId>,
    name: String,
    raster: RasterTile2D,
) -> Result<(AddLayer, EntityId), String> {
    let (mut steps, ids) = add_layers_pixels(document, below, vec![(name, raster)])?;
    steps
        .pop()
        .zip(ids.first().copied())
        .ok_or_else(|| tr!("layer-not-picture"))
}

/// New raster layers right above `below` (or at the top), in the order
/// given (the first lowest), each named and holding its raster (the
/// picture's size); their steps, to apply in order, and ids.
///
/// # Errors
/// If a raster is not the picture's size.
pub fn add_layers_pixels(
    document: &Document,
    below: Option<EntityId>,
    layers_in: Vec<(String, RasterTile2D)>,
) -> Result<(Vec<AddLayer>, Vec<EntityId>), String> {
    let [width, height] = size_of(document)?;
    let (parent, index) = landing(document, below);
    let (mut steps, mut ids) = (Vec::new(), Vec::new());
    for (offset, (name, raster)) in layers_in.into_iter().enumerate() {
        if raster.width() != width || raster.height() != height {
            return Err(tr!("layer-not-pictures-size"));
        }
        let layer = Layer::new(name, LayerContent::Raster(raster));
        ids.push(layer.id);
        steps.push(AddLayer::new(parent, index + offset, layer));
    }
    Ok((steps, ids))
}

/// A layer whose pixels are a mask for the layers below it in its folder
/// (the Mask mode of a layer, `Bool`): where it is clear they show
/// nothing, where it is opaque they show fully, and between, by its
/// opacity. The layer itself is not drawn.
pub const MASKING: &str = "layer.masking";

/// `true` if `layer` is a mask for the layers below it.
#[must_use]
pub fn is_masking(document: &Document, layer: EntityId) -> bool {
    document
        .layer(layer)
        .and_then(|layer| layer.properties.get(MASKING))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// A layer the fill and auto select can refer to (Set as Reference Layer,
/// `Bool`).
pub const REFERENCE: &str = "layer.reference";

/// `true` if `layer` is a reference layer.
#[must_use]
pub fn is_reference(document: &Document, layer: EntityId) -> bool {
    document
        .layer(layer)
        .and_then(|layer| layer.properties.get(REFERENCE))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// The edit that merges the picked `ids` of `picture` (Merge Selected
/// Layers): what they show together, effects, masks, modes and folders
/// baked, in the lowest picked raster layer, or with a folder picked in a
/// new layer in the topmost one's place (see [`super::merge_picked`]).
/// Hidden layers are left out. Returns the merged layer.
///
/// # Errors
/// If fewer than two layers and no folder are picked, or one is locked.
pub fn merge_layers(document: &Document, ids: &[EntityId]) -> Result<(Edit, EntityId), String> {
    super::merge_picked(document, ids)
}

/// A paper layer under every other layer.
#[must_use]
pub fn add_paper(color: Color) -> (AddLayer, EntityId) {
    let mut paper = Layer::new(tr!("paper-2"), LayerContent::Paper);
    paper.properties.set(picture::COLOR, color);
    let id = paper.id;
    (AddLayer::new(None, 0, paper), id)
}

/// A copy of `layer` right above it, under a new id, in the folder it is
/// in and with a copy of its mask; a folder's copy holds copies of all it
/// holds (see [`super::duplicate_layers`]).
///
/// # Errors
/// If the layer is gone.
pub fn duplicate(document: &Document, layer: EntityId) -> Result<(Edit, EntityId), String> {
    let (edit, copies) = super::duplicate_layers(document, &[layer])?;
    let id = copies.first().copied().ok_or(tr!("layer-not-picture"))?;
    Ok((edit, id))
}

/// Removes a layer (undo brings it back in its place).
#[must_use]
pub fn delete(layer: EntityId) -> RemoveLayer {
    RemoveLayer::new(layer)
}

/// Merges `layer` into the raster layer below it, with its blend mode and
/// opacity, and removes it. Returns the edit and the layer merged into.
///
/// # Errors
/// If there is no raster layer right below, or either is not 8-bit RGBA.
pub fn merge_down(
    document: &Document,
    layer: EntityId,
) -> Result<(Edit, EntityId), String> {
    let stack = layers(document);
    let index = stack
        .iter()
        .position(|info| info.id == layer)
        .ok_or(tr!("layer-not-picture"))?;
    // Under a folder is what lies under all it holds.
    let block = super::with_members(document, &[layer]);
    let lowest = stack
        .iter()
        .position(|info| block.first() == Some(&info.id))
        .unwrap_or(index);
    let below = lowest
        .checked_sub(1)
        .and_then(|at| stack.get(at))
        .filter(|info| info.kind == LayerKind::Raster && !is_folder(document, info.id))
        .ok_or(tr!("there-no-raster-layer-below-merge"))?;
    if below.locked {
        return Err(tr!("is-locked", name = below.name));
    }
    if !super::picked::merges_plainly(document, layer) {
        // A folder, or a layer with a mask or effects: baked.
        let edit = super::picked::merge_down_baked(document, layer, below.id)?;
        return Ok((edit, below.id));
    }
    let upper = raster(document, layer).ok_or(tr!("only-raster-layers-merge"))?;
    let lower = raster(document, below.id).ok_or(tr!("only-raster-layers-merge"))?;
    if upper.format() != PixelFormat::Rgba8 || lower.format() != PixelFormat::Rgba8 {
        return Err(tr!("only-rgba-layers-merge"));
    }
    let style = stack[index].style;
    let mut edit = Edit::new(tr!("merge", name = stack[index].name));
    if style.visible
        && let Some(patch) = merged_patch(upper, style, lower, below.style.offset)
    {
        edit = edit.then(RasterEdit::new(below.id, tr!("merge-2"), vec![patch]));
    }
    Ok((edit.then(RemoveLayer::new(layer)), below.id))
}

/// Lays selection layer `layer` onto `target`, one it took from, wherever
/// the two stand in the stack, and removes it. What it took stays taken.
///
/// # Errors
/// If `target` is locked, or either is not an 8-bit RGBA raster.
pub fn merge_into(document: &Document, layer: EntityId, target: EntityId) -> Result<Edit, String> {
    let upper = raster(document, layer).ok_or(tr!("only-raster-layers-merge"))?;
    let lower = raster(document, target).ok_or(tr!("only-raster-layers-merge"))?;
    if upper.format() != PixelFormat::Rgba8 || lower.format() != PixelFormat::Rgba8 {
        return Err(tr!("only-rgba-layers-merge"));
    }
    let missing = || tr!("layer-not-picture");
    let above = document.layer(layer).ok_or_else(missing)?;
    let below = document.layer(target).ok_or_else(missing)?;
    let style = LayerStyle::of(above);
    let under = LayerStyle::of(below);
    if picture::is_locked(below) {
        return Err(tr!("is-locked", name = below.name));
    }
    let mut edit = Edit::new(tr!("merge-2"));
    if style.visible
        && let Some(patch) = merged_patch(upper, style, lower, under.offset)
    {
        edit = edit.then(RasterEdit::new(target, tr!("merge-2"), vec![patch]));
    }
    Ok(edit.then(RemoveLayer::new(layer)))
}

/// Transfer To Lower Layer: `layer`'s pixels are laid onto the raster
/// layer below it, as Merge Down does, and `layer` stays, emptied. Answers
/// the edit and the layer below.
///
/// # Errors
/// As [`merge_down`].
pub fn transfer_down(
    document: &Document,
    layer: EntityId,
) -> Result<(Edit, EntityId), String> {
    let stack = layers(document);
    let index = stack
        .iter()
        .position(|info| info.id == layer)
        .ok_or(tr!("layer-not-picture"))?;
    let below = index
        .checked_sub(1)
        .and_then(|at| stack.get(at))
        .filter(|info| info.kind == LayerKind::Raster)
        .ok_or(tr!("there-no-raster-layer-below-merge"))?;
    if below.locked || stack[index].locked {
        return Err(tr!("is-locked", name = below.name));
    }
    let upper = raster(document, layer).ok_or(tr!("only-raster-layers-merge"))?;
    let lower = raster(document, below.id).ok_or(tr!("only-raster-layers-merge"))?;
    if upper.format() != PixelFormat::Rgba8 || lower.format() != PixelFormat::Rgba8 {
        return Err(tr!("only-rgba-layers-merge"));
    }
    let style = stack[index].style;
    let mut edit = Edit::new(tr!("transfer-to-lower-layer"));
    if let Some(patch) = merged_patch(upper, style, lower, below.style.offset) {
        edit = edit.then(RasterEdit::new(below.id, tr!("merge-2"), vec![patch]));
    }
    // The upper layer, emptied.
    let (width, height) = (upper.width(), upper.height());
    if let Some(before) = RasterPatch::read(upper, 0, 0, width, height)
        && before.iter().skip(3).step_by(4).any(|alpha| *alpha != 0)
    {
        let patch = RasterPatch {
            x: 0,
            y: 0,
            width,
            height,
            after: vec![0; before.len()],
            before,
        };
        edit = edit.then(RasterEdit::new(layer, tr!("clear"), vec![patch]));
    }
    Ok((edit, below.id))
}

/// The lower layer's pixels with the upper one laid over them, as a patch
/// covering the upper layer's pixels.
fn merged_patch(
    upper: &RasterTile2D,
    style: LayerStyle,
    lower: &RasterTile2D,
    lower_offset: [i64; 2],
) -> Option<RasterPatch> {
    let ub = upper.bytes()?;
    // Where the upper layer's pixels land in the lower layer.
    let shift = [
        style.offset[0] - lower_offset[0],
        style.offset[1] - lower_offset[1],
    ];
    let mut bounds: Option<[u32; 4]> = None;
    for y in 0..upper.height() {
        for x in 0..upper.width() {
            if ub[((y * upper.width() + x) * 4 + 3) as usize] == 0 {
                continue;
            }
            let (lx, ly) = (i64::from(x) + shift[0], i64::from(y) + shift[1]);
            if lx < 0 || ly < 0 || lx >= i64::from(lower.width()) || ly >= i64::from(lower.height())
            {
                continue;
            }
            let (lx, ly) = (lx as u32, ly as u32);
            bounds = Some(match bounds {
                Some([a, b, c, d]) => [a.min(lx), b.min(ly), c.max(lx + 1), d.max(ly + 1)],
                None => [lx, ly, lx + 1, ly + 1],
            });
        }
    }
    let [x0, y0, x1, y1] = bounds?;
    let (width, height) = (x1 - x0, y1 - y0);
    let before = RasterPatch::read(lower, x0, y0, width, height)?;
    let mut after = before.clone();
    for y in 0..height {
        for x in 0..width {
            let (lx, ly) = (i64::from(x0 + x), i64::from(y0 + y));
            let (ux, uy) = (lx - shift[0], ly - shift[1]);
            if ux < 0 || uy < 0 || ux >= i64::from(upper.width()) || uy >= i64::from(upper.height())
            {
                continue;
            }
            let at = ((uy as u32 * upper.width() + ux as u32) * 4) as usize;
            let mut source = unit(&ub[at..at + 4]);
            source[3] *= style.opacity;
            let here = ((y * width + x) * 4) as usize;
            let out = style.blend.composite(unit(&after[here..here + 4]), source);
            after[here..here + 4].copy_from_slice(&bytes(out));
        }
    }
    Some(RasterPatch {
        x: x0,
        y: y0,
        width,
        height,
        before,
        after,
    })
}

/// Composites the visible layers into a new raster layer on top (`flatten`
/// false), or replaces every layer with that one layer (`flatten` true).
///
/// # Errors
/// If the picture has no size.
pub fn merge_visible(document: &Document, flatten: bool) -> Result<(Edit, EntityId), String> {
    let [width, height] = size_of(document)?;
    let pixels = render(document, [0, 0, width, height], RenderOptions::default());
    let raster = RasterTile2D::from_bytes(width, height, PixelFormat::Rgba8, pixels)
        .map_err(|error| error.to_string())?;
    let name = if flatten {
        tr!("layer-number", number = 1)
    } else {
        tr!("merged")
    };
    let layer = Layer::new(name, LayerContent::Raster(raster));
    let id = layer.id;
    let mut edit = Edit::new(if flatten {
        tr!("flatten-image")
    } else {
        tr!("merge-visible-to-new-layer")
    });
    let mut index = document.layers.len();
    if flatten {
        for old in &document.layers {
            edit = edit.then(RemoveLayer::new(old.id));
        }
        index = 0;
    }
    Ok((edit.then(AddLayer::new(None, index, layer)), id))
}
