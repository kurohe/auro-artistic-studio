//! The tall opacity slider.

use super::*;

// ----- The tall slider ----------------------------------------------------------

/// A vertical slider. Made by [`tall_slider`].
#[must_use = "a slider is drawn by `show`"]
pub struct TallSlider<'a> {
    pub(super) salt: IdSalt,
    pub(super) value: &'a mut f64,
    pub(super) range: RangeInclusive<f64>,
    pub(super) label: &'a str,
    pub(super) fading: bool,
    pub(super) log: bool,
    pub(super) step: Option<f64>,
    pub(super) decimals: usize,
    pub(super) enabled: bool,
    pub(super) height: Option<f32>,
}

/// A tall slider that holds `value` inside `range`, the top being the
/// most. `salt` names it among the controls of its `Ui`.
pub fn tall_slider(
    salt: impl AsIdSalt,
    value: &mut f64,
    range: RangeInclusive<f64>,
) -> TallSlider<'_> {
    TallSlider {
        salt: IdSalt::new(salt),
        value,
        range,
        label: "",
        fading: false,
        log: false,
        step: None,
        decimals: 0,
        enabled: true,
        height: None,
    }
}

impl<'a> TallSlider<'a> {
    /// The name assistive technology reads out for it.
    pub fn label(mut self, label: &'a str) -> Self {
        self.label = label;
        self
    }

    /// Draws it as an opacity: solid at the top fading to clear at the
    /// bottom, over a checkerboard.
    pub fn fading(mut self) -> Self {
        self.fading = true;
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

    /// Makes it `height` tall. Without it, it takes the height there is,
    /// or ten rows.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// Shows it in the layout of `ui`, an icon button wide.
    pub fn show(self, ui: &mut Ui, theme: &Theme) -> Response {
        let density = Density::of(ui);
        let height = match self.height {
            Some(height) => height,
            None if ui.available_height().is_finite() => ui.available_height(),
            None => density.row() * 10.0,
        };
        let rect = ui.allocate_space(vec2(density.icon_button(), height)).1;
        self.show_at(ui, rect, theme)
    }

    /// Shows it down the middle of `lane`.
    pub fn show_at(self, ui: &mut Ui, lane: Rect, theme: &Theme) -> Response {
        let density = Density::of(ui);
        let id = control_id(ui, self.salt);
        let enabled = self.enabled && ui.is_enabled();
        let scale = Scale::new(&self.range, self.log);
        let geometry = TallGeometry::new(ui.painter(), lane, density, self.fading);
        let sense = if enabled {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        };
        let mut response = ui
            .interact(hit_rect(lane, density.min_hit()), id, sense)
            .with_new_rect(lane);
        let old = *self.value;
        if enabled
            && let Some(t) = held_share(ui, &response, geometry.track, true, scale.to_unit(old))
        {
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
        paint_tall(
            ui.painter(),
            &geometry,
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

/// Where the parts of a tall slider lie, on whole screen pixels so its
/// checkerboard stays crisp.
pub(super) struct TallGeometry {
    pub(super) track: Rect,
    /// Half the grip's extent along the track, at rest.
    pub(super) half_grip: f32,
    pub(super) density: Density,
    pub(super) cell: f32,
    pub(super) fading: bool,
}

impl TallGeometry {
    pub(super) fn new(painter: &Painter, lane: Rect, density: Density, fading: bool) -> Self {
        let pixel = 1.0 / painter.pixels_per_point();
        let snap = |value: f32| (value / pixel).round() * pixel;
        let cell = snap(TALL.checker).max(pixel);
        let width = if fading {
            cell * TALL.fade_cells
        } else {
            snap(TALL.thickness.at(density))
        };
        // A bar lies on its side here, so its width runs along the track.
        let half_grip = TALL.grip.size(density).x / 2.0;
        let inset = half_grip * (1.0 + TALL.grip.grow_pressed) + TALL.end_room;
        let track = Rect::from_min_max(
            pos2(
                snap(lane.center().x - width / 2.0),
                snap(lane.top() + inset),
            ),
            pos2(
                snap(lane.center().x - width / 2.0) + width,
                snap((lane.bottom() - inset).max(lane.top() + inset + 1.0)),
            ),
        );
        Self {
            track,
            half_grip,
            density,
            cell,
            fading,
        }
    }
}

/// Paints a tall slider at `t` of the way up.
pub(super) fn paint_tall(painter: &Painter, geometry: &TallGeometry, t: f32, theme: &Theme, look: Look) {
    let track = geometry.track;
    let y = track.bottom() - t.clamp(0.0, 1.0) * track.height();
    if geometry.fading {
        paint_fade(painter, track, geometry.cell, look.enabled);
        if !look.enabled {
            // A checkerboard is the loudest thing on a panel: a disabled
            // one sinks under a veil of the panel, as the other tracks
            // turn gray.
            let veil = TALL.veil.color(theme).gamma_multiply(TALL.veil_strength);
            painter.rect_filled(track, 0.0, veil);
        }
        painter.rect_stroke(
            track,
            0.0,
            Stroke::new(TALL.fade_outline, track_colors(theme, look, TALL.shades).0),
            StrokeKind::Outside,
        );
    } else {
        let radius = theme.radius(TALL.corner).min(track.width() / 2.0);
        let (rest, lit) = track_colors(theme, look, TALL.shades);
        painter.rect_filled(track, radius, rest);
        painter.rect_filled(
            Rect::from_min_max(pos2(track.left(), y), track.right_bottom()),
            radius,
            lit,
        );
    }
    paint_grip(
        painter,
        pos2(track.center().x, y),
        TALL.grip,
        TALL.corner,
        true,
        geometry.density,
        theme,
        look,
    );
}

/// Paints opacity down `track`: solid black at the top fading to clear
/// at the bottom over Sue's checkerboard, evenly to the eye. This is a
/// picture of transparency, as a canvas shows it, so it keeps the
/// checkerboard's own colors in every theme; disabled, it is as strong
/// as [`FADE`] says.
pub(super) fn paint_fade(painter: &Painter, track: Rect, cell: f32, enabled: bool) {
    crate::checker_fill(painter, track, 0.0, cell);
    let strength = if enabled {
        1.0
    } else {
        FADE.disabled_strength
    };
    let mut mesh = Mesh::default();
    let steps = u32::from(FADE.steps);
    for step in 0..=steps {
        let t = step as f32 / steps as f32;
        let opacity = 1.0 - t;
        // The screen blends in linear light: each step's alpha is the one
        // that darkens as much as the opacity does to the eye.
        let alpha =
            1.0 - egui::ecolor::linear_f32_from_gamma_u8(((1.0 - opacity) * 255.0).round() as u8);
        let color = Color32::from_black_alpha((alpha * strength * 255.0).round() as u8);
        let y = track.top() + t * track.height();
        mesh.colored_vertex(pos2(track.left(), y), color);
        mesh.colored_vertex(pos2(track.right(), y), color);
        if step > 0 {
            let at = step * 2;
            mesh.add_triangle(at - 2, at - 1, at + 1);
            mesh.add_triangle(at - 2, at + 1, at);
        }
    }
    painter.add(Shape::mesh(mesh));
}
