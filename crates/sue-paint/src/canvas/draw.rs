//! The Pixtor tool: strokes on the `sue-draw` engine, drawn as vectors and
//! written to the layer as pixels when the pen lifts.
//!
//! Every pointer move adds dabs to a [`Fitter`] (smooth, tolerances
//! scaled to the brush). No pixel is written before the pen lifts: the
//! canvas shows the simplified line, through a pixel filter for small brushes
//! and as a plain vector from [`PIXEL_FILTER_BELOW`] up
//! ([`paint_preview`](DrawStroke::paint_preview)). Lifting finishes
//! and simplifies the line and writes its pixels to the layer as one undo
//! step; no vector is kept.
//!
//! Left to the old engine (the press falls through to it): the eraser and
//! the transparent color.

use std::collections::HashMap;
use std::sync::Arc;

use egui::epaint::Mesh;
use egui::{Color32, Painter, Pos2, Rect, Shape};
use sue_brush::input::{Device, Kind, Pipeline, Sample, Settings as InputSettings};
use sue_draw::{Dab, FittedLine, Fitter, IRect, Mode, Settings, Span, Vec2};
use sue_model::BrushPreset;
use sue_model::brush::{BrushRegistry, param};
use sue_wm::AppletContext;

use crate::studio::{Gesture, SuePaint, TextureTile};
use crate::tools::SubTool;

/// The distance between dabs as a share of the brush size, and the least it
/// goes down to (one picture pixel). The line is a vector fitted to the
/// pointer, so a big brush needs no more dabs per brush width than a small
/// one: spacing follows the size and the cost does not grow with it.
const STEP_PER_SIZE: f32 = 0.05;

/// The distance between the dabs laid along a move for a brush `size` across,
/// in picture pixels.
fn dab_step(size: f32) -> f32 {
    (size * STEP_PER_SIZE).max(1.0)
}

/// The fit's position and radius tolerance, as a share of the brush size.
/// `FIT_FLOOR` is what a stroke keeps to the pen at no Stabilization,
/// `FIT_LOOSE` what it may stray at full Stabilization. Both only go down to
/// a quarter of a pixel, which is all a one-pixel line needs.
const FIT_FLOOR: f32 = 0.01;
const FIT_LOOSE: f32 = 0.075;
/// The finest fit, in pixels.
const FIT_LEAST: f32 = 0.25;

/// The share of the brush size the preview's flat pieces may stray from the
/// curve, and the least of that, in pixels.
const PREVIEW_PER_SIZE: f32 = 0.02;
const PREVIEW_LEAST: f32 = 0.5;

/// The most a simplified line may stray from the drawn one, as a share of
/// the brush width at that knot (its radius, for the width of the stroke).
/// 30% off is 70% on: however far Simplify is pushed, the line is at least
/// 70% true to what was drawn.
const MAX_DRIFT: f32 = 0.30;

/// The most Simplify can be, in percent.
const SIMPLIFY_MAX: f32 = 100.0;

/// Simplify percent for each pixel of brush size.
const SIMPLIFY_PER_PIXEL: f32 = 0.75;
/// The least and the most Simplify a brush size gives, in percent.
const SIMPLIFY_RANGE: (f32, f32) = (15.0, 70.0);

/// The Simplify (percent) for a brush `size` across: it grows with the size,
/// within [`SIMPLIFY_RANGE`].
fn dynamic_amount(size: f32) -> f32 {
    (size * SIMPLIFY_PER_PIXEL).clamp(SIMPLIFY_RANGE.0, SIMPLIFY_RANGE.1)
}

/// The fit a stroke of a brush `size` across is drawn with: smooth mode,
/// and position and radius may be off by a share of the brush's radius
/// (never under the pixel accuracy a thin line needs). The pixels are made at lift (see
/// `draw_release`), by the same rule.
///
/// `steady` is Stabilization, 0 (keeps to what was drawn) to 1.
fn live_settings(size: f32, steady: f32) -> Settings {
    // Every tolerance is a share of the brush, with a pixel's worth as the
    // floor for thin brushes only: nothing is capped from above, so the
    // centerline of a big brush has as few knots, per brush width, as a
    // small one.
    let floor = (size * FIT_FLOOR).max(FIT_LEAST);
    let loose = (size * FIT_LOOSE).max(floor);
    let tol = floor + (loose - floor) * steady;
    Settings { pos_tol: tol, rad_tol: tol, ..Settings::smooth() }
}

