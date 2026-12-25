//! The rows of `sue_draw`'s options.

use egui::{Color32, Pos2, Rect, Sense, Ui, Vec2};
use sue_draw::{BrushOption, Section, SectionKind};
use sue_wm::ui::Density;
use sue_wm::ui::slider_styles::BLUR_EDGE;

use super::fill::CLOSE_TARGETS;
use super::{Category, Rows, field_room};
use crate::studio::TextureBox;
use crate::tools::{Formation, SubTool};

/// Draws `sections`, each a check box that shows or hides its options.
pub(super) fn sections(
    ui: &mut Ui,
    rows: &mut Rows<'_>,
    sections: &[Section],
    sub: &mut SubTool,
    texture: &mut TextureBox,
) {
    for section in sections {
        let (id, label, category) = match section.kind {
            SectionKind::Basic => ("basic", tr!("basic-section"), Category::BrushSize),
            SectionKind::Shape => ("shape", tr!("shape-section"), Category::BrushSize),
            SectionKind::Fill => ("fill-section", tr!("basic-section"), Category::Ink),
            SectionKind::Area => ("area-section", Category::Area.label(), Category::Area),
            SectionKind::Reference => ("reference-section", Category::Reference.label(), Category::Reference),
        };
        let key = egui::Id::unique(("sue-paint-option-section", id));
        let mut open = ui.data(|data| data.get_temp(key)).unwrap_or(true);
        // Showing a section is not a change to the sub tool, so a locked
        // one can still be looked through.
        let locked = !std::mem::replace(&mut rows.enabled, true);
        let top = ui.cursor().top();
        rows.check(ui, id, category, &label, None, &mut open);
        rows.enabled = !locked;
        // A chevron at the header's right end (down while the section is
        // shown, right while it is hidden), and a line under the header.
        let side = Density::of(ui).icon_button();
        let bottom = ui.cursor().top().max(top + side);
        let spot = Rect::from_min_max(
            Pos2::new(ui.max_rect().right() - side, top),
            Pos2::new(ui.max_rect().right(), bottom),
        );
        let chevron = ui.interact(spot, key.with("chevron"), Sense::click());
        if chevron.clicked() {
            open = !open;
        }
        let c = spot.center();
        let w = side * 0.2;
        let points = if open {
            vec![Pos2::new(c.x - w, c.y - w * 0.5), Pos2::new(c.x, c.y + w * 0.5), Pos2::new(c.x + w, c.y - w * 0.5)]
        } else {
            vec![Pos2::new(c.x - w * 0.5, c.y - w), Pos2::new(c.x + w * 0.5, c.y), Pos2::new(c.x - w * 0.5, c.y + w)]
        };
        let tint = ui.visuals().text_color();
        ui.painter().add(egui::Shape::line(points, egui::Stroke::new(1.5, tint)));
        ui.separator();
        ui.data_mut(|data| data.insert_temp(key, open));
        if open {
            for option in section.options {
                if *option == BrushOption::Texture {
                    texture.row(ui, rows);
                } else {
                    draw(ui, rows, *option, sub);
                }
            }
        }
    }
}

