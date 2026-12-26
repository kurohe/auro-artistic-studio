//! Gathering a picture's layers for compositing: what each one shows
//! (pixels, paper or a correction) and how (its style, mask, camera and
//! effects), and which tiles of the picture it has anything in.

use std::collections::HashSet;

use sue_core::{Document, EntityId, LayerContent, PixelFormat, RasterTile2D, Value};
use sue_model::picture::{self, LayerKind, LayerStyle};

use super::{Compositor, FrameView, LiveStroke, RenderOptions, split};

/// A correction layer's change, ready for every pixel: a table a channel
/// for corrections that treat channels apart, else the filter itself.
pub(super) enum Correction {
    Table(Box<[[u8; 256]; 3]>),
    Pixel(Box<crate::filters::Filter>),
}

impl Correction {
    fn of(filter: crate::filters::Filter) -> Self {
        if filter.per_channel() {
            let mut table = Box::new([[0_u8; 256]; 3]);
            for value in 0..=255_u8 {
                let out = filter.point([value, value, value, 255], 0, 0);
                for channel in 0..3 {
                    table[channel][usize::from(value)] = out[channel];
                }
            }
            Self::Table(table)
        } else {
            Self::Pixel(Box::new(filter))
        }
    }

    /// `rgb` (straight, 0 to 1) corrected.
    pub(super) fn apply(&self, rgb: [f32; 3]) -> [f32; 3] {
        let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        match self {
            Self::Table(table) => [0, 1, 2]
                .map(|channel| f32::from(table[channel][usize::from(byte(rgb[channel]))]) / 255.0),
            Self::Pixel(filter) => {
                let out = filter.point([byte(rgb[0]), byte(rgb[1]), byte(rgb[2]), 255], 0, 0);
                [0, 1, 2].map(|channel| f32::from(out[channel]) / 255.0)
            }
        }
    }
}

pub(super) enum Source<'a> {
    Paper([f32; 3]),
    /// A correction layer: it changes the picture below it.
    Correction(Correction),
    Raster {
        raster: &'a RasterTile2D,
        offset: [i64; 2],
    },
    /// A folder that is not Through: its members composited on their own,
    /// bottom first, then laid on as one layer.
    Group(Vec<Layer<'a>>),
    /// A fill layer: one color (straight RGBA) everywhere.
    Solid([f32; 4]),
    /// An image material layer: its image, placed.
    Material {
        image: &'a RasterTile2D,
        place: crate::doc::Placement,
    },
}

pub(super) struct Layer<'a> {
    /// The layer's id (none for a thumbnail's stand-in).
    pub(super) id: Option<EntityId>,
    pub(super) source: Source<'a>,
    pub(super) style: LayerStyle,
    /// Drawn toward this color by this much (onion skin), keeping its
    /// alpha.
    pub(super) tint: Option<([f32; 3], f32)>,
    /// The layer mask: its cover is how much shows (see
    /// [`crate::doc::cover`]).
    pub(super) mask: Option<&'a RasterTile2D>,
    /// The picture pixel where the mask's top left sits.
    pub(super) mask_offset: [i64; 2],
    /// Seen through a camera: where each picture pixel looks on the layer.
    pub(super) warp: Option<[f32; 6]>,
    /// Its Layer Property effects.
    pub(super) effects: crate::effects::Effects,
    /// Its border's cover over the rectangle being drawn.
    pub(super) edge: Option<crate::effects::Edge>,
    /// Its watercolor edge over the rectangle: how near the paint's edge.
    pub(super) rim: Option<crate::effects::Edge>,
    /// Its extracted lines over the rectangle.
    pub(super) lines: Option<crate::effects::Lines>,
    /// Which tiles of the picture it has pixels in, when known for its
    /// current pixels.
    pub(super) occupancy: Option<std::sync::Arc<Occupancy>>,
    /// The stroke being painted on it, not in its pixels yet.
    pub(super) live: Option<std::sync::Arc<dyn LiveStroke>>,
}

impl<'a> Layer<'a> {
    /// A layer showing `source` as it is, with `style`: no mask, camera,
    /// tint or effect.
    pub(super) fn new(source: Source<'a>, style: LayerStyle) -> Self {
        Self {
            id: None,
            source,
            style,
            tint: None,
            mask: None,
            mask_offset: style.offset,
            warp: None,
            effects: crate::effects::Effects::default(),
            edge: None,
            rim: None,
            lines: None,
            occupancy: None,
            live: None,
        }
    }
}