/// `source` with fewer knots. Simplify `amount` is a strength from 0 to
/// [`SIMPLIFY_MAX`] percent, and what it allows is a share of the brush:
/// how far a knot may be from the line without it is a share of the knot's
/// own radius, so the bigger the brush (and the harder the pen pressed) the
/// more is simplified. The strength is taken to the square root, so the
/// slider does most of its work in its first part: a quarter of the way
/// is already half of what it can do. At the top the line may be off by
/// [`MAX_DRIFT`] of the brush width and no more, which keeps it 70% true.
fn simplify_line(source: &FittedLine, amount: f32) -> FittedLine {
    let strength = (amount / SIMPLIFY_MAX).clamp(0.0, 1.0);
    if strength <= 0.0 {
        return source.clone();
    }
    let drift = MAX_DRIFT * strength.sqrt();
    // The share of the radius: a share of the width is twice a share of
    // the radius for position, one for the radius itself.
    source.simplified_relative(2.0 * drift, drift)
}

/// Brushes under this size across are previewed through the pixel filter;
/// from it up the preview is the plain vector.
const PIXEL_FILTER_BELOW: f32 = 50.0;

/// The starting and ending of a simulated pen stroke, in pixels, as the
/// brush engine's tapered brushes have them.
const MOUSE_TAPER: f32 = 20.0;

/// The brush engine's own pipeline for a mouse's stroke `size` across: its
/// starting and ending thin the line, longer the quicker the mouse moves.
fn mouse_pressure(size: f32) -> Pipeline {
    let mut preset = BrushPreset::default();
    preset.set(param::SIZE, size);
    preset.taper.start = MOUSE_TAPER;
    preset.taper.end = MOUSE_TAPER;
    preset.taper.by_speed = true;
    preset.taper.size = true;
    preset.taper.opacity = false;
    Pipeline::new(&preset, &BrushRegistry::standard(), InputSettings::new(Device::MOUSE))
}

/// Sorts the runs by row and joins those that overlap, so that no pixel
/// is painted twice by a see-through stroke.
fn joined(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_unstable();
    spans.dedup_by(|next, kept| {
        let joins = next.y == kept.y && next.x0 <= kept.x1;
        if joins {
            kept.x1 = kept.x1.max(next.x1);
        }
        joins
    });
    spans
}

/// `color` at `opacity` laid over one straight-alpha RGBA pixel.
fn lay_over(pixel: &mut [u8], color: [u8; 3], opacity: f32) {
    let under = f32::from(pixel[3]) / 255.0 * (1.0 - opacity);
    let alpha = opacity + under;
    if alpha <= 0.0 {
        return;
    }
    for (channel, over) in pixel.iter_mut().zip(color) {
        let mixed = (f32::from(over) * opacity + f32::from(*channel) * under) / alpha;
        *channel = mixed.round() as u8;
    }
    pixel[3] = (alpha * 255.0).round() as u8;
}

/// What a segment's pixel rows depend on: its curve, radii and whether it
/// ends the line.
type SegmentKey = [u32; 11];

/// How much of each pixel in a box the stroke covers, 0 to 1.
struct Coverage {
    x0: usize,
    y0: usize,
    w: usize,
    h: usize,
    mask: Vec<f32>,
}

