//! The Pictor tool: strokes are previewed as they are drawn and written to the layer as pixels
//! when the pen lifts, as one undo step. No vector is kept.
//! The Eraser and the transparent color are the same stroke, taking paint away;
//! Blur is the same stroke, softening what it covers; Liquify is the same
//! stroke, warping along its line.

use sue_picture::brush::tip::{EDGE_REACH, edge_cover};
use std::collections::HashMap;
use std::sync::Arc;

use egui::epaint::Mesh;
use egui::{Color32, Painter, Pos2, Rect, Shape};
use sue_draw::{
    Dab, FittedLine, Fitter, IRect, Mode, PenSim, Span, Vec2, dab_step, dynamic_amount, live_settings,
    map_texture, preview_tolerance, previews_as_pixels, simplify_line, size_across,
};
use sue_model::BlendMode;
use sue_wm::AppletContext;

use crate::studio::{Gesture, SuePaint, TextureTile};
use crate::tools::{Formation, SubTool, Tool};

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

/// The pixels inside `line` closed from its end to its start, within
/// `clip` and a layer of `width` by `height`.
fn inside_spans(line: &FittedLine, clip: IRect, width: u32, height: u32) -> Vec<Span> {
    let pieces = line.polyline(0.25);
    let ring: Vec<Vec2> = pieces
        .first()
        .map(|piece| piece.0)
        .into_iter()
        .chain(pieces.iter().map(|piece| piece.2))
        .collect();
    let (w, h) = (width as usize, height as usize);
    let inside = sue_draw::fill_outlines(&[ring], w, h);
    let mut spans = Vec::new();
    for (y, row) in inside.chunks(w.max(1)).enumerate() {
        let y = y as i32;
        if y < clip.y0 || y >= clip.y1 {
            continue;
        }
        let mut x = 0;
        for run in row.chunk_by(|a, b| a == b) {
            let end = x + run.len() as i32;
            let (x0, x1) = (x.max(clip.x0), end.min(clip.x1));
            if run[0] && x0 < x1 {
                spans.push(Span { y, x0, x1 });
            }
            x = end;
        }
    }
    spans
}

/// The runs inside `line` closed from its end to its start, within `clip`,
/// by the even-odd rule at pixel centers, as [`inside_spans`] writes them.
/// It costs by the outline's size, not the layer's, so the preview can ask
/// every frame.
fn ring_spans(line: &FittedLine, clip: IRect) -> Vec<Span> {
    let pieces = line.polyline(0.25);
    let ring: Vec<Vec2> = pieces
        .first()
        .map(|piece| piece.0)
        .into_iter()
        .chain(pieces.iter().map(|piece| piece.2))
        .collect();
    let mut crossings: Vec<Vec<f32>> = vec![Vec::new(); (clip.y1 - clip.y0).max(0) as usize];
    for (index, a) in ring.iter().enumerate() {
        let b = ring[(index + 1) % ring.len()];
        let row = |y: f32| ((y - 0.5).ceil() as i32).clamp(clip.y0, clip.y1.max(clip.y0));
        for y in row(a.y.min(b.y))..row(a.y.max(b.y)) {
            let t = (y as f32 + 0.5 - a.y) / (b.y - a.y);
            crossings[(y - clip.y0) as usize].push(a.x + (b.x - a.x) * t);
        }
    }
    let mut spans = Vec::new();
    for (y, row) in (clip.y0..).zip(&mut crossings) {
        row.sort_by(f32::total_cmp);
        for pair in row.as_chunks::<2>().0 {
            let x0 = ((pair[0] - 0.5).ceil() as i32).max(clip.x0);
            let x1 = ((pair[1] - 0.5).floor() as i32 + 1).min(clip.x1);
            if x0 < x1 {
                spans.push(Span { y, x0, x1 });
            }
        }
    }
    spans
}

