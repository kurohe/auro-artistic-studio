//! Layer effects, as in Clip Studio Paint's Layer Property palette: Border
//! effect, Watercolor edge, Extract line, Tone, Layer color and Expression
//! color. Each is a property of
//! the layer that the compositor applies as it draws, so the layer's
//! pixels stay as they are and the effect can be turned off again.

use sue_core::{Color, Layer, Value};

/// A border drawn round the layer (`Bool`).
pub const BORDER: &str = "effect.border";
/// The border's width in pixels (`Float`).
pub const BORDER_WIDTH: &str = "effect.border.width";
/// The border's color (`Color`).
pub const BORDER_COLOR: &str = "effect.border.color";
/// The border's edge is smoothed (`Bool`, on when missing): off, every
/// pixel of the border is either in it or not (Anti-aliasing on border
/// effect).
pub const BORDER_AA: &str = "effect.border.antialias";
/// The paint's edges darkened, as watercolor dries (`Bool`).
pub const WATERCOLOR: &str = "effect.watercolor";
/// How far in from the edge it darkens, in pixels (`Float`).
pub const WATERCOLOR_WIDTH: &str = "effect.watercolor.width";
/// How dark the edge gets, 0 to 1 (`Float`).
pub const WATERCOLOR_DARKNESS: &str = "effect.watercolor.darkness";
/// The layer shown as the lines of what it holds (`Bool`).
pub const EXTRACT: &str = "effect.extract";
/// How faint an edge still becomes a line, 0 to 1 (`Float`).
pub const EXTRACT_THRESHOLD: &str = "effect.extract.threshold";
/// The lines' width in pixels (`Float`).
pub const EXTRACT_WIDTH: &str = "effect.extract.width";
/// The layer shown as halftone dots (`Bool`).
pub const TONE: &str = "effect.tone";
/// The dots' screen frequency in lines an inch (`Float`).
pub const TONE_LINES: &str = "effect.tone.lines";
/// The dots' angle in degrees (`Float`).
pub const TONE_ANGLE: &str = "effect.tone.angle";
/// What sets how large the dots are (`Int`): 0 the brightness of the
/// layer, 1 its opacity (see [`TONE_SOURCES`]).
pub const TONE_SOURCE: &str = "effect.tone.source";
/// How many steps of density there are (`Int`): 0 or 1 as many as the
/// pixels have, 2 or more that many (Posterization).
pub const TONE_LEVELS: &str = "effect.tone.levels";
/// The shape of the dots (`Int`, see [`TONE_SHAPES`]).
pub const TONE_SHAPE: &str = "effect.tone.shape";
/// The layer's opacity sets how dense the tone is, instead of fading
/// the dots (`Bool`, Reflect layer opacity).
pub const TONE_REFLECT_OPACITY: &str = "effect.tone.reflect_opacity";
/// Where the dots' grid starts across, in pixels (`Float`, Dot position).
pub const TONE_DOT_X: &str = "effect.tone.dot_x";
/// Where the dots' grid starts down, in pixels (`Float`, Dot position).
pub const TONE_DOT_Y: &str = "effect.tone.dot_y";

/// What can set the size of a tone's dots, in order.
pub const TONE_SOURCES: [&str; 2] = ["Brightness", "Opacity"];

/// The shapes a tone's dots take, in order: Noise ([`TONE_NOISE`])
/// scatters grains instead of drawing dots. Star, then Ellipse, Heart
/// and Flower came later, so they are last and files that keep an index
/// read as they did.
pub const TONE_SHAPES: [&str; 10] = [
    "Circle", "Square", "Diamond", "Line", "Cross", "Noise", "Star", "Ellipse", "Heart", "Flower",
];

/// The size of a noise tone's grains, in pixels (`Float`, 1 when
/// missing: single pixels).
pub const TONE_NOISE_SIZE: &str = "effect.tone.noise_size";
/// How strongly a noise tone's grains stand out, 0 to 1 (`Float`, 1 when
/// missing): at 0 the tone is an even veil of its density, at 1 every
/// grain is either inked or not.
pub const TONE_NOISE_FACTOR: &str = "effect.tone.noise_factor";