/// The stroke's runs as a coverage mask with its edge softened by `blur`
/// pixels.
fn coverage([width, height]: [u32; 2], spans: &[Span], blur: f32) -> Option<Coverage> {
    // Two box passes of this radius reach about `blur` pixels.
    let r = (blur / 2.0).round() as i64;
    let pad = 2 * r;
    let edge = |v: Option<i64>, max: u32| v.unwrap_or(0).clamp(0, i64::from(max));
    let x0 = edge(spans.iter().map(|s| i64::from(s.x0) - pad).min(), width);
    let x1 = edge(spans.iter().map(|s| i64::from(s.x1) + pad).max(), width);
    let y0 = edge(spans.iter().map(|s| i64::from(s.y) - pad).min(), height);
    let y1 = edge(spans.iter().map(|s| i64::from(s.y) + 1 + pad).max(), height);
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
    if w == 0 || h == 0 {
        return None;
    }
    let mut mask = vec![0.0_f32; w * h];
    for span in spans {
        let y = i64::from(span.y) - y0;
        if y < 0 || y >= h as i64 {
            continue;
        }
        for x in i64::from(span.x0).max(x0)..i64::from(span.x1).min(x1) {
            mask[y as usize * w + (x - x0) as usize] = 1.0;
        }
    }
    let r = r as usize;
    if r > 0 {
        // Rows, then columns, twice over, by running sums.
        let mut line = Vec::new();
        for _ in 0..2 {
            for (count, len, step, next) in [(h, w, 1, w), (w, h, w, 1)] {
                for n in 0..count {
                    let at = n * next;
                    line.clear();
                    line.extend((0..len).map(|i| mask[at + i * step]));
                    let mut sum: f32 = line.iter().take(r).sum();
                    for i in 0..len {
                        sum += line.get(i + r).copied().unwrap_or(0.0);
                        if i > r {
                            sum -= line[i - r - 1];
                        }
                        mask[at + i * step] = sum / (2 * r + 1) as f32;
                    }
                }
            }
        }
    }
    Some(Coverage { x0: x0 as usize, y0: y0 as usize, w, h, mask })
}

/// `color` at `opacity` laid over `pixels` where `cover` says.
fn lay_soft(pixels: &mut [u8], width: u32, cover: &Coverage, color: [u8; 3], opacity: f32) {
    for (i, &c) in cover.mask.iter().enumerate() {
        if c <= 1e-3 {
            continue;
        }
        let (x, y) = (cover.x0 + i % cover.w, cover.y0 + i / cover.w);
        let at = (y * width as usize + x) * 4;
        lay_over(&mut pixels[at..at + 4], color, opacity * c.min(1.0));
    }
}

/// Lays `tile` on top of what the stroke painted, tiled along the line: a
/// pixel's place on the tile is how far along the line its nearest point
/// is (arc length) and how far to its side, so the picture turns with the
/// stroke. One tile is `scale` pixels across. Where the picture is clear
/// the stroke shows through; where it is not it is laid over the stroke
/// by its own color, as much as the stroke covers there and `opacity`.
fn lay_texture(
    pixels: &mut [u8],
    width: u32,
    cover: &Coverage,
    line: &FittedLine,
    tile: &TextureTile,
    scale: f32,
    opacity: f32,
) {
    let (w, h) = (cover.w, cover.h);
    let scale = scale.max(1.0);
    let (ox, oy) = (cover.x0 as f32, cover.y0 as f32);
    // For each pixel: the squared distance to the line's nearest piece, and
    // where along it and aside it that is.
    let mut best = vec![f32::INFINITY; w * h];
    let mut along = vec![0.0_f32; w * h];
    let mut aside = vec![0.0_f32; w * h];
    let mut walked = 0.0_f32;
    let mut pieces = line.polyline(0.25);
    if pieces.is_empty() {
        // A dot: one piece of no length at its knot.
        if let Some(k) = line.knots().first() {
            pieces.push((k.pos, k.radius, k.pos, k.radius));
        }
    }
    for (a, ra, b, rb) in pieces {
        let d = b - a;
        let len2 = d.len2();
        let len = len2.sqrt();
        let reach = ra.max(rb) + 2.0;
        let lo = |v: f32, o: f32| (v - reach - o).floor().max(0.0) as usize;
        let hi = |v: f32, o: f32, max: usize| ((v + reach - o).ceil().max(0.0) as usize + 1).min(max);
        let (px0, px1) = (lo(a.x.min(b.x), ox), hi(a.x.max(b.x), ox, w));
        let (py0, py1) = (lo(a.y.min(b.y), oy), hi(a.y.max(b.y), oy, h));
        for py in py0..py1 {
            for px in px0..px1 {
                let i = py * w + px;
                if cover.mask[i] <= 1e-3 {
                    continue;
                }
                let p = Vec2::new(ox + px as f32 + 0.5, oy + py as f32 + 0.5);
                let t = if len2 > 1e-8 { (d.dot(p - a) / len2).clamp(0.0, 1.0) } else { 0.0 };
                let near = a + d * t;
                let gap = p - near;
                let d2 = gap.len2();
                if d2 >= best[i] {
                    continue;
                }
                best[i] = d2;
                along[i] = walked + t * len;
                // Which side of the line: the sign of the cross product.
                let side = if len > 1e-4 && d.x * (p.y - a.y) - d.y * (p.x - a.x) < 0.0 {
                    -1.0
                } else {
                    1.0
                };
                aside[i] = side * d2.sqrt();
            }
        }
        walked += len;
    }
    for (i, &c) in cover.mask.iter().enumerate() {
        if c <= 1e-3 || !best[i].is_finite() {
            continue;
        }
        let [r, g, b, a] = tile.sample(along[i] / scale, aside[i] / scale + 0.5);
        let alpha = opacity * c.min(1.0) * a;
        if alpha <= 0.0 {
            continue;
        }
        let (x, y) = (cover.x0 + i % w, cover.y0 + i / w);
        let at = (y * width as usize + x) * 4;
        let color = [r.round() as u8, g.round() as u8, b.round() as u8];
        lay_over(&mut pixels[at..at + 4], color, alpha);
    }
}