/// Side of an [`Occupancy`] tile.
const OCCUPANCY_TILE: u32 = 64;

/// Which 64 pixel tiles of the picture a layer has any pixel in (alpha
/// above 0), so compositing passes over its empty ones with a bit test.
#[derive(Debug)]
pub(super) struct Occupancy {
    columns: u32,
    bits: Vec<u64>,
}

impl Occupancy {
    /// The tiles of a picture of `size` that `raster` (8-bit RGBA, placed
    /// at `offset`) covers with anything.
    fn of(raster: &RasterTile2D, offset: [i64; 2], size: [u32; 2]) -> Option<Self> {
        if raster.format() != PixelFormat::Rgba8 {
            return None;
        }
        let bytes = raster.bytes()?;
        let columns = size[0].div_ceil(OCCUPANCY_TILE);
        let rows = size[1].div_ceil(OCCUPANCY_TILE);
        let count = (columns * rows) as usize;
        let mut bits = vec![0_u64; count.div_ceil(64)];
        let (width, height) = (i64::from(raster.width()), i64::from(raster.height()));
        let stride = width as usize * 4;
        for ly in 0..height {
            let py = ly + offset[1];
            if py < 0 || py >= i64::from(size[1]) {
                continue;
            }
            let ty = py as u32 / OCCUPANCY_TILE;
            let row = &bytes[ly as usize * stride..(ly as usize + 1) * stride];
            // Picture x from the first column the layer reaches, tile by tile.
            let mut px = offset[0].max(0);
            let end = (offset[0] + width).min(i64::from(size[0]));
            while px < end {
                let tx = px as u32 / OCCUPANCY_TILE;
                let tile_end = (i64::from((tx + 1) * OCCUPANCY_TILE)).min(end);
                let index = (ty * columns + tx) as usize;
                if bits[index / 64] & (1 << (index % 64)) == 0 {
                    let from = (px - offset[0]) as usize * 4;
                    let to = (tile_end - offset[0]) as usize * 4;
                    if row[from..to].as_chunks::<4>().0.iter().any(|p| p[3] != 0) {
                        bits[index / 64] |= 1 << (index % 64);
                    }
                }
                px = tile_end;
            }
        }
        Some(Self { columns, bits })
    }

    /// `true` if the layer has any pixel in tile `index` (in rows from
    /// the top left), or the tile is not one of the picture's.
    pub(super) fn has_tile(&self, index: usize) -> bool {
        self.bits
            .get(index / 64)
            .is_none_or(|word| word & (1 << (index % 64)) != 0)
    }

    /// `true` if the layer has any pixel in the tile of picture pixel
    /// `(x, y)`.
    fn has(&self, x: u32, y: u32) -> bool {
        let index = ((y / OCCUPANCY_TILE) * self.columns + x / OCCUPANCY_TILE) as usize;
        self.bits
            .get(index / 64)
            .is_none_or(|word| word & (1 << (index % 64)) != 0)
    }
}

/// Works out the effects of `layers` that look at neighbors (border,
/// watercolor edge, extracted lines) over `rect`.
pub(super) fn prepare(layers: &mut [Layer<'_>], rect: [u32; 4]) {
    for layer in layers.iter_mut() {
        if !layer.style.visible {
            continue;
        }
        if let Source::Group(members) = &mut layer.source {
            prepare(members, rect);
            continue;
        }
        let alpha = |layer: &Layer<'_>, x: i64, y: i64| {
            if x < 0 || y < 0 {
                0.0
            } else {
                layer.sample(x as u32, y as u32)[3]
            }
        };
        if let Some((width, _)) = layer.effects.watercolor {
            // The watercolor edge: how near each pixel is to where the
            // paint stops, from inside.
            let rim = crate::effects::Edge::fading(|x, y| 1.0 - alpha(layer, x, y), rect, width);
            layer.rim = Some(rim);
        }
        if let Some((threshold, width)) = layer.effects.extract {
            let lines = crate::effects::Lines::build(
                |x, y| {
                    if x < 0 || y < 0 {
                        [0.0; 4]
                    } else {
                        layer.sample(x as u32, y as u32)
                    }
                },
                rect,
                threshold,
                width,
            );
            layer.lines = Some(lines);
        }
        let Some((width, _)) = layer.effects.border else {
            continue;
        };
        if width <= 0.0 {
            continue;
        }
        let edge = crate::effects::Edge::build(
            |x, y| {
                if x < 0 || y < 0 {
                    0.0
                } else {
                    layer.sample(x as u32, y as u32)[3]
                }
            },
            rect,
            width,
        );
        layer.edge = Some(edge);
    }
}

