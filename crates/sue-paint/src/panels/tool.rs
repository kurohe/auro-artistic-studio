//! The Tool palette: a button for every entry of the toolbox, in its
//! order, then the main and sub colors as overlapping circles with their
//! swap, and the transparent color.
//!
//! A button is dragged to another place to reorder the palette; a sub
//! tool dragged from the Sub Tool palette and let go between two buttons
//! becomes a tool of its own there, or let go on a button joins that
//! tool. The arrangement is kept in the data folder as a tool layout
//! (`tools.suetools`, `docs/tool-layout-format.md`), so it comes back
//! next time and can be exported, shared and imported.

use sue_wm::ui::DotPaint;
use egui::{Color32, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use sue_wm::icons::Icon as WmIcon;
use sue_wm::ui::{Density, Radius, Space};
use sue_wm::{AppletContext, Theme};

use crate::color;
use crate::panels::Flow;
use crate::panels::tool_property::is_liquify_mode;
use crate::studio::SuePaint;
use crate::tools::layout::ToolLayout;
use crate::tools::{SATURATED_LINES, SPEED_LINES, Tool, ToolSlot};

/// The file in Sue Paint's data folder that keeps the tool palette's
/// arrangement between runs.
pub(crate) const TOOLS_FILE: &str = "tools.suetools";

/// What is being dragged between the tool palettes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ToolDrag {
    /// Tool palette entry `.0`.
    Slot(usize),
    /// Sub tool `index` of tool palette entry `slot`.
    Sub { slot: usize, index: usize },
}

/// `true` if tool palette entry `slot` is Liquify: Blend sub tools that
/// all liquify.
pub(crate) fn slot_is_liquify(slot: &ToolSlot) -> bool {
    slot.kind == Tool::Blend && slot.subs().iter().all(|sub| is_liquify_mode(sub.mode))
}

/// The icon of tool palette entry `slot` in Sue's icon set, which icon
/// packs replace by name.
pub(crate) fn slot_wm_icon(slot: &ToolSlot) -> WmIcon {
    slot_special_icon(slot).unwrap_or_else(|| kind_wm_icon(slot.kind))
}

/// The icon a tool palette entry shows instead of its tool's: Liquify's,
/// and for the Figure tool the icon of the group of its picked sub tool
/// (direct draw, saturated line or speed line).
pub(crate) fn slot_special_icon(slot: &ToolSlot) -> Option<WmIcon> {
    if slot_is_liquify(slot) {
        return Some(WmIcon::ToolLiquify);
    }
    if slot.kind == Tool::Figure {
        return match slot.subs().get(slot.picked()).map(|sub| sub.mode) {
            Some(SATURATED_LINES) => Some(WmIcon::ToolSaturatedLine),
            Some(SPEED_LINES) => Some(WmIcon::ToolSpeedLine),
            Some(_) => Some(WmIcon::ToolDirectDraw),
            None => None,
        };
    }
    None
}

fn kind_wm_icon(kind: Tool) -> WmIcon {
    match kind {
        Tool::Zoom => WmIcon::ToolZoom,
        Tool::Hand => WmIcon::ToolHand,
        Tool::MoveLayer => WmIcon::ToolMoveLayer,
        Tool::Select => WmIcon::ToolSelect,
        Tool::AutoSelect => WmIcon::ToolAutoSelect,
        Tool::Eyedropper => WmIcon::ToolEyedropper,
        Tool::Pen => WmIcon::ToolPen,
        Tool::Pencil => WmIcon::ToolPencil,
        Tool::Brush => WmIcon::ToolBrush,
        Tool::Airbrush => WmIcon::ToolAirbrush,
        Tool::Decoration => WmIcon::ToolDecoration,
        Tool::Eraser => WmIcon::ToolEraser,
        Tool::Blend => WmIcon::ToolBlend,
        Tool::Fill => WmIcon::ToolFill,
        Tool::Gradient => WmIcon::ToolGradient,
        Tool::Figure => WmIcon::ToolFigure,
        Tool::Text => WmIcon::ToolText,
        Tool::Balloon => WmIcon::ToolBalloon,
        Tool::Frame => WmIcon::ToolFrame,
        Tool::Ruler => WmIcon::ToolRuler,
        Tool::CorrectLine => WmIcon::ToolCorrectLine,
        Tool::Operation => WmIcon::ToolOperation,
        Tool::Pixtor => WmIcon::ToolPixtor,
    }
}

