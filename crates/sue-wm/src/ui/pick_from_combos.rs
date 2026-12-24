//! Combo boxes.

use super::*;

// ----- The combo ----------------------------------------------------------------

/// A text field that offers a list of answers. Made by [`combo`].
#[must_use = "a combo is drawn by `show`"]
pub struct Combo<'a, S> {
    pub(super) salt: IdSalt,
    pub(super) text: &'a mut String,
    pub(super) options: &'a [S],
    pub(super) hint: &'a str,
    pub(super) label: &'a str,
    pub(super) enabled: bool,
    pub(super) width: Option<f32>,
}

/// A field that holds `text`, with a button that opens a list of
/// `options`. A pick from the list puts it into the field. `salt` names it
/// among the controls of its `Ui`.
///
/// While the field is typed in, Down or Alt and Down open the list, and
/// while it is open, Up and Down walk it, Enter takes the highlighted
/// answer and Escape closes it. What is typed highlights the first answer
/// that starts with it.
pub fn combo<'a, S: AsRef<str>>(
    salt: impl AsIdSalt,
    text: &'a mut String,
    options: &'a [S],
) -> Combo<'a, S> {
    Combo {
        salt: IdSalt::new(salt),
        text,
        options,
        hint: "",
        label: "",
        enabled: true,
        width: None,
    }
}

impl<'a, S: AsRef<str>> Combo<'a, S> {
    /// Shows `hint` in the field while it is empty.
    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = hint;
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

    /// Makes it `width` wide. Without it, it is as wide as the room it is
    /// shown in.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Shows it in the layout of `ui`. The response is that of the text:
    /// `changed()` when something was typed or picked.
    pub fn show(self, ui: &mut Ui, theme: &Theme) -> Response {
        let density = Density::of(ui);
        let width = field_width(ui, self.width, density);
        let rect = ui
            .allocate_space(vec2(width.max(0.0), density.control_height()))
            .1;
        self.show_at(ui, rect, theme)
    }