/// The index of Noise in [`TONE_SHAPES`].
pub const TONE_NOISE: u8 = 5;

/// The index of Star in [`TONE_SHAPES`].
const TONE_STAR: u8 = 6;
/// The index of Ellipse in [`TONE_SHAPES`].
const TONE_ELLIPSE: u8 = 7;
/// The index of Heart in [`TONE_SHAPES`].
const TONE_HEART: u8 = 8;
/// The index of Flower in [`TONE_SHAPES`].
const TONE_FLOWER: u8 = 9;
/// The layer shown in one color (`Bool`).
pub const COLOR: &str = "effect.color";
/// That color (`Color`).
pub const COLOR_VALUE: &str = "effect.color.value";
/// The sub color (`Color`): when set, the layer's light parts take it and
/// its dark parts the layer color, in between a blend of the two.
pub const COLOR_SUB: &str = "effect.color.sub";
/// Expression color: 0 color, 1 gray, 2 monochrome (`Int`).
pub const EXPRESSION: &str = "effect.expression";
/// Where monochrome turns black, 0 to 1 (`Float`).
pub const THRESHOLD: &str = "effect.threshold";
/// Monochrome may draw black (`Bool`, on when missing); off, what would
/// be black is see-through.
pub const MONO_BLACK: &str = "effect.mono.black";
/// Monochrome may draw white (`Bool`, on when missing); off, what would
/// be white is see-through.
pub const MONO_WHITE: &str = "effect.mono.white";

/// The expression colors, in order.
pub const EXPRESSIONS: [&str; 3] = ["Color", "Gray", "Monochrome"];

/// A layer's effects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effects {
    /// The border's width and color.
    pub border: Option<(f32, [f32; 3])>,
    /// Watercolor edge: how far in it darkens, and how much.
    pub watercolor: Option<(f32, f32)>,
    /// Extract line: the threshold and the lines' width.
    pub extract: Option<(f32, f32)>,
    /// The tone's cell size in pixels and angle in radians.
    pub tone: Option<(f32, f32)>,
    /// What sets the dots' size: 0 brightness, 1 opacity.
    pub tone_source: u8,
    /// Steps of density (0 or 1: no posterization).
    pub tone_levels: u8,
    /// The dots' shape (an index of [`TONE_SHAPES`]).
    pub tone_shape: u8,
    /// The layer color.
    pub color: Option<[f32; 3]>,
    /// The sub color the layer's light parts take.
    pub sub_color: Option<[f32; 3]>,
    /// 0 color, 1 gray, 2 monochrome.
    pub expression: u8,
    /// Where monochrome turns black.
    pub threshold: f32,
    /// The border's edge is smoothed.
    pub border_aa: bool,
    /// With Reflect layer opacity on, the layer's opacity, which then
    /// sets the tone's density instead of fading the layer.
    pub tone_opacity: Option<f32>,
    /// Where the tone's grid starts, in pixels.
    pub tone_dot: [f32; 2],
    /// Monochrome draws black, and white.
    pub mono: [bool; 2],
    /// A noise tone's grain size in pixels, and how strongly the grains
    /// stand out (0 to 1).
    pub noise: [f32; 2],
}

impl Default for Effects {
    fn default() -> Self {
        Self {
            border: None,
            watercolor: None,
            extract: None,
            tone: None,
            tone_source: 0,
            tone_levels: 0,
            tone_shape: 0,
            color: None,
            sub_color: None,
            expression: 0,
            threshold: 0.5,
            border_aa: true,
            tone_opacity: None,
            tone_dot: [0.0; 2],
            mono: [true; 2],
            noise: [1.0, 1.0],
        }
    }
}

/// A switch stored at `key`, `or` when missing.
fn switch(layer: &Layer, key: &str, or: bool) -> bool {
    layer.properties.get(key).and_then(Value::as_bool).unwrap_or(or)
}

fn rgb(layer: &Layer, key: &str, or: [f32; 3]) -> [f32; 3] {
    match layer.properties.get(key) {
        Some(Value::Color(color)) => color.to_space(sue_core::ColorSpace::Srgb).rgb,
        _ => or,
    }
}

