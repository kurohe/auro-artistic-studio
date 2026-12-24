//! A dialog embedded or in a window of its own.

use super::*;

impl<'a> Dialog<'a> {
    /// The dialog inside the window: a scrim and a panel in its middle.
    /// Its header moves it, a resizable one is sized from its bottom
    /// right corner, and it opens where it was last put ([`places`]).
    pub(super) fn show_embedded<R>(self, ctx: &Context, body: impl FnOnce(&mut Ui) -> R) -> DialogResponse<R> {
        let theme = self.theme;
        let screen = ctx.content_rect();
        let (appeared, shown) = entered(ctx, self.id, Pace::Slow);
        let rise = (1.0 - shown) * theme.space(Space::S4);
        // Once it has come in it keeps its top where it stood: a body that
        // grows or shrinks (a list, a row shown or hidden) moves only its
        // bottom, never the controls under the pointer. Only when it would
        // run past the screen's bottom does it rise.
        let kept = self.id.with("sue-dialog-kept");
        // Where someone put it and the size they made it (its width and
        // its body's height), while it is open; it opens where it was
        // last left.
        let moved_key = self.id.with("sue-dialog-moved");
        let sized_key = self.id.with("sue-dialog-sized");
        if appeared {
            let remembered = places::remembered(ctx, self.id);
            ctx.data_mut(|data| {
                data.remove::<Rect>(kept);
                data.remove::<Pos2>(moved_key);
                data.remove::<egui::Vec2>(sized_key);
                if let Some(place) = remembered {
                    data.insert_temp(moved_key, place.at);
                    if let Some(size) = place.size.filter(|_| self.resizable) {
                        data.insert_temp(sized_key, size);
                    }
                }
            });
        }
        let placed: Option<Rect> = ctx.data(|data| data.get_temp(kept));
        let moved: Option<Pos2> = ctx.data(|data| data.get_temp(moved_key));
        let margin = theme.space(Space::S6);
        let density = touch_or(ctx, Density::Regular);
        let chrome = self.chrome(density, true);
        let room = (screen.height() - margin * 2.0 - chrome).max(0.0);
        let largest = vec2((screen.width() - margin * 2.0).max(margin), room);
        let sized: Option<egui::Vec2> = ctx
            .data(|data| data.get_temp::<egui::Vec2>(sized_key))
            .map(|size| size.min(largest));
        let area = Area::new(self.id)
            .kind(UiKind::Modal)
            .order(Layer::Dialog.order());
        let area = match (moved, placed) {
            (Some(at), _) => {
                let size = placed.map_or(vec2(self.width, chrome), |rect| rect.size());
                area.fixed_pos(keep_in(at, size, screen, chrome.min(size.y)))
            }
            (None, Some(last)) if shown >= 1.0 => {
                let room = theme.space(Space::S6);
                let top = last
                    .top()
                    .min(screen.bottom() - room - last.height())
                    .max(screen.top() + room);
                area.fixed_pos(pos2(last.left(), top))
            }
            _ => area.anchor(Align2::CENTER_CENTER, vec2(0.0, rise)),
        };
        let area = area
            .sense(Sense::hover())
            .interactable(true)
            .fade_in(false)
            .accessible_name(self.title);
        let top = if self.modal {
            ctx.memory_mut(|memory| {
                memory.set_modal_layer(area.layer());
                memory.top_modal_layer() == Some(area.layer())
            }) || appeared
        } else {
            true
        };
        let popup_open = egui::Popup::is_any_open(ctx);
        let width = sized
            .map_or(self.width, |size| size.x)
            .min(screen.width() - margin * 2.0)
            .max(margin);
        let frame = Frame::new()
            .fill(self.fill())
            .stroke(theme.hairline())
            .corner_radius(theme.corner(Radius::Xl))
            .shadow(theme.elevation(Elevation::Modal));
        let shown_area = area.show(ctx, |ui| {
            let mut scrim_clicked = false;
            if self.modal {
                let mut scrim = ui.new_child(
                    UiBuilder::new()
                        .sense(Sense::CLICK | Sense::DRAG)
                        .max_rect(screen),
                );
                scrim.set_min_size(screen.size());
                ui.painter()
                    .rect_filled(screen, 0.0, theme.scrim().gamma_multiply(shown));
                scrim_clicked = scrim.response().clicked();
            }
            // The panel takes the clicks on it, so they do not reach the
            // scrim.
            let panel =
                ui.scope_builder(UiBuilder::new().sense(Sense::CLICK | Sense::DRAG), |ui| {
                    ui.set_opacity(shown);
                    frame
                        .show(ui, |ui| {
                            // The outline is part of the width asked for.
                            ui.set_width(width - frame.stroke.width * 2.0);
                            match sized {
                                Some(size) => self.parts(ui, true, size.y, true, body),
                                None => {
                                    let height =
                                        self.height.map_or(room, |height| height.min(room));
                                    self.parts(ui, true, height, self.height.is_some(), body)
                                }
                            }
                        })
                        .inner
                });
            let mut parts = panel.inner;
            let rect = panel.response.rect;
            // A resizable one is sized from its bottom right corner.
            let resize = if self.resizable {
                resize_corner(ui, self.id, rect, theme)
            } else {
                egui::Vec2::ZERO
            };
            if scrim_clicked && self.scrim_cancels && parts.answer.is_none() {
                parts.answer = Some(Answer::Cancel);
            }
            self.keys(ui.ctx(), top && !popup_open, &mut parts.answer);
            if appeared {
                self.first_focus(ui);
            }
            (parts, rect, resize)
        });
        let (parts, rect, resize) = shown_area.inner;
        // Not the frame it appears in: egui learns its size then, and it
        // may not stand in its place yet.
        if shown >= 1.0 && !appeared {
            ctx.data_mut(|data| data.insert_temp(kept, rect));
        }
        if parts.dragged != egui::Vec2::ZERO || resize != egui::Vec2::ZERO {
            let at = keep_in(rect.min + parts.dragged, rect.size(), screen, chrome);
            // The least it can be shrunk to: 1% of the screen each way.
            let min = vec2((screen.width() * 0.01).max(1.0), (screen.height() * 0.01).max(1.0));
            let size = (resize != egui::Vec2::ZERO)
                .then(|| {
                    (vec2(rect.width(), parts.body_shown) + resize)
                        .max(min)
                        .min(largest)
                })
                .or(sized);
            ctx.data_mut(|data| {
                data.insert_temp(moved_key, at);
                if let Some(size) = size {
                    data.insert_temp(sized_key, size);
                }
            });
            places::remember(ctx, self.id, places::Place { at, size });
            ctx.request_repaint();
        }
        DialogResponse {
            inner: parts.inner,
            answer: parts.answer,
            rect,
            buttons: parts.buttons,
        }
    }

