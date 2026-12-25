//! The brush size palette and the Tool Sliders palette.

use egui::{Align2, Id, Rect, Sense, Ui, pos2, vec2};
use sue_wm::Theme;
use sue_wm::ui::{Radius, Space, TextRole};

use super::tool_property::size_opacity::{SIZES, opacity_row, size_row, size_text};
use crate::dock::Palette;
use crate::panels::{child, header};
use crate::studio::SuePaint;
use crate::tools::Tool;

impl SuePaint {
    /// `true` when the tool out has a brush size these palettes set.
    fn has_brush_size(&self) -> bool {
        let tool = self.toolbox.tool();
        tool.paints() || tool == Tool::Fill
    }

    /// Brush Size: Clip Studio Paint's grid of sizes, each a dot of its
    /// size (up to the cell) over its number; a click takes it. A locked
    /// sub tool shows its size and takes none.
    pub(super) fn brush_size_grid(&mut self, ui: &mut Ui, body: Rect, theme: &Theme) {
        if !self.has_brush_size() {
            ui.painter().text(
                body.center_top() + egui::Vec2::Y * theme.space(Space::S6),
                Align2::CENTER_CENTER,
                tr!("no-brush-size-for-this-tool"),
                theme.text_font(TextRole::Caption),
                theme.text_muted(),
            );
            return;
        }
        let locked = self.toolbox.current().locked;
        let step = theme.space(Space::S8) + theme.space(Space::S1);
        let columns = ((body.width() / step).floor() as usize).clamp(3, 8);
        let cell = body.width() / columns as f32;
        let label = theme.space(Space::S2);
        let now = self.toolbox.current().tip.size;
        let mut take = None;
        let painter = ui.painter().with_clip_rect(body);
        for (index, size) in SIZES.iter().enumerate() {
            let (row, column) = (index / columns, index % columns);
            let rect = Rect::from_min_size(
                pos2(
                    body.left() + column as f32 * cell,
                    body.top() + row as f32 * (cell + label),
                ),
                vec2(cell, cell + label),
            )
            .shrink(theme.space(Space::S1) / 2.0);
            // Whole rows only: a row the palette would cut through is
            // left out rather than shown as half dots (the first row
            // always shows).
            let row_bottom = body.top() + (row + 1) as f32 * (cell + label);
            if row > 0 && row_bottom > body.bottom() + 0.5 {
                break;
            }
            let response = ui.interact(
                rect,
                Id::unique(("sue-paint-size-cell", index)),
                if locked {
                    Sense::hover()
                } else {
                    Sense::click()
                },
            );
            let name = tr!("brush-size-of", size = size_text(*size));
            let chosen = (now - size).abs() < 0.01;
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::ListItem, !locked, chosen, &name)
            });
            let radius = theme.radius(Radius::Sm);
            let fill = if chosen {
                Some(theme.fill_selected())
            } else if response.hovered() && !locked {
                Some(theme.fill_hover())
            } else {
                None
            };
            if let Some(fill) = fill {
                painter.rect_filled(rect, radius, fill);
            }
            let dot = rect
                .shrink2(egui::Vec2::Y * theme.space(Space::S3))
                .translate(egui::Vec2::Y * -theme.space(Space::S2));
            // Sizes up to 30 grow; larger ones fill the cell.
            let extent =
                (size / 30.0).clamp(0.0, 1.0).sqrt() * dot.height().min(dot.width()) * 0.48;
            painter.circle_filled(dot.center(), extent.max(0.8), theme.text);
            painter.text(
                rect.center_bottom() - egui::Vec2::Y * (theme.space(Space::S1) / 2.0),
                Align2::CENTER_BOTTOM,
                size_text(*size),
                theme.text_font(TextRole::Micro),
                // The chosen size reads on its fill in every preset.
                fill.map_or_else(|| theme.text_muted(), |fill| theme.text_muted_on(fill)),
            );
            sue_wm::ui::focus_ring(ui, &response, radius, theme);
            if response.on_hover_text(&name).clicked() {
                take = Some(*size);
            }
        }
        if let Some(size) = take
            && let Some(sub) = self.toolbox.settings_mut()
        {
            sub.tip.size = size;
        }
    }

    /// Tool Sliders: Tool Property's brush size and opacity rows in a
    /// palette of their own.
    pub(crate) fn size_column(&mut self, ui: &mut Ui, rect: Rect, theme: &Theme) {
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::ZERO, theme.panel);
        ui.painter()
            .vline(rect.right(), rect.y_range(), theme.hairline());
        let (body, _) = header(
            ui,
            rect,
            &[(tr!("tool-sliders"), Palette::BrushSize.symbol(), true)],
            0,
            theme,
        );
        if !self.has_brush_size() {
            return;
        }
        let enabled = !self.toolbox.current().locked;
        let mut inner = child(ui, body.shrink(theme.space(Space::S1)), "sue-paint-tool-sliders");
        if let Some(sub) = self.toolbox.settings_mut() {
            size_row(&mut inner, theme, &mut sub.tip.size, enabled);
            opacity_row(&mut inner, theme, &mut sub.tip.opacity, enabled);
        }
    }
}