impl Layer<'_> {
    /// `true` when the layer has nothing at picture pixel `(x, y)`, known
    /// without reading it: its tile there is empty, and nothing it does
    /// (a camera, an effect, a border) could show there anyway.
    pub(super) fn empty_at(&self, x: u32, y: u32) -> bool {
        if let Source::Group(members) = &self.source {
            return members.iter().all(|member| member.empty_at(x, y));
        }
        matches!(self.source, Source::Raster { .. })
            && self.live.is_none()
            && self.warp.is_none()
            && self.effects.is_plain()
            && self
                .occupancy
                .as_ref()
                .is_some_and(|tiles| !tiles.has(x, y))
    }

    /// The layer's straight RGBA at picture pixel `(x, y)`, through its
    /// camera when it has one.
    pub(super) fn sample(&self, x: u32, y: u32) -> [f32; 4] {
        let Some(m) = self.warp else {
            return self.texel(i64::from(x), i64::from(y));
        };
        if !matches!(self.source, Source::Raster { .. }) {
            return self.texel(i64::from(x), i64::from(y));
        }
        // Bilinear, premultiplied, at the point the camera sees.
        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
        let (wx, wy) = (
            m[0] * px + m[1] * py + m[4] - 0.5,
            m[2] * px + m[3] * py + m[5] - 0.5,
        );
        let (x0, y0) = (wx.floor(), wy.floor());
        let (tx, ty) = (wx - x0, wy - y0);
        let mut sum = [0.0_f32; 4];
        for (dx, dy, weight) in [
            (0, 0, (1.0 - tx) * (1.0 - ty)),
            (1, 0, tx * (1.0 - ty)),
            (0, 1, (1.0 - tx) * ty),
            (1, 1, tx * ty),
        ] {
            let p = self.texel(x0 as i64 + dx, y0 as i64 + dy);
            for channel in 0..3 {
                sum[channel] += p[channel] * p[3] * weight;
            }
            sum[3] += p[3] * weight;
        }
        if sum[3] <= 0.0 {
            return [0.0; 4];
        }
        [
            sum[0] / sum[3],
            sum[1] / sum[3],
            sum[2] / sum[3],
            sum[3].min(1.0),
        ]
    }

    /// Where on the layer picture pixel `(x, y)` looks, to the nearest
    /// pixel (for its mask).
    pub(super) fn seen(&self, x: u32, y: u32) -> Option<(u32, u32)> {
        let Some(m) = self.warp else {
            return Some((x, y));
        };
        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
        let (wx, wy) = (m[0] * px + m[1] * py + m[4], m[2] * px + m[3] * py + m[5]);
        (wx >= 0.0 && wy >= 0.0).then_some((wx as u32, wy as u32))
    }

    /// The layer's straight RGBA at picture pixel `(x, y)`, as it is, with
    /// the stroke being painted on it.
    fn texel(&self, x: i64, y: i64) -> [f32; 4] {
        let own = self.own_texel(x, y);
        match (&self.live, &self.source) {
            (Some(live), Source::Raster { offset, .. }) => {
                live.over(x - offset[0], y - offset[1], own)
            }
            _ => own,
        }
    }

    /// The layer's straight RGBA at picture pixel `(x, y)`, from its own
    /// pixels.
    fn own_texel(&self, x: i64, y: i64) -> [f32; 4] {
        match &self.source {
            Source::Paper(rgb) => [rgb[0], rgb[1], rgb[2], 1.0],
            // A correction has no pixels of its own, and a folder's are
            // its members' (see `rows::fold`).
            Source::Correction(_) | Source::Group(_) => [0.0; 4],
            Source::Solid(rgba) => *rgba,
            Source::Material { image, place } => material_texel(image, place, x, y),
            Source::Raster { raster, offset } => {
                let lx = x - offset[0];
                let ly = y - offset[1];
                if lx < 0
                    || ly < 0
                    || lx >= i64::from(raster.width())
                    || ly >= i64::from(raster.height())
                {
                    return [0.0; 4];
                }
                let index = ly as usize * raster.width() as usize + lx as usize;
                match raster.format() {
                    PixelFormat::Rgba8 => raster.bytes().map_or([0.0; 4], |bytes| {
                        let p = &bytes[index * 4..index * 4 + 4];
                        [
                            f32::from(p[0]) / 255.0,
                            f32::from(p[1]) / 255.0,
                            f32::from(p[2]) / 255.0,
                            f32::from(p[3]) / 255.0,
                        ]
                    }),
                    PixelFormat::Gray8 => raster.bytes().map_or([0.0; 4], |bytes| {
                        let value = f32::from(bytes[index]) / 255.0;
                        [value, value, value, 1.0]
                    }),
                    PixelFormat::RgbaF32 => raster.f32_samples().map_or([0.0; 4], |samples| {
                        let p = &samples[index * 4..index * 4 + 4];
                        [p[0], p[1], p[2], p[3]].map(|value| value.clamp(0.0, 1.0))
                    }),
                }
            }
        }
    }
}

