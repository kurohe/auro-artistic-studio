//! The slider with two handles.

use super::*;

// ----- The range ----------------------------------------------------------------

/// A track with two handles. Made by [`range`].
#[must_use = "a range is drawn by `show`"]
pub struct RangeSlider<'a> {
    pub(super) salt: IdSalt,
    pub(super) low: &'a mut f64,
    pub(super) high: &'a mut f64,
    pub(super) bounds: RangeInclusive<f64>,
    pub(super) label: &'a str,
    pub(super) gap: f64,
    pub(super) fields: bool,
    pub(super) suffix: &'a str,
    pub(super) decimals: usize,
    pub(super) step: Option<f64>,
    pub(super) log: bool,
    pub(super) enabled: bool,
    pub(super) width: Option<f32>,
}

/// A track from `bounds` with a handle at `low` and one at `high`, which
/// never pass each other. `salt` names it among the controls of its `Ui`.
pub fn range<'a>(
    salt: impl AsIdSalt,
    low: &'a mut f64,
    high: &'a mut f64,
    bounds: RangeInclusive<f64>,
) -> RangeSlider<'a> {
    RangeSlider {
        salt: IdSalt::new(salt),
        low,
        high,
        bounds,
        label: "",
        gap: 0.0,
        fields: true,
        suffix: "",
        decimals: 0,
        step: None,
        log: false,
        enabled: true,
        width: None,
    }
}

impl<'a> RangeSlider<'a> {
    /// The name assistive technology reads out for it; its handles are
    /// read out as its start and its end.
    pub fn label(mut self, label: &'a str) -> Self {
        self.label = label;
        self
    }

    /// The least the two may lie apart.
    pub fn gap(mut self, gap: f64) -> Self {
        self.gap = gap.abs();
        self
    }

    /// Whether number fields at either end type the two values (they do
    /// unless told otherwise).
    pub fn fields(mut self, fields: bool) -> Self {
        self.fields = fields;
        self
    }

    /// The unit the fields show after the numbers.
    pub fn suffix(mut self, suffix: &'a str) -> Self {
        self.suffix = suffix;
        self
    }