/// A Pixtor stroke under way.
#[derive(Debug)]
pub(crate) struct DrawStroke {
    /// Where the layer sits in the picture.
    offset: [i64; 2],
    fitter: Fitter,
    color: [u8; 3],
    /// How much the stroke covers what is under it, 0 to 1.
    opacity: f32,
    /// How soft the edge is (pixels).
    blur: f32,
    /// The brush size across, and whether pressure changes it.
    size: f32,
    by_pressure: bool,
    /// Sizes a mouse's stroke as a pen would (Smooth); none for a pen, or
    /// with Smooth off.
    simulated: Option<Box<Pipeline>>,
    /// The last dab's place and pressure (layer pixels).
    last: Option<(Vec2, f32)>,
    /// The layer pixels that are inside the picture.
    clip: IRect,
    /// The simplified line the preview draws.
    line: FittedLine,
    /// The pixel filter's rows for each segment of [`Self::line`] (small
    /// brushes), so only segments that changed are worked out again.
    rows: HashMap<SegmentKey, Vec<Span>>,
    /// The rows of a line of one dab.
    dot: Vec<Span>,
    /// Stabilization, 0 to 1: how far the line is fitted loosely and
    /// simplified.
    steady: f32,
    /// The stroke moved since [`Self::line`] was worked out.
    stale: bool,
    /// The picture in the Texture box when the pen came down, laid on top
    /// of the stroke when it lifts.
    texture: Option<Arc<TextureTile>>,
}

impl DrawStroke {
    /// Adds the dabs from the last place to `to`.
    fn feed(&mut self, to: Vec2, pressure: f32) {
        let pressure = if self.by_pressure { pressure } else { 1.0 };
        let Some((from, p0)) = self.last else {
            self.last = Some((to, pressure));
            self.fitter.push(Dab::from_pen(to, self.size, pressure));
            return;
        };
        let count = ((to - from).len() / dab_step(self.size)).ceil() as u32;
        for n in 1..=count {
            let t = n as f32 / count as f32;
            let at = from + (to - from) * t;
            let dab = Dab::from_pen(at, self.size, p0 + (pressure - p0) * t);
            self.fitter.push(dab);
        }
        self.last = Some((to, pressure));
    }

    /// Takes the pointer at `at`: with a simulated pen, through its
    /// pipeline, else straight to the dabs.
    fn take(&mut self, kind: Kind, at: Vec2, pressure: f32, time: f64) {
        match &mut self.simulated {
            Some(pipeline) => {
                pipeline.push(Sample::new(kind, [at.x, at.y], time));
                self.last = Some((at, 1.0));
            }
            None => self.feed(at, pressure),
        }
    }