fn on(layer: &Layer, key: &str) -> bool {
    layer
        .properties
        .get(key)
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

fn number(layer: &Layer, key: &str, or: f64) -> f64 {
    layer.properties.get(key).and_then(Value::as_f64).unwrap_or(or)
}

/// An index below `count` stored at `key` (0 when missing or out of
/// range).
fn small(layer: &Layer, key: &str, count: usize) -> u8 {
    layer
        .properties
        .get(key)
        .and_then(Value::as_i64)
        .filter(|value| (0..count as i64).contains(value))
        .map_or(0, |value| value as u8)
}

/// How much of a tone cell's pixel a dot of `density` (0 to 1) covers:
/// `(du, dv)` is the pixel's place in its cell from the cell's middle, in
/// cells, `cell` the cell's side in pixels.
fn dot(shape: u8, density: f32, du: f32, dv: f32, cell: f32) -> f32 {
    if density <= 0.0 {
        return 0.0;
    }
    if let Some((area, outside)) = polar_shape(shape) {
        // As large as the density says; the shapes of the cells around
        // are drawn too, so a large one is never cut at its cell's edge.
        let scale = (density / area).sqrt();
        let mut cover: f32 = 0.0;
        for nu in [-1.0, 0.0, 1.0] {
            for nv in [-1.0, 0.0, 1.0] {
                let away = outside(du + nu, dv + nv, scale) * cell;
                cover = cover.max((0.5 - away).clamp(0.0, 1.0));
            }
        }
        return cover;
    }
    if shape == TONE_STAR {
        // A star's points reach past its own cell once it is large, so
        // the stars of the cells around are drawn too: a point is never
        // cut off at the cell's edge.
        let outer = (density / STAR_AREA).sqrt();
        let mut cover: f32 = 0.0;
        for nu in [-1.0, 0.0, 1.0] {
            for nv in [-1.0, 0.0, 1.0] {
                let outside = star_outside(du + nu, dv + nv, outer) * cell;
                cover = cover.max((0.5 - outside).clamp(0.0, 1.0));
            }
        }
        return cover;
    }
    let (du, dv) = (du.abs(), dv.abs());
    let (reach, away) = match shape {
        // Square: as large as the density, its side square-rooted.
        1 => (cell * density.sqrt() / 2.0, du.max(dv) * cell),
        // Diamond: a square turned on its point.
        2 => (cell * (density / 2.0).sqrt(), (du + dv) * cell),
        // Line: stripes along the angle.
        3 => (cell * density / 2.0, dv * cell),
        // Cross: two stripes that cover the density together.
        4 => (
            cell * (1.0 - (1.0 - density).max(0.0).sqrt()) / 2.0,
            du.min(dv) * cell,
        ),
        // Circle.
        _ => (
            cell * (density / std::f32::consts::PI).sqrt(),
            du.hypot(dv) * cell,
        ),
    };
    (reach - away + 0.5).clamp(0.0, 1.0)
}

/// How far `(du, dv)` (in cells, `dv` growing downward) lies outside a
/// shape of size `scale`; below zero inside.
type Outside = fn(f32, f32, f32) -> f32;

/// The tone shapes drawn from a curve around their middle: each one's
/// area at size 1 (in cells) and how far a point lies outside it.
fn polar_shape(shape: u8) -> Option<(f32, Outside)> {
    use std::f32::consts::PI;
    match shape {
        // An ellipse lying across, its height 0.6 of its width.
        TONE_ELLIPSE => Some((PI * ELLIPSE_RATIO, |du, dv, scale| {
            let (a, b) = (scale, scale * ELLIPSE_RATIO);
            let reach = (du / a).hypot(dv / b);
            (reach - 1.0) * b.min(a)
        })),
        // A heart, its notch up and its point down, about its middle:
        // r = (2 - 2 sin t + sin t sqrt|cos t| / (sin t + 1.4)) / 2.
        TONE_HEART => Some((HEART_AREA, |du, dv, scale| {
            let up = -dv + HEART_MIDDLE * scale;
            let reach = du.hypot(up);
            let turn = up.atan2(du);
            let (sin, cos) = turn.sin_cos();
            let edge = 0.5 * (2.0 - 2.0 * sin + sin * cos.abs().sqrt() / (sin + 1.4));
            (reach - scale * edge) * 0.5
        })),
        // A flower of five round petals.
        TONE_FLOWER => Some((PI * FLOWER_AREA, |du, dv, scale| {
            let reach = du.hypot(dv);
            let turn = (-dv).atan2(du) - PI / 2.0;
            (reach - scale * (0.72 + 0.28 * (5.0 * turn).cos())) * 0.7
        })),
        _ => None,
    }
}

/// A heart's area at size 1, in cells (measured once, numerically).
const HEART_AREA: f32 = 3.130_76;

/// How far below the heart's curve's own middle its middle of area lies,
/// at size 1.
const HEART_MIDDLE: f32 = -0.535_18;

/// An ellipse dot's height over its width.
const ELLIPSE_RATIO: f32 = 0.6;

/// A flower's area over pi at size 1: the mean of its radius squared.
const FLOWER_AREA: f32 = 0.72 * 0.72 + 0.28 * 0.28 / 2.0;

/// A number from 0 to 1 for picture point `(x, y)` that looks random and
/// is the same every time, in grains `size` pixels across, smoothly
/// between them (the noise tone).
fn grain(x: u32, y: u32, size: f32) -> f32 {
    if size <= 1.0 {
        return scatter(x, y);
    }
    let (fx, fy) = ((x as f32 + 0.5) / size, (y as f32 + 0.5) / size);
    let (gx, gy) = (fx.floor(), fy.floor());
    let (tx, ty) = (fx - gx, fy - gy);
    let (tx, ty) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let at = |i: f32, j: f32| scatter((gx + i) as i64 as u32, (gy + j) as i64 as u32);
    let top = at(0.0, 0.0) + (at(1.0, 0.0) - at(0.0, 0.0)) * tx;
    let bottom = at(0.0, 1.0) + (at(1.0, 1.0) - at(0.0, 1.0)) * tx;
    // Smoothed values gather round the middle: spread them back out so
    // a density still covers its share.
    let n = top + (bottom - top) * ty;
    (0.5 + (n - 0.5) * 1.7).clamp(0.0, 1.0)
}

/// How far an inner corner of the star lies from its middle, as a share
/// of how far its points reach.
const STAR_INNER: f32 = 0.42;

/// The area of a star whose points reach 1: ten triangles between the
/// middle, a point and an inner corner, 36 degrees apart.
const STAR_AREA: f32 = 5.0 * STAR_INNER * 0.587_785_25;

/// How far `(du, dv)` lies outside a five pointed star whose points
/// reach `outer`, with one point up (`dv` grows downward); below zero
/// inside. All in cells.
fn star_outside(du: f32, dv: f32, outer: f32) -> f32 {
    use std::f32::consts::PI;
    // The angle from the upper point, folded into the half of a point
    // between a point (0) and the next inner corner (36 degrees).
    let half = PI / 5.0;
    let mut turn = du.atan2(-dv).rem_euclid(2.0 * half);
    if turn > half {
        turn = 2.0 * half - turn;
    }
    let reach = du.hypot(dv);
    let (x, y) = (reach * turn.sin(), reach * turn.cos());
    // The edge from the point (0, outer) to the inner corner; its normal
    // faces away from the middle.
    let inner = outer * STAR_INNER;
    let (ex, ey) = (inner * half.sin(), inner * half.cos() - outer);
    let length = ex.hypot(ey).max(f32::EPSILON);
    (x * -ey + (y - outer) * ex) / length
}

/// A number from 0 to 1 for pixel `(x, y)` that looks random and is the
/// same every time (the noise tone).
fn scatter(x: u32, y: u32) -> f32 {
    let mut h = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h >> 8) as f32 / (1 << 24) as f32
}