/// Adds each of `spans`, a layer's runs, to `mesh` as a flat rectangle.
fn span_quads(
    mesh: &mut Mesh,
    spans: &[Span],
    [ox, oy]: [f32; 2],
    color: Color32,
    screen: &impl Fn([f32; 2]) -> Pos2,
) {
    for span in spans {
        let (x0, x1) = (span.x0 as f32 + ox, span.x1 as f32 + ox);
        let (y0, y1) = (span.y as f32 + oy, span.y as f32 + 1.0 + oy);
        let base = mesh.vertices.len() as u32;
        for corner in [[x0, y0], [x1, y0], [x1, y1], [x0, y1]] {
            mesh.colored_vertex(screen(corner), color);
        }
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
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

/// `color` at `opacity` mixed by `blend` with one straight-alpha RGBA pixel.
fn lay_blended(pixel: &mut [u8], color: [u8; 3], opacity: f32, blend: BlendMode) {
    if blend == BlendMode::Normal {
        return lay_over(pixel, color, opacity);
    }
    let unit = |v: u8| f32::from(v) / 255.0;
    let under = [unit(pixel[0]), unit(pixel[1]), unit(pixel[2]), unit(pixel[3])];
    let over = [unit(color[0]), unit(color[1]), unit(color[2]), opacity];
    for (channel, value) in pixel.iter_mut().zip(blend.composite(under, over)) {
        *channel = (value * 255.0).round().clamp(0.0, 255.0) as u8;
    }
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

/// Fades `mask` (1 inside the stroke, 0 outside) outward from the stroke
/// as the Blur edge rail says, by each pixel's distance to it.
fn shape_edge(mask: &mut [f32], w: usize, h: usize, knobs: [f32; 3]) {
    // Squared distances: down the columns, then along the rows.
    let far = ((w * w + h * h) as f32) * 4.0;
    let mut squared: Vec<f32> = mask.iter().map(|&m| if m > 0.0 { 0.0 } else { far }).collect();
    for (count, len, step, next) in [(w, h, w, 1), (h, w, 1, w)] {
        for n in 0..count {
            let line: Vec<f32> = (0..len).map(|i| squared[n * next + i * step]).collect();
            for (i, d) in nearest(&line).into_iter().enumerate() {
                squared[n * next + i * step] = d;
            }
        }
    }
    for (m, d) in mask.iter_mut().zip(squared) {
        if d > 0.0 {
            *m = edge_cover(&knobs, (d.sqrt() - 0.5) / EDGE_REACH);
        }
    }
}

/// For each place `q`, the least `(q - p)^2 + f[p]` over every `p`: the
/// lower envelope of parabolas (Felzenszwalb and Huttenlocher).
fn nearest(f: &[f32]) -> Vec<f32> {
    let mut hull = vec![0_usize];
    let mut starts = vec![f32::NEG_INFINITY];
    let meet = |q: usize, p: usize| {
        let (a, b) = (q as f32, p as f32);
        ((f[q] + a * a) - (f[p] + b * b)) / (2.0 * (a - b))
    };
    for q in 1..f.len() {
        let mut at = meet(q, hull[hull.len() - 1]);
        while at <= starts[starts.len() - 1] {
            hull.pop();
            starts.pop();
            at = meet(q, hull[hull.len() - 1]);
        }
        hull.push(q);
        starts.push(at);
    }
    let mut k = 0;
    (0..f.len())
        .map(|q| {
            while k + 1 < hull.len() && starts[k + 1] < q as f32 {
                k += 1;
            }
            let apart = q as f32 - hull[k] as f32;
            apart * apart + f[hull[k]]
        })
        .collect()
}

/// The stroke's runs as a coverage mask with its edge softened by `blur`
/// pixels.
fn coverage([width, height]: [u32; 2], spans: &[Span], blur: f32, knobs: [f32; 3]) -> Option<Coverage> {
    // Two box passes of this radius reach about `blur` pixels.
    // With the knobs set, the whole rail shapes the edge instead.
    let shaped = knobs[2] > 0.0;
    let r = if shaped { 0 } else { (blur / 2.0).round() as i64 };
    let pad = if shaped { (knobs[2] * EDGE_REACH).ceil() as i64 } else { 2 * r };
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
    if shaped {
        shape_edge(&mut mask, w, h, knobs);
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

/// `color` at `opacity` laid over `pixels` where `cover` says, mixed by `blend`.
fn lay_soft(
    pixels: &mut [u8],
    width: u32,
    cover: &Coverage,
    color: [u8; 3],
    opacity: f32,
    blend: BlendMode,
) {
    for (i, &c) in cover.mask.iter().enumerate() {
        if c <= 1e-3 {
            continue;
        }
        let (x, y) = (cover.x0 + i % cover.w, cover.y0 + i / cover.w);
        let at = (y * width as usize + x) * 4;
        lay_blended(&mut pixels[at..at + 4], color, opacity * c.min(1.0), blend);
    }
}

/// Takes `opacity` of the paint away from `pixels` where `cover` says.
fn erase_soft(pixels: &mut [u8], width: u32, cover: &Coverage, opacity: f32) {
    for (i, &c) in cover.mask.iter().enumerate() {
        if c <= 1e-3 {
            continue;
        }
        let (x, y) = (cover.x0 + i % cover.w, cover.y0 + i / cover.w);
        let alpha = &mut pixels[(y * width as usize + x) * 4 + 3];
        *alpha = (f32::from(*alpha) * (1.0 - opacity * c.min(1.0))).round() as u8;
    }
}

/// The Pictor's engine on an area rather than a line: `mask` (one byte a
/// picture pixel of `size`) is its cover over a layer of `layer` pixels at
/// `offset`. `color` none erases. The paint bucket and Close and fill are
/// wrappers round this.
#[allow(clippy::too_many_arguments, reason = "a fill names its whole setting")]
pub(super) fn lay_area_cover(
    pixels: &mut [u8],
    [width, height]: [u32; 2],
    offset: [i64; 2],
    mask: &[u8],
    size: [u32; 2],
    color: Option<[u8; 3]>,
    opacity: f32,
    alpha_lock: bool,
) {
    let (w, h) = (width as usize, height as usize);
    let cover = Coverage {
        x0: 0,
        y0: 0,
        w,
        h,
        mask: (0..w * h)
            .map(|i| {
                let x = (i % w) as i64 + offset[0];
                let y = (i / w) as i64 + offset[1];
                if x < 0 || y < 0 || x >= i64::from(size[0]) || y >= i64::from(size[1]) {
                    return 0.0;
                }
                f32::from(mask[y as usize * size[0] as usize + x as usize]) / 255.0
            })
            .collect(),
    };
    match color {
        // Lock Transparent Pixels: the color moves, the alpha stays.
        Some(color) if alpha_lock => {
            for (pixel, &c) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(&cover.mask) {
                for (channel, over) in pixel.iter_mut().zip(color) {
                    let old = f32::from(*channel);
                    *channel = (old + (f32::from(over) - old) * opacity * c).round() as u8;
                }
            }
        }
        Some(color) => lay_soft(pixels, width, &cover, color, opacity, BlendMode::Normal),
        None if alpha_lock => {}
        None => erase_soft(pixels, width, &cover, opacity),
    }
}

/// Blurs `pixels` where `cover` says, `opacity` of the way, each pixel the
/// average (by alpha) of a square `reach` pixels round it as it was.
fn blur_soft(pixels: &mut [u8], width: u32, height: u32, cover: &Coverage, reach: usize, opacity: f32) {
    let (width, height) = (width as usize, height as usize);
    let (x0, y0) = (cover.x0.saturating_sub(reach), cover.y0.saturating_sub(reach));
    let x1 = (cover.x0 + cover.w + reach).min(width);
    let y1 = (cover.y0 + cover.h + reach).min(height);
    let w = x1 - x0;
    // Running sums of premultiplied color and alpha, so a big brush costs
    // no more per pixel than a small one.
    let mut sums = vec![[0.0_f64; 4]; (w + 1) * (y1 - y0 + 1)];
    for y in y0..y1 {
        let mut row = [0.0_f64; 4];
        for x in x0..x1 {
            let at = (y * width + x) * 4;
            let a = f64::from(pixels[at + 3]) / 255.0;
            for c in 0..3 {
                row[c] += f64::from(pixels[at + c]) * a;
            }
            row[3] += a;
            let (i, j) = (x - x0 + 1, y - y0 + 1);
            for c in 0..4 {
                sums[j * (w + 1) + i][c] = sums[(j - 1) * (w + 1) + i][c] + row[c];
            }
        }
    }
    for (i, &covered) in cover.mask.iter().enumerate() {
        if covered <= 1e-3 {
            continue;
        }
        let (x, y) = (cover.x0 + i % cover.w, cover.y0 + i / cover.w);
        let (left, right) = (x.saturating_sub(reach).max(x0) - x0, (x + reach + 1).min(x1) - x0);
        let (top, bottom) = (y.saturating_sub(reach).max(y0) - y0, (y + reach + 1).min(y1) - y0);
        let sum: [f64; 4] = std::array::from_fn(|c| {
            sums[bottom * (w + 1) + right][c] - sums[top * (w + 1) + right][c]
                - sums[bottom * (w + 1) + left][c]
                + sums[top * (w + 1) + left][c]
        });
        let at = (y * width + x) * 4;
        let t = f64::from(opacity * covered.min(1.0));
        let old_alpha = f64::from(pixels[at + 3]) / 255.0;
        let soft_alpha = sum[3] / ((right - left) * (bottom - top)) as f64;
        let alpha = old_alpha + (soft_alpha - old_alpha) * t;
        if alpha > 0.0 {
            for c in 0..3 {
                let old = f64::from(pixels[at + c]) * old_alpha;
                let soft = if sum[3] > 0.0 { sum[c] / sum[3] * soft_alpha } else { 0.0 };
                pixels[at + c] = ((old + (soft - old) * t) / alpha).round().clamp(0.0, 255.0) as u8;
            }
        }
        pixels[at + 3] = (alpha * 255.0).round().clamp(0.0, 255.0) as u8;
    }
}

/// What a stroke does to the pixels it covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Effect {
    Paint,
    Erase,
    Blur,
    /// The Blend tool's mode, one of Liquify's.
    Liquify(u8),
}

/// How far Blur reads round a pixel, as a share of the brush size.
const BLUR_PER_SIZE: f32 = 0.15;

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
    let scale = scale.max(1.0);
    let area = [cover.x0, cover.y0, cover.w, cover.h];
    let spots = map_texture(line, area, &cover.mask);
    for (i, (&c, (along, aside, far))) in cover.mask.iter().zip(spots).enumerate() {
        if c <= 1e-3 || !far.is_finite() {
            continue;
        }
        let [r, g, b, a] = tile.sample(along / scale, aside / scale + 0.5);
        let alpha = opacity * c.min(1.0) * a;
        if alpha <= 0.0 {
            continue;
        }
        let (x, y) = (cover.x0 + i % cover.w, cover.y0 + i / cover.w);
        let at = (y * width as usize + x) * 4;
        let color = [r.round() as u8, g.round() as u8, b.round() as u8];
        lay_over(&mut pixels[at..at + 4], color, alpha);
    }
}

/// A Pictor stroke under way.
#[derive(Debug)]
pub(crate) struct DrawStroke {
    /// The stroke draws a selection: shown faded and without color.
    sketch: bool,
    /// Where the layer sits in the picture.
    offset: [i64; 2],
    fitter: Fitter,
    color: [u8; 3],
    /// How the paint mixes with the pixels under it when the pen lifts.
    blend: BlendMode,
    /// Unless it paints, [`Self::color`] is only the preview's.
    effect: Effect,
    /// How much the stroke covers what is under it, 0 to 1.
    opacity: f32,
    /// The share of Liquify's radius that works in full, 0 to 1.
    hardness: f32,
    /// How soft the edge is (pixels).
    blur: f32,
    /// Blur edge's knobs: the edge's falloff past the drawn line.
    knobs: [f32; 3],
    /// The brush size across, and whether pressure changes it.
    size: f32,
    by_pressure: bool,
    /// Sizes a mouse's stroke as a pen would (Smooth); none for a pen, or
    /// with Smooth off.
    simulated: Option<Box<PenSim>>,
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
    /// The shape the drag lays instead of following the pen.
    formation: Formation,
    /// The inside of the line, closed, is filled too.
    filled: bool,
    /// Where the pen came down, and the formation's outline from there
    /// (layer pixels).
    start: Option<Vec2>,
    outline: FittedLine,
}

/// The outline of `formation` dragged from `from` to `to`, `radius` thick:
/// a rectangle or ellipse as wide and high as the drag. `uniform` makes
/// it a square or circle, its side the longer of the two.
fn formation_outline(
    formation: Formation,
    from: Vec2,
    to: Vec2,
    radius: f32,
    uniform: bool,
) -> FittedLine {
    let (mut dx, mut dy) = (to.x - from.x, to.y - from.y);
    if uniform {
        let side = dx.abs().max(dy.abs());
        (dx, dy) = (side.copysign(dx), side.copysign(dy));
    }
    if dx.abs().max(dy.abs()) < 0.5 {
        return FittedLine::polygon([from], radius);
    }
    let (x0, x1) = (from.x.min(from.x + dx), from.x.max(from.x + dx));
    let (y0, y1) = (from.y.min(from.y + dy), from.y.max(from.y + dy));
    if formation == Formation::Circle {
        let (rx, ry) = (0.5 * (x1 - x0), 0.5 * (y1 - y0));
        let center = Vec2::new(x0 + rx, y0 + ry);
        // Sides about 3 pixels long.
        let sides = ((std::f32::consts::PI * (rx + ry) / 3.0).ceil() as u32).clamp(32, 720);
        let points = (0..=sides).map(|k| {
            let angle = (k % sides) as f32 / sides as f32 * std::f32::consts::TAU;
            Vec2::new(center.x + rx * angle.cos(), center.y + ry * angle.sin())
        });
        return FittedLine::polygon(points, radius);
    }
    let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)];
    FittedLine::polygon(corners.map(|(x, y)| Vec2::new(x, y)), radius)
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
    fn take(&mut self, at: Vec2, pressure: f32, time: f64) {
        match &mut self.simulated {
            Some(pen) => {
                let _ = pressure;
                pen.push(at, time);
                self.last = Some((at, 1.0));
            }
            None => self.feed(at, pressure),
        }
    }

    /// The pointer or pen moved to `at` (picture pixels); `uniform`
    /// (Shift held) keeps a formation's sides equal.
    fn move_to(&mut self, at: Pos2, pressure: f32, time: f64, uniform: bool) {
        let local = Vec2::new(
            at.x - self.offset[0] as f32,
            at.y - self.offset[1] as f32,
        );
        if self.formation != Formation::Free {
            let from = *self.start.get_or_insert(local);
            self.outline =
                formation_outline(self.formation, from, local, 0.5 * self.size, uniform);
        } else {
            self.take(local, pressure, time);
        }
        self.stale = true;
    }

    /// The pen lifted: the line takes every point, even one that came
    /// after the last [`Self::refresh`], and its last span ends.
    fn finish(&mut self) {
        self.refit();
        self.fitter.finish();
    }

    /// Liquify's dabs along the line, each its place (layer pixels), how
    /// far the pen moved to it and its radius. Spaced as the Blend tool's
    /// dabs are, so a stroke that never moved has none.
    fn warps(&self) -> Vec<([f32; 2], [f32; 2], f32)> {
        let mut dabs = Vec::new();
        // How far along the line since the last dab.
        let mut since = 0.0;
        let line = self.steadied();
        for (a, ra, b, rb) in line.polyline(preview_tolerance(self.size)) {
            let length = (b - a).len();
            if length <= 0.0 {
                continue;
            }
            let unit = (b - a) * (1.0 / length);
            let mut along = 0.0;
            loop {
                let radius = (ra + (rb - ra) * (along / length)).max(1.0);
                let step = (radius * 0.2).max(1.0);
                let next = along + (step - since).max(0.0);
                if next > length {
                    break;
                }
                along = next;
                since = 0.0;
                let at = a + unit * along;
                let radius = (ra + (rb - ra) * (along / length)).max(1.0);
                let motion = unit * step;
                dabs.push(([at.x, at.y], [motion.x, motion.y], radius));
            }
            since += length - along;
        }
        dabs
    }

    /// Fits the simulated stroke again from its points: the ending moves
    /// with the pointer, so dabs already laid change size.
    fn refit(&mut self) {
        let Some(pen) = &self.simulated else {
            return;
        };
        let points = pen.points();
        let mut fitter = Fitter::new(*self.fitter.settings());
        let mut last: Option<(Vec2, f32)> = None;
        for (to, size) in points {
            let radius = 0.5 * size;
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
        if self.formation != Formation::Free {
            return self.outline.clone();
        }
        simplify_line(self.fitter.line(), dynamic_amount(self.size) * self.steady)
    }

    /// Simplifies [`Self::line`] again, at most once a frame however often
    /// the pen reports. No pixels are worked out until the pen lifts.
    pub(crate) fn refresh(&mut self) {
        if std::mem::take(&mut self.stale) {
            self.refit();
            self.line = self.steadied();
            if previews_as_pixels(self.size, self.opacity) {
                self.filter();
            }
        }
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
        // A selection being drawn: gray, half as solid, as its layer shows.
        let [r, g, b] = if self.sketch && self.effect == Effect::Paint { [128; 3] } else { self.color };
        let shown = if matches!(self.effect, Effect::Blur | Effect::Liquify(_)) { self.opacity * 0.35 } else { self.opacity };
        let shown = if self.sketch { shown * 0.5 } else { shown };
        let alpha = (shown * 255.0).round() as u8;
        let color = Color32::from_rgba_unmultiplied(r, g, b, alpha);
        let (ox, oy) = (self.offset[0] as f32, self.offset[1] as f32);
        let inside = if self.filled {
            ring_spans(&self.line, self.clip)
        } else {
            Vec::new()
        };
        let mut mesh = Mesh::default();
        // Small brushes: the true pixel filter, flat rectangles over the
        // very pixels lifting will write. The inside is joined with the
        // line's runs, so no pixel is shown twice as solid.
        if previews_as_pixels(self.size, self.opacity) {
            let spans = self.rows.values().flatten().chain(&self.dot).chain(&inside);
            let spans = joined(spans.copied().collect());
            span_quads(&mut mesh, &spans, [ox, oy], color, screen);
            if !mesh.is_empty() {
                painter.add(Shape::mesh(mesh));
            }
            return;
        }
        // A filled shape shows its inside under the outline.
        span_quads(&mut mesh, &inside, [ox, oy], color, screen);
        if !mesh.is_empty() {
            painter.add(Shape::mesh(mesh));
        }
        // Big brushes: the vector as it is, no filter.
        let place = |p: Vec2| screen([p.x + ox, p.y + oy]);
        // A pixel line never thins below half a pixel across.
        let rad = |r: f32| r.max(0.5);
        let mut pieces = self.line.polyline(preview_tolerance(self.size));
        if pieces.is_empty()
            && let Some(k) = self.line.knots().first()
        {
            pieces.push((k.pos, k.radius, k.pos, k.radius));
        }
        for piece in &mut pieces {
            piece.1 = rad(piece.1);
            piece.3 = rad(piece.3);
        }
        let mesh = vector_mesh(&pieces, color, &place);
        if !mesh.is_empty() {
            painter.add(Shape::mesh(mesh));
        }
    }
}

/// The Pictor's vector side: the mesh of a line of `pieces` (start, radius,
/// end, radius), round at its ends and turns. `place` takes a point of the
/// pieces to the screen.
pub(crate) fn vector_mesh(
    pieces: &[(Vec2, f32, Vec2, f32)],
    color: Color32,
    place: &impl Fn(Vec2) -> Pos2,
) -> Mesh {
    let mut mesh = Mesh::default();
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
    let mut prev: Option<Vec2> = None;
    for (a, ra, b, rb) in pieces {
        let (ra, rb) = (*ra, *rb);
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
        disc(&mut mesh, *b, *rb);
    }
    mesh
}

/// A line through `points` (screen), drawn by the Pictor's vector side.
pub(super) fn vector_line(painter: &Painter, points: &[Pos2], stroke: egui::Stroke) {
    let half = 0.5 * stroke.width;
    let point = |p: Pos2| Vec2::new(p.x, p.y);
    let pieces: Vec<_> = points
        .windows(2)
        .map(|pair| (point(pair[0]), half, point(pair[1]), half))
        .collect();
    let mesh = vector_mesh(&pieces, stroke.color, &|p| Pos2::new(p.x, p.y));
    if !mesh.is_empty() {
        painter.add(Shape::mesh(mesh));
    }
}

/// The closed line through `points` (screen) as a dotted line: egui's
/// white dashes `dash` long on black. Lines off `view` are left out.
pub(super) fn dotted_line(painter: &Painter, points: &[Pos2], view: Rect, dash: f32, width: f32) {
    if points.len() < 2 || dash <= 0.0 || !view.intersects(Rect::from_points(points)) {
        return;
    }
    painter.add(Shape::line(points.to_vec(), egui::Stroke::new(width, Color32::BLACK)));
    painter.extend(Shape::dashed_line(
        points,
        egui::Stroke::new(width, Color32::WHITE),
        dash,
        dash,
    ));
}

/// How far the lasso's line may stray from where the pen went (picture
/// pixels).
const LASSO_TOL: f32 = 0.5;

/// The lasso's traced `points` (picture pixels) as the Pictor's line.
pub(super) fn fitted_outline(points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let traced: Vec<Vec2> = points.iter().map(|&[x, y]| Vec2::new(x, y)).collect();
    sue_draw::fit_trace(&traced, LASSO_TOL)
        .into_iter()
        .map(|p| [p.x, p.y])
        .collect()
}

impl SuePaint {
    /// The Pictor, the Eraser, Blur or Liquify pressed.
    pub(super) fn draw_press(
        &mut self,
        pos: Pos2,
        sub: &SubTool,
        viewport: Rect,
        size: [u32; 2],
        cx: &mut AppletContext<'_>,
    ) {
        let effect = if sub.tool == Tool::Blend && crate::blend::is_liquify(sub.mode) {
            Effect::Liquify(sub.mode)
        } else if sub.tool == Tool::Blend {
            Effect::Blur
        } else if sub.tool == Tool::Eraser || sub.tip.eraser || self.transparent {
            Effect::Erase
        } else {
            Effect::Paint
        };
        let Ok(info) = self.drawable(cx.world.current()) else {
            return;
        };
        let Some(stroke) = self.new_stroke(sub, effect, info.style.offset, size) else {
            return;
        };
        self.gesture = Some(Gesture::Draw(Box::new(stroke)));
        self.draw_drag(pos, viewport, size);
    }

    fn new_stroke(
        &self,
        sub: &SubTool,
        effect: Effect,
        offset: [i64; 2],
        size: [u32; 2],
    ) -> Option<DrawStroke> {
        let doc = self.docs.get(self.active)?;
        let size_across = size_across(sub.tip.size, sub.tip.screen_size, doc.view.zoom);
        // Only the Pictor lists Formation.
        let formation = if sub.tool == Tool::Pictor { sub.formation } else { Formation::Free };
        let steady = sub.stabilization.min(100) as f32 / 100.0;
        Some(DrawStroke {
            sketch: self.selection_session.is_some() && self.selection_session == self.layer(),
            offset,
            // Fitted as finely as the brush can show and no finer (see
            // `live_settings`), so a big brush has few knobs and a cheap
            // fit; Simplify is worked on the finished stroke (see
            // `dynamic_amount`) from this line.
            fitter: Fitter::new(live_settings(size_across.max(0.5), steady)),
            // An eraser previews as white, the look of bare paper; Blur as
            // gray, faint (below).
            color: match effect {
                Effect::Paint => self.drawing_color(),
                Effect::Erase => [255; 3],
                Effect::Blur | Effect::Liquify(_) => [128; 3],
            },
            effect,
            // Only the Pictor lists Blending mode.
            blend: if sub.tool == Tool::Pictor { sub.blend } else { BlendMode::Normal },
            opacity: sub.tip.opacity.clamp(0.0, 1.0),
            // Liquify works in full out to where Blur edge starts.
            hardness: 1.0 - (sub.tip.blur / 100.0).clamp(0.0, 1.0),
            // The edge is as soft as Blur edge says.
            blur: sub.tip.blur,
            knobs: sub.tip.blur_knobs,
            size: size_across.max(0.5),
            by_pressure: sub.tip.size_by.pressure,
            // No pressure reported: a mouse.
            simulated: (formation == Formation::Free && sub.tip.smooth && self.pressure.is_none())
                .then(|| Box::new(PenSim::new(size_across.max(0.5)))),
            last: None,
            clip: IRect::new(
                (-offset[0]).max(0) as i32,
                (-offset[1]).max(0) as i32,
                (i64::from(size[0]) - offset[0]) as i32,
                (i64::from(size[1]) - offset[1]) as i32,
            ),
            line: FittedLine::new(Mode::Smooth, 0.25),
            rows: HashMap::new(),
            dot: Vec::new(),
            steady,
            stale: false,
            texture: if effect == Effect::Paint { self.texture_box.tile() } else { None },
            formation,
            // Only the Pictor lists Filled.
            filled: sub.tool == Tool::Pictor
                && sub.filled
                && !matches!(effect, Effect::Liquify(_)),
            start: None,
            outline: FittedLine::new(Mode::Smooth, 0.25),
        })
    }

    /// The Pictor moved to `pos`: dabs along the move, and only the open
    /// tail of the line re-fitted. No pixel is made here.
    pub(super) fn draw_drag(&mut self, pos: Pos2, viewport: Rect, size: [u32; 2]) {
        let Some(view) = self.docs.get(self.active).map(|doc| doc.view) else {
            return;
        };
        let p = view.to_picture(viewport, size, pos);
        let pressure = self.pressure.unwrap_or(1.0);
        let time = self.clock.0;
        let uniform = self.modifiers.shift;
        let Some(Gesture::Draw(stroke)) = self.gesture.as_mut() else {
            return;
        };
        stroke.move_to(p, pressure, time, uniform);
    }

    /// The Pictor lifted: the runs the preview showed are written to the
    /// layer's raster as one undo step. Nothing of the vector is kept.
    pub(super) fn draw_release(&mut self, mut stroke: DrawStroke, cx: &mut AppletContext<'_>) {
        stroke.finish();
        if let Effect::Liquify(mode) = stroke.effect {
            self.warp_release(&stroke, mode, cx);
            return;
        }
        // By the rules of pixel mode: a pixel is on when its center is
        // within the stroke.
        let line = stroke.steadied().with_mode(Mode::Pixel);
        let mut spans = line.pixel_spans(stroke.clip);
        let (clip, offset) = (stroke.clip, stroke.offset);
        // A freehand fill stays within the selection.
        let selection = (stroke.filled && stroke.formation == Formation::Free)
            .then(|| self.docs.get(self.active).and_then(|doc| doc.selection.clone()))
            .flatten();
        let (color, opacity) = (stroke.color, stroke.opacity);
        let (blur, knobs, blend) = (stroke.blur, stroke.knobs, stroke.blend);
        let (texture, scale) = (stroke.texture.take(), stroke.size);
        let effect = stroke.effect;
        let filled = stroke.filled;
        let label = match effect {
            Effect::Paint => tr!("tool-pictor"),
            Effect::Erase => tr!("eraser"),
            Effect::Blur | Effect::Liquify(_) => tr!("blend"),
        };
        let reach = (scale * BLUR_PER_SIZE).round().max(1.0) as usize;
        self.rewrite(cx, &label, |pixels, width, height| {
            if filled {
                spans.extend(inside_spans(&line, clip, width, height));
                spans = joined(spans);
            }
            let Some(mut cover) = coverage([width, height], &spans, blur, knobs) else {
                return;
            };
            if let Some(selection) = &selection {
                let [across, down] = selection.size().map(i64::from);
                for (i, c) in cover.mask.iter_mut().enumerate() {
                    let x = (cover.x0 + i % cover.w) as i64 + offset[0];
                    let y = (cover.y0 + i / cover.w) as i64 + offset[1];
                    *c *= if x >= 0 && y >= 0 && x < across && y < down {
                        selection.at(x as u32, y as u32)
                    } else {
                        0.0
                    };
                }
            }
            match effect {
                Effect::Erase => return erase_soft(pixels, width, &cover, opacity),
                Effect::Blur => return blur_soft(pixels, width, height, &cover, reach, opacity),
                Effect::Paint => {}
                // Warped above, along the line rather than over its cover.
                Effect::Liquify(_) => return,
            }
            lay_soft(pixels, width, &cover, color, opacity, blend);
            if let Some(tile) = texture {
                lay_texture(pixels, width, &cover, &line, &tile, scale, opacity);
            }
        });
    }

    /// A Liquify stroke lifted: its warps run along the line, as one undo
    /// step.
    fn warp_release(&mut self, stroke: &DrawStroke, mode: u8, cx: &mut AppletContext<'_>) {
        let Some(kind) = crate::blend::BlendKind::of_mode(mode) else {
            return;
        };
        let dabs = stroke.warps();
        let (strength, hardness) = (stroke.opacity, stroke.hardness);
        self.rewrite(cx, &tr!("blend"), |pixels, width, height| {
            for (at, motion, radius) in dabs {
                crate::blend::dab_hard(
                    pixels, width, height, kind, at, radius, strength, motion, hardness,
                );
            }
        });
    }
}
