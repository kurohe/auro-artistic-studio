//! The list that dropdowns and combos open.

use super::*;

// ----- The open list ------------------------------------------------------------

/// The list of a dropdown or a combo, between frames.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ListState {
    /// It is open.
    pub(super) open: bool,
    /// The row the keyboard or the pointer is on.
    pub(super) highlight: usize,
    /// The highlight moved by keyboard this frame: the list scrolls to
    /// show it.
    pub(super) follow: bool,
}

pub(super) fn list_state(ctx: &egui::Context, id: Id) -> ListState {
    ctx.data(|data| data.get_temp(id.with("sue-list")))
        .unwrap_or_default()
}

pub(super) fn store_list(ctx: &egui::Context, id: Id, state: ListState) {
    ctx.data_mut(|data| data.insert_temp(id.with("sue-list"), state));
}

/// The id of row `index` of the list of `id`.
pub(super) fn row_id(id: Id, index: usize) -> Id {
    id.with(("sue-row", index))
}

/// How a list is laid out: its rows' height and the padding around them.
pub(super) struct ListMetrics {
    pub(super) row: f32,
    pub(super) padding: f32,
    pub(super) radius: f32,
}

impl ListMetrics {
    pub(super) fn new(theme: &Theme, density: Density) -> Self {
        Self {
            row: density.row(),
            padding: theme.space(Space::S2),
            radius: theme.radius(Radius::Xl),
        }
    }

    /// The radius of a row inside the list's corner.
    pub(super) fn row_radius(&self, theme: &Theme) -> f32 {
        super::super::nested_radius(self.radius, self.padding).min(theme.radius(Radius::Md))
    }
}

/// Where the list of the field `anchor` goes in `screen`: under it, or
/// over it when there is more room there, as wide as the field or its
/// widest row, and as tall as its rows, up to [`LIST_ROWS`] of them and
/// the room there is.
pub(super) fn list_rect(anchor: Rect, screen: Rect, width: f32, rows: usize, metrics: &ListMetrics) -> Rect {
    let margin = metrics.padding;
    let gap = metrics.padding;
    let full = rows.clamp(1, LIST_ROWS) as f32 * metrics.row + metrics.padding * 2.0;
    let below = screen.bottom() - anchor.bottom() - gap - margin;
    let above = anchor.top() - screen.top() - gap - margin;
    let width = width.max(anchor.width()).min(screen.width() - margin * 2.0);
    let left = anchor
        .left()
        .min(screen.right() - margin - width)
        .max(screen.left() + margin);
    let (top, height) = if full <= below || below >= above {
        (anchor.bottom() + gap, full.min(below.max(metrics.row)))
    } else {
        let height = full.min(above.max(metrics.row));
        (anchor.top() - gap - height, height)
    };
    Rect::from_min_size(pos2(left, top), vec2(width, height))
}

/// The width a list needs to show every one of `options` whole.
pub(super) fn list_width(painter: &Painter, options: &[&str], theme: &Theme, density: Density) -> f32 {
    let font = theme.text_font(TextRole::Body);
    let widest = options
        .iter()
        .map(|option| line(painter, option, font.clone(), f32::INFINITY).size().x)
        .fold(0.0, f32::max);
    widest + check_column(theme, density) + side_padding(theme, density) * 2.0
}

/// The width of the column the check mark of the chosen row sits in.
pub(super) fn check_column(theme: &Theme, density: Density) -> f32 {
    density.icon() + theme.space(Space::S2)
}

/// Paints the ground of an open list over `rect`: a floating surface
/// with its shadow.
pub(super) fn paint_list_ground(painter: &Painter, rect: Rect, theme: &Theme, metrics: &ListMetrics) {
    painter.add(
        theme
            .elevation(Elevation::Floating)
            .as_shape(rect, metrics.radius),
    );
    painter.rect(
        rect,
        metrics.radius,
        theme.surface(3),
        theme.hairline(),
        StrokeKind::Inside,
    );
}

