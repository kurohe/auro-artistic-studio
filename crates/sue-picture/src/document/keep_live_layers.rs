//! Layers that stay live: a fill layer (one color) and
//! an image material layer (a picture placed, scaled, turned and tiled).
//! Each is a layer entity of its own class whose settings are properties,
//! drawn by the compositor as it goes, so they can be changed again at
//! any time; Rasterize turns them into pixels. A Sue that does not know a
//! class keeps the layer and leaves it out of the picture (Rule 3).

use sue_core::txn::SpawnEntity;
use sue_core::{Arena, Color, Entity, EntityId, RasterTile2D, Relation, Value};

use super::Edit;
use super::layers::landed;

/// The class of a fill layer: one color over the whole picture.
pub const FILL_LAYER: &str = "sue.paint.fill_layer";
/// A fill layer's color (`Color`).
pub const FILL_COLOR: &str = "fill.color";

/// The class of an image material layer: the picture its
/// [`MATERIAL_IMAGE`] relation names, placed on the canvas.
pub const MATERIAL_LAYER: &str = "sue.paint.material_layer";
/// The relation from an image material layer to the raster it shows.
pub const MATERIAL_IMAGE: &str = "sue.paint.material_image";
/// The class of that raster.
pub const MATERIAL_IMAGE_CLASS: &str = "sue.paint.material_image";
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
    pub fn of(entity: &Entity) -> Self {
        let number =
            |key: &str, or: f64| entity.property(key).and_then(Value::as_f64).unwrap_or(or);
        Self {
            at: [
                number(MATERIAL_X, 0.0) as f32,
                number(MATERIAL_Y, 0.0) as f32,
            ],
            scale: (number(MATERIAL_SCALE, 1.0) as f32).max(1e-3),
            angle: number(MATERIAL_ANGLE, 0.0) as f32,
            tile: entity
                .property(MATERIAL_TILE)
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
pub fn material_image(arena: &Arena, layer: EntityId) -> Option<&RasterTile2D> {
    let image = arena
        .relations()
        .targets(layer, MATERIAL_IMAGE)
        .into_iter()
        .next()?;
    super::raster(arena, image)
}

/// The edit that makes a fill layer of `color` where a new layer goes with
/// `current` picked (see [`super::landing`]), and its id.
#[must_use]
pub fn new_fill_layer(
    arena: &Arena,
    picture: EntityId,
    current: Option<EntityId>,
    name: &str,
    color: Color,
) -> (Edit, EntityId) {
    let layer = Entity::empty(name, FILL_LAYER).with_property(FILL_COLOR, color);
    let id = layer.id();
    (
        Edit::new(tr!("new", name = name)).then(landed(arena, picture, current, layer)),
        id,
    )
}

/// The edit that makes an image material layer showing `image` placed as
/// `placement`, where a new layer goes with `current` picked, and its id.
#[must_use]
pub fn new_material_layer(
    arena: &Arena,
    picture: EntityId,
    current: Option<EntityId>,
    name: &str,
    image: RasterTile2D,
    placement: Placement,
) -> (Edit, EntityId) {
    let layer = Entity::empty(name, MATERIAL_LAYER)
        .with_property(MATERIAL_X, f64::from(placement.at[0]))
        .with_property(MATERIAL_Y, f64::from(placement.at[1]))
        .with_property(MATERIAL_SCALE, f64::from(placement.scale))
        .with_property(MATERIAL_ANGLE, f64::from(placement.angle))
        .with_property(MATERIAL_TILE, placement.tile);
    let id = layer.id();
    let image = Entity::new(name, image).with_class(MATERIAL_IMAGE_CLASS);
    let image_id = image.id();
    (
        Edit::new(tr!("new", name = name))
            .then(landed(arena, picture, current, layer))
            .then(SpawnEntity::new(image).with_relation(Relation::new(
                id,
                MATERIAL_IMAGE,
                image_id,
            ))),
        id,
    )
}

#[cfg(test)]
#[path = "keep_live_layers_check_behavior.rs"]
mod tests;