/// What a tool palette button says when the pointer rests on it: its
/// name, and its key when it has one (`Pen (P)`).
pub(crate) fn slot_tip(slot: &ToolSlot) -> String {
    let name = crate::localize(&slot.name);
    match slot.key {
        Some(key) => format!("{name} ({key})"),
        None => name,
    }
}

/// Where a drag over the tool palette would land: onto button `.0`
/// (`true`), or before it (`false`). Past the last button it lands
/// before `buttons.len()`.
fn landing(buttons: &[(usize, Rect)], pointer: Pos2, horizontal: bool) -> Option<(usize, bool)> {
    let along = |at: Pos2| if horizontal { at.x } else { at.y };
    let across = |rect: Rect| {
        if horizontal {
            rect.x_range()
        } else {
            rect.y_range()
        }
    };
    for (index, rect) in buttons {
        if rect.contains(pointer) {
            let range = across(*rect);
            let t = (along(pointer) - range.min) / range.span().max(1.0);
            return Some(match t {
                t if t < 0.25 => (*index, false),
                t if t > 0.75 => (*index + 1, false),
                _ => (*index, true),
            });
        }
    }
    let last = buttons.last()?;
    let nearest = buttons
        .iter()
        .min_by(|a, b| {
            a.1.center()
                .distance(pointer)
                .total_cmp(&b.1.center().distance(pointer))
        })
        .copied()
        .unwrap_or(*last);
    let after = along(pointer) > along(nearest.1.center());
    Some((nearest.0 + usize::from(after), false))
}

/// The transparent color's pill, in radii of the color circles: its left
/// edge in from the main circle's, its top below the sub circle, its width.
const PILL_INSET: f32 = 0.85;
const PILL_DROP: f32 = 3.2;
const PILL_WIDTH: f32 = 2.7;

/// How far the main color covers the sub color below it in the stacked
/// pile, in radii (the older overlapping layout covered one radius).
const STACK_OVERLAP: f32 = 0.5;

/// How tall the stacked color pile is at full size: the swap arrow, the
/// main and sub colors (overlapping) and the transparent pill, with a gap
/// between each.
fn color_stack_height(theme: &Theme) -> f32 {
    let side = theme.space(Space::S5) + theme.space(Space::S1);
    let radius = theme.space(Space::S5);
    2.0 * side + (4.0 - STACK_OVERLAP) * radius + 2.0 * theme.space(Space::S1)
}