/// The row of one option.
pub(super) fn draw(ui: &mut Ui, rows: &mut Rows<'_>, option: BrushOption, sub: &mut SubTool) {
    let tip = &mut sub.tip;
    match option {
        BrushOption::Size => super::paint::brush_size_row(ui, rows, tip),
        BrushOption::Opacity => {
            rows.row(ui, "opacity", Category::Ink, |ui, theme, enabled| {
                super::size_opacity::opacity_row(ui, theme, &mut tip.opacity, enabled)
            });
        }
        BrushOption::Smooth => {
            rows.check(
                ui,
                "smooth-stroke",
                Category::BrushSize,
                &tr!("smooth-stroke"),
                Some(&tr!("smooth-stroke-hint")),
                &mut tip.smooth,
            );
        }
        // A box of its own, drawn by `sections`.
        BrushOption::Texture => {}
        BrushOption::BlendMode => {
            super::blend_mode_row(ui, rows, "stroke-blend", &mut sub.blend);
        }
        BrushOption::BlurEdge => blur_edge_row(ui, rows, &mut tip.blur, &mut tip.blur_knobs),
        BrushOption::AreaOpacity => {
            rows.percent(
                ui,
                "fill-opacity",
                Category::Ink,
                &tr!("opacity"),
                &mut tip.opacity,
                0.0,
                100.0,
            );
        }
        BrushOption::CloseTarget => {
            let names: Vec<String> = CLOSE_TARGETS
                .iter()
                .map(|target| crate::dialogs::target_label(*target))
                .collect();
            let mut chosen = CLOSE_TARGETS
                .iter()
                .position(|target| *target == sub.close_target)
                .unwrap_or(0);
            if rows.choice(
                ui,
                "close-target",
                Category::Area,
                &tr!("target-color"),
                &mut chosen,
                &names,
            ) {
                sub.close_target = CLOSE_TARGETS[chosen];
            }
        }
        BrushOption::ConnectedOnly => {
            rows.check(
                ui,
                "connected-only",
                Category::Area,
                &tr!("apply-to-connected-pixels-only"),
                Some(&tr!("apply-to-connected-pixels-only-hint")),
                &mut sub.connected_only,
            );
        }
        BrushOption::CloseGap => {
            let gaps = [
                tr!("none"),
                tr!("weak"),
                tr!("medium"),
                tr!("strong"),
                tr!("max"),
            ];
            let mut gap = (sub.gap as usize).min(gaps.len() - 1);
            if rows.choice(
                ui,
                "close-gap",
                Category::Area,
                &tr!("close-gap"),
                &mut gap,
                &gaps,
            ) {
                sub.gap = gap as u32;
            }
        }
        BrushOption::Tolerance => {
            rows.percent(
                ui,
                "tolerance",
                Category::Area,
                &tr!("tolerance"),
                &mut sub.tolerance,
                0.0,
                100.0,
            );
        }
        BrushOption::AreaScaling => {
            let mut spread = sub.spread as f32;
            if rows.slider(
                ui,
                "area-scaling",
                Category::Area,
                &tr!("area-scaling"),
                &mut spread,
                -20.0..=20.0,
                &tr!("px"),
                false,
            ) {
                sub.spread = spread.round() as i32;
            }
        }
        BrushOption::Refer => super::fill::refer_rows(ui, rows, sub),
        BrushOption::Formation => {
            const KINDS: [Formation; 3] = [Formation::Free, Formation::Square, Formation::Circle];
            let names = [
                tr!("freehand"),
                tr!("square-formation"),
                tr!("circle-formation"),
            ];
            let mut chosen = KINDS
                .iter()
                .position(|kind| *kind == sub.formation)
                .unwrap_or(0);
            if rows.choice(
                ui,
                "formation",
                Category::BrushSize,
                &tr!("formation"),
                &mut chosen,
                &names,
            ) {
                sub.formation = KINDS[chosen];
            }
        }
        // No engine lists it: the row is here for one that would.
        BrushOption::DottedOutline => {
            rows.check(
                ui,
                "dotted-outline",
                Category::BrushSize,
                &tr!("dotted-outline"),
                None,
                &mut sub.dotted_outline,
            );
        }
        BrushOption::Filled => {
            rows.check(
                ui,
                "formation-filled",
                Category::BrushSize,
                &tr!("filled"),
                None,
                &mut sub.filled,
            );
        }
    }
}

/// How solid the stroke is at the share `x` of the Blur edge rail, for
/// the knobs `[solid ends, half clear, fully clear]`.
fn edge_cover(knobs: &[f32; 3], x: f32) -> f32 {
    let [near, mid, far] = *knobs;
    if x <= near {
        return 1.0;
    }
    if x >= far {
        return 0.0;
    }
    let width = far - near;
    let half = ((mid - near) / width).clamp(0.02, 0.98);
    // (1 - u)^g is a half at `half` when g = ln 0.5 / ln (1 - half).
    (1.0 - (x - near) / width).powf(0.5_f32.ln() / (1.0 - half).ln())
}