    /// The dialog as a window of its own, with Sue's title bar where Sue
    /// draws the frames. It opens centered on the window that showed it,
    /// or where it was last put; its title bar moves it, and one that is
    /// resizable can be made any size from its edges. Its place and the
    /// size it was made are remembered ([`places`]).
    pub(super) fn show_window<R>(self, ctx: &Context, body: impl FnOnce(&mut Ui) -> R) -> DialogResponse<R> {
        let theme = self.theme;
        let viewport = self.viewport();
        if self.modal {
            self.block_parent(ctx, viewport);
        }
        let own_frame = crate::widgets::own_frames(ctx);
        let bar = if own_frame {
            crate::widgets::TITLE_BAR
        } else {
            0.0
        };
        let density = touch_or(ctx, Density::Regular);
        let chrome = bar + self.chrome(density, false);
        // What is known of the window while it is open: where it was put,
        // how tall its body turned out, the size last asked of it and
        // whether someone resized it.
        let memory = self.id.with("sue-dialog-window");
        // Shown in the last pass; one not shown since opens afresh.
        let pass = ctx.cumulative_pass_nr();
        let known: Option<Placed> = ctx
            .data(|data| data.get_temp::<Placed>(memory))
            .filter(|known| known.pass + 1 >= pass);
        let kept = places::remembered(ctx, self.id);
        // Never taller than the screen it opens on: the body scrolls past
        // that.
        let monitor = ctx.input(|input| input.viewport().monitor_size);
        let tallest = monitor.map_or(f32::INFINITY, |screen| {
            (screen.y * 0.85 - chrome).max(theme.space(Space::S9) * 2.0)
        });
        let parent = ctx
            .input(|input| input.viewport().outer_rect)
            .unwrap_or_else(|| ctx.content_rect());
        let fitted = |body_height: f32| vec2(self.width, chrome + body_height.min(tallest));
        let user_size = kept.and_then(|kept| kept.size).filter(|_| self.resizable);
        let mut builder = ViewportBuilder::default()
            .with_title(self.title)
            .with_resizable(self.resizable)
            .with_decorations(!own_frame);
        let mut placed = known.unwrap_or_else(|| {
            // Opening: where it was last put (kept on the screens around
            // the window that shows it), else centered on that window.
            let size = user_size
                .unwrap_or_else(|| fitted(self.height.unwrap_or(theme.space(Space::S9) * 3.0)));
            let at = kept.map_or_else(
                || parent.center() - size / 2.0,
                |kept| on_screen(kept.at, size, parent, monitor),
            );
            Placed {
                at,
                body_height: self.height.unwrap_or(theme.space(Space::S9) * 3.0),
                asked: size,
                asked_at: 0,
                user_sized: user_size.is_some(),
                frames: 0,
                centered: kept.is_some() || self.height.is_some(),
                pass,
            }
        });
        // Only what Sue means to change is asked of the window: a window
        // told its place every frame could not be moved by anyone else.
        if placed.frames == 0 {
            builder = builder
                .with_position(placed.at)
                .with_inner_size(placed.asked);
        } else if !placed.user_sized {
            // As tall as what it holds, until someone sizes it.
            let size = fitted(self.height.unwrap_or(placed.body_height));
            if (size - placed.asked).length() >= 1.0 {
                placed.asked = size;
                placed.asked_at = placed.frames;
            }
            builder = builder.with_inner_size(placed.asked);
            if !placed.centered {
                // The first frames do not know how tall the body is (the
                // first measures it in a room it does not have yet): put
                // it again around the parent's middle at the size it
                // turned out to have, until that size holds for a frame.
                placed.at = parent.center() - placed.asked / 2.0;
                builder = builder.with_position(placed.at);
                let steady = known.is_some_and(|known| {
                    (known.asked - placed.asked).length() < 1.0 && known.frames > 1
                });
                placed.centered = steady || placed.frames > 8;
            }
        }
        if self.resizable {
            // The least it can be shrunk to: 1% of the screen each way.
            let least = monitor.map_or(vec2(19.0, 11.0), |screen| screen * 0.01);
            builder = builder.with_min_inner_size(vec2(least.x.max(1.0), least.y.max(1.0)));
        }
        let appeared = known.is_none();
        let mut body = Some(body);
        let mut out = None;
        ctx.show_viewport_immediate(viewport, builder, |ui, _| {
            let Some(body) = body.take() else {
                return;
            };
            let rect = ui.max_rect();
            ui.painter().rect_filled(rect, 0.0, self.fill());
            let mut closed = false;
            if own_frame {
                let top = Rect::from_min_size(rect.min, vec2(rect.width(), bar));
                closed = crate::widgets::title_bar(ui, top, self.title, false, theme);
                ui.add_space(bar);
            }
            let height = if placed.user_sized {
                (rect.height() - chrome).max(0.0)
            } else {
                self.height.unwrap_or(placed.body_height).min(tallest)
            };
            let fixed = placed.user_sized || self.height.is_some();
            let popup_open = egui::Popup::is_any_open(ui.ctx());
            let mut parts = self.parts(ui, false, height, fixed, body);
            let mut resized = false;
            if own_frame && self.resizable {
                resized = crate::widgets::resize_edges(ui, rect);
            }
            closed |= ui.input(|input| input.viewport().close_requested());
            if closed && parts.answer.is_none() {
                parts.answer = Some(Answer::Cancel);
            }
            self.keys(ui.ctx(), !popup_open, &mut parts.answer);
            if appeared {
                self.first_focus(ui);
            }
            let actual = ui.input(|input| {
                let info = input.viewport();
                info.outer_rect.zip(info.inner_rect)
            });
            out = Some((parts, rect, resized, actual));
        });
        let (parts, rect, resized, actual) =
            out.expect("the window's contents are drawn in the call");
        placed.body_height = parts.body_height;
        placed.frames += 1;
        placed.pass = pass;
        if let Some((outer, inner)) = actual {
            // Resized by its edges, or (with the system's frame) found at
            // another size than asked well after asking: someone sized it.
            let settled = placed.frames.saturating_sub(placed.asked_at) > 3;
            let other = (inner.size() - placed.asked).length() >= 2.0;
            if self.resizable && (resized || (settled && other && !own_frame)) {
                placed.user_sized = true;
            }
            placed.at = outer.min;
            places::remember(
                ctx,
                self.id,
                places::Place {
                    at: outer.min,
                    size: placed.user_sized.then_some(inner.size()),
                },
            );
        }
        if parts.answer.is_some() {
            // Answered: the next time it opens, it opens where it was
            // left.
            ctx.data_mut(|data| data.remove::<Placed>(memory));
        } else {
            if known.is_some_and(|known| known.body_height != placed.body_height) {
                // Its body grew or shrank: the window follows.
                ctx.request_repaint();
            }
            ctx.data_mut(|data| data.insert_temp(memory, placed));
        }
        DialogResponse {
            inner: parts.inner,
            answer: parts.answer,
            rect,
            buttons: parts.buttons,
        }
    }