/// The default border color, layer color and their `Color` values.
#[must_use]
pub fn default_color(key: &str) -> Color {
    if key == BORDER_COLOR {
        Color::srgb8(255, 255, 255)
    } else {
        Color::srgb8(40, 120, 220)
    }
}

impl Effects {
    /// The effects of `layer` on a picture of `dpi`.
    #[must_use]
    pub fn of(layer: &Layer, dpi: f64) -> Self {
        let lines = number(layer, TONE_LINES, 60.0).max(1.0);
        Self {
            border: on(layer, BORDER).then(|| {
                (
                    number(layer, BORDER_WIDTH, 4.0).max(0.0) as f32,
                    rgb(layer, BORDER_COLOR, [1.0; 3]),
                )
            }),
            watercolor: on(layer, WATERCOLOR).then(|| {
                (
                    number(layer, WATERCOLOR_WIDTH, 6.0).clamp(1.0, 200.0) as f32,
                    number(layer, WATERCOLOR_DARKNESS, 0.5).clamp(0.0, 1.0) as f32,
                )
            }),
            extract: on(layer, EXTRACT).then(|| {
                (
                    number(layer, EXTRACT_THRESHOLD, 0.25).clamp(0.01, 1.0) as f32,
                    number(layer, EXTRACT_WIDTH, 1.0).clamp(0.5, 10.0) as f32,
                )
            }),
            tone: on(layer, TONE).then(|| {
                (
                    ((dpi / lines) as f32).max(3.0),
                    (number(layer, TONE_ANGLE, 45.0) as f32).to_radians(),
                )
            }),
            tone_source: small(layer, TONE_SOURCE, TONE_SOURCES.len()),
            tone_levels: layer
                .properties
                .get(TONE_LEVELS)
                .and_then(Value::as_i64)
                .map_or(0, |value| value.clamp(0, 255) as u8),
            tone_shape: small(layer, TONE_SHAPE, TONE_SHAPES.len()),
            color: on(layer, COLOR).then(|| {
                rgb(
                    layer,
                    COLOR_VALUE,
                    [40.0 / 255.0, 120.0 / 255.0, 220.0 / 255.0],
                )
            }),
            sub_color: on(layer, COLOR)
                .then(|| match layer.properties.get(COLOR_SUB) {
                    Some(Value::Color(color)) => {
                        Some(color.to_space(sue_core::ColorSpace::Srgb).rgb)
                    }
                    _ => None,
                })
                .flatten(),
            expression: layer
                .properties
                .get(EXPRESSION)
                .and_then(Value::as_i64)
                .map_or(0, |value| value.clamp(0, 2) as u8),
            threshold: number(layer, THRESHOLD, 0.5) as f32,
            border_aa: switch(layer, BORDER_AA, true),
            tone_opacity: (on(layer, TONE) && on(layer, TONE_REFLECT_OPACITY)).then(|| {
                sue_model::picture::LayerStyle::of(layer)
                    .opacity
                    .clamp(0.0, 1.0)
            }),
            tone_dot: [
                number(layer, TONE_DOT_X, 0.0) as f32,
                number(layer, TONE_DOT_Y, 0.0) as f32,
            ],
            mono: [
                switch(layer, MONO_BLACK, true),
                switch(layer, MONO_WHITE, true),
            ],
            noise: [
                number(layer, TONE_NOISE_SIZE, 1.0).clamp(1.0, 64.0) as f32,
                number(layer, TONE_NOISE_FACTOR, 1.0).clamp(0.0, 1.0) as f32,
            ],
        }
    }

