//! Sliders: the controls a person drags a value along.
//!
//! - [`slider`]: a horizontal track with a thin upright handle
//!   (`---[]---`), an optional label before it and a number field after
//!   it that types the same value.
//! - [`tall_slider`]: a vertical track whose top is the most, lit from the
//!   bottom up to a round knob, as the quick sliders beside a canvas
//!   stand. Its opacity form fades from solid at the top to clear at the
//!   bottom over a checkerboard.
//! - [`range`]: one track with two handles, for a lowest and a highest
//!   value.
//! - [`wedge`]: a triangle that grows to the right, lit up to the value,
//!   as the compact size and opacity sliders of a tool's settings are
//!   drawn.
//!
//! Every one follows the pointer from where it went down, takes the
//! arrow keys while it holds focus (Page Up and Page Down ten steps, Home
//! and End the ends), slows to a tenth while Shift is held during a drag,
//! can map its values by their logarithm (sizes, where the small end needs
//! room), and reads, draws and names itself as the inputs of
//! [`super::input`] do.
//!
//! How they look is data in [`super::slider_styles`]; change it there.
//!
//! [`sheet`] draws all of them, in every state, for review.

use crate::ui::DotPaint;
use std::ops::RangeInclusive;

use egui::AsIdSalt;
use egui::epaint::Mesh;
use egui::{
    Color32, EventFilter, Id, IdSalt, Key, Modifiers, Painter, Pos2, Rect, Response, Role, Sense,
    Shape, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};

use super::input::{
    Look, STATES, Table, control_id, disabled_ink, hit_rect, line, mix, number_field,
    paint_number_sample,
};
use super::slider_styles::{FADE, Grip, GripShape, ROW, RailShades, TALL, TRACK, WEDGE};
use super::{Density, Radius, Space, TextRole, focus, motion};
use crate::Theme;

/// A step of the keys, as a share of the track, when no step is given.
const KEY_SHARE: f64 = 0.01;

/// How much slower a drag goes while Shift is held.
const SLOW: f64 = 0.1;

// ----- Values on a track --------------------------------------------------------

/// How values map onto a track: evenly, or by their logarithm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    low: f64,
    high: f64,
    log: bool,
}

impl Scale {
    /// The scale of `range`, by the logarithm when `log` (and the range
    /// reaches above 0).
    #[must_use]
    pub fn new(range: &RangeInclusive<f64>, log: bool) -> Self {
        let (low, high) = (*range.start(), *range.end());
        let (low, high) = if low <= high {
            (low, high)
        } else {
            (high, low)
        };
        Self {
            low,
            high,
            log: log && high > 0.0,
        }
    }

    /// The lowest value a logarithmic track reaches before its very end,
    /// which is the low end itself.
    fn floor(self) -> f64 {
        if self.low > 0.0 {
            self.low
        } else {
            (self.high * 1e-6).max(f64::MIN_POSITIVE)
        }
    }

    /// Where `value` lies along the track, from 0 at the low end to 1.
    #[must_use]
    pub fn to_unit(self, value: f64) -> f64 {
        if self.high.partial_cmp(&self.low) != Some(std::cmp::Ordering::Greater)
            || !value.is_finite()
        {
            return 0.0;
        }
        let t = if self.log {
            let floor = self.floor();
            (value.max(floor).ln() - floor.ln()) / (self.high.ln() - floor.ln())
        } else {
            (value - self.low) / (self.high - self.low)
        };
        t.clamp(0.0, 1.0)
    }

    /// The value at `t` along the track.
    #[must_use]
    pub fn from_unit(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        if self.log {
            if t <= 0.0 {
                return self.low;
            }
            let floor = self.floor();
            (floor.ln() + t * (self.high.ln() - floor.ln()))
                .exp()
                .clamp(self.low, self.high)
        } else {
            self.low + t * (self.high - self.low)
        }
    }