    /// Dims the window a dialog of its own window belongs to and takes
    /// its input; a click on it brings the dialog to the front.
    pub(super) fn block_parent(&self, ctx: &Context, viewport: ViewportId) {
        let screen = ctx.content_rect();
        let area = Area::new(self.id.with("sue-dialog-parent"))
            .kind(UiKind::Modal)
            .order(Layer::Dialog.order())
            .fixed_pos(screen.min)
            .constrain(false)
            .sense(Sense::hover())
            .fade_in(false);
        ctx.memory_mut(|memory| memory.set_modal_layer(area.layer()));
        area.show(ctx, |ui| {
            let response = ui.allocate_rect(screen, Sense::CLICK | Sense::DRAG);
            ui.painter().rect_filled(screen, 0.0, self.theme.scrim());
            if response.clicked() || response.drag_started() {
                ctx.send_viewport_cmd_to(viewport, ViewportCommand::Focus);
            }
        });
    }

    /// The header (when asked for), the body and the footer, top down in
    /// `ui`. The body gets up to `height` points, or exactly that when
    /// `fixed`.
    pub(super) fn parts<R>(
        &self,
        ui: &mut Ui,
        header: bool,
        height: f32,
        fixed: bool,
        body: impl FnOnce(&mut Ui) -> R,
    ) -> Parts<R> {
        let theme = self.theme;
        let regular = touch_or(ui.ctx(), Density::Regular);
        regular.scope(ui, |ui| {
            let density = Density::of(ui);
            let margin = theme.dialog_margin();
            let width = ui.available_width();
            let mut answer = None;
            let mut dragged = egui::Vec2::ZERO;
            ui.spacing_mut().item_spacing = vec2(theme.space(Space::S4), 0.0);
            if header {
                let pad = theme.space(Space::S4);
                let (_, whole) = ui.allocate_space(vec2(width, pad + density.icon_button() + pad));
                let row = whole.shrink2(vec2(0.0, pad));
                let close = Rect::from_min_size(
                    pos2(row.right() - pad - row.height(), row.top()),
                    vec2(row.height(), row.height()),
                );
                let room = if self.close_button {
                    close.left() - pad
                } else {
                    row.right() - margin
                } - (row.left() + margin);
                // The header is its title bar: dragging it moves the
                // dialog. The close button, drawn after, keeps its clicks.
                let grip = ui.interact(
                    Rect::from_min_max(
                        whole.min,
                        pos2(row.left() + margin + room.max(0.0), whole.bottom()),
                    ),
                    self.id.with("sue-dialog-grip"),
                    Sense::DRAG,
                );
                if grip.dragged() {
                    dragged = grip.drag_delta();
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                }
                let title = one_line(ui, self.title, TextRole::Title, theme.text, room, theme);
                ui.painter().galley(
                    pos2(row.left() + margin, row.center().y - title.size().y / 2.0),
                    title,
                    theme.text,
                );
                if self.close_button
                    && close_button(ui, self.close_id(), close, &tr!("dialog-close"), theme)
                        .clicked()
                {
                    answer = Some(Answer::Cancel);
                }
            } else {
                ui.add_space(margin);
            }
            let mut body_height = 0.0;
            let mut body_shown = 0.0;
            let inner = Frame::new()
                .inner_margin(Margin::symmetric(margin.round().clamp(0.0, 127.0) as i8, 0))
                .show(ui, |ui| {
                    let mut scroll = ScrollArea::vertical()
                        .id_salt(self.id.with("sue-dialog-body"))
                        .max_height(height.max(0.0));
                    scroll = if fixed {
                        scroll
                            .auto_shrink([false, false])
                            .min_scrolled_height(height.max(0.0))
                    } else {
                        scroll.auto_shrink([false, true])
                    };
                    // A body taller than its room says so: its scrollbar
                    // always shows (egui's own floats in on hover only),
                    // and it is shaded where it is cut. People did not
                    // notice that a dialog went on below.
                    let scroll_style = ui.spacing().scroll;
                    ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
                    let shown = scroll.show(ui, |ui| {
                        ui.spacing_mut().scroll = scroll_style;
                        ui.spacing_mut().item_spacing =
                            vec2(theme.space(Space::S4), theme.form_row_gap());
                        body(ui)
                    });
                    ui.spacing_mut().scroll = scroll_style;
                    body_height = shown.content_size.y;
                    let seen = shown.inner_rect;
                    body_shown = seen.height();
                    let hidden_above = shown.state.clamped_offset().y;
                    let hidden_below = shown.content_size.y - seen.height() - hidden_above;
                    let fade = theme.space(Space::S7).min(seen.height() / 3.0);
                    if hidden_above > 1.0 {
                        cut_fade(ui, seen, fade, true, theme.scrim());
                    }
                    if hidden_below > 1.0 {
                        cut_fade(ui, seen, fade, false, theme.scrim());
                    }
                    shown.inner
                })
                .inner;
            let mut buttons = Vec::new();
            if self.has_footer() {
                ui.add_space(theme.space(Space::S6));
                let footer = Frame::new()
                    .inner_margin(Margin::symmetric(margin.round().clamp(0.0, 127.0) as i8, 0))
                    .show(ui, |ui| self.footer(ui, density))
                    .inner;
                answer = answer.or(footer.0);
                buttons = footer.1;
            }
            ui.add_space(margin);
            Parts {
                inner,
                answer,
                buttons,
                body_height,
                dragged,
                body_shown,
            }
        })
    }