impl SuePaint {
    /// Clip Studio Paint's tool palette: a button for each entry of the
    /// toolbox in its order (lit while it is out; a click takes it out),
    /// then the main and sub colors as overlapping circles with their
    /// swap, and the transparent color.
    pub(crate) fn tool_strip(
        &mut self,
        ui: &mut Ui,
        strip: Rect,
        cx: &mut AppletContext<'_>,
        theme: &Theme,
    ) {
        ui.painter()
            .rect_filled(strip, egui::CornerRadius::ZERO, theme.panel);
        ui.painter()
            .vline(strip.right(), strip.y_range(), theme.hairline());
        let count = self.toolbox.slots().len();
        let current = self.toolbox.current_slot();
        // Where each button goes: in a line along a row (the top or the
        // bottom), in one column, or in several once people widen the
        // palette's column, as Clip Studio Paint's tool palette does.
        let horizontal = strip.width() > strip.height() * 1.3;
        // `draw_palette` lays a palette out in a room of at least 96 points
        // and clips it to the window, so a narrow window gets a `strip`
        // wider than what shows. Lanes and centering follow what shows,
        // or a second lane sits half cut off beside the first.
        let visible = strip.intersect(ui.clip_rect());
        let visible = if visible.is_positive() { visible } else { strip };
        let show_colors = cx
            .rice()
            .get_bool(crate::panels::TOOL_COLOR_ICON)
            .unwrap_or(true);
        let colors = show_colors
            && if horizontal {
                strip.width() >= theme.space(Space::S9) * 5.5
                    && strip.height() >= theme.space(Space::S8) * 2.0
            } else {
                strip.height() >= (theme.space(Space::S9) * 5.0).max(color_stack_height(theme) * 2.5)
            };
        let cell = Density::Compact.icon_button() + theme.space(Space::S1) * 3.0;
        let gap = theme.space(Space::S1);
        let mut places: Vec<(usize, Rect)> = Vec::with_capacity(count);
        if horizontal {
            let reserve = if colors {
                theme.space(Space::S9) * 1.5
            } else {
                theme.space(Space::S7)
            };
            let mut flow = Flow::new(
                strip.shrink2(egui::Vec2::Y * theme.space(Space::S2)),
                theme.space(Space::S6),
                reserve,
                cell + gap,
            );
            for index in 0..count {
                if let Some(rect) = flow.next(vec2(cell, cell), cell + gap) {
                    places.push((index, rect));
                }
            }
        } else {
            let colors_room = if colors {
                color_stack_height(theme) + theme.space(Space::S3) * 2.0
            } else {
                theme.space(Space::S4)
            };
            let top = strip.top() + theme.space(Space::S3);
            let bottom = strip.bottom() - colors_room;
            // One lane until the column is wide enough for a second
            // full button beside the first; only then several lanes.
            let fits_two = visible.width() >= 2.0 * (cell + gap) + theme.space(Space::S4);
            let columns = if fits_two {
                ((visible.width() - theme.space(Space::S4)) / (cell + gap))
                    .floor()
                    .max(1.0) as usize
            } else {
                1
            };
            // One column shrinks its buttons a little before any is cut
            // off; several keep them square.
            let step = if columns == 1 {
                ((bottom - top) / count.max(1) as f32).clamp(cell * 0.7, cell + gap)
            } else {
                cell + gap
            };
            let width = cell.min(visible.width() - theme.space(Space::S2)).max(1.0);
            let left = visible.center().x - (columns as f32 * (width + gap) - gap) / 2.0;
            for index in 0..count {
                let (row, column) = (index / columns, index % columns);
                let y = top + row as f32 * step;
                if y + step - gap > bottom {
                    break;
                }
                places.push((
                    index,
                    Rect::from_min_size(
                        pos2(left + column as f32 * (width + gap), y),
                        vec2(width, step - gap),
                    ),
                ));
            }
        }
        let dragging = egui::DragAndDrop::payload::<ToolDrag>(ui.ctx()).map(|drag| *drag);
        for (index, rect) in &places {
            let slot = &self.toolbox.slots()[*index];
            let tip = slot_tip(slot);
            // Under the button, a sense of drags only: the button above
            // takes the clicks (egui finds the topmost of each kind).
            let grip = ui.interact(
                *rect,
                Id::unique(("sue-paint-tool-drag", *index)),
                Sense::drag(),
            );
            let response =
                sue_wm::ui::icon_button(("sue-paint-tool", *index), slot_wm_icon(slot), &tip)
                    .selected(*index == current)
                    .quiet()
                    .show_at(ui, *rect, theme);
            if response.clicked() {
                self.toolbox.pick_slot(*index);
            }
            if grip.drag_started() {
                egui::DragAndDrop::set_payload(ui.ctx(), ToolDrag::Slot(*index));
            }
        }
        // A drag over the palette: where it would land, and the landing.
        let pointer = ui.ctx().pointer_latest_pos();
        if let (Some(drag), Some(pointer)) = (dragging, pointer)
            && strip.contains(pointer)
            && let Some((at, onto)) = landing(&places, pointer, horizontal)
        {
            let released = ui.ctx().input(|input| input.pointer.any_released());
            let mark = theme.focus_stroke();
            let onto = onto && matches!(drag, ToolDrag::Sub { .. });
            if onto {
                if let Some((_, rect)) = places.iter().find(|(index, _)| *index == at) {
                    ui.painter().rect_stroke(
                        *rect,
                        theme.radius(Radius::Md),
                        mark,
                        StrokeKind::Outside,
                    );
                }
            } else {
                let edge = places
                    .iter()
                    .find(|(index, _)| *index == at)
                    .map(|(_, rect)| if horizontal { rect.left() } else { rect.top() })
                    .or_else(|| {
                        places.last().map(|(_, rect)| {
                            if horizontal {
                                rect.right()
                            } else {
                                rect.bottom()
                            }
                        })
                    });
                if let Some(edge) = edge {
                    let painter = ui.painter();
                    if horizontal {
                        painter.vline(edge - gap / 2.0, strip.shrink(gap * 2.0).y_range(), mark);
                    } else {
                        painter.hline(strip.shrink(gap * 2.0).x_range(), edge - gap / 2.0, mark);
                    }
                }
            }
            if released {
                egui::DragAndDrop::clear_payload(ui.ctx());
                match drag {
                    ToolDrag::Slot(from) => {
                        let to = if at > from { at - 1 } else { at };
                        self.toolbox.move_slot(from, to);
                    }
                    ToolDrag::Sub { slot, index } if onto => {
                        let group = self.toolbox.slots()[at].groups().len().saturating_sub(1);
                        self.toolbox.move_sub(slot, index, at, group, usize::MAX);
                    }
                    ToolDrag::Sub { slot, index } => {
                        if let Some(made) = self.toolbox.promote_sub(slot, index, at) {
                            self.toolbox.pick_slot(made);
                        }
                    }
                }
            }
        }
        // What is being dragged follows the pointer.
        if let (Some(drag), Some(pointer)) = (dragging, pointer) {
            self.drag_ghost(ui, drag, pointer, theme);
        }
        if colors && horizontal {
            self.color_circles(
                ui,
                pos2(
                    strip.right() - theme.space(Space::S9) * 1.25,
                    strip.center().y - theme.space(Space::S5),
                ),
                visible,
                false,
                theme,
            );
        } else if colors {
            self.color_circles(
                ui,
                pos2(visible.center().x, strip.bottom() - theme.space(Space::S2)),
                visible,
                true,
                theme,
            );
        }
    }