    /// Fits the simulated stroke again from its points: the ending moves
    /// with the pointer, so dabs already laid change size.
    fn refit(&mut self) {
        let Some(pipeline) = &self.simulated else {
            return;
        };
        let points = pipeline.points();
        let mut fitter = Fitter::new(*self.fitter.settings());
        let mut last: Option<(Vec2, f32)> = None;
        for point in points {
            let to = Vec2::new(point.pos[0], point.pos[1]);
            let radius = 0.5 * point.size;
            let (from, r0) = last.unwrap_or((to, radius));
            let count = (((to - from).len() / dab_step(self.size)).ceil() as u32).max(1);
            for n in 1..=count {
                let t = n as f32 / count as f32;
                fitter.push(Dab {
                    center: from + (to - from) * t,
                    radius: r0 + (radius - r0) * t,
                });
            }
            last = Some((to, radius));
        }
        self.fitter = fitter;
    }

    /// The fitted line, simplified as far as Stabilization says.
    fn steadied(&self) -> FittedLine {
        simplify_line(self.fitter.line(), dynamic_amount(self.size) * self.steady)
    }

    /// Simplifies [`Self::line`] again, at most once a frame however often
    /// the pen reports. No pixels are worked out until the pen lifts.
    pub(crate) fn refresh(&mut self) {
        if std::mem::take(&mut self.stale) {
            self.refit();
            self.line = self.steadied();
            if self.pixel_preview() {
                self.filter();
            }
        }
    }

    /// Small brushes are previewed by their pixels, and so is every
    /// see-through stroke: the vector's pieces overlap and would darken.
    fn pixel_preview(&self) -> bool {
        self.size < PIXEL_FILTER_BELOW || self.opacity < 1.0
    }

    /// Brings [`Self::rows`] up to date with [`Self::line`].
    fn filter(&mut self) {
        let line = self.line.clone().with_mode(Mode::Pixel);
        let mut old = std::mem::take(&mut self.rows);
        for i in 0..line.segment_count() {
            let c = line.cubic(i);
            let mut key = [0; 11];
            let parts = c.p.iter().flat_map(|p| [p.x, p.y]).chain(c.r);
            for (slot, value) in key.iter_mut().zip(parts) {
                *slot = value.to_bits();
            }
            key[10] = u32::from(i + 1 == line.segment_count());
            let rows = old
                .remove(&key)
                .unwrap_or_else(|| line.segment_spans(i, self.clip));
            self.rows.insert(key, rows);
        }
        self.dot = if line.segment_count() == 0 {
            line.pixel_spans(self.clip)
        } else {
            Vec::new()
        };
    }
}