    /// The footer's buttons, in their one order. Returns the button
    /// pressed and where each was drawn.
    pub(super) fn footer(&self, ui: &mut Ui, density: Density) -> (Option<Answer>, Vec<(Answer, Rect)>) {
        let theme = self.theme;
        let height = density.control_height();
        let gap = theme.space(Space::S4);
        let font = theme.text_font(TextRole::Body);
        let labels: Vec<(Answer, &str, f32)> = Answer::ORDER
            .into_iter()
            .filter_map(|answer| {
                let label = self.label(answer)?;
                let text = ui
                    .painter()
                    .layout_no_wrap(label.to_owned(), font.clone(), theme.text);
                let width = (text.size().x + theme.space(Space::S6) * 2.0)
                    .max(theme.space(Space::S9) * 2.0);
                Some((answer, label, width))
            })
            .collect();
        let room = ui.available_width();
        let needed: f32 = labels.iter().map(|(_, _, width)| *width).sum::<f32>()
            + gap * labels.len().saturating_sub(1) as f32;
        let mut places = Vec::with_capacity(labels.len());
        if needed <= room {
            // One row: the extra action at the leading edge, the others
            // together at the trailing one.
            let (_, row) = ui.allocate_space(vec2(room, height));
            let mut right = row.right();
            for (answer, _, width) in labels.iter().rev() {
                if *answer == Answer::Extra {
                    places.push(Rect::from_min_size(row.min, vec2(*width, height)));
                } else {
                    places.push(Rect::from_min_size(
                        pos2(right - width, row.top()),
                        vec2(*width, height),
                    ));
                    right -= width + gap;
                }
            }
            places.reverse();
        } else {
            // Too narrow for a row: one under the other, the accepting
            // button first and the extra action last.
            let count = labels.len() as f32;
            let (_, column) = ui.allocate_space(vec2(room, height * count + gap * (count - 1.0)));
            let mut top = column.top();
            let mut rows = vec![Rect::NOTHING; labels.len()];
            let extra_last = labels
                .iter()
                .enumerate()
                .filter(|(_, (answer, ..))| *answer != Answer::Extra)
                .chain(
                    labels
                        .iter()
                        .enumerate()
                        .filter(|(_, (answer, ..))| *answer == Answer::Extra),
                );
            for (index, _) in extra_last {
                rows[index] = Rect::from_min_size(pos2(column.left(), top), vec2(room, height));
                top += height + gap;
            }
            places = rows;
        }
        let mut pressed = None;
        let mut drawn = Vec::with_capacity(labels.len());
        for ((answer, label, _), place) in labels.iter().zip(places) {
            let (kind, enabled) = match answer {
                Answer::Accept if self.danger => (Kind::Danger, self.accept_enabled),
                Answer::Accept => (Kind::Primary, self.accept_enabled),
                _ => (Kind::Secondary, true),
            };
            let button = action_button(
                ui,
                self.button_id(*answer),
                place,
                label,
                kind,
                enabled,
                theme,
            );
            if button.clicked() && enabled {
                pressed = Some(*answer);
            }
            drawn.push((*answer, place));
        }
        (pressed, drawn)
    }

