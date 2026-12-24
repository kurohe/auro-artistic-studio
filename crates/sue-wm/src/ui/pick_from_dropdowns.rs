//! Dropdowns and picker boxes.

use super::*;

/// A field that shows one of a list of answers and opens the list when
/// clicked. Made by [`dropdown`].
#[must_use = "a dropdown is drawn by `show`"]
pub struct Dropdown<'a, S> {
    pub(super) salt: IdSalt,
    pub(super) chosen: &'a mut usize,
    pub(super) options: &'a [S],
    pub(super) label: &'a str,
    pub(super) enabled: bool,
    pub(super) width: Option<f32>,
}

/// A dropdown showing `options[*chosen]`. `salt` names it among the
/// controls of its `Ui`.
///
/// A click opens the list; the arrow keys, Home and End step it while it
/// holds focus and is closed, and Enter, Space or Alt and Down open it.
/// The wheel over it steps it too, once the pointer has rested on it for
/// [`WHEEL_SETTLE`] seconds, and the page under it does not scroll then.
/// Each step changes the choice at once, so what it drives previews it.
pub fn dropdown<'a, S: AsRef<str>>(
    salt: impl AsIdSalt,
    chosen: &'a mut usize,
    options: &'a [S],
) -> Dropdown<'a, S> {
    Dropdown {
        salt: IdSalt::new(salt),
        chosen,
        options,
        label: "",
        enabled: true,
        width: None,
    }
}

impl<'a, S: AsRef<str>> Dropdown<'a, S> {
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

    /// Makes it `width` wide. Without it, it is wide enough for its
    /// widest answer.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Shows it in the layout of `ui`. `changed()` on the response says
    /// the choice changed.
    pub fn show(self, ui: &mut Ui, theme: &Theme) -> Response {
        let density = Density::of(ui);
        let width = self.width.unwrap_or_else(|| {
            let options: Vec<&str> = self.options.iter().map(AsRef::as_ref).collect();
            let text = options
                .iter()
                .map(|option| {
                    line(
                        ui.painter(),
                        option,
                        theme.text_font(TextRole::Body),
                        f32::INFINITY,
                    )
                    .size()
                    .x
                })
                .fold(0.0, f32::max);
            (text + side_padding(theme, density) * 2.0 + density.control_height())
                .ceil()
                .min(ui.available_width().max(density.control_height() * 3.0))
        });
        // A width set by hand comes out negative in a narrow palette; egui panics on that.
        let rect = ui
            .allocate_space(vec2(width.max(0.0), density.control_height()))
            .1;
        self.show_at(ui, rect, theme)
    }

    /// Shows it at `rect`, where the caller lays things out by hand.
    pub fn show_at(self, ui: &mut Ui, rect: Rect, theme: &Theme) -> Response {
        let density = Density::of(ui);
        let id = control_id(ui, self.salt);
        let enabled = self.enabled && ui.is_enabled() && !self.options.is_empty();
        let options: Vec<&str> = self.options.iter().map(AsRef::as_ref).collect();
        let last = options.len().saturating_sub(1);
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let mut response = ui
            .interact(hit_rect(rect, density.min_hit()), id, sense)
            .with_new_rect(rect);
        let old = *self.chosen;
        let mut state = list_state(ui.ctx(), id);
        if !enabled {
            state.open = false;
        }
        if enabled && state.open {
            ui.memory_mut(|memory| {
                memory.set_focus_lock_filter(
                    id,
                    EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: true,
                        tab: false,
                    },
                );
            });
        }
        // The wheel, over it while it is closed.
        let ours = enabled && !state.open && wheel_is_ours(ui, id, rect, response.hovered());
        if ours {
            let steps = wheel_steps(ui, id, density.row() * POINTS_PER_STEP);
            if steps != 0 {
                *self.chosen = step_index(*self.chosen, steps, last);
            }
            ui.input_mut(|input| input.smooth_scroll_delta = Vec2::ZERO);
        }
        // A click of the pointer opens and closes it. Enter and Space
        // count as clicks in egui too, but they are the list's keys here.
        let pointer_click = enabled && response.clicked_by(egui::PointerButton::Primary);
        // The keys, while it holds focus and is closed.
        if enabled && !state.open && response.has_focus() && !pointer_click {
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
            let (open, steps, home, end) = ui.input_mut(|input| {
                let open = input.consume_key(Modifiers::ALT, Key::ArrowDown)
                    || input.consume_key(Modifiers::NONE, Key::Enter)
                    || input.consume_key(Modifiers::NONE, Key::Space);
                let mut press = |key| input.count_and_consume_key(Modifiers::NONE, key) as i64;
                let steps = press(Key::ArrowDown) + press(Key::ArrowRight)
                    - press(Key::ArrowUp)
                    - press(Key::ArrowLeft);
                (open, steps, press(Key::Home) > 0, press(Key::End) > 0)
            });
            if steps != 0 {
                *self.chosen = step_index(*self.chosen, steps, last);
            }
            if home {
                *self.chosen = 0;
            }
            if end {
                *self.chosen = last;
            }
            if open {
                state = ListState {
                    open: true,
                    highlight: (*self.chosen).min(last),
                    follow: true,
                };
            }
        } else if pointer_click {
            // A click opens it, and gives it focus so that the keys walk
            // the list (no ring shows for a click).
            ui.memory_mut(|memory| memory.request_focus(id));
            state = if state.open {
                ListState::default()
            } else {
                ListState {
                    open: true,
                    highlight: (*self.chosen).min(last),
                    follow: true,
                }
            };
        }
        let opacity = motion::fade(ui.ctx(), id.with("sue-list-fade"), state.open);
        if state.open {
            let keys = list_keys(ui, &mut state, &options, true, true);
            let outcome = show_list(
                ui,
                id,
                rect,
                &options,
                Some(*self.chosen),
                &mut state,
                theme,
                density,
                opacity,
            );
            let pick = outcome
                .picked
                .or_else(|| keys.pick.then_some(state.highlight));
            if let Some(index) = pick {
                *self.chosen = index.min(last);
                state.open = false;
                ui.memory_mut(|memory| memory.request_focus(id));
            }
            let focus_left = ui.memory(|memory| {
                memory
                    .focused()
                    .is_some_and(|focused| focused != id && !is_row(id, focused, options.len()))
            });
            if keys.close || focus_left || pressed_outside(ui, response.interact_rect, outcome.rect)
            {
                state.open = false;
            }
            if keys.escape {
                // Escape closes the list, and focus stays on the dropdown.
                ui.memory_mut(|memory| memory.request_focus(id));
            }
        }
        store_list(ui.ctx(), id, state);
        if *self.chosen != old {
            response.mark_changed();
        }
        let look = Look::of(ui, &response, enabled, state.open);
        let shown = options.get(*self.chosen).copied().unwrap_or_default();
        paint_dropdown(
            ui.painter(),
            rect,
            theme,
            density,
            shown,
            look,
            motion::timed(
                ui.ctx(),
                id.with("sue-chevron"),
                state.open,
                motion::Pace::Fast,
            ),
        );
        let (label, shown) = (self.label, shown.to_owned());
        let open = state.open;
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::ComboBox, enabled, label);
            info.current_text_value = Some(shown.clone());
            info.selected = Some(open);
            info
        });
        response
    }
}