/// Paints one row of a list: `text`, the check mark when it is the
/// `chosen` one, the hover fill when it is `lit`.
#[allow(clippy::too_many_arguments, reason = "one row and how it looks")]
pub(super) fn paint_row(
    painter: &Painter,
    rect: Rect,
    text: &str,
    chosen: bool,
    lit: bool,
    theme: &Theme,
    density: Density,
    metrics: &ListMetrics,
) {
    if lit {
        painter.rect_filled(rect, metrics.row_radius(theme), theme.fill_hover());
    }
    let padding = side_padding(theme, density);
    let column = check_column(theme, density);
    if chosen {
        let side = density.icon() * 0.8;
        let mark = Rect::from_center_size(
            pos2(rect.left() + padding + side / 2.0, rect.center().y),
            Vec2::splat(side),
        );
        let at = |x: f32, y: f32| mark.min + vec2(x, y) * side;
        painter.line(
            vec![at(0.18, 0.52), at(0.4, 0.74), at(0.82, 0.28)],
            Stroke::new(icons::weight(side * 1.4), theme.text),
        );
    }
    let left = rect.left() + padding + column;
    let galley = line(
        painter,
        text,
        theme.text_font(TextRole::Body),
        rect.right() - padding - left,
    );
    painter.galley(
        pos2(left, rect.center().y - galley.size().y / 2.0),
        galley,
        theme.text,
    );
}

/// What an open list did in one frame.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct ListOutcome {
    /// The row that was clicked.
    pub(super) picked: Option<usize>,
    /// Where the list lies.
    pub(super) rect: Option<Rect>,
}

/// Shows the open list of the field `anchor`, whose id is `id`, with
/// `options`, the `chosen` one checked, at `opacity`.
#[allow(clippy::too_many_arguments, reason = "a list and where it hangs")]
pub(super) fn show_list(
    ui: &Ui,
    id: Id,
    anchor: Rect,
    options: &[&str],
    chosen: Option<usize>,
    state: &mut ListState,
    theme: &Theme,
    density: Density,
    opacity: f32,
) -> ListOutcome {
    let ctx = ui.ctx();
    let metrics = ListMetrics::new(theme, density);
    let width = list_width(ui.painter(), options, theme, density);
    let place = list_rect(anchor, ctx.content_rect(), width, options.len(), &metrics);
    let lift = (1.0 - opacity) * metrics.padding;
    let place = place.translate(vec2(
        0.0,
        if place.top() > anchor.top() {
            -lift
        } else {
            lift
        },
    ));
    let mut outcome = ListOutcome {
        picked: None,
        rect: Some(place),
    };
    let follow = std::mem::take(&mut state.follow);
    Area::new(id.with("sue-list-area"))
        .order(Layer::Popover.order())
        .fixed_pos(place.min)
        .constrain(false)
        .show(ctx, |ui| {
            ui.multiply_opacity(opacity);
            ui.set_min_size(place.size());
            paint_list_ground(ui.painter(), place, theme, &metrics);
            let inner = place.shrink(metrics.padding);
            let mut rows = ui.new_child(UiBuilder::new().max_rect(inner));
            ScrollArea::vertical()
                .id_salt(id.with("sue-list-scroll"))
                .max_height(inner.height())
                .auto_shrink([false, false])
                .show(&mut rows, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    let moved = ui.input(|input| input.pointer.is_moving());
                    for (index, option) in options.iter().enumerate() {
                        let rect = ui.allocate_space(vec2(inner.width(), metrics.row)).1;
                        let row = ui.interact(rect, row_id(id, index), Sense::CLICK);
                        if row.hovered() && moved {
                            state.highlight = index;
                        }
                        if follow && index == state.highlight {
                            ui.scroll_to_rect(rect, None);
                        }
                        paint_row(
                            ui.painter(),
                            rect,
                            option,
                            chosen == Some(index),
                            state.highlight == index,
                            theme,
                            density,
                            &metrics,
                        );
                        row.widget_info(|| {
                            WidgetInfo::selected(
                                Role::ListBoxOption,
                                true,
                                chosen == Some(index),
                                *option,
                            )
                        });
                        if row.clicked() {
                            outcome.picked = Some(index);
                        }
                    }
                });
        });
    outcome
}

/// What the keys did to an open list this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ListKeys {
    /// Enter or Space picked the highlighted row.
    pub(super) pick: bool,
    /// Escape or Tab closed it.
    pub(super) close: bool,
    /// It was Escape.
    pub(super) escape: bool,
}

