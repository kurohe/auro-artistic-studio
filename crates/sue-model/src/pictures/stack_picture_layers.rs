//! Layered pictures: how a [`Document`] is read as a picture. Its size is
//! in [`WIDTH`] and [`HEIGHT`], and its layers are stacked bottom first. How
//! a layer is laid over the ones below is read with [`LayerStyle::of`].

use sue_core::{Color, Document, Layer, LayerContent};

use crate::BlendMode;

/// The picture's name (`Text`).
pub const NAME: &str = "image.name";
/// Picture width in pixels (`Int`).
pub const WIDTH: &str = "image.width";
/// Picture height in pixels (`Int`).
pub const HEIGHT: &str = "image.height";
/// Print resolution in pixels per inch (`Float`).
pub const DPI: &str = "image.dpi";
/// Layer opacity, 0 to 1 (`Float`).
pub const OPACITY: &str = "style.opacity";
/// Layer blend mode by [`BlendMode::name`] (`Text`).
pub const BLEND: &str = "style.blend";
/// `false` hides a layer (`Bool`).
pub const VISIBLE: &str = "layer.visible";
/// `true` keeps a layer from being edited (`Bool`).
pub const LOCKED: &str = "layer.locked";
/// `true` keeps painting inside a layer's existing pixels (`Bool`).
pub const ALPHA_LOCKED: &str = "layer.alpha_locked";
/// `true` shows a layer only where the layer below it has pixels (`Bool`).
pub const CLIP: &str = "layer.clip";
/// `true` marks a sketch layer left out of exports (`Bool`).
pub const DRAFT: &str = "layer.draft";
/// The fill of a paper layer (`Color`).
pub const COLOR: &str = "layer.color";
/// Horizontal offset of a layer's pixels in the picture (`Int`).
pub const X: &str = "layer.x";
/// Vertical offset of a layer's pixels in the picture (`Int`).
pub const Y: &str = "layer.y";

/// What a layer that is drawn live (fill, image material, correction) is
/// (`Text`). A layer without it is what its content says.
pub const KIND: &str = "layer.kind";

/// A picture's name, if it has one.
#[must_use]
pub fn name(document: &Document) -> Option<&str> {
    document.properties.get(NAME).and_then(sue_core::Value::as_str)
}

/// A picture's size in pixels, if it has one.
#[must_use]
pub fn size(document: &Document) -> Option<[u32; 2]> {
    let read = |key| {
        document
            .properties
            .get(key)
            .and_then(sue_core::Value::as_i64)
            .and_then(|value| u32::try_from(value).ok())
            .filter(|value| *value > 0)
    };
    Some([read(WIDTH)?, read(HEIGHT)?])
}

/// What a layer is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerKind {
    /// Painted pixels.
    Raster,
    /// One color over the whole picture.
    Paper,
    /// Anything else (vector lines, text, a folder).
    Other,
}

impl LayerKind {
    /// The kind of `layer`.
    #[must_use]
    pub fn of(layer: &Layer) -> Self {
        if layer.properties.get(KIND).is_some() {
            return Self::Other;
        }
        match layer.content {
            LayerContent::Raster(_) => Self::Raster,
            LayerContent::Paper => Self::Paper,
            _ => Self::Other,
        }
    }
}

/// How a layer is laid over the layers below it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayerStyle {
    /// Drawn at all.
    pub visible: bool,
    /// 0 to 1.
    pub opacity: f32,
    /// How its color mixes with the backdrop.
    pub blend: BlendMode,
    /// Shown only where the nearest unclipped layer below has pixels.
    pub clip: bool,
    /// Where its pixels start in the picture.
    pub offset: [i64; 2],
    /// Left out of exports.
    pub draft: bool,
}

impl Default for LayerStyle {
    fn default() -> Self {
        Self {
            visible: true,
            opacity: 1.0,
            blend: BlendMode::Normal,
            clip: false,
            offset: [0, 0],
            draft: false,
        }
    }
}

impl LayerStyle {
    /// Reads the style of `layer`; missing properties take the defaults.
    #[must_use]
    pub fn of(layer: &Layer) -> Self {
        let flag = |key, default| {
            layer
                .properties.get(key)
                .and_then(sue_core::Value::as_bool)
                .unwrap_or(default)
        };
        let int = |key| {
            layer
                .properties.get(key)
                .and_then(sue_core::Value::as_i64)
                .unwrap_or(0)
        };
        Self {
            visible: flag(VISIBLE, true),
            opacity: layer
                .properties.get(OPACITY)
                .and_then(sue_core::Value::as_f64)
                .map_or(1.0, |value| value.clamp(0.0, 1.0) as f32),
            blend: layer
                .properties.get(BLEND)
                .and_then(sue_core::Value::as_str)
                .map_or(BlendMode::Normal, BlendMode::from_name_or_normal),
            clip: flag(CLIP, false),
            offset: [int(X), int(Y)],
            draft: flag(DRAFT, false),
        }
    }
}

/// The fill of a paper layer (white if it has none).
#[must_use]
pub fn paper_color(layer: &Layer) -> Color {
    match layer.properties.get(COLOR) {
        Some(sue_core::Value::Color(color)) => *color,
        _ => Color::srgb8(255, 255, 255),
    }
}

/// `true` if a layer is locked against edits.
#[must_use]
pub fn is_locked(layer: &Layer) -> bool {
    layer
        .properties.get(LOCKED)
        .and_then(sue_core::Value::as_bool)
        .unwrap_or(false)
}

/// `true` if painting keeps a layer's alpha.
#[must_use]
pub fn is_alpha_locked(layer: &Layer) -> bool {
    layer
        .properties.get(ALPHA_LOCKED)
        .and_then(sue_core::Value::as_bool)
        .unwrap_or(false)
}
