//! The Pixtor tool: strokes on the `sue-draw` engine, drawn as vectors and
//! written to the layer as pixels when the pen lifts.
//!
//! Every pointer move adds dabs to a [`Fitter`] (smooth, tolerances
//! scaled to the brush), which re-fits only the open tail of the stroke.
//! No pixel is written, or even cut, before the pen lifts: while drawing the
//! canvas shows the fitted line as a mesh whose vertices are snapped to the
//! picture's pixel grid (a pixel filter on the vector, [`paint_preview`]).
//! When the pen lifts the last span is fitted, simplified (see
//! `dynamic_amount`) and written to the layer's raster as one undo step; no
//! vector is kept.
//!
//! Left to the old engine (the press falls through to it): the eraser and
//! the transparent color.

use egui::epaint::Mesh;
use egui::{Color32, Painter, Pos2, Rect, Shape};
use sue_draw::{Coverage, Dab, FittedLine, Fitter, IRect, Mode, Settings, Vec2};
use sue_platform::time::Instant;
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

/// The Simplify of a stroke drawn with a brush `BASE_SIZE` across, slowly.
const BASE_AMOUNT: f32 = 15.0;
/// The brush size (picture pixels) `BASE_AMOUNT` is for.
const BASE_SIZE: f32 = 5.0;
/// The pen speed (picture pixels a second) that doubles the Simplify.
const SPEED_REF: f32 = 1500.0;
/// The most the speed adds, as a multiple of the size's Simplify: at the
/// top a stroke is simplified three times as much as a slow one.
const MAX_SPEED_GAIN: f32 = 2.0;

/// The Simplify (percent) a stroke is given as it is drawn: 15 for a
/// brush 5 across drawn slowly, growing in step with the brush size and
/// with how fast the pen went on the whole (`speed`, picture pixels a
/// second), never above [`SIMPLIFY_MAX`].
fn dynamic_amount(size: f32, speed: f32) -> f32 {
    let by_size = BASE_AMOUNT * size / BASE_SIZE;
    let by_speed = 1.0 + (speed / SPEED_REF).clamp(0.0, MAX_SPEED_GAIN);
    (by_size * by_speed).clamp(0.0, SIMPLIFY_MAX)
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
    /// When the pen pressed, and how far it has gone since (layer pixels),
    /// for the pen's speed.
    started: Instant,
    travelled: f32,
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
        self.travelled += (to - from).len();
        let count = ((to - from).len() / STEP).ceil() as u32;
        for n in 1..=count {
            let t = n as f32 / count as f32;
            let at = from + (to - from) * t;
            let dab = Dab::from_pen(at, self.size, p0 + (pressure - p0) * t);
            self.fitter.push(dab);
        }
        self.last = Some((to, pressure));
    }
}

impl DrawStroke {
    /// The stroke under way, shown through the pixel filter: the fine line
    /// as a mesh of solid triangles, every vertex snapped to a corner of the
    /// picture's pixel grid. Nothing is cut into pixels or sent to a
    /// texture, so the cost follows the knots, not the brush size. `screen`
    /// takes a picture point to the screen.
    pub(crate) fn paint_preview(&self, painter: &Painter, screen: &impl Fn([f32; 2]) -> Pos2) {
        let color = Color32::from_rgb(self.color[0], self.color[1], self.color[2]);
        let (ox, oy) = (self.offset[0] as f32, self.offset[1] as f32);
        let snap = |p: Vec2| screen([(p.x + ox).round(), (p.y + oy).round()]);
        let mut mesh = Mesh::default();
        let quad = |mesh: &mut Mesh, p: [Vec2; 4]| {
            let base = mesh.vertices.len() as u32;
            for v in p {
                mesh.colored_vertex(snap(v), color);
            }
            mesh.add_triangle(base, base + 1, base + 2);
            mesh.add_triangle(base, base + 2, base + 3);
        };
        let disc = |mesh: &mut Mesh, c: Vec2, r: f32| {
            let n = (r.ceil() as usize).clamp(8, 40);
            let base = mesh.vertices.len() as u32;
            mesh.colored_vertex(snap(c), color);
            for k in 0..n {
                let a = k as f32 / n as f32 * std::f32::consts::TAU;
                mesh.colored_vertex(snap(Vec2::new(c.x + r * a.cos(), c.y + r * a.sin())), color);
            }
            for k in 0..n as u32 {
                mesh.add_triangle(base, base + 1 + k, base + 1 + (k + 1) % n as u32);
            }
        };
        // A pixel line never thins below half a pixel across.
        let rad = |r: f32| r.max(0.5);
        let pieces = self.fitter.line().polyline((self.size * 0.05).clamp(0.5, 2.0));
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
            // Round the joins that turn, and the start; the nearly straight
            // ones need no disc.
            if prev.map_or(true, |p| p.x * dir.x + p.y * dir.y < 0.97) {
                disc(&mut mesh, *a, ra);
            }
            prev = Some(dir);
        }
        if let Some((_, _, b, rb)) = pieces.last() {
            disc(&mut mesh, *b, rad(*rb));
        } else if let Some(k) = self.fitter.line().knots().first() {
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
            started: Instant::now(),
            travelled: 0.0,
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
        stroke.feed(at, pressure);
        // Nothing else: the canvas paints the fine line itself, every
        // frame, through the pixel filter (`paint_preview`).
    }

    /// The Pixtor lifted: the last span is fitted, and the stroke's pixels
    /// are written to the layer's raster as one undo step. Nothing of the
    /// vector is kept.
    pub(super) fn draw_release(&mut self, mut stroke: DrawStroke, cx: &mut AppletContext<'_>) {
        stroke.fitter.finish();
        let seconds = stroke.started.elapsed().as_secs_f32().max(0.05);
        let amount = dynamic_amount(stroke.size, stroke.travelled / seconds).round();
        // Written by the rules of pixel mode: a pixel is on when its center
        // is within the stroke.
        let line = simplify_line(stroke.fitter.line(), amount).with_mode(Mode::Pixel);
        let [r, g, b] = stroke.color;
        self.rewrite(cx, &tr!("tool-pixtor"), |pixels, width, height| {
            let layer = IRect::new(0, 0, width as i32, height as i32);
            let rect = layer.intersect(line.bounds());
            if rect.is_empty() {
                return;
            }
            let mut cov = Coverage::new(rect);
            line.render(rect, &mut cov);
            for y in rect.y0..rect.y1 {
                for x in rect.x0..rect.x1 {
                    if cov.get(x, y) > 0.5 {
                        let at = ((y as u32 * width + x as u32) * 4) as usize;
                        pixels[at..at + 4].copy_from_slice(&[r, g, b, 255]);
                    }
                }
            }
        });
    }
}