/// A box that looks like a [`dropdown`] showing `text`, `width` wide, for
/// a choice whose list the caller draws itself (a font list with a search
/// field, in a [`popover`](super::super::popover) under the box). `label` is the
/// name assistive technology reads out and the tooltip shows; `open`
/// turns its chevron up while the caller's list shows. A click, or Enter
/// or Space while it holds focus, is the response's `clicked()`.
pub fn picker_box(
    ui: &mut Ui,
    salt: impl AsIdSalt,
    text: &str,
    label: &str,
    open: bool,
    width: f32,
    theme: &Theme,
) -> Response {
    let density = Density::of(ui);
    let id = control_id(ui, IdSalt::new(salt));
    let enabled = ui.is_enabled();
    let rect = ui
        .allocate_space(vec2(width.max(0.0), density.control_height()))
        .1;
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui
        .interact(hit_rect(rect, density.min_hit()), id, sense)
        .with_new_rect(rect);
    if enabled && response.clicked_by(egui::PointerButton::Primary) {
        // A click gives it focus, so the keys reach the caller's list and
        // focus comes back here when it closes (no ring shows for a click).
        ui.memory_mut(|memory| memory.request_focus(id));
    }
    let look = Look::of(ui, &response, enabled, open);
    let flip = motion::timed(ui.ctx(), id.with("sue-chevron"), open, motion::Pace::Fast);
    paint_dropdown(ui.painter(), rect, theme, density, text, look, flip);
    let (name, shown) = (label.to_owned(), text.to_owned());
    response.widget_info(|| {
        let mut info = WidgetInfo::labeled(Role::ComboBox, enabled, &name);
        info.current_text_value = Some(shown.clone());
        info.selected = Some(open);
        info
    });
    if label.is_empty() || open {
        response
    } else {
        response.on_hover_text(label)
    }
}

/// `true` when `focused` is one of the `count` rows of the list of `id`.
pub(super) fn is_row(id: Id, focused: Id, count: usize) -> bool {
    (0..count).any(|index| row_id(id, index) == focused)
}

/// `index` moved `steps` along a list whose last index is `last`,
/// stopping at its ends.
pub(super) fn step_index(index: usize, steps: i64, last: usize) -> usize {
    let moved = index.min(last) as i64 + steps;
    moved.clamp(0, last as i64) as usize
}

/// Paints a dropdown showing `text`, in `look`, its chevron turned
/// `flip` of the way up.
pub(super) fn paint_dropdown(
    painter: &Painter,
    rect: Rect,
    theme: &Theme,
    density: Density,
    text: &str,
    look: Look,
    flip: f32,
) {
    painter.add(body_shape(theme, rect, Body::Raised, look));
    let fill = body_fill(theme, Body::Raised, look);
    let padding = side_padding(theme, density);
    let square = trailing_square(rect);
    let room = (square.left() - rect.left() - padding).max(0.0);
    let galley = line(painter, text, theme.text_font(TextRole::Body), room);
    painter.galley(
        pos2(
            rect.left() + padding,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        field_ink(theme, look),
    );
    paint_chevron(
        painter,
        square.center(),
        density.icon() * 0.5,
        flip,
        quiet_ink(theme, look, fill),
    );
    focus::paint_focus_ring(painter, rect, field_radius(theme, rect), look.focus, theme);
}