    /// How much of a pixel the border covers, from what its edge says:
    /// as it is, or all or nothing with anti-aliasing off.
    #[must_use]
    pub fn border_cover(&self, cover: f32) -> f32 {
        if self.border_aa {
            cover
        } else if cover >= 0.5 {
            1.0
        } else {
            0.0
        }
    }

    /// How opaque the layer is laid on, for its `opacity`: fully when the
    /// tone takes the opacity in as its density (Reflect layer opacity).
    #[must_use]
    pub fn laid_opacity(&self, opacity: f32) -> f32 {
        if self.tone_opacity.is_some() {
            1.0
        } else {
            opacity
        }
    }

    /// `true` when the layer shows as it is.
    #[must_use]
    pub fn is_plain(&self) -> bool {
        self.border.is_none()
            && self.watercolor.is_none()
            && self.extract.is_none()
            && self.tone.is_none()
            && self.color.is_none()
            && self.expression == 0
    }

    /// `true` when an effect looks at a pixel's neighbors (a border, a
    /// watercolor edge, extracted lines), so the layer is drawn a
    /// rectangle at a time.
    #[must_use]
    pub fn needs_area(&self) -> bool {
        self.border.is_some() || self.watercolor.is_some() || self.extract.is_some()
    }

    /// `rgba` (straight, 0 to 1) at picture pixel `(x, y)` through the
    /// expression color, the tone and the layer color.
    #[must_use]
    pub fn apply(&self, [r, g, b, a]: [f32; 4], x: u32, y: u32) -> [f32; 4] {
        let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let mut out = match self.expression {
            1 => [luma, luma, luma, a],
            2 => {
                let white = luma >= self.threshold;
                let ink = if white { 1.0 } else { 0.0 };
                // A color the layer may not draw is see-through.
                let kept = if white { self.mono[1] } else { self.mono[0] };
                [ink, ink, ink, if kept { a } else { 0.0 }]
            }
            _ => [r, g, b, a],
        };
        if let Some((cell, angle)) = self.tone {
            // Dots on a turned grid, as large as the gray is dark (or the
            // layer opaque), in steps when posterized.
            let mut density = if self.tone_source == 1 {
                a
            } else {
                1.0 - (0.2126 * out[0] + 0.7152 * out[1] + 0.0722 * out[2])
            }
            .clamp(0.0, 1.0);
            if let Some(opacity) = self.tone_opacity {
                density *= opacity;
            }
            if self.tone_levels >= 2 {
                let steps = f32::from(self.tone_levels - 1);
                density = (density * steps).round() / steps;
            }
            let cover = if self.tone_shape == TONE_NOISE {
                // Grains of the noise size, standing out as much as the
                // noise factor says.
                let inked = if grain(x, y, self.noise[0]) < density {
                    1.0
                } else {
                    0.0
                };
                let factor = self.noise[1].clamp(0.0, 1.0);
                density * (1.0 - factor) + inked * factor
            } else {
                let (sin, cos) = angle.sin_cos();
                let (px, py) = (
                    x as f32 + 0.5 - self.tone_dot[0],
                    y as f32 + 0.5 - self.tone_dot[1],
                );
                let (u, v) = ((px * cos + py * sin) / cell, (-px * sin + py * cos) / cell);
                let (hu, hv) = (u + 0.5, v + 0.5);
                match self.tone_shape {
                    _ if density >= 1.0 => 1.0,
                    // Dark dots past half turn into light holes between
                    // them, so the coverage keeps up to solid.
                    0..=2 | TONE_STAR..=TONE_FLOWER if density > 0.5 => {
                        1.0 - dot(
                            self.tone_shape,
                            1.0 - density,
                            hu - hu.round(),
                            hv - hv.round(),
                            cell,
                        )
                    }
                    shape => dot(shape, density, u - u.round(), v - v.round(), cell),
                }
            };
            let alpha = if self.tone_source == 1 { 1.0 } else { a };
            out = [0.0, 0.0, 0.0, alpha * cover];
        }
        if let Some(color) = self.color {
            out = match self.sub_color {
                // The dark parts take the layer color, the light ones the
                // sub color.
                Some(sub) => {
                    let light =
                        (0.2126 * out[0] + 0.7152 * out[1] + 0.0722 * out[2]).clamp(0.0, 1.0);
                    [
                        color[0] + (sub[0] - color[0]) * light,
                        color[1] + (sub[1] - color[1]) * light,
                        color[2] + (sub[2] - color[2]) * light,
                        out[3],
                    ]
                }
                None => [color[0], color[1], color[2], out[3]],
            };
        }
        out
    }
}