    /// `value` held inside the range.
    #[must_use]
    pub fn clamp(self, value: f64) -> f64 {
        value.clamp(self.low, self.high)
    }
}

/// `value` rounded to `decimals` digits, without a negative zero.
fn rounded(value: f64, decimals: usize) -> f64 {
    let factor = 10_f64.powi(decimals.min(9) as i32);
    let value = (value * factor).round() / factor;
    if value == 0.0 { 0.0 } else { value }
}

/// What the keys asked of a slider that holds focus: steps (ten for a
/// page) and an end (`Some(true)` for End). Its arrows are its own while
/// it holds focus.
fn keyed(ui: &Ui, id: Id, focused: bool) -> (i64, Option<bool>) {
    if !focused {
        return (0, None);
    }
    ui.memory_mut(|memory| {
        memory.set_focus_lock_filter(
            id,
            EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                ..EventFilter::default()
            },
        );
    });
    ui.input_mut(|input| {
        let mut press = |key| input.count_and_consume_key(Modifiers::NONE, key) as i64;
        let steps = press(Key::ArrowRight) + press(Key::ArrowUp)
            - press(Key::ArrowLeft)
            - press(Key::ArrowDown)
            + 10 * (press(Key::PageUp) - press(Key::PageDown));
        let end = if press(Key::End) > 0 {
            Some(true)
        } else if press(Key::Home) > 0 {
            Some(false)
        } else {
            None
        };
        (steps, end)
    })
}

/// `value` moved by `steps` keys: `step` each where one is given, else a
/// hundredth of the track, rounded to `decimals` digits and kept inside
/// the range. Where rounding would undo the move (a hundredth of a short
/// track, or the small end of a logarithmic one), each key moves one unit
/// of the last digit kept instead, so a key always moves a value that can
/// move.
fn stepped(value: f64, steps: i64, scale: Scale, step: Option<f64>, decimals: usize) -> f64 {
    let moved = match step {
        Some(step) if step > 0.0 => value + steps as f64 * step,
        _ => scale.from_unit(scale.to_unit(value) + steps as f64 * KEY_SHARE),
    };
    let current = rounded(value, decimals);
    let mut next = rounded(moved, decimals);
    if steps != 0 && next == current {
        let unit = 10_f64.powi(-(decimals.min(9) as i32));
        next = rounded(current + steps as f64 * unit, decimals);
    }
    scale.clamp(next)
}

/// The value at `t` along the track of `scale`, rounded to `decimals`
/// digits and kept inside the range (rounding can leave it).
fn value_at(scale: Scale, t: f64, decimals: usize) -> f64 {
    scale.clamp(rounded(scale.from_unit(t), decimals))
}

/// Where along `track` the pointer holds the control behind `response`,
/// from 0 to 1 (bottom to top when `upright`). While Shift is held during
/// a drag it moves a tenth of the drag from `now` instead.
fn held_share(ui: &Ui, response: &Response, track: Rect, upright: bool, now: f64) -> Option<f64> {
    if !response.is_pointer_button_down_on() {
        return None;
    }
    let length = if upright {
        track.height()
    } else {
        track.width()
    }
    .max(1.0);
    if response.dragged() && ui.input(|input| input.modifiers.shift_only()) {
        let delta = response.drag_delta();
        let along = if upright { -delta.y } else { delta.x };
        return Some((now + f64::from(along / length) * SLOW).clamp(0.0, 1.0));
    }
    let at = response.interact_pointer_pos()?;
    let t = if upright {
        (track.bottom() - at.y) / length
    } else {
        (at.x - track.left()) / length
    };
    Some(f64::from(t).clamp(0.0, 1.0))
}

// ----- How sliders are painted ----------------------------------------------------

/// The thickness of a horizontal track at `density`.
fn rail(density: Density) -> f32 {
    TRACK.thickness.at(density)
}

/// The size of the upright handle at `density`.
fn handle(density: Density) -> Vec2 {
    TRACK.grip.size(density)
}

