//! Number fields and how numbers are read.

use super::*;

// ----- Numbers ----------------------------------------------------------------

/// The decimal separator of the language being read now, such as `.` or
/// `,`.
pub(super) fn decimal_separator() -> String {
    let half = sue_lang::number(0.5, 1);
    half.get(1..half.len().saturating_sub(1))
        .unwrap_or(".")
        .to_owned()
}

/// The separator between groups of thousands in the language being read
/// now, if it has one that is not a space.
pub(super) fn group_separator() -> Option<char> {
    // Large enough that every language groups it.
    let large = sue_lang::number(1e12, 0);
    let middle = large.get(1..large.len().saturating_sub(3))?;
    let mut chars = middle.chars();
    let group = chars.next()?;
    (!group.is_ascii_digit() && !group.is_whitespace()).then_some(group)
}

/// `value` with `decimals` digits after the language's decimal separator
/// and no group separators: what a field gives to be typed over.
#[must_use]
pub fn plain_number(value: f64, decimals: usize) -> String {
    let text = format!("{:.*}", decimals, value);
    let text = if text
        .trim_start_matches('-')
        .bytes()
        .all(|byte| matches!(byte, b'0' | b'.'))
    {
        text.trim_start_matches('-').to_owned()
    } else {
        text
    };
    text.replace('.', &decimal_separator())
}

/// Reads a number typed in the language being read now: its decimal
/// separator, group separators only where three digits follow them, any
/// spaces, a minus sign or a hyphen, and `suffix` (the unit) at the end.
/// A point is read as a decimal point too where it cannot be a group
/// separator, so `1.5` is one and a half in every language. `None` when
/// it is not a number.
#[must_use]
pub fn parse_number(text: &str, suffix: &str) -> Option<f64> {
    let mut text = text.trim();
    let unit = suffix.trim();
    if !unit.is_empty()
        && let Some(rest) = text.strip_suffix(unit)
    {
        text = rest;
    }
    let decimal = decimal_separator();
    let chars: Vec<char> = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| if c == '\u{2212}' { '-' } else { c })
        .collect();
    let group = group_separator().filter(|group| decimal.chars().ne(std::iter::once(*group)));
    let mut kept = String::with_capacity(chars.len());
    for (index, c) in chars.iter().enumerate() {
        let is_group = Some(*c) == group && {
            let after = &chars[index + 1..];
            index > 0
                && chars[index - 1].is_ascii_digit()
                && after.len() >= 3
                && after[..3].iter().all(char::is_ascii_digit)
                && after.get(3).is_none_or(|next| !next.is_ascii_digit())
        };
        if !is_group {
            kept.push(*c);
        }
    }
    let kept = if decimal == "." {
        kept
    } else {
        kept.replace(decimal.as_str(), ".")
    };
    if kept.is_empty() || kept.matches('.').count() > 1 {
        return None;
    }
    kept.parse::<f64>().ok().filter(|value| value.is_finite())
}

/// What is typed into a number field, kept between frames.
#[derive(Clone, Debug, Default)]
pub(super) struct Typing {
    /// What is typed so far.
    pub(super) text: String,
    /// The value the field had when it was typed: the typing is dropped
    /// when something else changes the value meanwhile.
    pub(super) value: f64,
}

/// A field that holds a number. Made by [`number_field`].
#[must_use = "a field is drawn by `show`"]
pub struct NumberField<'a> {
    pub(super) salt: IdSalt,
    pub(super) value: &'a mut f64,
    pub(super) range: RangeInclusive<f64>,
    pub(super) step: f64,
    pub(super) decimals: usize,
    pub(super) speed: Option<f64>,
    pub(super) suffix: &'a str,
    pub(super) label: &'a str,
    pub(super) enabled: bool,
    pub(super) width: Option<f32>,
}

/// A field that holds the number `value`: dragged sideways to change it,
/// clicked to type it, stepped with the arrow keys while it is typed in.
/// `salt` names it among the controls of its `Ui`.
pub fn number_field(salt: impl AsIdSalt, value: &mut f64) -> NumberField<'_> {
    NumberField {
        salt: IdSalt::new(salt),
        value,
        range: f64::NEG_INFINITY..=f64::INFINITY,
        step: 1.0,
        decimals: 0,
        speed: None,
        suffix: "",
        label: "",
        enabled: true,
        width: None,
    }
}

