//! The Hub's own pieces, drawn from the design system's tokens: the rail
//! and the tab bar of places and the headings of sections. Each answers the pointer with a fill
//! that fades on the riced motion (and snaps when transitions are
//! instant), darkens while pressed and draws the focus ring when the
//! keyboard is on it.

use egui::{
    Align2, Color32, CornerRadius, Rect, Response, Sense, Ui, Vec2, pos2, vec2,
};

use crate::Theme;
use crate::icons::{self, Icon, IconStyle};
use crate::ui::{Density, Radius, Space, TextRole, focus_ring, motion};

/// The color `t` of the way from `from` to `to`.
fn blend(from: Color32, to: Color32, t: f32) -> Color32 {
    from.lerp_to_gamma(to, t.clamp(0.0, 1.0))
}

/// The rail's width (or the tab bar's height) and the pane beside it.
pub(super) fn split_area(
    area: Rect,
    narrow: bool,
    density: Density,
    theme: &Theme,
) -> (Rect, Rect) {
    if narrow {
        let height =
            density.icon() + theme.text_size(TextRole::Caption) + theme.space(Space::S5) * 2.0;
        let height = height.max(density.min_hit() + theme.space(Space::S4));
        let nav = Rect::from_min_max(pos2(area.left(), area.bottom() - height), area.max);
        let pane = Rect::from_min_max(area.min, pos2(area.right(), nav.top()));
        (nav, pane)
    } else {
        let width = density.icon_button() * 2.0 + theme.space(Space::S5);
        let nav = Rect::from_min_max(area.min, pos2(area.left() + width, area.bottom()));
        let pane = Rect::from_min_max(pos2(nav.right(), area.top()), area.max);
        (nav, pane)
    }
}

/// How lit a control is: its hover fading in and out, and whether it is
/// held down.
fn lit(ui: &Ui, response: &Response) -> (f32, bool) {
    let focused = response.has_focus() && crate::ui::focus_visible(ui.ctx());
    let over = ui.is_enabled() && (response.hovered() || focused);
    let t = motion::hover_t(ui.ctx(), response.id.with("sue-hub-lit"), over);
    (t, ui.is_enabled() && response.is_pointer_button_down_on())
}

/// The places in `nav`: a rail of icon and name cells, or a tab bar along
/// the bottom (`narrow`). The chosen one sits on a pill. Returns the
/// place clicked and where each was drawn.
pub(super) fn places(
    ui: &mut Ui,
    nav: Rect,
    items: &[(String, String, Icon)],
    current: &str,
    narrow: bool,
    theme: &Theme,
) -> (Option<String>, Vec<(String, Response)>) {
    let density = Density::of(ui);
    let painter = ui.painter().clone();
    painter.rect_filled(nav, CornerRadius::ZERO, theme.surface(1));
    if narrow {
        painter.hline(nav.x_range(), nav.top(), theme.hairline());
    } else {
        painter.vline(nav.right(), nav.y_range(), theme.hairline());
    }
    let gap = theme.space(Space::S2);
    let cell = if narrow {
        let width = nav.width() / items.len().max(1) as f32;
        vec2(width, nav.height())
    } else {
        let height = density.icon()
            + theme.text_size(TextRole::Caption)
            + theme.space(Space::S5) * 2.0
            + theme.space(Space::S4);
        vec2(nav.width(), height)
    };
    let mut clicked = None;
    let mut rects = Vec::new();
    for (index, (id, label, icon)) in items.iter().enumerate() {
        let rect = if narrow {
            Rect::from_min_size(pos2(nav.left() + cell.x * index as f32, nav.top()), cell)
        } else {
            Rect::from_min_size(
                pos2(
                    nav.left(),
                    nav.top() + theme.space(Space::S4) + (cell.y + gap) * index as f32,
                ),
                cell,
            )
        };
        let response = ui
            .interact(
                rect,
                ui.scope_id().with(("sue-hub-place", id.as_str())),
                Sense::click(),
            )
            .on_hover_text(label);
        let on = id == current;
        let (t, down) = lit(ui, &response);
        let icon_side = density.icon();
        let caption = theme.text_size(TextRole::Caption);
        let block = icon_side + theme.space(Space::S3) + caption;
        let top = rect.center().y - block / 2.0;
        // The icon's spot, and the whole cell filled behind it: solid when
        // chosen, faint on hover.
        let pill = Rect::from_center_size(
            pos2(rect.center().x, top + icon_side / 2.0),
            vec2(icon_side * 2.5, icon_side + theme.space(Space::S3)),
        );
        let fill = if on {
            theme.fill_selected()
        } else if down {
            theme.fill_pressed()
        } else {
            blend(Color32::TRANSPARENT, theme.fill_hover(), t)
        };
        if fill != Color32::TRANSPARENT {
            painter.rect_filled(rect, 0.0, fill);
        }
        let ink = if on {
            theme.text
        } else {
            blend(theme.text_muted(), theme.text, t)
        };
        icons::paint_styled(
            &painter,
            Rect::from_center_size(pill.center(), Vec2::splat(icon_side)),
            *icon,
            if on {
                IconStyle::Solid
            } else {
                IconStyle::Line
            },
            ink,
        );
        let name = painter.layout(
            label.clone(),
            theme.text_font(TextRole::Caption),
            ink,
            rect.width() - gap * 2.0,
        );
        painter.galley(
            pos2(
                rect.center().x - name.size().x / 2.0,
                pill.bottom() + theme.space(Space::S1),
            ),
            name,
            ink,
        );
        focus_ring(ui, &response, theme.radius(Radius::Lg), theme);
        if response.clicked() {
            clicked = Some(id.clone());
        }
        rects.push((id.clone(), response));
    }
    (clicked, rects)
}

/// A section's heading across `width`, with an optional quiet link at its
/// right. Returns the link's response.
pub(super) fn heading(
    ui: &mut Ui,
    width: f32,
    text: &str,
    link: Option<(&str, Icon)>,
    theme: &Theme,
) -> Option<Response> {
    let density = Density::of(ui);
    let height = density.min_hit();
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    ui.painter().text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        text,
        theme.text_font(TextRole::Title),
        theme.text,
    );
    let (label, icon) = link?;
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        theme.text_font(TextRole::Body),
        theme.text_muted(),
    );
    let pad = theme.space(Space::S4);
    let icon_side = density.icon();
    let link_width = galley.size().x + pad * 2.0 + icon_side + theme.space(Space::S2);
    let link = Rect::from_min_max(pos2(rect.right() - link_width, rect.top()), rect.max);
    let response = ui.interact(
        link,
        ui.scope_id().with(("sue-hub-link", text)),
        Sense::click(),
    );
    let (t, down) = lit(ui, &response);
    let fill = if down {
        theme.fill_pressed()
    } else {
        blend(Color32::TRANSPARENT, theme.fill_hover(), t)
    };
    if fill != Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(link, theme.radius(Radius::Md), fill);
    }
    let ink = blend(theme.text_muted(), theme.text, t);
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_owned(), theme.text_font(TextRole::Body), ink);
    ui.painter().galley(
        pos2(link.left() + pad, link.center().y - galley.size().y / 2.0),
        galley,
        ink,
    );
    icons::paint(
        ui.painter(),
        Rect::from_center_size(
            pos2(link.right() - pad - icon_side / 2.0, link.center().y),
            Vec2::splat(icon_side),
        ),
        icon,
        ink,
    );
    focus_ring(ui, &response, theme.radius(Radius::Md), theme);
    Some(response)
}