/// Answers the keys of an open list of `count` rows: Up and Down move the
/// highlight, Home and End to the ends, Page Up and Page Down by a page,
/// Enter picks, Escape and Tab close, and a letter goes to the next row
/// that starts with it (when `type_ahead`). `space_picks` lets Space pick
/// too, where it is not typed.
pub(super) fn list_keys(
    ui: &Ui,
    state: &mut ListState,
    options: &[&str],
    type_ahead: bool,
    space_picks: bool,
) -> ListKeys {
    let count = options.len();
    if count == 0 {
        return ListKeys {
            close: ui.input(|input| input.key_pressed(Key::Escape) || input.key_pressed(Key::Tab)),
            ..ListKeys::default()
        };
    }
    let last = count - 1;
    let page = LIST_ROWS.saturating_sub(1).max(1);
    let mut keys = ListKeys::default();
    let before = state.highlight;
    ui.input_mut(|input| {
        let mut press = |key| input.count_and_consume_key(Modifiers::NONE, key);
        let down = press(Key::ArrowDown) + page * press(Key::PageDown);
        let up = press(Key::ArrowUp) + page * press(Key::PageUp);
        let home = press(Key::Home) > 0;
        let end = press(Key::End) > 0;
        let enter = press(Key::Enter) > 0;
        let space = space_picks && press(Key::Space) > 0;
        let escape = press(Key::Escape) > 0;
        let mut at = state.highlight.min(last);
        at = (at + down).min(last).saturating_sub(up);
        if home {
            at = 0;
        }
        if end {
            at = last;
        }
        state.highlight = at;
        keys.pick = enter || space;
        keys.close = escape || input.key_pressed(Key::Tab);
        keys.escape = escape;
    });
    if type_ahead {
        let typed: Vec<char> = ui.input(|input| {
            input
                .events
                .iter()
                .filter_map(|event| match event {
                    Event::Text(text) => text.chars().next(),
                    _ => None,
                })
                .filter(|c| !c.is_whitespace() || !space_picks)
                .collect()
        });
        for letter in typed {
            let letter: String = letter.to_lowercase().collect();
            let start = state.highlight + 1;
            if let Some(found) = (0..count)
                .map(|step| (start + step) % count)
                .find(|index| options[*index].to_lowercase().starts_with(&letter))
            {
                state.highlight = found;
            }
        }
    }
    if state.highlight != before {
        state.follow = true;
    }
    keys
}

/// Closes the list of `id` when a press lands outside both the field
/// `anchor` and the list `list`. Returns `true` when it did.
pub(super) fn pressed_outside(ui: &Ui, anchor: Rect, list: Option<Rect>) -> bool {
    ui.input(|input| {
        input.pointer.any_pressed()
            && input.pointer.press_origin().is_some_and(|at| {
                !anchor.contains(at) && list.is_none_or(|list| !list.contains(at))
            })
    })
}

// ----- The dropdown -------------------------------------------------------------

/// Whole steps the wheel turned over the control `id` this frame, down
/// (toward the end of a list) counting up. A trackpad's points are added
/// up between frames, `notch` points a step.
pub(super) fn wheel_steps(ui: &Ui, id: Id, notch: f32) -> i64 {
    let turned: f32 = ui.input(|input| {
        input
            .events
            .iter()
            .filter_map(|event| match event {
                Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                    ..
                } if !(modifiers.ctrl || modifiers.command || modifiers.mac_cmd) => {
                    let along = if delta.y == 0.0 { delta.x } else { delta.y };
                    Some(match unit {
                        MouseWheelUnit::Point => along / notch.max(1.0),
                        MouseWheelUnit::Line | MouseWheelUnit::Page => along,
                    })
                }
                _ => None,
            })
            .sum()
    });
    let key = id.with("sue-wheel");
    let carried: f32 = ui.data(|data| data.get_temp(key)).unwrap_or(0.0);
    let total = carried + turned;
    let whole = total.trunc();
    ui.data_mut(|data| data.insert_temp(key, total - whole));
    // A wheel turned up moves the content down: a step back.
    -(whole as i64)
}

/// `true` once the pointer has rested on the control `id`, which lies at
/// `rect`, long enough for the wheel to be meant for it: [`WHEEL_SETTLE`]
/// seconds after it came, with the control standing still in between. A
/// control that the page scrolls under the pointer moves, so the wait
/// starts again and the page goes on scrolling.
pub(super) fn wheel_is_ours(ui: &Ui, id: Id, rect: Rect, hovered: bool) -> bool {
    let key = id.with("sue-hover-since");
    let now = ui.input(|input| input.time);
    if !hovered {
        ui.data_mut(|data| data.remove_temp::<Option<(f64, Rect)>>(key));
        return false;
    }
    let since = ui.data_mut(|data| {
        let held = data.get_temp_mut_or(key, None::<(f64, Rect)>);
        match held {
            Some((since, at)) if *at == rect => *since,
            _ => {
                *held = Some((now, rect));
                now
            }
        }
    });
    if now - since < WHEEL_SETTLE {
        // Still settling: ask to be looked at again when it has.
        ui.ctx()
            .request_repaint_after_secs((WHEEL_SETTLE - (now - since)) as f32);
        return false;
    }
    true
}
