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

use egui::epaint::Mesh;
use egui::{Color32, Painter, Pos2, Rect, Shape};
use sue_draw::{Dab, FittedLine, Fitter, IRect, Mode, Settings, Span, Vec2};
use sue_wm::AppletContext;

use crate::studio::{Gesture, SuePaint};
use crate::tools::SubTool;

/// The distance between the dabs laid along a move, in picture pixels.
const STEP: f32 = 1.0;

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
/// (never under the pixel accuracy a thin line needs). Pixel mode checked
/// every re-fit by stamping the span's dabs and comparing pixels, a cost
/// that grows with the brush's area; smooth mode checks each dab against
/// the curve, whatever the brush. The pixels are made at lift (see
/// `draw_release`), by the same rule.
fn live_settings(size: f32) -> Settings {
    let tol = (size * 0.075).clamp(0.25, 4.0);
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

/// What a segment's pixel rows depend on: its curve, radii and whether it
/// ends the line.
type SegmentKey = [u32; 11];

/// A Pixtor stroke under way.
#[derive(Debug)]
pub(crate) struct DrawStroke {
    /// Where the layer sits in the picture.
    offset: [i64; 2],
    fitter: Fitter,
    color: [u8; 3],
    /// The brush size across, and whether pressure changes it.
    size: f32,
    by_pressure: bool,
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
    /// The stroke moved since [`Self::line`] was worked out.
    stale: bool,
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
        let count = ((to - from).len() / STEP).ceil() as u32;
        for n in 1..=count {
            let t = n as f32 / count as f32;
            let at = from + (to - from) * t;
            let dab = Dab::from_pen(at, self.size, p0 + (pressure - p0) * t);
            self.fitter.push(dab);
        }
        self.last = Some((to, pressure));
    }

    /// Simplifies [`Self::line`] again, at most once a frame however often
    /// the pen reports. No pixels are worked out until the pen lifts.
    pub(crate) fn refresh(&mut self) {
        if std::mem::take(&mut self.stale) {
            self.line = simplify_line(self.fitter.line(), dynamic_amount(self.size));
            if self.size < PIXEL_FILTER_BELOW {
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
        let color = Color32::from_rgb(self.color[0], self.color[1], self.color[2]);
        let (ox, oy) = (self.offset[0] as f32, self.offset[1] as f32);
        let mut mesh = Mesh::default();
        // Small brushes: the true pixel filter, flat rectangles over the
        // very pixels lifting will write.
        if self.size < PIXEL_FILTER_BELOW {
            for span in self.rows.values().flatten().chain(&self.dot) {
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
        let pieces = self.line.polyline((self.size * 0.05).clamp(0.5, 2.0));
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
        self.gesture = Some(Gesture::Draw(Box::new(DrawStroke {
            offset: info.style.offset,
            // Fitted as finely as the brush can show and no finer (see
            // `live_settings`), so a big brush has few knobs and a cheap
            // fit; Simplify is worked on the finished stroke (see
            // `dynamic_amount`) from this line.
            fitter: Fitter::new(live_settings(size_across.max(0.5))),
            color: self.drawing_color(),
            size: size_across.max(0.5),
            by_pressure: sub.tip.size_by.pressure,
            last: None,
            clip: IRect::new(
                (-info.style.offset[0]).max(0) as i32,
                (-info.style.offset[1]).max(0) as i32,
                (i64::from(size[0]) - info.style.offset[0]) as i32,
                (i64::from(size[1]) - info.style.offset[1]) as i32,
            ),
            line: FittedLine::new(Mode::Smooth, 0.25, 0.25),
            rows: HashMap::new(),
            dot: Vec::new(),
            stale: false,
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
        let Some(Gesture::Draw(stroke)) = self.gesture.as_mut() else {
            return;
        };
        let at = Vec2::new(p.x - stroke.offset[0] as f32, p.y - stroke.offset[1] as f32);
        // A pen resting in place changes nothing.
        if stroke.last.is_some_and(|(last, _)| (at - last).len() < 1e-3) {
            return;
        }
        stroke.feed(at, pressure);
        stroke.stale = true;
    }

    /// The Pixtor lifted: the runs the preview showed are written to the
    /// layer's raster as one undo step. Nothing of the vector is kept.
    pub(super) fn draw_release(&mut self, mut stroke: DrawStroke, cx: &mut AppletContext<'_>) {
        stroke.fitter.finish();
        // By the rules of pixel mode: a pixel is on when its center is
        // within the stroke.
        let line = simplify_line(stroke.fitter.line(), dynamic_amount(stroke.size))
            .with_mode(Mode::Pixel);
        let spans = line.pixel_spans(stroke.clip);
        let [r, g, b] = stroke.color;
        self.rewrite(cx, &tr!("tool-pixtor"), |pixels, width, height| {
            for span in &spans {
                if span.y < 0 || span.y as u32 >= height {
                    continue;
                }
                for x in span.x0.max(0) as u32..(span.x1.max(0) as u32).min(width) {
                    let at = ((span.y as u32 * width + x) * 4) as usize;
                    pixels[at..at + 4].copy_from_slice(&[r, g, b, 255]);
                }
            }
        });
    }
}