pub(super) fn gather(document: &Document, options: RenderOptions) -> Vec<Layer<'_>> {
    gather_view(document, options, None)
}

/// What every layer of a gather needs to know.
struct Gathering<'a, 'v> {
    document: &'a Document,
    options: RenderOptions,
    view: Option<&'v FrameView>,
    dpi: f64,
}

/// What the folders around a layer pass on to it.
struct Around {
    /// No folder around it is hidden.
    visible: bool,
    /// The opacity of the Through folders up to the first folder that is
    /// composited on its own.
    opacity: f32,
    /// The effects of the nearest folder with a layer color on.
    color: crate::effects::Effects,
}

impl Around {
    /// `style` as these folders pass it on.
    fn pass(&self, style: &mut LayerStyle) {
        style.visible &= self.visible;
        style.opacity *= self.opacity;
    }
}

/// One layer of the stack (not a folder), ready to composite.
fn gather_layer<'a>(
    layer: &'a sue_core::Layer,
    around: &Around,
    how: &Gathering<'a, '_>,
) -> Option<Layer<'a>> {
    let mut style = LayerStyle::of(layer);
    if let Some(opacity) = how.view.and_then(|view| view.opacity_of(layer.id)) {
        style.opacity = opacity;
    }
    around.pass(&mut style);
    let mut tint = None;
    let mut placed = None;
    if let Some(view) = how.view
        && view.hidden.contains(&layer.id)
    {
        match view.onion.iter().find(|skin| skin.cel == layer.id) {
            Some(skin) => {
                style.opacity *= skin.opacity;
                tint = Some((skin.color, skin.tint));
                placed = skin.place;
                if skin.force {
                    style.visible = true;
                }
            }
            None => style.visible = false,
        }
    }
    if style.draft && !how.options.drafts {
        style.visible = false;
    }
    let source = match LayerKind::of(layer) {
        LayerKind::Raster => match &layer.content {
            LayerContent::Raster(raster) => Source::Raster {
                raster,
                offset: style.offset,
            },
            _ => return None,
        },
        LayerKind::Paper => {
            if !how.options.paper {
                style.visible = false;
            }
            let color = picture::paper_color(layer).to_space(sue_core::ColorSpace::Srgb);
            Source::Paper(color.rgb)
        }
        LayerKind::Other => match crate::doc::live_kind(layer) {
            Some(crate::doc::FILL_LAYER) => {
                let color = match layer.properties.get(crate::doc::FILL_COLOR) {
                    Some(Value::Color(color)) => {
                        let srgb = color.to_space(sue_core::ColorSpace::Srgb);
                        [srgb.rgb[0], srgb.rgb[1], srgb.rgb[2], srgb.alpha]
                    }
                    _ => [1.0; 4],
                };
                Source::Solid(color)
            }
            Some(crate::doc::MATERIAL_LAYER) => Source::Material {
                image: crate::doc::material_image(how.document, layer.id)?,
                place: crate::doc::Placement::of(layer),
            },
            Some(crate::doc::CORRECTION) => {
                let filter = layer
                    .properties
                    .get(crate::doc::CORRECTION_FILTER)
                    .and_then(Value::as_str)
                    .and_then(crate::filters::Filter::from_text)?;
                Source::Correction(Correction::of(filter))
            }
            // Text and comic layers carry a kind but show their own pixels.
            _ => match &layer.content {
                LayerContent::Raster(raster) => Source::Raster {
                    raster,
                    offset: style.offset,
                },
                _ => return None,
            },
        },
    };
    // Seen through the camera and keyed folders around it and its own
    // keyframes.
    let warp = placed.or_else(|| how.view?.warp(how.document, layer.id));
    let effects = if matches!(source, Source::Raster { .. }) {
        let mut effects = crate::effects::Effects::of(layer, how.dpi);
        if effects.color.is_none() {
            effects.color = around.color.color;
            effects.sub_color = around.color.sub_color;
        }
        // Shown in its palette color, the picture itself unchanged.
        if effects.color.is_none()
            && how.view.is_some_and(|view| view.palette_colors)
            && let Some(Value::Color(color)) = layer.properties.get(crate::doc::PALETTE_COLOR)
        {
            effects.color = Some(color.to_space(sue_core::ColorSpace::Srgb).rgb);
        }
        effects
    } else {
        crate::effects::Effects::default()
    };
    Some(Layer {
        id: Some(layer.id),
        tint,
        warp,
        effects,
        ..Layer::new(source, style)
    })
}

