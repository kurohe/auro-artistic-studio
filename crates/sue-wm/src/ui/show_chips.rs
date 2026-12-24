//! Chips.

use super::*;

/// A small label that filters or tags. Made by [`chip`].
#[derive(Clone, Debug)]
#[must_use = "a chip is drawn by `show`"]
pub struct Chip<'a> {
    pub(super) salt: IdSalt,
    pub(super) label: &'a str,
    pub(super) on: bool,
    pub(super) icon: Option<Icon>,
    pub(super) remove: Option<&'a str>,
    pub(super) enabled: bool,
    pub(super) squared: bool,
}

/// What a [`Chip`] answers with.
#[derive(Clone, Debug)]
pub struct ChipResponse {
    /// The chip: `clicked()` asks to flip it.
    pub response: Response,
    /// Its cross was clicked, or Delete or Backspace was pressed on it:
    /// take it away.
    pub removed: bool,
}

/// A chip that says `label`, lit while `on`. A click asks to flip it.
pub fn chip(salt: impl AsIdSalt, label: &str, on: bool) -> Chip<'_> {
    Chip {
        salt: IdSalt::new(salt),
        label,
        on,
        icon: None,
        remove: None,
        enabled: true,
        squared: false,
    }
}

impl<'a> Chip<'a> {
    /// Puts `icon` before the label.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Gives it a cross that takes it away. `name` says so ("Remove the
    /// tag"): it is read out and shown on hover.
    pub fn removable(mut self, name: &'a str) -> Self {
        self.remove = Some(name);
        self
    }

    /// Whether it can be used.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Gives it the small corners of a chip inside a strip, where a row
    /// of pills would not sit flush.
    pub fn squared(mut self) -> Self {
        self.squared = true;
        self
    }

    pub(super) fn height(density: Density) -> f32 {
        match density {
            Density::Compact => 22.0,
            Density::Regular => 26.0,
            Density::Touch => 34.0,
        }
    }

    pub(super) fn role(density: Density) -> TextRole {
        match density {
            Density::Compact => TextRole::Caption,
            Density::Regular | Density::Touch => TextRole::Body,
        }
    }

    pub(super) fn icon_side(density: Density) -> f32 {
        (Self::height(density) * 0.6).round()
    }

    /// The width its icon takes, with the gap after it.
    pub(super) fn lead_width(&self, theme: &Theme, density: Density) -> f32 {
        if self.icon.is_some() {
            Self::icon_side(density) + theme.space(Space::S2)
        } else {
            0.0
        }
    }

    /// The size it takes.
    #[must_use]
    pub fn size(&self, painter: &Painter, theme: &Theme, density: Density) -> Vec2 {
        let height = Self::height(density);
        let padding = (height * 0.45).round();
        let text = line(
            painter,
            self.label,
            theme.text_font(Self::role(density)),
            f32::INFINITY,
        );
        let tail = if self.remove.is_some() {
            height
        } else {
            padding
        };
        vec2(
            (padding + self.lead_width(theme, density) + text.size().x + tail).ceil(),
            height,
        )
    }

    /// The square its cross lies in, at the end of `rect`.
    pub(super) fn cross(rect: Rect) -> Rect {
        Rect::from_min_max(pos2(rect.right() - rect.height(), rect.top()), rect.max)
    }

    /// Shows it in the layout of `ui`.
    pub fn show(self, ui: &mut Ui, theme: &Theme) -> ChipResponse {
        let rect = place(ui, self.size(ui.painter(), theme, Density::of(ui)));
        self.show_at(ui, rect, theme)
    }

