//! Layered pictures and the undoable edits Sue Paint makes to them.
//!
//! A picture is a [`Document`]: folders own their layers, and each layer
//! owns its pixels. Each function here builds an edit by layer id, and the
//! studio applies it through the undo history.

#[path = "resize_and_rotate_pictures.rs"]
mod convert;
#[path = "nest_layers_in_folders.rs"]
mod folders;
#[path = "keep_live_layers.rs"]
mod kinds;
#[path = "make_copy_and_merge_layers.rs"]
mod layers;
#[path = "mask_layers_below.rs"]
mod masks;
#[path = "order_layers_in_stack.rs"]
mod order;
#[path = "color_code_layers.rs"]
mod palette;
#[path = "edit_picked_layers_together.rs"]
mod picked;
#[path = "use_layers_as_selections.rs"]
mod selecting;
#[cfg(test)]
#[path = "picked_layer_edits_check_undo_and_redo.rs"]
mod picked_tests;
pub use convert::{
    fitted, flip_canvas, rasterize, resample, resize_canvas, resize_rgba, rotate_canvas, };
pub use folders::{
    HIDDEN_GROUP, OPEN, delete_folder, folder_blend, folder_of, folders_around,
    is_folder, is_hidden_group, is_open, members, new_folder, set_folder,
};
pub use kinds::{
    FILL_COLOR, FILL_LAYER, MATERIAL_ANGLE, MATERIAL_LAYER, MATERIAL_SCALE, MATERIAL_TILE, MATERIAL_X, MATERIAL_Y, Placement, material_image, new_fill_layer, new_material_layer,
};
pub use layers::{
    CORRECTION, CORRECTION_FILTER, MASKING, REFERENCE, TEXT, add_layer_pixels, add_layers_pixels,
    add_paper, add_raster_layer, add_raster_layer_at, delete,
    duplicate, is_masking, is_reference, landed, merge_down, merge_into, merge_layers, merge_visible,
    new_correction, transfer_down,
};
pub use selecting::{
    SELECTING, absorb, absorbed_of, confirm_selection, is_selecting,
    release, taken_from,
};
pub use masks::{cover, mask_layer_over};
pub use order::{landing, move_block, reorder};
pub use palette::{
    PALETTE_COLOR, PALETTE_COLORS, named_palette_color, palette_color, set_palette_color,
};
pub use picked::{
    delete_layers, duplicate_layers, folder_insert, merge_picked, move_layers, outermost,
    rasterize_any, rasterizes, set_layers, with_members,
};

use sue_core::txn::{Batch, RasterEdit, RasterPatch, SetProperty};
use sue_core::{
    Color, Document, EntityId, Layer, LayerContent, PixelFormat, RasterTile2D, Value,
};
use sue_model::picture::{self, LayerKind, LayerStyle};

/// An edit of a picture: several steps undone as one.
pub type Edit = Batch<Document>;

/// The largest side of a new picture, in pixels.
pub const MAX_SIDE: u32 = 20_000;

/// What a new picture looks like.
#[derive(Clone, Debug, PartialEq)]
pub struct NewPicture {
    /// Its name.
    pub name: String,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Print resolution in pixels per inch.
    pub dpi: f64,
    /// The paper color, or `None` for a clear background.
    pub paper: Option<Color>,
    /// It records its timelapse from the start.
    pub timelapse: bool,
}

impl Default for NewPicture {
    fn default() -> Self {
        Self {
            name: tr!("illustration"),
            width: 1600,
            height: 1200,
            dpi: 72.0,
            paper: None,
            timelapse: false,
        }
    }
}

/// A new picture with one empty layer, over a paper if asked.
///
/// # Errors
/// If the size is zero or larger than [`MAX_SIDE`].
pub fn create(spec: &NewPicture) -> Result<Document, String> {
    if spec.width == 0 || spec.height == 0 || spec.width > MAX_SIDE || spec.height > MAX_SIDE {
        return Err(tr!(
            "picture-must-1-pixels-side-not",
            width = spec.width,
            height = spec.height,
            MAX_SIDE = MAX_SIDE
        ));
    }
    let mut document = Document::default();
    let properties = &mut document.properties;
    properties.set(picture::NAME, spec.name.clone());
    properties.set(picture::WIDTH, i64::from(spec.width));
    properties.set(picture::HEIGHT, i64::from(spec.height));
    properties.set(picture::DPI, spec.dpi);
    properties.set(crate::timelapse::RECORD, spec.timelapse);
    if let Some(color) = spec.paper {
        let mut paper = Layer::new(tr!("paper-2"), LayerContent::Paper);
        paper.properties.set(picture::COLOR, color);
        document.layers.push(paper);
    }
    let raster = RasterTile2D::blank(spec.width, spec.height, PixelFormat::Rgba8)
        .map_err(|error| error.to_string())?;
    document.layers.push(Layer::new(
        tr!("layer-number", number = 1),
        LayerContent::Raster(raster),
    ));
    Ok(document)
}