/// A folder composited on its own, holding `members`: laid on as one
/// layer with the folder's visibility, opacity, mode, clipping and mask.
fn gather_group<'a>(
    folder: &sue_core::Layer,
    members: Vec<Layer<'a>>,
    around: &Around,
    how: &Gathering<'a, '_>,
) -> Layer<'a> {
    let mut style = LayerStyle::of(folder);
    style.blend = crate::doc::folder_blend(how.document, folder.id);
    style.offset = [0, 0];
    if let Some(opacity) = how.view.and_then(|view| view.opacity_of(folder.id)) {
        style.opacity = opacity;
    }
    around.pass(&mut style);
    if how
        .view
        .is_some_and(|view| view.hidden.contains(&folder.id))
    {
        style.visible = false;
    }
    if style.draft && !how.options.drafts {
        style.visible = false;
    }
    Layer {
        id: Some(folder.id),
        ..Layer::new(Source::Group(members), style)
    }
}

/// A layer in Mask mode, met while gathering: the layers gathered so far
/// in its folder (`stack` from `floor` up, the picture's paper excepted)
/// become one group that the layer's pixels mask, by their opacity, and
/// the layer itself is not drawn. Hidden, it masks nothing. Answers
/// `false` for a layer with no pixels to mask by, which is gathered as
/// any other.
fn mask_below<'a>(
    layer: &'a sue_core::Layer,
    stack: &mut Vec<Layer<'a>>,
    floor: usize,
    nested: bool,
    around: &Around,
    how: &Gathering<'a, '_>,
) -> bool {
    let LayerContent::Raster(raster) = &layer.content else {
        return false;
    };
    // A fill or a correction layer holds no pixels of its own.
    if matches!(
        crate::doc::live_kind(layer),
        Some(crate::doc::FILL_LAYER | crate::doc::CORRECTION)
    ) {
        return false;
    }
    let mut style = LayerStyle::of(layer);
    around.pass(&mut style);
    if how.view.is_some_and(|view| view.hidden.contains(&layer.id)) {
        style.visible = false;
    }
    if !style.visible {
        return true;
    }
    // The layers below it that are in its folder (or, with none around
    // it, the whole stack). In a folder, an earlier mask's group (it has
    // no id) ends them.
    let mut start = stack.len();
    while start > floor && (!nested || stack[start - 1].id.is_some()) {
        start -= 1;
    }
    // The paper is what the picture stands on, not something to mask.
    while start < stack.len() && matches!(stack[start].source, Source::Paper(_)) {
        start += 1;
    }
    if start == stack.len() {
        return true;
    }
    let offset = style.offset;
    style.blend = sue_model::BlendMode::Normal;
    style.opacity = 1.0;
    style.clip = false;
    style.draft = false;
    style.offset = [0, 0];
    let members = stack.split_off(start);
    stack.push(Layer {
        mask: Some(raster),
        mask_offset: offset,
        ..Layer::new(Source::Group(members), style)
    });
    true
}