    /// Escape and Enter, when `listening` and nothing answered yet.
    pub(super) fn keys(&self, ctx: &Context, listening: bool, answer: &mut Option<Answer>) {
        if answer.is_some() || !listening {
            return;
        }
        let pressed = |key: Key| ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key));
        if pressed(Key::Escape) {
            *answer = Some(Answer::Cancel);
            return;
        }
        // A control that holds focus takes Enter itself; a one-line text
        // field has given focus up by now.
        let accepts = self.enter_accepts
            && !self.danger
            && self.accept.is_some()
            && self.accept_enabled
            && ctx.memory(|memory| memory.focused()).is_none();
        if accepts && pressed(Key::Enter) {
            *answer = Some(Answer::Accept);
        }
    }

    /// Gives keyboard focus to the dialog on the frame it appears, unless
    /// its body took it: to the button that accepts, or to Cancel when
    /// accepting destroys something.
    pub(super) fn first_focus(&self, ui: &Ui) {
        let ctx = ui.ctx();
        let layer = ui.layer_id();
        let inside = ctx
            .memory(|memory| memory.focused())
            .and_then(|id| ctx.read_response(id))
            .is_some_and(|response| response.layer_id == layer);
        if inside {
            return;
        }
        let accept = (self.accept.is_some() && self.accept_enabled).then_some(Answer::Accept);
        let cancel = self.cancel.is_some().then_some(Answer::Cancel);
        let first = if self.danger {
            cancel.or(accept)
        } else {
            accept.or(cancel)
        };
        let id = match first {
            Some(answer) => self.button_id(answer),
            None if self.close_button => self.close_id(),
            None => return,
        };
        ctx.memory_mut(|memory| memory.request_focus(id));
    }
}