/// The lines of what a layer holds over a rectangle (Extract line): how
/// much ink each pixel takes, where the layer's color or coverage changes
/// sharply.
#[derive(Clone, Debug, PartialEq)]
pub struct Lines {
    rect: [u32; 4],
    ink: Vec<f32>,
}

impl Lines {
    /// The lines of `rgba(x, y)` (straight, 0 to 1) over `rect`: edges
    /// stronger than `threshold` become ink, `width` pixels wide.
    #[must_use]
    pub fn build(
        rgba: impl Fn(i64, i64) -> [f32; 4],
        rect: [u32; 4],
        threshold: f32,
        width: f32,
    ) -> Self {
        let reach = width.ceil() as i64 + 1;
        let (x0, y0) = (i64::from(rect[0]) - reach, i64::from(rect[1]) - reach);
        let (x1, y1) = (i64::from(rect[2]) + reach, i64::from(rect[3]) + reach);
        let (w, h) = ((x1 - x0).max(0) as usize, (y1 - y0).max(0) as usize);
        // Each pixel's lightness over white, so clear reads as paper.
        let mut light = vec![1.0_f32; w * h];
        for y in 0..h {
            for x in 0..w {
                let [r, g, b, a] = rgba(x0 + x as i64, y0 + y as i64);
                let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                light[y * w + x] = luma * a + (1.0 - a);
            }
        }
        let at = |x: usize, y: usize| light[y.min(h - 1) * w + x.min(w - 1)];
        // Sobel: how sharply the lightness changes.
        let mut edge = vec![0.0_f32; w * h];
        for y in 1..h.saturating_sub(1) {
            for x in 1..w.saturating_sub(1) {
                let gx = at(x + 1, y - 1) + 2.0 * at(x + 1, y) + at(x + 1, y + 1)
                    - at(x - 1, y - 1)
                    - 2.0 * at(x - 1, y)
                    - at(x - 1, y + 1);
                let gy = at(x - 1, y + 1) + 2.0 * at(x, y + 1) + at(x + 1, y + 1)
                    - at(x - 1, y - 1)
                    - 2.0 * at(x, y - 1)
                    - at(x + 1, y - 1);
                let strength = gx.hypot(gy) / 4.0;
                edge[y * w + x] =
                    ((strength - threshold) / threshold.max(0.05) + 0.5).clamp(0.0, 1.0);
            }
        }
        // As wide as asked: the strongest edge within the line's radius.
        let radius = ((width - 1.0) / 2.0).max(0.0);
        let spread = radius.ceil() as i64;
        let (rw, rh) = (
            rect[2].saturating_sub(rect[0]) as usize,
            rect[3].saturating_sub(rect[1]) as usize,
        );
        let mut ink = Vec::with_capacity(rw * rh);
        for y in 0..rh {
            for x in 0..rw {
                let (cx, cy) = (x as i64 + reach, y as i64 + reach);
                let mut most: f32 = 0.0;
                for dy in -spread..=spread {
                    for dx in -spread..=spread {
                        if ((dx * dx + dy * dy) as f32).sqrt() > radius + 0.5 {
                            continue;
                        }
                        let (sx, sy) = (cx + dx, cy + dy);
                        if sx < 0 || sy < 0 || sx >= w as i64 || sy >= h as i64 {
                            continue;
                        }
                        most = most.max(edge[sy as usize * w + sx as usize]);
                    }
                }
                ink.push(most);
            }
        }
        Self { rect, ink }
    }