/// Gathers `layers`, the layers of one folder (or of the picture, with
/// `nested` unset), onto `stack`.
fn gather_into<'a>(
    layers: &'a [sue_core::Layer],
    stack: &mut Vec<Layer<'a>>,
    nested: bool,
    around: &Around,
    how: &Gathering<'a, '_>,
) {
    // Where this folder's layers begin in the stack.
    let floor = stack.len();
    for layer in layers {
        if let LayerContent::Folder(inside) = &layer.content {
            let mut style = LayerStyle::of(layer);
            if let Some(opacity) = how.view.and_then(|view| view.opacity_of(layer.id)) {
                style.opacity = opacity;
            }
            // Through (the default) or composited on its own.
            let isolated =
                crate::doc::folder_blend(how.document, layer.id) != sue_model::BlendMode::Through;
            let own = crate::effects::Effects::of(layer, how.dpi);
            let within = Around {
                visible: around.visible && style.visible,
                opacity: if isolated {
                    1.0
                } else {
                    around.opacity * style.opacity
                },
                color: if own.color.is_some() {
                    own
                } else {
                    around.color
                },
            };
            if isolated {
                let mut members = Vec::new();
                gather_into(inside, &mut members, true, &within, how);
                if !members.is_empty() {
                    stack.push(gather_group(layer, members, around, how));
                }
            } else {
                gather_into(inside, stack, true, &within, how);
            }
            continue;
        }
        if crate::doc::is_masking(how.document, layer.id)
            && mask_below(layer, stack, floor, nested, around, how)
        {
            // With Switch Using Layer Color on, a mask shows itself too:
            // drawn in its layer color over the layers it masks.
            let tinted = layer
                .properties
                .get(crate::effects::COLOR)
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if tinted && let Some(layer) = gather_layer(layer, around, how) {
                stack.push(layer);
            }
            continue;
        }
        if let Some(layer) = gather_layer(layer, around, how) {
            stack.push(layer);
        }
    }
}

/// The layers of `document`, bottom first, ready to composite: each folder
/// that is not Through becomes one layer holding its members (see
/// [`Source::Group`]), and a Through folder's layers stay in the stack
/// the folder is in, passed its visibility, opacity and mask.
pub(super) fn gather_view<'a>(
    document: &'a Document,
    options: RenderOptions,
    view: Option<&FrameView>,
) -> Vec<Layer<'a>> {
    let how = Gathering {
        document,
        options,
        view,
        dpi: document
            .properties
            .get(picture::DPI)
            .and_then(Value::as_f64)
            .unwrap_or(72.0),
    };
    let around = Around {
        visible: true,
        opacity: 1.0,
        color: crate::effects::Effects::default(),
    };
    let mut stack = Vec::new();
    gather_into(&document.layers, &mut stack, false, &around, &how);
    stack
}