impl<'a> NumberField<'a> {
    /// Keeps the value inside `range`. Dragging and typing never leave
    /// it; a value set from outside is shown as it is.
    pub fn range(mut self, range: RangeInclusive<f64>) -> Self {
        self.range = range;
        self
    }

    /// What one press of an arrow key adds (ten for Page Up).
    pub fn step(mut self, step: f64) -> Self {
        self.step = step.abs();
        self
    }

    /// How many digits it shows after the decimal separator, and keeps.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(9);
        self
    }

    /// How much one point of dragging adds. Without it, dragging across
    /// 200 points covers the whole range, or a step every two points
    /// when the range has no ends.
    pub fn speed(mut self, speed: f64) -> Self {
        self.speed = Some(speed.abs());
        self
    }

    /// The unit shown after the number, such as `px` or `%`. It may be
    /// typed after the number too.
    pub fn suffix(mut self, suffix: &'a str) -> Self {
        self.suffix = suffix;
        self
    }

    /// The name assistive technology reads out for it.
    pub fn label(mut self, label: &'a str) -> Self {
        self.label = label;
        self
    }

    /// Whether it can be used.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Makes it `width` wide. Without it, it is wide enough for a few
    /// digits and the unit at its density.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// The range, low end first.
    pub(super) fn bounds(&self) -> (f64, f64) {
        let (low, high) = (*self.range.start(), *self.range.end());
        if low <= high {
            (low, high)
        } else {
            (high, low)
        }
    }

    /// `value` rounded to the field's decimals and held inside its range.
    pub(super) fn tidy(&self, value: f64) -> f64 {
        let (low, high) = self.bounds();
        let factor = 10_f64.powi(self.decimals as i32);
        let rounded = (value * factor).round() / factor;
        let rounded = if rounded == 0.0 { 0.0 } else { rounded };
        rounded.clamp(low, high)
    }

    /// How much a point of dragging adds.
    pub(super) fn drag_speed(&self) -> f64 {
        if let Some(speed) = self.speed {
            return speed;
        }
        let (low, high) = self.bounds();
        if (high - low).is_finite() && high > low {
            (high - low) / 200.0
        } else {
            self.step.max(10_f64.powi(-(self.decimals as i32))) / 2.0
        }
    }

    /// The default width at `density`.
    pub(super) fn default_width(density: Density) -> f32 {
        (density.control_height() * 2.6).round()
    }

    /// Shows it in the layout of `ui`. `changed()` on the response says
    /// the value changed, by dragging, stepping or typing (which takes
    /// effect when typing ends).
    pub fn show(self, ui: &mut Ui, theme: &Theme) -> Response {
        let density = Density::of(ui);
        let width = self.width.unwrap_or_else(|| Self::default_width(density));
        let rect = ui
            .allocate_space(vec2(width.max(0.0), density.control_height()))
            .1;
        self.show_at(ui, rect, theme)
    }

    /// Shows it at `rect`, where the caller lays things out by hand.
    pub fn show_at(mut self, ui: &mut Ui, rect: Rect, theme: &Theme) -> Response {
        let density = Density::of(ui);
        let id = control_id(ui, self.salt);
        let enabled = self.enabled && ui.is_enabled();
        let ctx = ui.ctx().clone();
        let typing_now = enabled
            && ui.memory_mut(|memory| {
                memory.interested_in_focus(id, ui.layer_id());
                memory.has_focus(id)
            });
        let was_typing =
            ctx.data(|data| data.get_temp::<bool>(id.with("sue-typing"))) == Some(true);
        let escape = ui.input(|input| input.key_pressed(Key::Escape));
        let old = *self.value;
        // Typing that ended without this field being drawn as a text edit
        // (focus went elsewhere in a frame it drew first) still counts.
        if was_typing && !typing_now {
            let typed = ctx.data_mut(|data| data.remove_temp::<Typing>(id));
            if !escape
                && let Some(typed) = typed.filter(|typed| typed.value == old)
                && let Some(parsed) = parse_number(&typed.text, self.suffix)
            {
                *self.value = self.tidy(parsed);
            }
        }
        let slot = ui.painter().add(Shape::Noop);
        let suffix_width = if self.suffix.is_empty() {
            0.0
        } else {
            line(
                ui.painter(),
                self.suffix,
                theme.text_font(TextRole::Body),
                f32::INFINITY,
            )
            .size()
            .x + unit_gap(theme)
        };
        let padding = side_padding(theme, density);
        let mut invalid = false;
        let mut response = if typing_now {
            // The arrow keys step the value while it is typed in.
            let steps = ui.input_mut(|input| {
                let count = |input: &mut egui::InputState, key| {
                    input.count_and_consume_key(Modifiers::NONE, key) as f64
                };
                count(input, Key::ArrowUp) - count(input, Key::ArrowDown)
                    + 10.0 * (count(input, Key::PageUp) - count(input, Key::PageDown))
            });
            if steps != 0.0 {
                let from = ctx
                    .data(|data| data.get_temp::<Typing>(id))
                    .and_then(|typed| parse_number(&typed.text, self.suffix))
                    .unwrap_or(*self.value);
                *self.value = self.tidy(from + steps * self.step);
                ctx.data_mut(|data| data.remove_temp::<Typing>(id));
            }
            let mut text = ctx
                .data_mut(|data| data.remove_temp::<Typing>(id))
                .filter(|typed| typed.value == *self.value)
                .map_or_else(
                    || plain_number(*self.value, self.decimals),
                    |typed| typed.text,
                );
            let rest = Look {
                enabled,
                ..Look::REST
            };
            let edit = TextEdit::singleline(&mut text)
                .id(id)
                .frame(Frame::NONE.inner_margin(edit_margin(padding, padding + suffix_width)))
                .font(theme.text_font(TextRole::Body))
                .text_color(field_ink(theme, rest))
                .align(Align2::RIGHT_CENTER)
                .desired_width(rect.width());
            let mut response = ui.put(rect, edit).with_new_rect(rect);
            if !was_typing || steps != 0.0 {
                select_all(&ctx, id, &text);
            }
            // Typing is not a change of the value: that comes when typing
            // ends.
            response.flags.remove(egui::response::Flags::CHANGED);
            invalid = !text.trim().is_empty() && parse_number(&text, self.suffix).is_none();
            if response.lost_focus() || !response.has_focus() {
                if !escape && let Some(parsed) = parse_number(&text, self.suffix) {
                    *self.value = self.tidy(parsed);
                }
                ctx.data_mut(|data| data.insert_temp(id.with("sue-typing"), false));
            } else {
                ctx.data_mut(|data| {
                    data.insert_temp(
                        id,
                        Typing {
                            text,
                            value: *self.value,
                        },
                    );
                    data.insert_temp(id.with("sue-typing"), true);
                });
            }
            response
        } else {
            ctx.data_mut(|data| data.insert_temp(id.with("sue-typing"), false));
            let sense = if enabled {
                Sense::click_and_drag()
            } else {
                Sense::hover()
            };
            let response = ui
                .interact(hit_rect(rect, density.min_hit()), id, sense)
                .with_new_rect(rect);
            self.drag(ui, &response);
            if response.clicked() {
                ui.memory_mut(|memory| memory.request_focus(id));
            }
            if enabled && (response.hovered() || response.dragged()) {
                ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
            }
            response
        };
        let typing = response.has_focus() && typing_now;
        let look = Look {
            invalid,
            focus: 0.0,
            ..Look::of(ui, &response, enabled, typing)
        };
        ui.painter()
            .set(slot, body_shape(theme, rect, Body::Inset, look));
        let fill = body_fill(theme, Body::Inset, look);
        if !typing_now {
            paint_number_face(
                ui.painter(),
                rect,
                theme,
                density,
                &shown_number(*self.value, self.decimals),
                self.suffix,
                look,
            );
        } else if !self.suffix.is_empty() {
            let galley = line(
                ui.painter(),
                self.suffix,
                theme.text_font(TextRole::Body),
                f32::INFINITY,
            );
            let at = pos2(
                rect.right() - padding - galley.size().x,
                rect.center().y - galley.size().y / 2.0,
            );
            ui.painter()
                .galley(at, galley, quiet_ink(theme, look, fill));
        }
        if invalid {
            paint_invalid_mark(ui.painter(), rect, theme, density);
        }
        if *self.value != old {
            response.mark_changed();
        }
        let (label, value, suffix) = (self.label, *self.value, self.suffix);
        let shown = shown_number(value, self.decimals);
        response.widget_info(|| {
            let mut info = WidgetInfo::drag_value(enabled, value);
            if !label.is_empty() {
                info.label = Some(label.to_owned());
            }
            info.current_text_value = Some(if suffix.is_empty() {
                shown.clone()
            } else {
                format!("{shown} {suffix}")
            });
            info
        });
        response
    }

    /// Changes the value by the drag of `response`: to the right and up
    /// adds. Shift slows it ten times.
    pub(super) fn drag(&mut self, ui: &Ui, response: &Response) {
        let precise = response.id.with("sue-precise");
        if response.drag_started() || !response.dragged() {
            ui.data_mut(|data| data.remove_temp::<f64>(precise));
        }
        if !response.dragged() {
            return;
        }
        let delta = response.drag_delta();
        let points = f64::from(delta.x - delta.y);
        if points == 0.0 {
            return;
        }
        let slow = ui.input(|input| input.modifiers.shift_only());
        let speed = self.drag_speed() * if slow { 0.1 } else { 1.0 };
        let from = ui
            .data(|data| data.get_temp::<f64>(precise))
            .unwrap_or(*self.value);
        let (low, high) = self.bounds();
        let to = (from + points * speed).clamp(low, high);
        ui.data_mut(|data| data.insert_temp(precise, to));
        *self.value = self.tidy(to);
    }
}

