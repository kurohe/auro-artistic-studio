//! The Pixtor tool: strokes on the `sue-draw` engine, kept as vectors.
//!
//! Every pointer move adds dabs to a [`Fitter`], which re-fits only the
//! open tail of the stroke. Nothing is painted into the layer: a stroke is
//! its fitted line, and the canvas draws that line itself, every frame, as
//! a mesh in screen space ([`paint_stroke`]). What shows is therefore cut
//! at the resolution of the screen, not of the picture: zoom in and the
//! edge stays sharp, the curves stay curves.
//!
//! Strokes are kept in [`SuePaint::pixtor`] with the picture they belong
//! to. They are drawn over the picture's layers, are not part of the
//! layers' pixels (so not of the composite or an export yet) and are not
//! saved with the file or undone yet.
//!
//! Left to the old engine (the press falls through to it): the eraser and
//! the transparent color.

use egui::epaint::Mesh;
use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2 as EVec};
use sue_core::EntityId;
use sue_draw::{Dab, FittedLine, Fitter, Settings, Vec2};
use sue_wm::ui::DotPaint;
use sue_wm::{AppletContext, Theme};

use super::marks;
use crate::studio::{Gesture, SuePaint};
use crate::tools::SubTool;

/// The distance between the dabs laid along a move, in picture pixels.
const STEP: f32 = 1.0;

/// The soft edge of a drawn stroke, in screen pixels.
const FEATHER: f32 = 1.0;

/// A finished Pixtor stroke: the vector, nothing else.
#[derive(Clone, Debug)]
pub(crate) struct PixtorStroke {
    /// The picture it belongs to.
    pub(crate) picture: EntityId,
    /// Where its layer sits in the picture.
    pub(crate) offset: [i64; 2],
    pub(crate) color: [u8; 3],
    pub(crate) line: FittedLine,
}

/// A Pixtor stroke under way.
#[derive(Debug)]
pub(crate) struct DrawStroke {
    picture: EntityId,
    /// Where the layer sits in the picture.
    offset: [i64; 2],
    fitter: Fitter,
    color: [u8; 3],
    /// The brush size across, and whether pressure changes it.
    size: f32,
    by_pressure: bool,
    /// The last dab's place and pressure (layer pixels).
    last: Option<(Vec2, f32)>,
}

impl DrawStroke {
    /// The line fitted so far, where its layer sits and its color.
    pub(crate) fn line(&self) -> (&FittedLine, [i64; 2], [u8; 3]) {
        (self.fitter.line(), self.offset, self.color)
    }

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
}

/// Draws a stroke's line as a mesh in screen space: a strip of the line's
/// width at each point with a one pixel soft edge, round caps, and a round
/// join where the line turns sharply. `screen` takes a picture point to
/// the screen; `zoom` is screen pixels per picture pixel. The line is cut
/// into pieces a quarter of a *screen* pixel from the curve, so it is as
/// smooth as the screen can show at any zoom.
pub(super) fn paint_stroke(
    painter: &Painter,
    line: &FittedLine,
    offset: [i64; 2],
    color: [u8; 3],
    zoom: f32,
    screen: &impl Fn([f32; 2]) -> Pos2,
) {
    let at = |p: Vec2| screen([p.x + offset[0] as f32, p.y + offset[1] as f32]);
    let pieces = line.polyline(0.25 / zoom.max(1e-3));
    let mut points: Vec<(Pos2, f32)> = Vec::with_capacity(pieces.len() + 1);
    if let Some((a, ra, ..)) = pieces.first() {
        points.push((at(*a), *ra * zoom));
    }
    for (_, _, b, rb) in &pieces {
        let (p, r) = (at(*b), *rb * zoom);
        match points.last_mut() {
            // A repeated point only widens the one before.
            Some((q, s)) if (*q - p).length() < 1e-3 => *s = s.max(r),
            _ => points.push((p, r)),
        }
    }
    if points.is_empty()
        && let Some(knot) = line.knots().first()
    {
        points.push((at(knot.pos), knot.radius * zoom));
    }
    let solid = Color32::from_rgb(color[0], color[1], color[2]);
    let mut mesh = Mesh::default();
    if let &[(p, r)] = points.as_slice() {
        disc(&mut mesh, p, r, solid);
    } else if let (Some(&(p, r)), Some(&(q, s))) = (points.first(), points.last()) {
        disc(&mut mesh, p, r, solid);
        disc(&mut mesh, q, s, solid);
        strip(&mut mesh, &points, solid);
    }
    painter.add(Shape::mesh(mesh));
}

/// A round dab: solid to `radius`, then a soft edge.
fn disc(mesh: &mut Mesh, center: Pos2, radius: f32, solid: Color32) {
    let radius = radius.max(0.25);
    let steps = ((radius + FEATHER) * 2.0).clamp(8.0, 48.0) as u32;
    let first = mesh.vertices.len() as u32;
    mesh.colored_vertex(center, solid);
    for (ring, color) in [(radius, solid), (radius + FEATHER, Color32::TRANSPARENT)] {
        for n in 0..steps {
            let angle = n as f32 / steps as f32 * std::f32::consts::TAU;
            mesh.colored_vertex(center + EVec::angled(angle) * ring, color);
        }
    }
    let (inner, outer) = (first + 1, first + 1 + steps);
    for n in 0..steps {
        let next = (n + 1) % steps;
        mesh.add_triangle(first, inner + n, inner + next);
        mesh.add_triangle(inner + n, outer + n, outer + next);
        mesh.add_triangle(inner + n, outer + next, inner + next);
    }
}