/// One layer as the panels show it.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerInfo {
    /// The layer's id.
    pub id: EntityId,
    /// The folder it is in.
    pub parent: Option<EntityId>,
    /// Its name.
    pub name: String,
    /// What it is.
    pub kind: LayerKind,
    /// How it is laid over the layers below.
    pub style: LayerStyle,
    /// Locked against edits.
    pub locked: bool,
    /// Painting keeps its alpha.
    pub alpha_locked: bool,
}

/// Every layer of `document`, bottom first. A folder's own row comes right
/// after the layers in it.
#[must_use]
pub fn layers(document: &Document) -> Vec<LayerInfo> {
    let mut out = Vec::new();
    collect(&document.layers, None, &mut out);
    out
}

fn collect(layers: &[Layer], parent: Option<EntityId>, out: &mut Vec<LayerInfo>) {
    for layer in layers {
        let mut style = LayerStyle::of(layer);
        if let LayerContent::Folder(inside) = &layer.content {
            collect(inside, Some(layer.id), out);
            // A folder with no mode stored lays its layers on Through,
            // not Normal.
            style.blend = folders::blend_of(layer);
        }
        out.push(LayerInfo {
            id: layer.id,
            parent,
            name: layer.name.clone(),
            kind: LayerKind::of(layer),
            style,
            locked: picture::is_locked(layer),
            alpha_locked: picture::is_alpha_locked(layer),
        });
    }
}

/// What a live layer is ([`picture::KIND`]); `None` for any other.
#[must_use]
pub fn live_kind(layer: &Layer) -> Option<&str> {
    layer.properties.get(picture::KIND).and_then(Value::as_str)
}

/// The size of a picture.
fn size_of(document: &Document) -> Result<[u32; 2], String> {
    picture::size(document).ok_or_else(|| tr!("the-picture-has-no-size"))
}

/// The pixels of a layer that can be painted on.
#[must_use]
pub fn raster(document: &Document, layer: EntityId) -> Option<&RasterTile2D> {
    let layer = document.layer(layer)?;
    match &layer.content {
        LayerContent::Raster(raster) if live_kind(layer).is_none() => Some(raster),
        _ => None,
    }
}

/// The pixels of a raster layer, to paint in place.
pub fn raster_mut(document: &mut Document, layer: EntityId) -> Option<&mut RasterTile2D> {
    let layer = document.layer_mut(layer)?;
    if live_kind(layer).is_some() {
        return None;
    }
    match &mut layer.content {
        LayerContent::Raster(raster) => Some(raster),
        _ => None,
    }
}

/// A name like `Layer 3`, in the language in use, that no layer has yet
/// (the number at the end of a name counts, whatever its language).
#[must_use]
pub fn new_layer_name(document: &Document) -> String {
    let highest = layers(document)
        .iter()
        .filter_map(|layer| layer.name.rsplit(' ').next()?.parse::<u32>().ok())
        .max()
        .unwrap_or(0);
    tr!("layer-number", number = highest + 1)
}

/// Sets one property of a layer, as an undo step named for what
/// it changes.
pub fn set(id: EntityId, key: &str, value: impl Into<Value>) -> Edit {
    let value = value.into();
    Edit::new(label(key, &value)).then(SetProperty::new(id, key, value))
}

/// What people read in the history for setting `key` to `value`.
#[must_use]
pub fn label(key: &str, value: &Value) -> String {
    let on = value.as_bool().unwrap_or(true);
    let pick = |yes: &str, no: &str| if on { yes } else { no }.to_owned();
    match key {
        picture::VISIBLE => pick(&tr!("show-layer"), &tr!("hide-layer")),
        picture::LOCKED => pick(&tr!("lock-layer"), &tr!("unlock-layer")),
        picture::ALPHA_LOCKED => pick(
            &tr!("lock-transparent-pixels"),
            &tr!("unlock-transparent-pixels"),
        ),
        picture::CLIP => pick(&tr!("clip-to-layer-below"), &tr!("release-clipping")),
        picture::DRAFT => pick(&tr!("set-as-draft-layer"), &tr!("unset-draft-layer")),
        picture::OPACITY => tr!("layer-opacity"),
        picture::BLEND => tr!("blend-mode"),
        picture::COLOR => tr!("paper-color-2"),
        picture::X | picture::Y => tr!("move-layer"),
        crate::effects::BORDER => pick(&tr!("border-effect"), &tr!("no-border-effect")),
        crate::effects::BORDER_WIDTH | crate::effects::BORDER_COLOR => tr!("border-effect"),
        crate::effects::TONE => pick(&tr!("tone"), &tr!("no-tone")),
        crate::effects::TONE_LINES
        | crate::effects::TONE_ANGLE
        | crate::effects::TONE_SOURCE
        | crate::effects::TONE_LEVELS
        | crate::effects::TONE_SHAPE => tr!("tone"),
        crate::effects::COLOR => pick(&tr!("layer-color"), &tr!("no-layer-color")),
        crate::effects::COLOR_VALUE | crate::effects::COLOR_SUB => tr!("layer-color"),
        PALETTE_COLOR => tr!("change-palette-color"),
        crate::effects::EXPRESSION | crate::effects::THRESHOLD => tr!("expression-color"),
        MASKING => pick(&tr!("set-as-mask-layer"), &tr!("unset-mask-layer")),
        SELECTING => pick(
            &tr!("set-as-selection-layer"),
            &tr!("unset-selection-layer"),
        ),
        REFERENCE => pick(
            &tr!("set-as-reference-layer"),
            &tr!("unset-reference-layer"),
        ),
        other => tr!("set", other = other),
    }
}