    /// Shows it at `rect`, where the caller lays things out by hand.
    pub fn show_at(self, ui: &mut Ui, rect: Rect, theme: &Theme) -> Response {
        let density = Density::of(ui);
        let id = control_id(ui, self.salt);
        let enabled = self.enabled && ui.is_enabled();
        let options: Vec<&str> = self.options.iter().map(AsRef::as_ref).collect();
        let mut state = list_state(ui.ctx(), id);
        if !enabled || options.is_empty() {
            state.open = false;
        }
        let typing = enabled && ui.memory(|memory| memory.has_focus(id));
        // Escape closes an open list, also where egui took focus from the
        // field for it before this frame drew it.
        let escape = state.open && ui.input(|input| input.key_pressed(Key::Escape));
        // The keys the list takes, before the text edit sees them.
        let mut keys = ListKeys::default();
        if typing && state.open {
            keys = list_keys(ui, &mut state, &options, false, false);
        } else if typing && !options.is_empty() {
            let open = ui.input_mut(|input| {
                input.consume_key(Modifiers::ALT, Key::ArrowDown)
                    || input.consume_key(Modifiers::NONE, Key::ArrowDown)
            });
            if open {
                state = ListState {
                    open: true,
                    highlight: first_match(&options, self.text).unwrap_or(0),
                    follow: true,
                };
            }
        }
        let body = ui.painter().add(Shape::Noop);
        let square = trailing_square(rect);
        let (left, right) = text_margins(rect, theme, density, false, square.width());
        let rest = Look {
            enabled,
            ..Look::REST
        };
        let fill = body_fill(theme, Body::Inset, rest);
        let edit = TextEdit::singleline(&mut *self.text)
            .id(id)
            .frame(Frame::NONE.inner_margin(edit_margin(left, right)))
            .font(theme.text_font(TextRole::Body))
            .text_color(field_ink(theme, rest))
            .hint_text(RichText::new(self.hint).color(quiet_ink(theme, rest, fill)))
            .align(Align2::LEFT_CENTER)
            .interactive(enabled)
            .event_filter(combo_keys(state.open))
            .desired_width(rect.width());
        let mut response = ui.put(rect, edit).with_new_rect(rect);
        if response.changed()
            && state.open
            && let Some(found) = first_match(&options, self.text)
        {
            state.highlight = found;
            state.follow = true;
        }
        // The button that opens the list.
        let sense = if enabled && !options.is_empty() {
            Sense::CLICK
        } else {
            Sense::hover()
        };
        let button = ui.interact(square, id.with("sue-open"), sense);
        if button.clicked() {
            state = if state.open {
                ListState::default()
            } else {
                ListState {
                    open: true,
                    highlight: first_match(&options, self.text).unwrap_or(0),
                    follow: true,
                }
            };
            ui.memory_mut(|memory| memory.request_focus(id));
        }
        let opacity = motion::fade(ui.ctx(), id.with("sue-list-fade"), state.open);
        if state.open {
            let outcome = show_list(
                ui,
                id,
                rect,
                &options,
                options
                    .iter()
                    .position(|option| *option == self.text.as_str()),
                &mut state,
                theme,
                density,
                opacity,
            );
            let pick = outcome
                .picked
                .or_else(|| keys.pick.then_some(state.highlight));
            if let Some(index) = pick
                && let Some(option) = options.get(index)
            {
                if self.text.as_str() != *option {
                    *self.text = (*option).to_owned();
                    response.mark_changed();
                }
                state.open = false;
                ui.memory_mut(|memory| memory.request_focus(id));
                let end = self.text.chars().count();
                let mut edit = TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
                edit.cursor
                    .set_char_range(Some(CCursorRange::one(egui::text::CCursor::new(end))));
                edit.store(ui.ctx(), id);
            }
            let focus_left = ui.memory(|memory| {
                memory
                    .focused()
                    .is_some_and(|focused| focused != id && !is_row(id, focused, options.len()))
            });
            if keys.close || escape || focus_left || pressed_outside(ui, rect, outcome.rect) {
                state.open = false;
            }
            if escape {
                ui.memory_mut(|memory| memory.request_focus(id));
            }
        }
        // Up, Down and Escape are the list's while it is open, from the next
        // frame on too.
        ui.memory_mut(|memory| memory.set_focus_lock_filter(id, combo_keys(state.open)));
        store_list(ui.ctx(), id, state);
        let look = Look {
            focus: 0.0,
            ..Look::of(ui, &response, enabled, response.has_focus() || state.open)
        };
        ui.painter()
            .set(body, body_shape(theme, rect, Body::Inset, look));
        let hover = motion::hover_t(ui.ctx(), button.id, button.hovered());
        paint_combo_button(
            ui.painter(),
            square,
            theme,
            density,
            look,
            hover,
            motion::timed(
                ui.ctx(),
                id.with("sue-chevron"),
                state.open,
                motion::Pace::Fast,
            ),
        );
        let name = tr!("field-choices");
        button.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, &name));
        if !self.label.is_empty() {
            let (label, text) = (self.label, self.text.clone());
            response.widget_info(|| {
                let mut info = WidgetInfo::labeled(Role::ComboBox, enabled, label);
                info.current_text_value = Some(text.clone());
                info
            });
        }
        response
    }
}

/// The keys the field of a combo keeps from egui's focus moves: the
/// arrows, and Escape while its list is `open`.
pub(super) fn combo_keys(open: bool) -> EventFilter {
    EventFilter {
        horizontal_arrows: true,
        vertical_arrows: true,
        tab: false,
        escape: open,
    }
}

/// The first of `options` that starts with `typed`, ignoring case.
pub(super) fn first_match(options: &[&str], typed: &str) -> Option<usize> {
    let typed = typed.trim().to_lowercase();
    if typed.is_empty() {
        return None;
    }
    options
        .iter()
        .position(|option| option.to_lowercase().starts_with(&typed))
}

/// Paints the button at the end of a combo: a chevron, over a hover fill
/// inside the field's corner.
pub(super) fn paint_combo_button(
    painter: &Painter,
    square: Rect,
    theme: &Theme,
    density: Density,
    look: Look,
    hover: f32,
    flip: f32,
) {
    let inset = theme.space(Space::S1) + Theme::STRONG_STROKE;
    let inner = square.shrink(inset);
    if hover > 0.0 && look.enabled {
        painter.rect_filled(
            inner,
            super::super::nested_radius(theme.radius(Radius::Md), inset),
            theme.fill_hover().gamma_multiply(hover),
        );
    }
    let fill = body_fill(theme, Body::Inset, look);
    paint_chevron(
        painter,
        square.center(),
        density.icon() * 0.5,
        flip,
        quiet_ink(theme, look, fill),
    );
}
