//! What is drawn over the picture: selections, shape previews, the
//! brush outline, grids and rulers.

use crate::find_layers::FindLayer as _;
use std::hash::{Hash, Hasher};

use super::draw::{dotted_line, vector_line};
use sue_wm::ui::DotPaint;
use egui::{Color32, Pos2, Rect, Response, Shape, Stroke, Ui, Vec2, pos2};

use super::marks;
use sue_wm::{AppletContext, Theme};

use crate::doc;
use crate::studio::{Gesture, SuePaint};
use crate::tools::Tool;

/// How much of the output frame the title-safe area takes, per side (as
/// New's preview shows it).
#[allow(dead_code)]
const TITLE_SAFE: f32 = 0.8;

impl SuePaint {
    pub(super) fn overlays(
        &mut self,
        ui: &mut Ui,
        viewport: Rect,
        size: [u32; 2],
        response: &Response,
        cx: &AppletContext<'_>,
        theme: &Theme,
    ) {
        if !self.ready {
            return;
        }
        let painter = ui.painter().with_clip_rect(viewport);
        // Read before the document is borrowed mutably below.
        let instancing = self.ruler_instancing();
        let Some(doc) = self.docs.get_mut(self.active) else {
            return;
        };
        let view = doc.view;
        let screen = |p: [f32; 2]| view.to_screen(viewport, size, pos2(p[0], p[1]));
        // The Pictor stroke under way: the vector through a pixel filter,
        // nothing written before the pen lifts.
        if let Some(Gesture::Draw(stroke)) = &mut self.gesture {
            stroke.refresh();
            stroke.paint_preview(&painter, &screen);
        }
        // Grids.
        let visible = {
            let points = [
                viewport.left_top(),
                viewport.right_top(),
                viewport.right_bottom(),
                viewport.left_bottom(),
            ]
            .map(|corner| view.to_picture(viewport, size, corner));
            let min_x = points
                .iter()
                .map(|p| p.x)
                .fold(f32::INFINITY, f32::min)
                .max(0.0);
            let max_x = points
                .iter()
                .map(|p| p.x)
                .fold(f32::NEG_INFINITY, f32::max)
                .min(size[0] as f32);
            let min_y = points
                .iter()
                .map(|p| p.y)
                .fold(f32::INFINITY, f32::min)
                .max(0.0);
            let max_y = points
                .iter()
                .map(|p| p.y)
                .fold(f32::NEG_INFINITY, f32::max)
                .min(size[1] as f32);
            [min_x, min_y, max_x, max_y]
        };
        // Lines `step` apart through `origin`, in picture pixels.
        let lines = |step: f32, origin: [f32; 2], color: Color32| {
            let count = ((visible[2] - visible[0]) / step) + ((visible[3] - visible[1]) / step);
            if count > 600.0 || step <= 0.0 {
                return;
            }
            let mut x = origin[0] + ((visible[0] - origin[0]) / step).floor() * step;
            while x <= visible[2] {
                painter.line_segment(
                    [screen([x, visible[1]]), screen([x, visible[3]])],
                    Stroke::new(marks::hair(theme), color),
                );
                x += step;
            }
            let mut y = origin[1] + ((visible[1] - origin[1]) / step).floor() * step;
            while y <= visible[3] {
                painter.line_segment(
                    [screen([visible[0], y]), screen([visible[2], y])],
                    Stroke::new(marks::hair(theme), color),
                );
                y += step;
            }
        };
        if self.pixel_grid && view.zoom >= 12.0 {
            lines(1.0, [0.0, 0.0], Color32::from_black_alpha(40));
        }
        if self.grid {
            // The picture's grid (View, Grid Settings): its divisions
            // fainter than its main lines.
            let grid = crate::grid::Grid::of(cx.world.current(), doc.picture);
            let origin = crate::grid::origin_of(cx.world.current(), doc.picture, size);
            if grid.divisions > 1 {
                lines(
                    grid.step(),
                    origin,
                    Color32::from_rgba_unmultiplied(0, 120, 255, 30),
                );
            }
            lines(
                grid.gap,
                origin,
                Color32::from_rgba_unmultiplied(0, 120, 255, 70),
            );
        }
        // Webtoon Display Settings: where each screen of the reader's
        // device ends, numbered.
        if cx
            .rice()
            .get_bool(crate::dialogs::assets::WEBTOON_GUIDES)
            .unwrap_or(false)
        {
            let tall = crate::dialogs::assets::screen_height(
                cx.rice().get_str(crate::dialogs::assets::WEBTOON_SCREEN),
                size[0],
            );
            let mut y = tall;
            let mut screen_number = 1;
            while y < size[1] as f32 && screen_number < 400 {
                marks::guide(
                    &painter,
                    vec![screen([0.0, y]), screen([size[0] as f32, y])],
                    false,
                    theme,
                );
                let at = screen([0.0, y]) + Vec2::new(0.0, theme.space(sue_wm::ui::Space::S1));
                marks::tag(
                    &painter,
                    at,
                    &tr!("webtoon-screen-end", value = screen_number),
                    theme,
                );
                y += tall;
                screen_number += 1;
            }
        }
        // A selection being drawn: a dotted line round every pixel painted
        // on its layer at all.
        if let Some(layer) = self.selection_session
            && self.toolbox.current().dotted_outline
            && cx
                .world
                .documents
                .get(&doc.picture)
                .is_some_and(|document| document.layer(layer).is_some())
            && let Ok(entity) = cx.world.current().find_layer(layer)
            && let Some(raster) = doc::raster(cx.world.current(), layer)
        {
            let style = sue_model::picture::LayerStyle::of(entity);
            if style.visible {
                let mut hasher = std::hash::DefaultHasher::new();
                (layer.to_u128(), style.offset).hash(&mut hasher);
                (raster.width(), raster.height()).hash(&mut hasher);
                raster.tile_revisions().hash(&mut hasher);
                let stamp = hasher.finish();
                if self.sketch_edges.as_ref().is_none_or(|(seen, _)| *seen != stamp) {
                    let painted: Vec<bool> = raster.bytes().map_or_else(Vec::new, |bytes| {
                        bytes.as_chunks::<4>().0.iter().map(|pixel| pixel[3] > 0).collect()
                    });
                    let lines = sue_draw::vector_outlines(&painted, raster.width(), raster.height());
                    self.sketch_edges = Some((stamp, lines));
                }
                if let Some((_, lines)) = &self.sketch_edges {
                    let [dx, dy] = style.offset.map(|value| value as f32);
                    let place = |p: sue_draw::Vec2| screen([p.x + dx, p.y + dy]);
                    // Half a point from the curve at any zoom.
                    let tol = (0.5 / view.zoom.max(1e-3)).clamp(0.05, 1.0);
                    for line in lines {
                        let pieces = line.polyline(tol);
                        let points: Vec<Pos2> = pieces
                            .first()
                            .map(|piece| place(piece.0))
                            .into_iter()
                            .chain(pieces.iter().map(|piece| place(piece.2)))
                            .collect();
                        dotted_line(&painter, &points, viewport, 4.0, marks::hair(theme));
                    }
                }
            }
        }
        // The selection.
        if self.show_selection
            && let Some(selection) = &doc.selection
        {
            let edges = doc.edges.get_or_insert_with(|| selection.edges());
            if edges.len() < 60_000 {
                for [a, b] in edges.iter() {
                    let (a, b) = (screen(*a), screen(*b));
                    painter.line_segment([a, b], Stroke::new(marks::bold(theme), Color32::BLACK));
                    painter.line_segment([a, b], Stroke::new(marks::hair(theme), Color32::WHITE));
                }
            }
        }
        // What a drag is drawing.
        match &self.gesture {
            Some(Gesture::Shape {
                tool,
                sub,
                from,
                to,
                ..
            }) => {
                let outline = Stroke::new(marks::hair(theme), theme.border_active);
                let (min, max) = (from.min(*to), from.max(*to));
                match tool {
                    Tool::Ruler =>
                    {
                        // A ruler keeps to its
                        // Step of angle, or Shift's 45 degrees, as it
                        // will be laid (canvas/tools/ruler.rs).
                        let end = if tool == &Tool::Ruler {
                            super::shape::line_constrained(
                                [from.x, from.y],
                                [to.x, to.y],
                                if sub.mode == 9 && sub.omni_right_angle && !sub.omni_perspective {
                                    90.0
                                } else {
                                    sub.angle_step
                                },
                                self.modifiers.shift,
                            )
                        } else {
                            [to.x, to.y]
                        };
                        if tool == &Tool::Ruler && sub.mode == 9 && sub.omni_quad {
                            let box_ = [[from.x, from.y], [to.x, from.y], [to.x, to.y], [from.x, to.y]];
                            let box_ = box_.into_iter().map(screen).collect();
                            painter.add(Shape::closed_line(box_, outline));
                        } else {
                            painter.line_segment([screen([from.x, from.y]), screen(end)], outline);
                        }
                    }
                    _ => {
                        let points = [
                            [min.x, min.y],
                            [max.x, min.y],
                            [max.x, max.y],
                            [min.x, max.y],
                        ]
                        .map(screen);
                        painter.add(Shape::closed_line(points.to_vec(), outline));
                    }
                }
            }
            Some(Gesture::LassoFill { points, .. }) => {
                // The very line whose inside fills when the pen lifts.
                let path = super::draw::fitted_outline(points).into_iter().map(screen).collect();
                marks::selection_path(&painter, path, false, theme);
            }
            Some(Gesture::Comic(edit)) => {
                for outline in edit.outlines() {
                    let path = outline.into_iter().map(screen).collect::<Vec<_>>();
                    painter.add(Shape::closed_line(
                        path,
                        Stroke::new(marks::firm(theme), theme.border_active),
                    ));
                }
            }
            _ => {}
        }
        // The Object tool on effect lines: their handles.
        if self.toolbox.tool() == Tool::Operation
            && self.gesture.is_none()
            && let Some(lines) = doc
                .layer
                .and_then(|layer| Self::effect_of(cx.world.current(), layer))
        {
            let stroke = Stroke::new(marks::hair(theme), theme.border_active);
            let outline = crate::comic::effect_outline(&lines)
                .into_iter()
                .map(screen)
                .collect();
            painter.add(if lines.speed {
                Shape::line(outline, stroke)
            } else {
                Shape::closed_line(outline, stroke)
            });
            for end in [lines.a, lines.b] {
                painter.dot_filled(screen(end), marks::knob(theme), theme.border_active);
            }
        }
        if doc.show_rulers {
            let segments = Self::omni_sub(&self.toolbox)
                .is_some_and(|sub| sub.omni_segment && (sub.omni_quad || !sub.omni_perspective));
            let rulers = crate::rulers::Rulers::seen(cx.world.current(), doc.layer)
                .instanced(instancing.0, instancing.1);
            ruler_overlay(
                &painter,
                &rulers,
                [
                    doc.ruler_on && crate::commands::special_snaps(cx.world.current(), doc.picture),
                    doc.snap_ruler,
                ],
                segments,
                &screen,
                theme,
            );
        }
        // A curve ruler being placed, or a ruler being drawn with the pen,
        // in the color rulers have.
        let violet = theme.focus();
        if !self.curve_points.is_empty() {
            let mut points = self.curve_points.clone();
            if let Some(pointer) = self.pointer {
                let at = view.to_picture(viewport, size, pointer);
                points.push([at.x, at.y]);
            }
            let path = crate::rulers::Path::curve(&points);
            let line: Vec<Pos2> = path.points.iter().map(|point| screen(*point)).collect();
            vector_line(&painter, &line, Stroke::new(marks::firm(theme), violet));
            for point in &self.curve_points {
                painter.dot_stroke(screen(*point), marks::knob(theme), Stroke::new(marks::firm(theme), violet));
            }
        }
        if let Some(Gesture::RulerPen { points }) = &self.gesture {
            let path = crate::rulers::Path::pen(points);
            let line: Vec<Pos2> = path.points.iter().map(|point| screen(*point)).collect();
            vector_line(&painter, &line, Stroke::new(marks::firm(theme), violet));
        }
        // The brush outline under the pointer.
        let tool = self.toolbox.tool();
        if response.hovered()
            && (tool.paints()
                || tool == Tool::Blend)
            && let Some(pointer) = self.pointer
        {
            let radius =
                (self.toolbox.current().tip.size * 0.5 * view.zoom).max(marks::speck_mid(theme));
            // Preferences, Cursor: the brush's outline, a crosshair or a dot.
            let shape = cx
                .rice()
                .get_str("sue_paint.brush_cursor")
                .unwrap_or("brush");
            let dark = Stroke::new(marks::bold(theme), Color32::from_black_alpha(140));
            let light = Stroke::new(marks::hair(theme), Color32::from_white_alpha(220));
            match shape {
                "crosshair" => {
                    for stroke in [dark, light] {
                        painter.line_segment(
                            [
                                pointer - Vec2::X * marks::arm(theme),
                                pointer + Vec2::X * marks::arm(theme),
                            ],
                            stroke,
                        );
                        painter.line_segment(
                            [
                                pointer - Vec2::Y * marks::arm(theme),
                                pointer + Vec2::Y * marks::arm(theme),
                            ],
                            stroke,
                        );
                    }
                }
                "dot" => {
                    painter.dot_filled(pointer, marks::speck_big(theme), Color32::from_black_alpha(160));
                    painter.dot_filled(pointer, marks::speck_mid(theme), Color32::WHITE);
                }
                _ => {
                    painter.dot_stroke(pointer, radius, dark);
                    painter.dot_stroke(pointer, radius, light);
                    painter.dot_filled(pointer, marks::speck(theme), Color32::WHITE);
                }
            }
        }
        let _ = cx;
    }
}