    /// What a drag between the tool palettes carries, drawn at the pointer
    /// over everything: the tool's icon, or the sub tool's name.
    fn drag_ghost(&self, ui: &Ui, drag: ToolDrag, pointer: Pos2, theme: &Theme) {
        let painter = ui.ctx().layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            Id::unique("sue-paint-tool-drag-ghost"),
        ));
        let pad = theme.space(Space::S2);
        let (icon, text) = match drag {
            ToolDrag::Slot(index) => match self.toolbox.slots().get(index) {
                Some(slot) => (slot_wm_icon(slot), crate::localize(&slot.name)),
                None => return,
            },
            ToolDrag::Sub { slot, index } => {
                match self.toolbox.slots().get(slot).and_then(|entry| {
                    entry
                        .subs()
                        .get(index)
                        .map(|sub| (slot_wm_icon(entry), sub))
                }) {
                    Some((icon, sub)) => (icon, crate::localize(&sub.name)),
                    None => return,
                }
            }
        };
        let font = theme.text_font(sue_wm::ui::TextRole::Caption);
        let galley = painter.layout_no_wrap(text, font, theme.text);
        let side = Density::Compact.icon();
        // Around the icon and the name: `pad` inside, a wider step from the
        // pointer, so the hand does not hide it.
        let (wide, double) = (theme.space(Space::S5), theme.space(Space::S4));
        let size = vec2(
            side + wide + galley.size().x,
            side.max(galley.size().y) + double,
        );
        let rect = Rect::from_min_size(pointer + egui::Vec2::splat(wide), size);
        painter.rect_filled(rect, theme.radius(Radius::Md), theme.surface(3));
        painter.rect_stroke(
            rect,
            theme.radius(Radius::Md),
            theme.hairline(),
            StrokeKind::Inside,
        );
        sue_wm::icons::paint(
            &painter,
            Rect::from_min_size(rect.min + vec2(pad, pad), egui::Vec2::splat(side)),
            icon,
            theme.text,
        );
        painter.galley(
            pos2(
                rect.left() + side + double,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            theme.text,
        );
    }

    /// Reads the tool palette's kept arrangement once, then writes it
    /// again whenever it changed (Settings, Remember Palette Layout).
    pub(crate) fn keep_tools(&mut self, cx: &mut AppletContext<'_>) {
        let remember = cx
            .rice()
            .get_bool(crate::extras::REMEMBER_LAYOUT)
            .unwrap_or(true);
        let Some(folder) = crate::colorsets::folder(cx).filter(|_| remember) else {
            return;
        };
        let file = folder.join(TOOLS_FILE);
        if !self.tool_palettes.loaded {
            self.tool_palettes.loaded = true;
            if let Ok(bytes) = sue_platform::fs::read(&file) {
                let (layout, _) = ToolLayout::parse(&String::from_utf8_lossy(&bytes));
                if !layout.tools.is_empty() {
                    // What it cannot follow (a sub tool made last time and
                    // not kept) is left where Sue Paint puts it.
                    let _ = self.toolbox.arrange(&layout);
                }
            }
            self.tool_palettes.kept = Some(self.toolbox.layout());
            return;
        }
        let now = self.toolbox.layout();
        if self.tool_palettes.kept.as_ref() == Some(&now) {
            return;
        }
        let written = sue_platform::fs::create_dir_all(&folder)
            .and_then(|()| sue_platform::fs::write(&file, now.to_text()));
        if let Err(error) = written {
            cx.fail(tr!("cannot-keep-the-palettes-settings", error = error));
        }
        self.tool_palettes.kept = Some(now);
    }

    /// The main and sub colors as Clip Studio Paint shows them, in the tool
    /// strip and under the color wheel alike: overlapping circles with the
    /// main one at `main_at` and the sub behind it, the swap arrow, and the
    /// transparent color as a checkered pill below. A click opens Color Settings
    /// on that color; the swap arrow is how brushes change colors.
    pub(super) fn color_circles(
        &mut self,
        ui: &mut Ui,
        main_at: Pos2,
        fit: Rect,
        stacked: bool,
        theme: &Theme,
    ) {
        let margin = theme.space(Space::S1);
        let radius_full = theme.space(Space::S5);
        let diameter_full = theme.space(Space::S7);
        let swap_full = theme.space(Space::S5) + theme.space(Space::S1);
        let (main_at, sub_at, swap, clear, radius, diameter) = if stacked {
            // Like books on a shelf: the swap arrow, the main color, the
            // sub color and the transparent pill, one over the next, each
            // as wide as a circle and centered in `fit` (the part of the
            // palette that shows); the main color slightly covers the sub
            // one under it. `main_at.y` is the bottom of the pile.
            let room = (fit.width() - 2.0 * margin).max(1.0);
            let scale = (room / (2.0 * radius_full)).clamp(0.5, 1.0);
            let (radius, diameter, side) = (
                radius_full * scale,
                diameter_full * scale,
                swap_full * scale,
            );
            let x = fit.center().x;
            let clear =
                Rect::from_min_size(pos2(x - radius, main_at.y - side), vec2(2.0 * radius, side));
            let sub_at = pos2(x, clear.top() - margin - radius);
            let main_at = pos2(x, sub_at.y - (2.0 - STACK_OVERLAP) * radius);
            let swap = Rect::from_center_size(
                pos2(x, main_at.y - radius - margin - side / 2.0),
                egui::Vec2::splat(side),
            );
            (main_at, sub_at, swap, clear, radius, diameter)
        } else {
            // Overlapping circles; the whole cluster must lie inside `fit`:
            // it shrinks, down to half, then slides, rather than be clipped.
            let span = |radius: f32, diameter: f32, side: f32| -> (f32, f32) {
                let left = (-diameter / 2.0).min(-radius * PILL_INSET);
                let right = (radius * (PILL_WIDTH - PILL_INSET))
                    .max(radius + diameter / 2.0)
                    .max(radius + theme.space(Space::S1) / 2.0 + side);
                (left, right)
            };
            let (left_full, right_full) = span(radius_full, diameter_full, swap_full);
            let room = (fit.width() - 2.0 * margin).max(1.0);
            let scale = (room / (right_full - left_full)).clamp(0.5, 1.0);
            let (radius, diameter, side) = (
                radius_full * scale,
                diameter_full * scale,
                swap_full * scale,
            );
            let (left, right) = span(radius, diameter, side);
            let (low, high) = (fit.left() + margin - left, fit.right() - margin - right);
            let main_at = pos2(
                if low <= high { main_at.x.clamp(low, high) } else { low },
                main_at.y,
            );
            let swap = Rect::from_min_size(
                pos2(
                    main_at.x + radius + theme.space(Space::S1) / 2.0,
                    main_at.y - radius - side * 0.85,
                ),
                egui::Vec2::splat(side),
            );
            let clear = Rect::from_min_size(
                main_at + vec2(-radius * PILL_INSET, radius * PILL_DROP),
                vec2(radius * PILL_WIDTH, side),
            );
            (main_at, main_at + egui::Vec2::splat(radius), swap, clear, radius, diameter)
        };
        let disc = |ui: &mut Ui, at: Pos2, rgb: [u8; 3], chosen: bool, tip: &str| {
            let rect = Rect::from_center_size(at, egui::Vec2::splat(diameter));
            let response = ui.interact(
                rect,
                Id::unique((
                    "sue-paint-color-circle",
                    tip,
                    main_at.x as i32,
                    main_at.y as i32,
                )),
                Sense::click(),
            );
            let [r, g, b] = rgb;
            ui.painter()
                .dot_filled(at, radius, Color32::from_rgb(r, g, b));
            ui.painter().dot_stroke(at, radius, if chosen {
                    theme.selected_stroke()
                } else {
                    Stroke::new(theme.hairline().width, theme.border)
                });
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::RadioButton, true, chosen, tip)
            });
            sue_wm::ui::focus_ring(ui, &response, radius, theme);
            response.on_hover_text(tip).clicked()
        };
        if disc(
            ui,
            sub_at,
            self.sub,
            self.sub_active && !self.transparent,
            &tr!("sub-color"),
        ) {
            self.open_color_settings(crate::dialogs::ColorTarget::Sub);
        }
        if disc(
            ui,
            main_at,
            self.main,
            !self.sub_active && !self.transparent,
            &tr!("main-color"),
        ) {
            self.open_color_settings(crate::dialogs::ColorTarget::Main);
        }
        if sue_wm::ui::icon_button(
            ("sue-paint-color-swap", main_at.x as i32, main_at.y as i32),
            WmIcon::ColorSwap,
            &tr!("swap-main-and-sub-color-values"),
        )
        .quiet()
        .show_at(ui, swap, theme)
        .clicked()
        {
            std::mem::swap(&mut self.main, &mut self.sub);
            self.hex = color::hex(self.drawing_color());
        }
        // The transparent color: a checker; brushes erase with it on.
        // Under the circles, as wide as both together: its left edge a
        // little in from the main circle's, its top below the sub circle.
        let response = ui
            .interact(
                clear,
                Id::unique(("sue-paint-transparent", main_at.x as i32, main_at.y as i32)),
                Sense::click(),
            )
            .on_hover_text(tr!("transparent-color"));
        let transparent = self.transparent;
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::Role::CheckBox,
                true,
                transparent,
                tr!("transparent-color"),
            )
        });
        let round = clear.height() / 2.0;
        sue_wm::checker_fill(ui.painter(), clear, round, theme.space(Space::S1) * 1.75);
        ui.painter().rect_stroke(
            clear,
            round,
            if self.transparent {
                theme.selected_stroke()
            } else {
                Stroke::new(theme.hairline().width, theme.border)
            },
            StrokeKind::Outside,
        );
        sue_wm::ui::focus_ring(ui, &response, round, theme);
        if response.clicked() {
            self.transparent = !self.transparent;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn column(count: usize) -> Vec<(usize, Rect)> {
        (0..count)
            .map(|index| {
                (
                    index,
                    Rect::from_min_size(pos2(0.0, index as f32 * 30.0), vec2(30.0, 28.0)),
                )
            })
            .collect()
    }

    #[test]
    fn a_drag_lands_before_on_or_after_a_button() {
        let buttons = column(4);
        // The top quarter of a button: before it; its middle: onto it;
        // its bottom quarter: after it.
        assert_eq!(landing(&buttons, pos2(15.0, 31.0), false), Some((1, false)));
        assert_eq!(landing(&buttons, pos2(15.0, 44.0), false), Some((1, true)));
        assert_eq!(landing(&buttons, pos2(15.0, 57.0), false), Some((2, false)));
        // Past the last button: at the end.
        assert_eq!(
            landing(&buttons, pos2(15.0, 400.0), false),
            Some((4, false))
        );
        assert_eq!(landing(&[], pos2(0.0, 0.0), false), None);
    }

    #[test]
    fn every_slot_has_an_icon_of_the_set_and_a_tip() {
        let toolbox = crate::tools::Toolbox::default();
        for slot in toolbox.slots() {
            let icon = slot_wm_icon(slot);
            assert!(sue_wm::icons::Icon::from_name(icon.name()).is_some());
            assert!(!slot_tip(slot).is_empty());
        }
        let liquify = toolbox
            .slots()
            .iter()
            .find(|slot| slot.name == "Liquify")
            .expect("Liquify is a tool");
        assert_eq!(slot_wm_icon(liquify), WmIcon::ToolLiquify);
        // One Figure button whose icon follows its picked group.
        let mut toolbox = crate::tools::Toolbox::default();
        toolbox.pick(Tool::Figure);
        let at = toolbox.current_slot();
        let icon_of = |toolbox: &crate::tools::Toolbox| slot_wm_icon(&toolbox.slots()[at]);
        assert_eq!(icon_of(&toolbox), WmIcon::ToolDirectDraw);
        let sub = |toolbox: &crate::tools::Toolbox, mode| {
            toolbox.slots()[at].subs().iter().position(|s| s.mode == mode)
        };
        let saturated = sub(&toolbox, SATURATED_LINES).expect("saturated line");
        toolbox.pick_sub(Tool::Figure, saturated);
        assert_eq!(icon_of(&toolbox), WmIcon::ToolSaturatedLine);
        let speed = sub(&toolbox, SPEED_LINES).expect("speed line");
        toolbox.pick_sub(Tool::Figure, speed);
        assert_eq!(icon_of(&toolbox), WmIcon::ToolSpeedLine);
    }
}