/// The colors of a track: the part beyond the value, the part up to it.
fn track_colors(theme: &Theme, look: Look, shades: RailShades) -> (Color32, Color32) {
    if !look.enabled {
        return (
            shades.disabled_rest.color(theme),
            shades.disabled_lit.color(theme),
        );
    }
    let lit = mix(
        shades.lit.color(theme),
        shades.lit_hover.color(theme),
        look.hover,
    );
    (shades.rest.color(theme), lit)
}

/// The fill of a handle or a knob.
fn grip_fill(theme: &Theme, look: Look, grip: Grip) -> Color32 {
    if look.enabled {
        grip.fill.color(theme)
    } else {
        grip.disabled_fill.color(theme)
    }
}

/// The ring that sets a handle or a knob off its track.
fn grip_ring(theme: &Theme, grip: Grip) -> Stroke {
    Stroke::new(grip.outline_width, grip.outline.color(theme))
}

/// How much larger a handle draws than at rest.
fn grow(look: Look, grip: Grip) -> f32 {
    if !look.enabled {
        1.0
    } else if look.pressed {
        1.0 + grip.grow_pressed
    } else {
        1.0 + grip.grow_hover * look.hover
    }
}

/// Paints a horizontal track over `track`, lit from the left up to `t`
/// (or from `from` to `t`, for a range).
fn paint_rail(painter: &Painter, track: Rect, from: f32, t: f32, theme: &Theme, look: Look) {
    let radius = theme.radius(TRACK.corner).min(track.height() / 2.0);
    let (rest, lit) = track_colors(theme, look, TRACK.shades);
    painter.rect_filled(track, radius, rest);
    let x = |share: f32| track.left() + share.clamp(0.0, 1.0) * track.width();
    let part = Rect::from_min_max(pos2(x(from), track.top()), pos2(x(t), track.bottom()));
    if part.width() > 0.0 {
        painter.rect_filled(part, radius, lit);
    }
}