    /// Shows it at `rect`, where the caller lays things out by hand.
    pub fn show_at(self, ui: &Ui, rect: Rect, theme: &Theme) -> ChipResponse {
        let enabled = self.enabled && ui.is_enabled();
        let id = control_id(ui, self.salt);
        let response = interact(ui, rect, id, enabled);
        let (label, on) = (self.label, self.on);
        response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, on, label));
        // The cross is sensed after the chip, so it lies above it.
        // Like every control, the cross is never harder to hit than the
        // density allows, though it is drawn smaller than that.
        let cross = self.remove.map(|name| {
            let cross = interact(ui, Self::cross(rect), id.with("sue-chip-remove"), enabled);
            cross.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, name));
            if name.is_empty() {
                cross
            } else {
                cross.on_hover_text(name)
            }
        });
        let by_key = enabled
            && self.remove.is_some()
            && response.has_focus()
            && ui.input_mut(|input| {
                input.consume_key(Modifiers::NONE, Key::Delete)
                    || input.consume_key(Modifiers::NONE, Key::Backspace)
            });
        if ui.is_rect_visible(rect) {
            let visual = Visual::of(ui, &response, enabled);
            let cross_visual = cross.as_ref().map(|cross| Visual::of(ui, cross, enabled));
            self.paint(
                ui.painter(),
                rect,
                theme,
                Density::of(ui),
                visual,
                cross_visual,
            );
        }
        ChipResponse {
            removed: by_key || cross.is_some_and(|cross| cross.clicked()),
            response,
        }
    }

    pub(super) fn paint(
        &self,
        painter: &Painter,
        rect: Rect,
        theme: &Theme,
        density: Density,
        visual: Visual,
        cross: Option<Visual>,
    ) {
        let radius = if self.squared {
            theme.radius(Radius::Sm)
        } else {
            theme.radius(Radius::Full)
        }
        .min(rect.height() / 2.0);
        let (fill, stroke, ink) = self.skin(theme, visual);
        painter.rect(rect, radius, fill, stroke, StrokeKind::Inside);
        self.paint_inside(painter, rect, theme, density, ink, cross);
        focus::paint_focus_ring(painter, rect, radius, visual.focus, theme);
    }

    /// Its fill and its text color in the state `visual`.
    #[cfg(test)]
    pub(super) fn colors(&self, theme: &Theme, visual: Visual) -> (Color32, Color32) {
        let (fill, _, ink) = self.skin(theme, visual);
        (fill, ink)
    }

    /// Its fill, its outline and its text color in the state `visual`.
    pub(super) fn skin(&self, theme: &Theme, visual: Visual) -> (Color32, Stroke, Color32) {
        let hairline = theme.border_width;
        if !visual.enabled {
            let ink = disabled_ink(theme);
            if self.on {
                let fill = mix(theme.surface(1), theme.fill_selected(), 0.5);
                (fill, Stroke::new(hairline, ink), theme.text_disabled(fill))
            } else {
                (
                    Color32::TRANSPARENT,
                    Stroke::new(hairline, theme.border),
                    ink,
                )
            }
        } else if self.on {
            (
                chosen_fill(theme, visual),
                theme.hairline_active(),
                theme.text,
            )
        } else {
            let fill = if visual.pressed {
                theme.fill_pressed()
            } else {
                mix(theme.surface(2), theme.fill_hover(), visual.hover)
            };
            (
                fill,
                Stroke::new(
                    hairline,
                    mix(edge(theme), theme.border_strong(), visual.hover),
                ),
                mix(theme.text_muted_on(fill), theme.text, visual.hover),
            )
        }
    }

    /// Paints its icon, its label and its cross over its body in `ink`.
    pub(super) fn paint_inside(
        &self,
        painter: &Painter,
        rect: Rect,
        theme: &Theme,
        density: Density,
        ink: Color32,
        cross: Option<Visual>,
    ) {
        let height = Self::height(density);
        let padding = (height * 0.45).round();
        let tail = if self.remove.is_some() {
            rect.height()
        } else {
            padding
        };
        let mut left = rect.left() + padding;
        if let Some(icon) = self.icon {
            let side = Self::icon_side(density);
            icons::paint(
                painter,
                Rect::from_center_size(pos2(left + side / 2.0, rect.center().y), Vec2::splat(side)),
                icon,
                ink,
            );
            left += self.lead_width(theme, density);
        }
        let text = line(
            painter,
            self.label,
            theme.text_font(Self::role(density)),
            rect.right() - tail - left,
        );
        paint_line(painter, left, rect.center().y, text, ink);
        if let Some(cross) = cross {
            let place = Self::cross(rect);
            let center = place.center();
            if cross.enabled {
                let under = if cross.pressed {
                    theme.fill_pressed()
                } else {
                    theme.fill_hover().gamma_multiply(cross.hover)
                };
                painter.rect_filled(
                    Rect::from_center_size(center, egui::Vec2::splat(place.height() * 0.72)),
                    0.0,
                    mix(under, ink, 0.12),
                );
            }
            let arm = (place.height() * 0.14).max(3.0);
            let pen = Stroke::new(icons::weight(arm * 4.0), ink);
            for turn in [1.0, -1.0] {
                painter.line_segment(
                    [
                        pos2(center.x - arm, center.y - arm * turn),
                        pos2(center.x + arm, center.y + arm * turn),
                    ],
                    pen,
                );
            }
            focus::paint_focus_ring(
                painter,
                Rect::from_center_size(center, Vec2::splat(place.height() * 0.72)),
                place.height(),
                cross.focus,
                theme,
            );
        }
    }
}
