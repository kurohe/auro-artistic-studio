//! Layers that stay live: a fill layer (one color) and an image material
//! layer (a picture placed, scaled, turned and tiled). Each says what it is
//! in its [`picture::KIND`] property and keeps its settings beside it, so
//! they can be changed again at any time; Rasterize turns them into pixels.

use sue_core::{Color, Document, EntityId, Layer, LayerContent, RasterTile2D, Value};
use sue_model::picture;

use super::layers::{landed, no_pixels};
use super::{Edit, live_kind};

/// The kind of a fill layer: one color over the whole picture.
pub const FILL_LAYER: &str = "sue.paint.fill_layer";
/// A fill layer's color (`Color`).
pub const FILL_COLOR: &str = "fill.color";

/// The kind of an image material layer: the raster it holds, placed on
/// the canvas.
pub const MATERIAL_LAYER: &str = "sue.paint.material_layer";
/// Where the image's middle sits, in picture pixels (`Float`s).
pub const MATERIAL_X: &str = "material.x";
/// See [`MATERIAL_X`].
pub const MATERIAL_Y: &str = "material.y";
/// How large the image shows, 1 as it is (`Float`).
pub const MATERIAL_SCALE: &str = "material.scale";
/// How far the image is turned, in degrees clockwise (`Float`).
pub const MATERIAL_ANGLE: &str = "material.angle";
/// The image repeats over the whole canvas (`Bool`).
pub const MATERIAL_TILE: &str = "material.tile";

/// How an image material layer places its image.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// Where the image's middle sits, in picture pixels.
    pub at: [f32; 2],
    /// How large it shows.
    pub scale: f32,
    /// How far it is turned, in degrees clockwise.
    pub angle: f32,
    /// It repeats over the whole canvas.
    pub tile: bool,
}

impl Placement {
    /// The placement a material layer holds.
    #[must_use]
    pub fn of(layer: &Layer) -> Self {
        let number =
            |key: &str, or: f64| layer.properties.get(key).and_then(Value::as_f64).unwrap_or(or);
        Self {
            at: [
                number(MATERIAL_X, 0.0) as f32,
                number(MATERIAL_Y, 0.0) as f32,
            ],
            scale: (number(MATERIAL_SCALE, 1.0) as f32).max(1e-3),
            angle: number(MATERIAL_ANGLE, 0.0) as f32,
            tile: layer
                .properties
                .get(MATERIAL_TILE)
                .and_then(Value::as_bool)
                .unwrap_or(false),
        }
    }

    /// Where on an image of `size` picture point `(px, py)` looks.
    #[must_use]
    pub fn look(&self, size: [u32; 2], px: f32, py: f32) -> [f32; 2] {
        let (sin, cos) = self.angle.to_radians().sin_cos();
        let (dx, dy) = (
            (px - self.at[0]) / self.scale,
            (py - self.at[1]) / self.scale,
        );
        // Turned back by the angle.
        let (u, v) = (dx * cos + dy * sin, -dx * sin + dy * cos);
        [u + size[0] as f32 / 2.0, v + size[1] as f32 / 2.0]
    }
}

/// The raster an image material layer shows.
#[must_use]
pub fn material_image(document: &Document, layer: EntityId) -> Option<&RasterTile2D> {
    let layer = document.layer(layer)?;
    match &layer.content {
        LayerContent::Raster(image) if live_kind(layer) == Some(MATERIAL_LAYER) => Some(image),
        _ => None,
    }
}

/// The edit that makes a fill layer of `color` where a new layer goes with
/// `current` picked (see [`super::landing`]), and its id.
///
/// # Errors
/// If the layer cannot be made.
pub fn new_fill_layer(
    document: &Document,
    current: Option<EntityId>,
    name: &str,
    color: Color,
) -> Result<(Edit, EntityId), String> {
    let mut layer = Layer::new(name, LayerContent::Raster(no_pixels()?));
    layer.properties.set(picture::KIND, FILL_LAYER);
    layer.properties.set(FILL_COLOR, color);
    let id = layer.id;
    Ok((
        Edit::new(tr!("new", name = name)).then(landed(document, current, layer)),
        id,
    ))
}

/// The edit that makes an image material layer showing `image` placed as
/// `placement`, where a new layer goes with `current` picked, and its id.
#[must_use]
pub fn new_material_layer(
    document: &Document,
    current: Option<EntityId>,
    name: &str,
    image: RasterTile2D,
    placement: Placement,
) -> (Edit, EntityId) {
    let mut layer = Layer::new(name, LayerContent::Raster(image));
    let properties = &mut layer.properties;
    properties.set(picture::KIND, MATERIAL_LAYER);
    properties.set(MATERIAL_X, f64::from(placement.at[0]));
    properties.set(MATERIAL_Y, f64::from(placement.at[1]));
    properties.set(MATERIAL_SCALE, f64::from(placement.scale));
    properties.set(MATERIAL_ANGLE, f64::from(placement.angle));
    properties.set(MATERIAL_TILE, placement.tile);
    let id = layer.id;
    (
        Edit::new(tr!("new", name = name)).then(landed(document, current, layer)),
        id,
    )
}