/// Fills `band` with `stops` spread evenly along it. A disabled one is
/// dimmed.
fn paint_band(painter: &Painter, band: Rect, stops: &[Color32], look: Look) {
    let dim = if look.enabled {
        1.0
    } else {
        TRACK.band_disabled
    };
    let mut mesh = Mesh::default();
    let last = (stops.len() - 1) as f32;
    for (index, stop) in stops.iter().enumerate() {
        let x = band.left() + band.width() * index as f32 / last;
        let color = stop.gamma_multiply(dim);
        mesh.colored_vertex(pos2(x, band.top()), color);
        mesh.colored_vertex(pos2(x, band.bottom()), color);
        if index > 0 {
            let at = u32::try_from(index * 2).unwrap_or(u32::MAX);
            mesh.add_triangle(at - 2, at - 1, at);
            mesh.add_triangle(at - 1, at, at + 1);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// Paints a color slider's track: `stops` spread evenly along it, as
/// tall as [`TRACK`] says (a share of the handle) so the colors read, with a hairline around it.
/// A disabled one is dimmed.
fn paint_gradient_rail(
    painter: &Painter,
    track: Rect,
    stops: &[Color32],
    density: Density,
    theme: &Theme,
    look: Look,
) {
    let band = Rect::from_center_size(
        track.center(),
        vec2(track.width(), (handle(density).y * TRACK.band_share).max(track.height())),
    );
    paint_band(painter, band, stops, look);
    painter.rect_stroke(band, 0.0, theme.hairline(), StrokeKind::Outside);
}

/// Paints a flush color slider: the colors fill `room`, and the handle
/// stays inside it, so nothing reaches a neighbor.
fn paint_flush_band(
    painter: &Painter,
    room: Rect,
    stops: &[Color32],
    t: f32,
    density: Density,
    theme: &Theme,
    look: Look,
) {
    paint_band(painter, room, stops, look);
    let width = handle(density).x.min(room.width());
    let left = (room.left() + t * room.width() - width / 2.0)
        .clamp(room.left(), room.right() - width);
    let mark = Rect::from_min_size(pos2(left, room.top()), vec2(width, room.height()));
    painter.rect(
        mark,
        0.0,
        grip_fill(theme, look, TRACK.grip),
        grip_ring(theme, TRACK.grip),
        StrokeKind::Inside,
    );
    focus::paint_focus_ring(painter, mark, 0.0, look.focus, theme);
}

/// Paints `grip` centered on `center`, as a bar or a knob, with the ring
/// that sets it off a lit track, and its focus ring. A bar lies on its
/// side on an `upright` track.
#[allow(clippy::too_many_arguments)]
fn paint_grip(
    painter: &Painter,
    center: Pos2,
    grip: Grip,
    corner: Radius,
    upright: bool,
    density: Density,
    theme: &Theme,
    look: Look,
) {
    let size = grip.size(density) * grow(look, grip);
    let ring_width = grip.outline_width;
    match grip.shape {
        GripShape::Bar(_) => {
            let size = if upright { vec2(size.y, size.x) } else { size };
            let rect = Rect::from_center_size(center, size);
            let radius = theme.radius(corner).min(size.x.min(size.y) / 2.0);
            painter.rect(
                rect,
                radius,
                grip_fill(theme, look, grip),
                grip_ring(theme, grip),
                StrokeKind::Outside,
            );
            let focus_radius = if radius > 0.0 {
                radius + ring_width
            } else {
                0.0
            };
            focus::paint_focus_ring(painter, rect.expand(ring_width), focus_radius, look.focus, theme);
        }
        GripShape::Knob(_) => {
            let radius = size.x / 2.0;
            painter.dot_filled(center, radius, grip_fill(theme, look, grip));
            painter.dot_stroke(center, radius, grip_ring(theme, grip));
            let ring = Rect::from_center_size(center, Vec2::splat(radius * 2.0 + ring_width * 2.0));
            focus::paint_focus_ring(painter, ring, ring.width() / 2.0, look.focus, theme);
        }
    }
}

/// Paints the handle of a level slider or a range on `center`.
fn paint_handle(painter: &Painter, center: Pos2, density: Density, theme: &Theme, look: Look) {
    paint_grip(painter, center, TRACK.grip, TRACK.corner, false, density, theme, look);
}

/// Where the track of a slider lies in `room`: centered on its height,
/// inset at the ends by half a pressed handle so the handle stays inside.
fn rail_in(room: Rect, density: Density) -> Rect {
    let inset = handle(density).x * (1.0 + TRACK.grip.grow_pressed) / 2.0 + TRACK.grip.outline_width;
    Rect::from_center_size(
        room.center(),
        vec2((room.width() - inset * 2.0).max(1.0), rail(density)),
    )
}

/// Paints the label of a slider, quiet and cut short to `room`.
fn paint_label(painter: &Painter, room: Rect, text: &str, theme: &Theme, look: Look) {
    let galley = line(
        painter,
        text,
        theme.text_font(TextRole::Caption),
        room.width(),
    );
    let ink = if look.enabled {
        theme.text_muted()
    } else {
        disabled_ink(theme)
    };
    painter.galley(
        pos2(room.left(), room.center().y - galley.size().y / 2.0),
        galley,
        ink,
    );
}

// ----- The slider ----------------------------------------------------------------

/// A horizontal slider. Made by [`slider`].
#[must_use = "a slider is drawn by `show`"]
pub struct Slider<'a> {
    salt: IdSalt,
    value: &'a mut f64,
    range: RangeInclusive<f64>,
    label: &'a str,
    show_label: bool,
    label_width: Option<f32>,
    field: bool,
    suffix: &'a str,
    decimals: usize,
    step: Option<f64>,
    log: bool,
    enabled: bool,
    width: Option<f32>,
    gradient: &'a [Color32],
    flush: bool,
}

/// A slider that holds `value` inside `range`. `salt` names it among the
/// controls of its `Ui`.
pub fn slider(salt: impl AsIdSalt, value: &mut f64, range: RangeInclusive<f64>) -> Slider<'_> {
    Slider {
        salt: IdSalt::new(salt),
        value,
        range,
        label: "",
        show_label: false,
        label_width: None,
        field: true,
        suffix: "",
        decimals: 0,
        step: None,
        log: false,
        enabled: true,
        width: None,
        gradient: &[],
        flush: false,
    }
}

impl<'a> Slider<'a> {
    /// A color band filling its whole room, with no padding around it: the
    /// handle stays inside, so bands stacked edge to edge touch.
    pub fn flush(mut self) -> Self {
        self.flush = true;
        self
    }

    /// Writes `label` before the track, and names it so for assistive
    /// technology.
    pub fn label(mut self, label: &'a str) -> Self {
        self.label = label;
        self.show_label = true;
        self
    }

    /// Names it `name` for assistive technology without writing it, where
    /// a label beside it says what it is.
    pub fn name(mut self, name: &'a str) -> Self {
        self.label = name;
        self.show_label = false;
        self
    }

    /// How wide the label is, so the tracks of a column line up.
    pub fn label_width(mut self, width: f32) -> Self {
        self.label_width = Some(width);
        self
    }

    /// Whether a number field after the track types the value (it does
    /// unless told otherwise).
    pub fn field(mut self, field: bool) -> Self {
        self.field = field;
        self
    }

    /// The unit the field shows after the number.
    pub fn suffix(mut self, suffix: &'a str) -> Self {
        self.suffix = suffix;
        self
    }

    /// How many digits after the decimal separator it keeps.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(9);
        self
    }

    /// What one arrow key adds. Without it, a key moves a hundredth of
    /// the track.
    pub fn step(mut self, step: f64) -> Self {
        self.step = Some(step.abs());
        self
    }

    /// Maps the values by their logarithm, so the low end gets as much
    /// room as the high end (sizes).
    pub fn logarithmic(mut self) -> Self {
        self.log = true;
        self
    }

    /// Whether it can be used.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Makes it `width` wide, label and field included. Without it, it is
    /// as wide as the room it is shown in.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Paints the track as the colors `stops`, spread evenly from its
    /// start to its end, instead of the theme's rail: what each place on
    /// a color slider gives. Two stops at least; fewer leave the rail.
    pub fn gradient(mut self, stops: &'a [Color32]) -> Self {
        self.gradient = stops;
        self
    }

    /// The width of the label at `density`, when it shows one.
    fn label_room(&self, theme: &Theme) -> f32 {
        if self.show_label {
            self.label_width
                .unwrap_or_else(|| theme.space(ROW.label_space) * ROW.label_spaces)
        } else {
            0.0
        }
    }

    /// Shows it in the layout of `ui`. `changed()` on the response says
    /// the value changed, by dragging, the keys or the field;
    /// `drag_stopped()` says a drag ended.
    pub fn show(self, ui: &mut Ui, theme: &Theme) -> Response {
        let density = Density::of(ui);
        let width = match self.width {
            Some(width) => width,
            None if ui.available_width().is_finite() => ui.available_width(),
            None => density.control_height() * 8.0,
        };
        // Too thin to drag along: stand it up. A color band stays level.
        if width < TRACK.upright_below && self.gradient.is_empty() {
            let upright = TallSlider {
                salt: self.salt,
                value: self.value,
                range: self.range,
                label: self.label,
                fading: false,
                log: self.log,
                step: self.step,
                decimals: self.decimals,
                enabled: self.enabled,
                height: Some(TRACK.upright_length),
            };
            return upright.show(ui, theme);
        }
        let rect = ui.allocate_space(vec2(width, density.control_height())).1;
        self.show_at(ui, rect, theme)
    }

    /// Shows it at `rect`, where the caller lays things out by hand.
    pub fn show_at(self, ui: &mut Ui, rect: Rect, theme: &Theme) -> Response {
        let density = Density::of(ui);
        let id = control_id(ui, self.salt);
        let enabled = self.enabled && ui.is_enabled();
        let scale = Scale::new(&self.range, self.log);
        let gap = theme.space(ROW.gap);
        let label_room = self.label_room(theme);
        let field_room = if self.field {
            (density.control_height() * ROW.field_heights).round()
        } else {
            0.0
        };
        let mut left = rect.left();
        let label_rect = Rect::from_min_size(rect.min, vec2(label_room, rect.height()));
        if label_room > 0.0 {
            left += label_room + gap;
        }
        let mut right = rect.right();
        let field_rect = Rect::from_min_max(pos2(rect.right() - field_room, rect.top()), rect.max);
        if field_room > 0.0 {
            right -= field_room + gap;
        }
        let room = Rect::from_min_max(pos2(left, rect.top()), pos2(right.max(left), rect.bottom()));
        let track = if self.flush {
            room
        } else {
            rail_in(room, density)
        };
        let sense = if enabled {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        };
        let mut response = ui
            .interact(hit_rect(room, density.min_hit()), id, sense)
            .with_new_rect(room);
        let old = *self.value;
        let now = scale.to_unit(old);
        if enabled && let Some(t) = held_share(ui, &response, track, false, now) {
            *self.value = value_at(scale, t, self.decimals);
        }
        let (steps, end) = keyed(ui, id, enabled && response.has_focus());
        if steps != 0 {
            *self.value = stepped(*self.value, steps, scale, self.step, self.decimals);
        }
        if let Some(end) = end {
            *self.value = if end { scale.high } else { scale.low };
        }
        if self.field {
            let mut typed = *self.value;
            let field = number_field((self.salt, "sue-field"), &mut typed)
                .range(scale.low..=scale.high)
                .decimals(self.decimals)
                .step(self.step.unwrap_or(10_f64.powi(-(self.decimals as i32))))
                .suffix(self.suffix)
                .label(self.label)
                .enabled(enabled)
                .show_at(ui, field_rect, theme);
            if field.changed() {
                *self.value = typed;
            }
        }
        let look = Look::of(ui, &response, enabled, false);
        let look = Look {
            pressed: look.pressed || response.dragged(),
            ..look
        };
        let painter = ui.painter();
        if label_room > 0.0 {
            paint_label(painter, label_rect, self.label, theme, look);
        }
        let t = scale.to_unit(*self.value) as f32;
        if self.flush && self.gradient.len() >= 2 {
            paint_flush_band(painter, room, self.gradient, t, density, theme, look);
        } else {
            if self.gradient.len() >= 2 {
                paint_gradient_rail(painter, track, self.gradient, density, theme, look);
            } else {
                paint_rail(painter, track, 0.0, t, theme, look);
            }
            paint_handle(
                painter,
                pos2(track.left() + t * track.width(), track.center().y),
                density,
                theme,
                look,
            );
        }
        if *self.value != old {
            response.mark_changed();
        }
        let (label, value) = (self.label, *self.value);
        response.widget_info(|| WidgetInfo::slider(enabled, value, label));
        response
    }
}

#[cfg(test)]
#[path = "test_sliders.rs"]
mod tests;

// The rest of this module, one job to a file.
#[path = "drag_tall_sliders.rs"]
mod drag_tall_sliders;
pub use drag_tall_sliders::*;
#[path = "drag_range_sliders.rs"]
mod drag_range_sliders;
pub use drag_range_sliders::*;
#[path = "drag_wedges.rs"]
mod drag_wedges;
pub use drag_wedges::*;
#[path = "review_slider_sheets.rs"]
mod review_slider_sheets;
pub use review_slider_sheets::*;