/// Straight RGBA8 as 0 to 1.
#[must_use]
pub fn unit(pixel: &[u8]) -> [f32; 4] {
    [
        f32::from(pixel[0]) / 255.0,
        f32::from(pixel[1]) / 255.0,
        f32::from(pixel[2]) / 255.0,
        f32::from(pixel[3]) / 255.0,
    ]
}

/// 0 to 1 as straight RGBA8.
#[must_use]
pub fn bytes(color: [f32; 4]) -> [u8; 4] {
    color.map(|value| (value.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// A whole-layer edit: `change` rewrites a copy of the layer's pixels (as
/// straight RGBA8, with the layer's width) and the result becomes one
/// patch over the rectangle that changed.
///
/// # Errors
/// If the layer is not an 8-bit RGBA raster.
pub fn rewrite(
    document: &Document,
    layer: EntityId,
    label: &str,
    change: impl FnOnce(&mut [u8], u32, u32),
) -> Result<Option<RasterEdit>, String> {
    let source = raster(document, layer).ok_or(tr!("only-raster-layers-can-change"))?;
    let (width, height) = (source.width(), source.height());
    if source.format() == PixelFormat::Gray8 {
        // A mask (Gray8 since 0.0.8): `change` works on it as white
        // whose alpha is how much shows, and the alpha goes back.
        let before = source.bytes().ok_or(tr!("layer-not-8-bit"))?;
        let mut work: Vec<u8> = before
            .iter()
            .flat_map(|value| [u8::MAX, u8::MAX, u8::MAX, *value])
            .collect();
        change(&mut work, width, height);
        let after: Vec<u8> = work
            .as_chunks::<4>()
            .0
            .iter()
            .map(|pixel| pixel[3])
            .collect();
        return Ok(changed_rect(before, &after, width, height, 1)
            .map(|patch| RasterEdit::new(layer, label, vec![patch])));
    }
    if source.format() != PixelFormat::Rgba8 {
        return Err(tr!("only-rgba-layers-can-change"));
    }
    let before = source.bytes().ok_or(tr!("layer-not-8-bit"))?;
    let mut after = before.to_vec();
    change(&mut after, width, height);
    Ok(diff_patch(before, &after, width, height)
        .map(|patch| RasterEdit::new(layer, label, vec![patch])))
}

/// The smallest patch that turns `before` into `after` (both full layers).
#[must_use]
pub fn diff_patch(before: &[u8], after: &[u8], width: u32, height: u32) -> Option<RasterPatch> {
    changed_rect(before, after, width, height, 4)
}

/// [`diff_patch`] for layers of `pixel` bytes a pixel.
fn changed_rect(
    before: &[u8],
    after: &[u8],
    width: u32,
    height: u32,
    pixel: u32,
) -> Option<RasterPatch> {
    let mut bounds: Option<[u32; 4]> = None;
    for y in 0..height {
        let row = (y * width * pixel) as usize..((y + 1) * width * pixel) as usize;
        let (a, b) = (&before[row.clone()], &after[row]);
        if a == b {
            continue;
        }
        let first = a.iter().zip(b).position(|(x, y)| x != y).unwrap_or(0) as u32 / pixel;
        let last = a.iter().zip(b).rposition(|(x, y)| x != y).unwrap_or(0) as u32 / pixel + 1;
        bounds = Some(match bounds {
            Some([x0, y0, x1, _]) => [x0.min(first), y0, x1.max(last), y + 1],
            None => [first, y, last, y + 1],
        });
    }
    let [x0, y0, x1, y1] = bounds?;
    let cut = |pixels: &[u8]| {
        let mut out = Vec::with_capacity(((x1 - x0) * (y1 - y0) * pixel) as usize);
        for y in y0..y1 {
            let at = ((y * width + x0) * pixel) as usize;
            out.extend_from_slice(&pixels[at..at + ((x1 - x0) * pixel) as usize]);
        }
        out
    };
    Some(RasterPatch {
        x: x0,
        y: y0,
        width: x1 - x0,
        height: y1 - y0,
        before: cut(before),
        after: cut(after),
    })
}

#[cfg(test)]
#[path = "picture_layers_check_behavior.rs"]
mod tests;