/// The room between a number and its unit.
pub(super) fn unit_gap(theme: &Theme) -> f32 {
    theme.space(Space::S2)
}

/// `value` as a number field shows it: in the language's way, with
/// `decimals` digits after the separator.
pub(super) fn shown_number(value: f64, decimals: usize) -> String {
    sue_lang::number(value, decimals)
}

/// Selects everything typed in the text edit `id`, as a field that was
/// just entered does.
pub(super) fn select_all(ctx: &egui::Context, id: Id, text: &str) {
    let mut state = TextEdit::load_state(ctx, id).unwrap_or_default();
    state
        .cursor
        .set_char_range(Some(CCursorRange::select_all_str(text)));
    state.store(ctx, id);
}

/// Paints the number and unit of a number field that is not being typed
/// in: at its right end, the unit quieter than the number.
pub(super) fn paint_number_face(
    painter: &Painter,
    rect: Rect,
    theme: &Theme,
    density: Density,
    number: &str,
    suffix: &str,
    look: Look,
) {
    let padding = side_padding(theme, density);
    let font = theme.text_font(TextRole::Body);
    let fill = body_fill(theme, Body::Inset, look);
    let mut right = rect.right() - padding;
    if !suffix.is_empty() {
        let unit = line(painter, suffix, font.clone(), f32::INFINITY);
        right -= unit.size().x;
        painter.galley(
            pos2(right, rect.center().y - unit.size().y / 2.0),
            unit,
            quiet_ink(theme, look, fill),
        );
        right -= unit_gap(theme);
    }
    let room = (right - rect.left() - padding).max(0.0);
    let galley = line(painter, number, font, room);
    painter.galley(
        pos2(
            right - galley.size().x,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        field_ink(theme, look),
    );
}

/// Paints the mark of a value that cannot be taken at the left end of a
/// number field, where right-aligned digits leave room.
pub(super) fn paint_invalid_mark(painter: &Painter, rect: Rect, theme: &Theme, density: Density) {
    let side = density.icon() * 0.8;
    let square = Rect::from_center_size(
        pos2(
            rect.left() + side_padding(theme, density) + side / 2.0,
            rect.center().y,
        ),
        Vec2::splat(side),
    );
    paint_alert(painter, square, theme.danger());
}