/// Draws `rulers` (picture pixels, `screen` maps them) in the theme's
/// accent, faint while their snapping (`[special, linear]`) is off.
#[allow(clippy::too_many_arguments, reason = "the rulers and how they show")]
fn ruler_overlay(
    painter: &egui::Painter,
    rulers: &crate::rulers::Rulers,
    snapping: [bool; 2],
    segments: bool,
    screen: &dyn Fn([f32; 2]) -> Pos2,
    theme: &Theme,
) {
    // Sue's own color for rulers, the theme's accent (rule 10 of the
    // 0.0.8 plan: no color matched to Clip Studio Paint's).
    let violet = theme.focus();
    let tone = |on: bool| {
        if on {
            violet
        } else {
            violet.gamma_multiply(0.35)
        }
    };
    let (special, linear) = (tone(snapping[0]), tone(snapping[1]));
    // A whole line through two different points, with no end in view.
    let through = |a: [f32; 2], b: [f32; 2], stroke: Stroke| {
        endless_ruler_line(painter, screen(a), screen(b), stroke);
    };
    if let Some(omni) = &rulers.omni {
        // Each line runs right across, unless only its segment shows. A free
        // ruler's copies are drawn too, the lines and circles strokes follow.
        for instance in omni.instances() {
            match instance {
                crate::rulers::OmniInstance::Line([a, b]) => {
                    let stroke = Stroke::new(marks::firm(theme), linear);
                    if segments {
                        // Only between its two dots, no extension past them.
                        vector_line(painter, &[screen(a), screen(b)], stroke);
                    } else {
                        through(a, b, stroke);
                    }
                }
                crate::rulers::OmniInstance::Circle { center, radius } => {
                    let path = crate::rulers::Path::figure(
                        [center[0] - radius, center[1] - radius],
                        [center[0] + radius, center[1] + radius],
                        true,
                    );
                    let mut ring: Vec<Pos2> = path.points.iter().map(|point| screen(*point)).collect();
                    ring.extend(ring.first().copied());
                    vector_line(painter, &ring, Stroke::new(marks::hair(theme), linear));
                }
            }
        }
        for quad in omni.quads() {
            if let Some([a, b]) = quad.predicted_horizon() {
                through(a, b, Stroke::new(marks::firm(theme), special));
                for point in quad.vanishing_points().into_iter().flatten() {
                    painter.dot_filled(screen(point), marks::speck_mid(theme), special);
                }
            }
        }
        if let Some(height) = omni.horizon {
            // The horizon: flat across the picture, through both handles.
            // A second point far enough along to keep its direction when zoomed out.
            through([0.0, height], [1000.0, height], Stroke::new(marks::firm(theme), special));
        }
        // Handles: the two on the horizon, or each end of the one line.
        let handles: Vec<[f32; 2]> = if omni.horizon.is_some() {
            omni.lines.iter().map(|line| line[0]).collect()
        } else {
            omni.lines.iter().flat_map(|line| line.iter().copied()).collect()
        };
        for point in handles {
            painter.rect_stroke(
                Rect::from_center_size(screen(point), Vec2::splat(marks::square(theme))),
                egui::CornerRadius::ZERO,
                Stroke::new(marks::firm(theme), special),
                egui::StrokeKind::Middle,
            );
        }
        for (_, _, at) in omni.intersections() {
            painter.dot_stroke(screen(at), marks::ring_small(theme), Stroke::new(marks::firm(theme), special));
            painter.dot_filled(screen(at), marks::speck_mid(theme), special);
        }
    }
    for path in &rulers.paths {
        let mut points: Vec<Pos2> = path.points.iter().map(|point| screen(*point)).collect();
        if path.closed
            && let Some(first) = points.first().copied()
        {
            points.push(first);
        }
        vector_line(painter, &points, Stroke::new(marks::firm(theme), linear));
    }
}

/// The ruler line through `a` and `b` (screen), running on past both to
/// the edges of what `painter` shows.
fn endless_ruler_line(painter: &egui::Painter, a: Pos2, b: Pos2, stroke: Stroke) {
    let point = |p: Pos2| sue_draw::Vec2::new(p.x, p.y);
    // A little past the edges, so the line's round ends never show.
    let shown = painter.clip_rect().expand(stroke.width);
    if let Some((from, to)) = sue_draw::EndlessLine::joining(point(a), point(b))
        .and_then(|line| line.within(point(shown.min), point(shown.max)))
    {
        vector_line(
            painter,
            &[Pos2::new(from.x, from.y), Pos2::new(to.x, to.y)],
            stroke,
        );
    }
}