    /// How many digits after the decimal separator it keeps.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(9);
        self
    }

    /// What one arrow key adds.
    pub fn step(mut self, step: f64) -> Self {
        self.step = Some(step.abs());
        self
    }

    /// Maps the values by their logarithm.
    pub fn logarithmic(mut self) -> Self {
        self.log = true;
        self
    }

    /// Whether it can be used.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Makes it `width` wide, fields included.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Shows it in the layout of `ui`. `changed()` on the response says
    /// either value changed.
    pub fn show(self, ui: &mut Ui, theme: &Theme) -> Response {
        let density = Density::of(ui);
        let width = match self.width {
            Some(width) => width,
            None if ui.available_width().is_finite() => ui.available_width(),
            None => density.control_height() * 10.0,
        };
        let rect = ui.allocate_space(vec2(width, density.control_height())).1;
        self.show_at(ui, rect, theme)
    }

    /// Shows it at `rect`, where the caller lays things out by hand.
    pub fn show_at(mut self, ui: &mut Ui, rect: Rect, theme: &Theme) -> Response {
        let density = Density::of(ui);
        let id = control_id(ui, self.salt);
        let enabled = self.enabled && ui.is_enabled();
        let scale = Scale::new(&self.bounds, self.log);
        let gap = theme.space(ROW.gap);
        let field_room = if self.fields {
            (density.control_height() * ROW.field_heights).round()
        } else {
            0.0
        };
        let low_field = Rect::from_min_size(rect.min, vec2(field_room, rect.height()));
        let high_field = Rect::from_min_max(pos2(rect.right() - field_room, rect.top()), rect.max);
        let inset = if self.fields { field_room + gap } else { 0.0 };
        let room = Rect::from_min_max(
            pos2(rect.left() + inset, rect.top()),
            pos2(
                (rect.right() - inset).max(rect.left() + inset),
                rect.bottom(),
            ),
        );
        let track = rail_in(room, density);
        let (old_low, old_high) = (*self.low, *self.high);
        // The two in order, inside the bounds.
        *self.high = scale.clamp(*self.high);
        *self.low = scale.clamp(*self.low).min(*self.high);
        let sense = if enabled {
            Sense::CLICK | Sense::DRAG
        } else {
            Sense::hover()
        };
        let mut response = ui
            .interact(hit_rect(room, density.min_hit()), id, sense)
            .with_new_rect(room);
        let x_of = |value: f64| track.left() + scale.to_unit(value) as f32 * track.width();
        let handle_rect = |value: f64| {
            hit_rect(
                Rect::from_center_size(pos2(x_of(value), track.center().y), handle(density)),
                density.min_hit(),
            )
        };
        let focusable = if enabled {
            Sense::focusable_noninteractive()
        } else {
            Sense::hover()
        };
        let low_id = id.with("sue-low");
        let high_id = id.with("sue-high");
        let low_handle = ui.interact(handle_rect(*self.low), low_id, focusable);
        let high_handle = ui.interact(handle_rect(*self.high), high_id, focusable);
        // Which handle the pointer holds: the one nearer where it went
        // down. On two handles that lie together, the way the pointer
        // then goes picks one, so they can always be parted.
        let grab_key = id.with("sue-grab");
        let grabbed = ui.data(|data| data.get_temp::<bool>(grab_key));
        let picked = grabbed.or_else(|| {
            let (at, now) =
                ui.input(|input| (input.pointer.press_origin(), input.pointer.latest_pos()));
            let at = at.map_or(track.center().x, |at| at.x);
            let (to_low, to_high) = ((at - x_of(*self.low)).abs(), (at - x_of(*self.high)).abs());
            if (to_low - to_high).abs() >= f32::EPSILON {
                Some(to_high < to_low)
            } else if to_high > density.min_hit() / 2.0 {
                Some(at > x_of(*self.high))
            } else {
                let moved = now.map_or(0.0, |now| now.x - at);
                (moved.abs() >= 1.0).then_some(moved > 0.0)
            }
        });
        if enabled
            && response.is_pointer_button_down_on()
            && let Some(high) = picked
        {
            if grabbed.is_none() {
                ui.data_mut(|data| data.insert_temp(grab_key, high));
                ui.memory_mut(|memory| memory.request_focus(if high { high_id } else { low_id }));
            }
            let now = scale.to_unit(if high { *self.high } else { *self.low });
            if let Some(t) = held_share(ui, &response, track, false, now) {
                let value = value_at(scale, t, self.decimals);
                self.set(high, value, scale);
            }
        } else if !(enabled && response.is_pointer_button_down_on()) {
            ui.data_mut(|data| data.remove_temp::<bool>(grab_key));
        }
        for (high, held) in [(false, &low_handle), (true, &high_handle)] {
            let (steps, end) = keyed(ui, held.id, enabled && held.has_focus());
            let current = if high { *self.high } else { *self.low };
            let mut value = current;
            if steps != 0 {
                value = stepped(value, steps, scale, self.step, self.decimals);
            }
            if let Some(end) = end {
                value = if end { scale.high } else { scale.low };
            }
            if value != current {
                self.set(high, value, scale);
            }
        }
        // Its two ends, as assistive technology reads them out.
        let start = tr!("range-start", name = self.label.to_owned());
        let end = tr!("range-end", name = self.label.to_owned());
        if self.fields {
            for (high, place) in [(false, low_field), (true, high_field)] {
                let mut typed = if high { *self.high } else { *self.low };
                let field = number_field((self.salt, "sue-field", high), &mut typed)
                    .range(scale.low..=scale.high)
                    .decimals(self.decimals)
                    .step(self.step.unwrap_or(10_f64.powi(-(self.decimals as i32))))
                    .suffix(self.suffix)
                    .label(if high { &end } else { &start })
                    .enabled(enabled)
                    .show_at(ui, place, theme);
                if field.changed() {
                    self.set(high, typed, scale);
                }
            }
        }
        let look = Look::of(ui, &response, enabled, false);
        let held: Option<bool> = ui.data(|data| data.get_temp(grab_key));
        let look_of = |handle: &Response, high: bool| Look {
            pressed: held == Some(high) && (look.pressed || response.dragged()),
            focus: motion::hover_t(
                ui.ctx(),
                handle.id.with("sue-focus-ring"),
                enabled && focus::focus_visible(ui.ctx()) && handle.has_focus(),
            ),
            ..look
        };
        let painter = ui.painter();
        let (from, to) = (
            scale.to_unit(*self.low) as f32,
            scale.to_unit(*self.high) as f32,
        );
        paint_rail(painter, track, from, to, theme, look);
        for (high, handle_response, value) in [
            (false, &low_handle, *self.low),
            (true, &high_handle, *self.high),
        ] {
            paint_handle(
                painter,
                pos2(x_of(value), track.center().y),
                density,
                theme,
                look_of(handle_response, high),
            );
        }
        let changed = *self.low != old_low || *self.high != old_high;
        let label = self.label;
        let (low, high) = (*self.low, *self.high);
        low_handle.widget_info(|| WidgetInfo::slider(enabled, low, &start));
        high_handle.widget_info(|| WidgetInfo::slider(enabled, high, &end));
        response.widget_info(|| WidgetInfo::labeled(Role::Group, enabled, label));
        response = response.union(low_handle).union(high_handle);
        if changed {
            response.mark_changed();
        }
        response
    }

    /// Moves the `high` handle (or the low one) to `value`, held at least
    /// the gap from the other and inside the bounds.
    pub(super) fn set(&mut self, high: bool, value: f64, scale: Scale) {
        let value = scale.clamp(value);
        if high {
            *self.high = value.max(*self.low + self.gap).min(scale.high);
            *self.low = (*self.low).min(*self.high - self.gap).max(scale.low);
        } else {
            *self.low = value.min(*self.high - self.gap).max(scale.low);
            *self.high = (*self.high).max(*self.low + self.gap).min(scale.high);
        }
    }
}