/// Blur edge: a rail that fades from solid to clear with three knobs on
/// it (where solid ends, where it is half clear, where it is clear), and
/// a swatch beside it that shows the stroke's edge falling off so.
fn blur_edge_row(ui: &mut Ui, rows: &mut Rows<'_>, blur: &mut f32, knobs: &mut [f32; 3]) {
    /// Stacked discs the swatch's falloff is drawn with.
    const RINGS: u32 = 24;
    let style = BLUR_EDGE;
    let label_width = super::name_width(rows.theme);
    let label = tr!("blur-edge");
    rows.row(ui, "blur-edge", Category::BrushTip, |ui, theme, enabled| {
        let side = Density::of(ui).icon_button() * 2.0;
        let height = Density::of(ui).control_height() * style.heights;
        ui.horizontal(|ui| {
            ui.add_sized([label_width, height], egui::Label::new(label.as_str()));
            let room = field_room(ui, theme);
            let sense = if enabled { Sense::drag() } else { Sense::hover() };
            let (rect, response) = ui.allocate_exact_size(Vec2::new(room, height), sense);
            let rail = Rect::from_min_max(
                Pos2::new(rect.left(), rect.top() + height * style.rail_top),
                Pos2::new(rect.right(), rect.bottom() - height * style.rail_bottom),
            );
            if enabled && let Some(pointer) = response.interact_pointer_pos() {
                let t = ((pointer.x - rail.left()) / rail.width().max(1.0)).clamp(0.0, 1.0);
                let key = response.id.with("knob");
                if response.drag_started() {
                    // The nearest knob; on a tie the outer one, so knobs
                    // stacked at 0 are pulled out from the last.
                    let pick = (0..3)
                        .rev()
                        .min_by(|a, b| (knobs[*a] - t).abs().total_cmp(&(knobs[*b] - t).abs()))
                        .unwrap_or(2);
                    ui.data_mut(|data| data.insert_temp(key, pick));
                }
                if response.dragged() {
                    let pick: usize = ui.data(|data| data.get_temp(key)).unwrap_or(2);
                    let low = if pick == 0 { 0.0 } else { knobs[pick - 1] };
                    let high = if pick == 2 { 1.0 } else { knobs[pick + 1] };
                    knobs[pick] = t.clamp(low, high);
                    *blur = (knobs[2] - knobs[0]) * 100.0;
                }
            }
            let painter = ui.painter_at(rect.expand(1.0));
            painter.rect_filled(rail, style.corner, style.rail.color(theme));
            let fade = style.fade.color(theme);
            let mut mesh = egui::Mesh::default();
            for i in 0..=style.columns {
                let x = i as f32 / style.columns as f32;
                let color = fade.gamma_multiply(edge_cover(knobs, x));
                let at = rail.left() + x * rail.width();
                mesh.colored_vertex(Pos2::new(at, rail.top()), color);
                mesh.colored_vertex(Pos2::new(at, rail.bottom()), color);
                if i > 0 {
                    let v = i * 2;
                    mesh.add_triangle(v - 2, v - 1, v);
                    mesh.add_triangle(v - 1, v + 1, v);
                }
            }
            painter.add(egui::Shape::mesh(mesh));
            let s = height * style.marker;
            let fill = if enabled {
                style.fill
            } else {
                style.disabled_fill
            }
            .color(theme);
            let outline = egui::Stroke::new(style.outline_width, style.outline.color(theme));
            for knob in *knobs {
                let x = rail.left() + knob * rail.width();
                painter.add(egui::Shape::convex_polygon(
                    vec![
                        Pos2::new(x - s, rail.top() - 2.0 * s),
                        Pos2::new(x + s, rail.top() - 2.0 * s),
                        Pos2::new(x, rail.top() - 1.0),
                    ],
                    fill,
                    outline,
                ));
            }
        });
        // The preview sits under the rail, so no knob is ever over it.
        ui.horizontal(|ui| {
            ui.add_space(label_width + ui.spacing().item_spacing.x);
            let (swatch, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
            let painter = ui.painter_at(swatch);
            painter.rect_filled(swatch, 0.0, Color32::BLACK);
            // The discs are stacked outside in, each with the alpha that
            // lifts the stack's coverage from the one before to what the
            // rail says at its radius.
            let radius = swatch.width() * 0.3;
            let spread = (knobs[2] - knobs[0]) * radius;
            let mut before = 0.0_f32;
            for j in 1..=RINGS {
                let step = j as f32 / RINGS as f32;
                let cover = edge_cover(knobs, knobs[2] - (knobs[2] - knobs[0]) * step);
                let alpha = if before >= 1.0 {
                    0.0
                } else {
                    ((cover - before) / (1.0 - before)).clamp(0.0, 1.0)
                };
                before = before.max(cover);
                let r = (radius + spread - 2.0 * spread * step).max(0.5);
                let tint = Color32::from_white_alpha((alpha * 255.0).round() as u8);
                painter.circle_filled(swatch.center(), r, tint);
            }
        });
    });
}
