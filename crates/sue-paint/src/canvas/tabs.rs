//! The tab strip over the canvas, its right-click menu, and Window,
//! Canvas, Tile.
//!
//! The strip is Sue's own (`sue_wm::ui::tab_strip`): a tab is a canvas
//! of the column, named as its picture is, with a star while it has
//! changes that are not saved. A click shows it, its cross or the middle
//! button closes it, dragging it along the strip moves it, and dragging
//! it down out of the strip opens it in a window of its own. The button
//! after the last tab makes a new canvas.

use egui::{Id, Rect, Sense, Ui, Vec2};
use sue_model::picture;
use sue_wm::{AppletContext, Theme};

use crate::studio::SuePaint;

impl SuePaint {
    /// Window, Canvas, Tile: every canvas of the column in a grid cell of
    /// `area`, the current one live in its cell (returned), the others as
    /// they last showed; a click on one makes it current.
    pub(super) fn tile_others(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        cx: &mut AppletContext<'_>,
        theme: &Theme,
    ) -> Rect {
        let main = self.main_docs();
        let count = main.len();
        let columns = (count as f32).sqrt().ceil().max(1.0) as usize;
        let rows = count.div_ceil(columns);
        let cell_size = Vec2::new(area.width() / columns as f32, area.height() / rows as f32);
        let inset = theme.border_width;
        let cell = |place: usize| {
            let (column, row) = (place % columns, place / columns);
            Rect::from_min_size(
                area.min + Vec2::new(column as f32 * cell_size.x, row as f32 * cell_size.y),
                cell_size,
            )
            .shrink(inset)
        };
        let mut pick = None;
        let own = main.iter().position(|&index| index == self.active);
        for (place, &index) in main.iter().enumerate() {
            if Some(place) == own {
                continue;
            }
            let rect = cell(place);
            let doc = &self.docs[index];
            let painter = ui.painter().with_clip_rect(rect);
            painter.rect_filled(rect, egui::CornerRadius::ZERO, theme.void);
            let size = cx
                .world
                .arena
                .get_by_id(doc.picture)
                .ok()
                .and_then(picture::size);
            let (pixels, shown, version) = doc.compositor.display();
            if let Some(size) = size.filter(|size| *size == shown) {
                let mut view = doc.view;
                view.fit(rect, size);
                let corners = view.corners(rect, size);
                let compositor = &doc.compositor;
                if let Some(texture) = cx.textures.texture_changed(
                    crate::studio::texture_key(doc.picture, 0),
                    version,
                    size,
                    4,
                    pixels,
                    false,
                    &|since| compositor.changed_since(since),
                ) {
                    painter.add(super::view::picture_quad(texture, corners, 1.0));
                }
            }
            painter.rect_stroke(
                rect,
                egui::CornerRadius::ZERO,
                theme.hairline(),
                egui::StrokeKind::Inside,
            );
            // A cell is a button that shows its canvas: named for the
            // keyboard and a screen reader, ringed while it has the keys.
            let name = self.doc_name(index, cx);
            let response = ui.interact(rect, Id::unique(("sue-paint-tile", index)), Sense::click());
            let label = name.clone();
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label.clone())
            });
            sue_wm::ui::focus_ring(ui, &response, theme.radius(sue_wm::ui::Radius::Sm), theme);
            if sue_wm::ui::tooltip(response, &sue_wm::ui::Tip::new(&name), theme).clicked() {
                pick = Some(index);
            }
        }
        if let Some(index) = pick {
            self.active = index;
        }
        let own = cell(own.unwrap_or_default());
        ui.painter().rect_stroke(
            own,
            egui::CornerRadius::ZERO,
            theme.hairline_active(),
            egui::StrokeKind::Outside,
        );
        own
    }
}

/// An icon button that tells its name and `keys` in Sue's tooltip (and
/// to a screen reader its name), drawn at `rect`.
pub(super) fn keyed_icon_button(
    ui: &Ui,
    rect: Rect,
    salt: &str,
    icon: sue_wm::icons::Icon,
    (name, keys): (&str, &str),
    theme: &Theme,
) -> egui::Response {
    let response = sue_wm::ui::icon_button(salt, icon, "").show_at(ui, rect, theme);
    let label = name.to_owned();
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label.clone())
    });
    sue_wm::ui::tooltip(response, &sue_wm::ui::Tip::new(name).shortcut(keys), theme)
}