impl DrawStroke {
    /// The stroke under way, shown through the pixel filter: the simplified
    /// line as a mesh of solid triangles, every vertex snapped to a corner of the
    /// picture's pixel grid. Nothing is cut into pixels or sent to a
    /// texture, so the cost follows the knots, not the brush size. `screen`
    /// takes a picture point to the screen.
    pub(crate) fn paint_preview(&self, painter: &Painter, screen: &impl Fn([f32; 2]) -> Pos2) {
        let [r, g, b] = self.color;
        let alpha = (self.opacity * 255.0).round() as u8;
        let color = Color32::from_rgba_unmultiplied(r, g, b, alpha);
        let (ox, oy) = (self.offset[0] as f32, self.offset[1] as f32);
        let mut mesh = Mesh::default();
        // Small brushes: the true pixel filter, flat rectangles over the
        // very pixels lifting will write.
        if self.pixel_preview() {
            let spans = self.rows.values().flatten().chain(&self.dot);
            for span in joined(spans.copied().collect()) {
                let (x0, x1) = (span.x0 as f32 + ox, span.x1 as f32 + ox);
                let (y0, y1) = (span.y as f32 + oy, span.y as f32 + 1.0 + oy);
                let base = mesh.vertices.len() as u32;
                for corner in [[x0, y0], [x1, y0], [x1, y1], [x0, y1]] {
                    mesh.colored_vertex(screen(corner), color);
                }
                mesh.add_triangle(base, base + 1, base + 2);
                mesh.add_triangle(base, base + 2, base + 3);
            }
            if !mesh.is_empty() {
                painter.add(Shape::mesh(mesh));
            }
            return;
        }
        // Big brushes: the vector as it is, no filter.
        let place = |p: Vec2| screen([p.x + ox, p.y + oy]);
        let quad = |mesh: &mut Mesh, p: [Vec2; 4]| {
            let base = mesh.vertices.len() as u32;
            for v in p {
                mesh.colored_vertex(place(v), color);
            }
            mesh.add_triangle(base, base + 1, base + 2);
            mesh.add_triangle(base, base + 2, base + 3);
        };
        let disc = |mesh: &mut Mesh, c: Vec2, r: f32| {
            let n = (r.ceil() as usize).clamp(8, 40);
            let base = mesh.vertices.len() as u32;
            mesh.colored_vertex(place(c), color);
            for k in 0..n {
                let a = k as f32 / n as f32 * std::f32::consts::TAU;
                mesh.colored_vertex(place(Vec2::new(c.x + r * a.cos(), c.y + r * a.sin())), color);
            }
            for k in 0..n as u32 {
                mesh.add_triangle(base, base + 1 + k, base + 1 + (k + 1) % n as u32);
            }
        };
        // A pixel line never thins below half a pixel across.
        let rad = |r: f32| r.max(0.5);
        let pieces = self.line.polyline((self.size * PREVIEW_PER_SIZE).max(PREVIEW_LEAST));
        let mut prev: Option<Vec2> = None;
        for (a, ra, b, rb) in &pieces {
            let (ra, rb) = (rad(*ra), rad(*rb));
            let d = *b - *a;
            let len = d.len();
            if len < 1e-4 {
                disc(&mut mesh, *a, ra);
                continue;
            }
            let dir = d * (1.0 / len);
            let n = Vec2::new(-dir.y, dir.x);
            quad(&mut mesh, [*a + n * ra, *b + n * rb, *b + n * -rb, *a + n * -ra]);
            // Two slabs that turn leave a wedge open between them, wide on a
            // big brush: round the start and the sharp turns, and close
            // every gentler join with a triangle on each side.
            match prev {
                Some(p) if p.x * dir.x + p.y * dir.y >= 0.97 => {
                    let m = Vec2::new(-p.y, p.x);
                    for side in [ra, -ra] {
                        let base = mesh.vertices.len() as u32;
                        for v in [*a, *a + m * side, *a + n * side] {
                            mesh.colored_vertex(place(v), color);
                        }
                        mesh.add_triangle(base, base + 1, base + 2);
                    }
                }
                _ => disc(&mut mesh, *a, ra),
            }
            prev = Some(dir);
        }
        if let Some((_, _, b, rb)) = pieces.last() {
            disc(&mut mesh, *b, rad(*rb));
        } else if let Some(k) = self.line.knots().first() {
            disc(&mut mesh, k.pos, rad(k.radius));
        }
        if !mesh.is_empty() {
            painter.add(Shape::mesh(mesh));
        }
    }
}

impl SuePaint {
    /// The Pixtor pressed. `false` when this stroke is the old engine's
    /// (see the module note); nothing was started then.
    pub(super) fn draw_press(
        &mut self,
        pos: Pos2,
        sub: &SubTool,
        viewport: Rect,
        size: [u32; 2],
        cx: &mut AppletContext<'_>,
    ) -> bool {
        if sub.tip.eraser || self.transparent {
            return false;
        }
        let Some(doc) = self.docs.get(self.active) else {
            return false;
        };
        let Ok(info) = self.drawable(&cx.world.arena) else {
            return false;
        };
        let mut size_across = sub.tip.size;
        if sub.tip.screen_size {
            size_across /= doc.view.zoom.max(0.01);
        }
        let steady = sub.stabilization.min(100) as f32 / 100.0;
        self.gesture = Some(Gesture::Draw(Box::new(DrawStroke {
            offset: info.style.offset,
            // Fitted as finely as the brush can show and no finer (see
            // `live_settings`), so a big brush has few knobs and a cheap
            // fit; Simplify is worked on the finished stroke (see
            // `dynamic_amount`) from this line.
            fitter: Fitter::new(live_settings(size_across.max(0.5), steady)),
            color: self.drawing_color(),
            opacity: sub.tip.opacity.clamp(0.0, 1.0),
            // The edge is as soft as Blur edge says; there is no Hardness.
            blur: sub.tip.blur,
            size: size_across.max(0.5),
            by_pressure: sub.tip.size_by.pressure,
            // No pressure reported: a mouse.
            simulated: (sub.tip.smooth && self.pressure.is_none())
                .then(|| Box::new(mouse_pressure(size_across.max(0.5)))),
            last: None,
            clip: IRect::new(
                (-info.style.offset[0]).max(0) as i32,
                (-info.style.offset[1]).max(0) as i32,
                (i64::from(size[0]) - info.style.offset[0]) as i32,
                (i64::from(size[1]) - info.style.offset[1]) as i32,
            ),
            line: FittedLine::new(Mode::Smooth, 0.25),
            rows: HashMap::new(),
            dot: Vec::new(),
            steady,
            stale: false,
            texture: self.texture_box.tile(),
        })));
        self.draw_drag(pos, viewport, size);
        true
    }