    /// The ink at picture pixel `(x, y)`, 0 outside the rectangle.
    #[must_use]
    pub fn at(&self, x: u32, y: u32) -> f32 {
        let [x0, y0, x1, y1] = self.rect;
        if x < x0 || y < y0 || x >= x1 || y >= y1 {
            return 0.0;
        }
        self.ink[((y - y0) * (x1 - x0) + (x - x0)) as usize]
    }
}

/// How much border covers each pixel of a rectangle: 1 where the layer
/// is, falling off over the border's width round it.
#[derive(Clone, Debug, PartialEq)]
pub struct Edge {
    rect: [u32; 4],
    cover: Vec<f32>,
}

/// The squared distance transform of `f` in one dimension (Felzenszwalb
/// and Huttenlocher), in place.
fn distance_1d(f: &mut [f32], v: &mut [usize], z: &mut [f32]) {
    let n = f.len();
    if n == 0 {
        return;
    }
    let input: Vec<f32> = f.to_vec();
    let mut k = 0;
    v[0] = 0;
    z[0] = f32::NEG_INFINITY;
    z[1] = f32::INFINITY;
    for q in 1..n {
        if !input[q].is_finite() {
            continue;
        }
        loop {
            let p = v[k];
            let s = if input[p].is_finite() {
                ((input[q] + (q * q) as f32) - (input[p] + (p * p) as f32))
                    / (2.0 * (q as f32 - p as f32))
            } else {
                f32::NEG_INFINITY
            };
            if s <= z[k] && k > 0 {
                k -= 1;
                continue;
            }
            if !input[p].is_finite() {
                // Nothing to the left yet: start from here.
                v[k] = q;
                z[k] = f32::NEG_INFINITY;
                z[k + 1] = f32::INFINITY;
                break;
            }
            k += 1;
            v[k] = q;
            z[k] = s;
            z[k + 1] = f32::INFINITY;
            break;
        }
    }
    let mut k = 0;
    for (q, out) in f.iter_mut().enumerate() {
        while z[k + 1] < q as f32 {
            k += 1;
        }
        let p = v[k];
        *out = if input[p].is_finite() {
            let d = q as f32 - p as f32;
            d * d + input[p]
        } else {
            f32::INFINITY
        };
    }
}