impl Compositor {
    /// Gives `layers` the occupancy kept for their current pixels. With
    /// `find`, layers without one get it worked out (on every core), as a
    /// full composite does; a stroke's refresh does not, so the layer being
    /// painted is read everywhere.
    pub(super) fn attach(&mut self, layers: &mut [Layer<'_>], find: bool) {
        let mut all = Vec::new();
        every_layer(layers, &mut all);
        if let Some(sketch) = self.sketch {
            for layer in &mut all {
                if layer.id == Some(sketch) {
                    layer.style.opacity *= 0.5;
                    layer.tint = Some(([0.5; 3], 1.0));
                    // No layer color a folder hands down.
                    layer.effects = crate::effects::Effects::default();
                }
            }
        }
        if let Some(live) = &self.live {
            for layer in &mut all {
                if layer.id == Some(live.layer()) {
                    layer.live = Some(live.clone());
                }
            }
        }
        let size = self.size;
        let mut missing = Vec::new();
        for (index, layer) in all.iter_mut().enumerate() {
            let (Some(id), Source::Raster { raster, offset }) = (layer.id, &layer.source) else {
                continue;
            };
            // By the pixels' own revisions: a new name or a lock does not
            // make the layer be read again.
            let revision = pixel_stamp(raster);
            match self.occupancy.get(&id) {
                Some((seen, at, tiles)) if *seen == revision && at == offset => {
                    layer.occupancy = Some(tiles.clone());
                }
                _ if find => missing.push((index, id, revision, *raster, *offset)),
                _ => {}
            }
        }
        let rasters: Vec<(&RasterTile2D, [i64; 2])> = missing
            .iter()
            .map(|(_, _, _, raster, offset)| (*raster, *offset))
            .collect();
        let found: Vec<Option<Occupancy>> = split(&rasters, |(raster, offset)| {
            Occupancy::of(raster, *offset, size)
        });
        for ((index, id, revision, _, offset), tiles) in missing.into_iter().zip(found) {
            if let Some(tiles) = tiles {
                let tiles = std::sync::Arc::new(tiles);
                all[index].occupancy = Some(tiles.clone());
                self.occupancy.insert(id, (revision, offset, tiles));
            }
        }
        // Layers that are gone keep nothing.
        let present: HashSet<EntityId> = all.iter().filter_map(|layer| layer.id).collect();
        self.occupancy.retain(|id, _| present.contains(id));
    }
}

/// A number that changes whenever `raster`'s pixels may have.
fn pixel_stamp(raster: &RasterTile2D) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (raster.width(), raster.height()).hash(&mut hasher);
    raster.tile_revisions().hash(&mut hasher);
    hasher.finish()
}

/// Every layer of `layers` with pixels of its own, the members of
/// folders included, into `out`.
fn every_layer<'s, 'a>(layers: &'s mut [Layer<'a>], out: &mut Vec<&'s mut Layer<'a>>) {
    for layer in layers {
        if !matches!(layer.source, Source::Group(_)) {
            out.push(layer);
        } else if let Source::Group(members) = &mut layer.source {
            every_layer(members, out);
        }
    }
}

/// An image material's straight RGBA at picture pixel `(x, y)`: bilinear
/// between the image pixels it looks at, clear off the image unless it
/// tiles.
fn material_texel(image: &RasterTile2D, place: &crate::doc::Placement, x: i64, y: i64) -> [f32; 4] {
    let size = [image.width(), image.height()];
    if size[0] == 0 || size[1] == 0 || image.format() != PixelFormat::Rgba8 {
        return [0.0; 4];
    }
    let Some(bytes) = image.bytes() else {
        return [0.0; 4];
    };
    let [u, v] = place.look(size, x as f32 + 0.5, y as f32 + 0.5);
    let (u, v) = (u - 0.5, v - 0.5);
    let (x0, y0) = (u.floor(), v.floor());
    let (tx, ty) = (u - x0, v - y0);
    let texel = |ix: i64, iy: i64| -> [f32; 4] {
        let (w, h) = (i64::from(size[0]), i64::from(size[1]));
        let (ix, iy) = if place.tile {
            (ix.rem_euclid(w), iy.rem_euclid(h))
        } else if ix < 0 || iy < 0 || ix >= w || iy >= h {
            return [0.0; 4];
        } else {
            (ix, iy)
        };
        let at = (iy as usize * size[0] as usize + ix as usize) * 4;
        let p = &bytes[at..at + 4];
        [0, 1, 2, 3].map(|channel| f32::from(p[channel]) / 255.0)
    };
    let mut sum = [0.0_f32; 4];
    for (dx, dy, weight) in [
        (0, 0, (1.0 - tx) * (1.0 - ty)),
        (1, 0, tx * (1.0 - ty)),
        (0, 1, (1.0 - tx) * ty),
        (1, 1, tx * ty),
    ] {
        let p = texel(x0 as i64 + dx, y0 as i64 + dy);
        for channel in 0..3 {
            sum[channel] += p[channel] * p[3] * weight;
        }
        sum[3] += p[3] * weight;
    }
    if sum[3] <= 0.0 {
        return [0.0; 4];
    }
    [
        sum[0] / sum[3],
        sum[1] / sum[3],
        sum[2] / sum[3],
        sum[3].min(1.0),
    ]
}
