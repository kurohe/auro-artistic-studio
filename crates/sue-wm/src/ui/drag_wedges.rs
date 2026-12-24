//! The wedge.

use super::*;

// ----- The wedge ----------------------------------------------------------------

/// A wedge slider. Made by [`wedge`].
#[must_use = "a wedge is drawn by `show`"]
pub struct Wedge<'a> {
    pub(super) salt: IdSalt,
    pub(super) value: &'a mut f64,
    pub(super) range: RangeInclusive<f64>,
    pub(super) label: &'a str,
    pub(super) log: bool,
    pub(super) step: Option<f64>,
    pub(super) decimals: usize,
    pub(super) enabled: bool,
    pub(super) width: Option<f32>,
}

/// A wedge that holds `value` inside `range`. `salt` names it among the
/// controls of its `Ui`.
pub fn wedge(salt: impl AsIdSalt, value: &mut f64, range: RangeInclusive<f64>) -> Wedge<'_> {
    Wedge {
        salt: IdSalt::new(salt),
        value,
        range,
        label: "",
        log: false,
        step: None,
        decimals: 0,
        enabled: true,
        width: None,
    }
}

/// The height of a wedge at `density`.
pub(super) fn wedge_height(density: Density) -> f32 {
    (density.control_height() * 0.75).round()
}

impl<'a> Wedge<'a> {
    /// The name assistive technology reads out for it.
    pub fn label(mut self, label: &'a str) -> Self {
        self.label = label;
        self
    }

    /// Maps the values by their logarithm (sizes).
    pub fn logarithmic(mut self) -> Self {
        self.log = true;
        self
    }

    /// What one arrow key adds.
    pub fn step(mut self, step: f64) -> Self {
        self.step = Some(step.abs());
        self
    }

    /// How many digits after the decimal separator it keeps.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(9);
        self
    }

    /// Whether it can be used.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Makes it `width` wide. Without it, it is as wide as the room.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Shows it in the layout of `ui`.
    pub fn show(self, ui: &mut Ui, theme: &Theme) -> Response {
        let density = Density::of(ui);
        let width = match self.width {
            Some(width) => width,
            None if ui.available_width().is_finite() => ui.available_width(),
            None => density.control_height() * 5.0,
        };
        let rect = ui
            .allocate_space(vec2(width.max(24.0), wedge_height(density)))
            .1;
        self.show_at(ui, rect, theme)
    }

    /// Shows it at `rect`, where the caller lays things out by hand.
    pub fn show_at(self, ui: &mut Ui, rect: Rect, theme: &Theme) -> Response {
        let density = Density::of(ui);
        let id = control_id(ui, self.salt);
        let enabled = self.enabled && ui.is_enabled();
        let scale = Scale::new(&self.range, self.log);
        let shape = wedge_rect(rect);
        let sense = if enabled {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        };
        let mut response = ui
            .interact(hit_rect(rect, density.min_hit()), id, sense)
            .with_new_rect(rect);
        let old = *self.value;
        if enabled && let Some(t) = held_share(ui, &response, shape, false, scale.to_unit(old)) {
            *self.value = value_at(scale, t, self.decimals);
        }
        let (steps, end) = keyed(ui, id, enabled && response.has_focus());
        if steps != 0 {
            *self.value = stepped(*self.value, steps, scale, self.step, self.decimals);
        }
        if let Some(end) = end {
            *self.value = if end { scale.high } else { scale.low };
        }
        let look = Look::of(ui, &response, enabled, false);
        let look = Look {
            pressed: look.pressed || response.dragged(),
            ..look
        };
        paint_wedge(
            ui.painter(),
            rect,
            scale.to_unit(*self.value) as f32,
            theme,
            look,
        );
        if *self.value != old {
            response.mark_changed();
        }
        let (label, value) = (self.label, *self.value);
        response.widget_info(|| WidgetInfo::slider(enabled, value, label));
        response
    }
}

/// Where the triangle of a wedge lies in `rect`.
pub(super) fn wedge_rect(rect: Rect) -> Rect {
    rect.shrink2(vec2(1.0, 2.0))
}

/// Paints a wedge over `rect`, lit up to `t`.
pub(super) fn paint_wedge(painter: &Painter, rect: Rect, t: f32, theme: &Theme, look: Look) {
    let wedge = wedge_rect(rect);
    let x = wedge.left() + t.clamp(0.0, 1.0) * wedge.width();
    // The top edge at `x`: a point at the left, full height at the right.
    let top_at = |x: f32| {
        let u = (x - wedge.left()) / wedge.width().max(1.0);
        wedge.bottom() - wedge.height() * (0.08 + 0.92 * u)
    };
    let lit = if look.enabled {
        let hot = look.hover.max(if look.pressed { 1.0 } else { 0.0 });
        mix(mix(theme.text, theme.surface(1), 0.22), theme.text, hot)
    } else {
        disabled_ink(theme)
    };
    let dark = theme.surface(0);
    let part = |from: f32, to: f32, color: Color32| {
        if to - from < 0.5 {
            return;
        }
        painter.add(Shape::convex_polygon(
            vec![
                pos2(from, wedge.bottom()),
                pos2(from, top_at(from)),
                pos2(to, top_at(to)),
                pos2(to, wedge.bottom()),
            ],
            color,
            Stroke::NONE,
        ));
    };
    part(wedge.left(), x, lit);
    part(x, wedge.right(), dark);
    let edge = if look.enabled {
        theme.border_strong()
    } else {
        mix(theme.border, disabled_ink(theme), 0.4)
    };
    painter.add(Shape::closed_line(
        vec![
            pos2(wedge.left(), wedge.bottom()),
            pos2(wedge.left(), top_at(wedge.left())),
            pos2(wedge.right(), wedge.top()),
            pos2(wedge.right(), wedge.bottom()),
        ],
        Stroke::new(1.0, edge),
    ));
    let bar = if look.enabled {
        theme.text
    } else {
        disabled_ink(theme)
    };
    painter.line_segment(
        [pos2(x, wedge.top()), pos2(x, wedge.bottom())],
        Stroke::new(if look.pressed { 2.0 } else { 1.5 }, bar),
    );
    focus::paint_focus_ring(painter, rect, theme.radius(Radius::Xs), look.focus, theme);
}