impl Edge {
    /// The border `width` pixels wide round where `alpha(x, y)` is at
    /// least a half, over `rect` (`[x0, y0, x1, y1]`).
    #[must_use]
    pub fn build(alpha: impl Fn(i64, i64) -> f32, rect: [u32; 4], width: f32) -> Self {
        Self::shaped(alpha, rect, width, |d| (width + 0.5 - d).clamp(0.0, 1.0))
    }

    /// The same, fading from full at the shape to nothing `width` pixels
    /// away (the watercolor edge's darkening, from the paint's rim in).
    #[must_use]
    pub fn fading(alpha: impl Fn(i64, i64) -> f32, rect: [u32; 4], width: f32) -> Self {
        Self::shaped(alpha, rect, width, |d| {
            let t = (1.0 - d / width.max(0.5)).clamp(0.0, 1.0);
            t * t
        })
    }

    fn shaped(
        alpha: impl Fn(i64, i64) -> f32,
        rect: [u32; 4],
        width: f32,
        cover_of: impl Fn(f32) -> f32,
    ) -> Self {
        let reach = width.ceil() as i64 + 1;
        let (x0, y0) = (i64::from(rect[0]) - reach, i64::from(rect[1]) - reach);
        let (x1, y1) = (i64::from(rect[2]) + reach, i64::from(rect[3]) + reach);
        let (w, h) = ((x1 - x0).max(0) as usize, (y1 - y0).max(0) as usize);
        let mut grid = vec![f32::INFINITY; w * h];
        for y in 0..h {
            for x in 0..w {
                if alpha(x0 + x as i64, y0 + y as i64) >= 0.5 {
                    grid[y * w + x] = 0.0;
                }
            }
        }
        let longest = w.max(h) + 1;
        let (mut v, mut z) = (vec![0_usize; longest], vec![0.0_f32; longest + 1]);
        let mut column = vec![0.0_f32; h];
        for x in 0..w {
            for y in 0..h {
                column[y] = grid[y * w + x];
            }
            distance_1d(&mut column, &mut v, &mut z);
            for y in 0..h {
                grid[y * w + x] = column[y];
            }
        }
        for row in grid.chunks_mut(w.max(1)) {
            distance_1d(row, &mut v, &mut z);
        }
        let (rw, rh) = (
            rect[2].saturating_sub(rect[0]) as usize,
            rect[3].saturating_sub(rect[1]) as usize,
        );
        let mut cover = Vec::with_capacity(rw * rh);
        for y in 0..rh {
            for x in 0..rw {
                let d = grid[(y + reach as usize) * w + x + reach as usize].sqrt();
                cover.push(cover_of(d));
            }
        }
        Self { rect, cover }
    }

    /// The border's cover at picture pixel `(x, y)`, 0 outside the rectangle.
    #[must_use]
    pub fn at(&self, x: u32, y: u32) -> f32 {
        let [x0, y0, x1, y1] = self.rect;
        if x < x0 || y < y0 || x >= x1 || y >= y1 {
            return 0.0;
        }
        self.cover[((y - y0) * (x1 - x0) + (x - x0)) as usize]
    }
}

#[cfg(test)]
#[path = "apply_layer_effects_check_behavior.rs"]
mod tests;