    /// The Pixtor moved to `pos`: dabs along the move, and only the open
    /// tail of the line re-fitted. No pixel is made here.
    pub(super) fn draw_drag(&mut self, pos: Pos2, viewport: Rect, size: [u32; 2]) {
        let Some(view) = self.docs.get(self.active).map(|doc| doc.view) else {
            return;
        };
        let p = view.to_picture(viewport, size, pos);
        let pressure = self.pressure.unwrap_or(1.0);
        let time = self.clock.0;
        let Some(Gesture::Draw(stroke)) = self.gesture.as_mut() else {
            return;
        };
        let at = Vec2::new(p.x - stroke.offset[0] as f32, p.y - stroke.offset[1] as f32);
        // A pen resting in place changes nothing.
        if stroke.last.is_some_and(|(last, _)| (at - last).len() < 1e-3) {
            return;
        }
        let kind = if stroke.last.is_none() {
            Kind::Down
        } else {
            Kind::Move
        };
        stroke.take(kind, at, pressure, time);
        stroke.stale = true;
    }

    /// The Pixtor lifted: the runs the preview showed are written to the
    /// layer's raster as one undo step. Nothing of the vector is kept.
    pub(super) fn draw_release(&mut self, mut stroke: DrawStroke, cx: &mut AppletContext<'_>) {
        if let (true, Some((at, pressure))) = (stroke.simulated.is_some(), stroke.last) {
            stroke.take(Kind::Up, at, pressure, self.clock.0);
            stroke.refit();
        }
        stroke.fitter.finish();
        // By the rules of pixel mode: a pixel is on when its center is
        // within the stroke.
        let line = stroke.steadied().with_mode(Mode::Pixel);
        let spans = line.pixel_spans(stroke.clip);
        let (color, opacity) = (stroke.color, stroke.opacity);
        let blur = stroke.blur;
        let (texture, scale) = (stroke.texture.take(), stroke.size);
        self.rewrite(cx, &tr!("tool-pixtor"), |pixels, width, height| {
            let Some(cover) = coverage([width, height], &spans, blur) else {
                return;
            };
            lay_soft(pixels, width, &cover, color, opacity);
            if let Some(tile) = texture {
                lay_texture(pixels, width, &cover, &line, &tile, scale, opacity);
            }
        });
    }
}

#[cfg(test)]
mod scale_tests {
    use super::*;

    #[test]
    fn the_fit_is_the_same_share_of_a_big_brush_as_of_a_small_one() {
        let loose = |size: f32| live_settings(size, 1.0).pos_tol / size;
        let tight = |size: f32| live_settings(size, 0.0).pos_tol / size;
        assert!((loose(200.0) - loose(400.0)).abs() < 1e-4);
        assert!((tight(200.0) - tight(400.0)).abs() < 1e-4);
        // No cap from above: a big brush is fitted far looser in pixels.
        assert!(live_settings(400.0, 1.0).pos_tol > 10.0 * live_settings(20.0, 1.0).pos_tol);
    }

    #[test]
    fn a_thin_line_keeps_its_pixel_accuracy() {
        assert_eq!(live_settings(2.0, 0.0).pos_tol, FIT_LEAST);
    }

    #[test]
    fn dabs_are_spaced_by_the_brush() {
        assert_eq!(dab_step(2.0), 1.0);
        assert!(dab_step(200.0) >= 10.0);
    }
}