/// The body of a line: at each point four vertices across (clear edge,
/// solid, solid, clear edge) joined to the next point's. A sharp turn gets
/// a round join.
fn strip(mesh: &mut Mesh, points: &[(Pos2, f32)], solid: Color32) {
    let direction = |a: Pos2, b: Pos2| (b - a).normalized();
    let colors = [Color32::TRANSPARENT, solid, solid, Color32::TRANSPARENT];
    let mut before: Option<EVec> = None;
    let mut first = None;
    for (index, &(p, r)) in points.iter().enumerate() {
        let r = r.max(0.25);
        let ahead = points.get(index + 1).map(|&(q, _)| direction(p, q));
        let dir = match (before, ahead) {
            (Some(a), Some(b)) => {
                let sum = a + b;
                if sum.length() < 1e-3 { a } else { sum.normalized() }
            }
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => EVec::X,
        };
        let normal = EVec::new(-dir.y, dir.x);
        // The corner is longer across than the line is wide: cap it.
        let miter = before.map_or(1.0, |a| 1.0 / normal.dot(EVec::new(-a.y, a.x)).max(0.5));
        let across = [-(r + FEATHER), -r, r, r + FEATHER];
        let base = mesh.vertices.len() as u32;
        for (offset, color) in across.iter().zip(colors) {
            mesh.colored_vertex(p + normal * (*offset * miter), color);
        }
        if let Some(prev) = first {
            for band in 0..3 {
                let (a, b) = (prev + band, base + band);
                mesh.add_triangle(a, a + 1, b);
                mesh.add_triangle(a + 1, b, b + 1);
            }
        }
        first = Some(base);
        if let (Some(a), Some(b)) = (before, ahead)
            && a.dot(b) < 0.5
        {
            disc(mesh, p, r, solid);
        }
        before = ahead.or(before);
    }
}

/// Draws the vector under the pixels as marks: the fitted centerline, its
/// knots (squares) and each knot's two tangent handles (lines ending in
/// dots). `screen` takes a picture point to the screen.
pub(super) fn paint_vector(
    painter: &Painter,
    line: &FittedLine,
    offset: [i64; 2],
    screen: &impl Fn([f32; 2]) -> Pos2,
    theme: &Theme,
) {
    let violet = theme.focus();
    let at = |p: Vec2| screen([p.x + offset[0] as f32, p.y + offset[1] as f32]);
    let pieces = line.polyline(0.25);
    let mut path: Vec<Pos2> = Vec::with_capacity(pieces.len() + 1);
    if let Some((a, ..)) = pieces.first() {
        path.push(at(*a));
    }
    path.extend(pieces.iter().map(|(_, _, b, _)| at(*b)));
    if path.len() > 1 {
        painter.add(Shape::line(path, Stroke::new(marks::firm(theme), violet)));
    }
    let handle = Stroke::new(marks::hair(theme), violet);
    for (index, knot) in line.knots().iter().enumerate() {
        let from = at(knot.pos);
        if line.knots().len() > 1 {
            let (back, ahead) = line.offsets(index);
            for off in [back, ahead] {
                if off.len() > 1e-3 {
                    let to = at(knot.pos + off);
                    painter.line_segment([from, to], handle);
                    painter.dot_stroke(to, marks::knob_small(theme), handle);
                }
            }
        }
        let square = Rect::from_center_size(from, EVec::splat(marks::control_point(theme)));
        let fill = if knot.corner { violet } else { Color32::WHITE };
        painter.rect_filled(square, egui::CornerRadius::ZERO, fill);
        painter.rect_stroke(
            square,
            egui::CornerRadius::ZERO,
            handle,
            egui::StrokeKind::Inside,
        );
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
            picture: doc.picture,
            offset: info.style.offset,
            fitter: Fitter::new({
                let mut settings = Settings::smooth();
                let tol = sub.amount.max(0.0);
                if tol > 0.0 {
                    settings.pos_tol = 0.25 + tol;
                    settings.rad_tol = 0.25 + tol;
                }
                settings
            }),
            color: self.drawing_color(),
            size: size_across.max(0.5),
            by_pressure: sub.tip.size_by.pressure,
            last: None,
        })));
        self.draw_drag(pos, viewport, size);
        true
    }

    /// The Pixtor moved to `pos`: dabs along the move, and only the open
    /// tail of the line re-fitted. Nothing is painted: the canvas draws the
    /// line itself (`paint_stroke`).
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
    }

    /// The Pixtor lifted: the last span is fitted, and the vector is kept.
    pub(super) fn draw_release(&mut self, mut stroke: DrawStroke) {
        stroke.fitter.finish();
        self.pixtor.push(PixtorStroke {
            picture: stroke.picture,
            offset: stroke.offset,
            color: stroke.color,
            line: stroke.fitter.line().clone(),
        });
    }
}
