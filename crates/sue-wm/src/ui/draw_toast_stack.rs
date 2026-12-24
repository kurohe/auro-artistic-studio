//! Drawing the stack of notices.

use super::*;

impl Toasts {
    /// Draws the stack at the bottom of `within`, the part of the window
    /// notices may cover (leave the status bar and a tab bar out of it),
    /// and says what happened to which notice.
    #[expect(
        clippy::too_many_lines,
        reason = "one frame of the stack, from the clock to the drawing"
    )]
    pub fn show(&mut self, ctx: &Context, within: Rect, theme: &Theme) -> Vec<ToastEvent> {
        let mut events = Vec::new();
        if self.entries.is_empty() {
            self.rest();
            return events;
        }
        let now = ctx.input(|input| input.time);
        let passed = self.last.map_or(0.0, |last| (now - last).max(0.0));
        self.last = Some(now);
        let density = if crate::widgets::is_touch(ctx) {
            Density::Touch
        } else {
            Density::Regular
        };
        let seconds = Motion::of(ctx).seconds(Pace::Base);
        let along = |since: f64| {
            if seconds <= 0.0 {
                1.0
            } else {
                motion::ease(((now - since) as f32 / seconds).clamp(0.0, 1.0))
            }
        };
        // A modal dialog (as the last frame left it): the stack waits
        // under its scrim, with its clock stopped.
        let modal = ctx.memory(|memory| memory.top_modal_layer()).is_some();

        // Sizes.
        let margin = theme.space(Space::S6);
        let gap = theme.space(Space::S4);
        let pad = vec2(theme.space(Space::S5), theme.space(Space::S3));
        let tight = theme.space(Space::S2);
        let control = density.min_hit();
        let icon = density.icon();
        let width = MAX_WIDTH
            .min(within.width() - margin * 2.0)
            .max(control * 4.0);
        let font = theme.text_font(TextRole::Body);
        let room_for = if within.width() < NARROW {
            MAX_SHOWN_NARROW
        } else {
            MAX_SHOWN
        };

        // The clock: it stands still while the pointer is over the stack.
        let pointer = ctx.pointer_hover_pos();
        let pressed = ctx.input(|input| input.pointer.any_down());
        let hovered = !modal
            && pointer.is_some_and(|at| {
                self.entries
                    .iter()
                    .filter_map(|entry| entry.rects.map(|rects| rects.toast))
                    .chain(self.fold)
                    .any(|rect| rect.expand(gap).contains(at))
            });
        let paused = modal || hovered;
        let mut fresh = false;
        for entry in &mut self.entries {
            if entry.leaving.is_some() {
                continue;
            }
            if entry.dismissed {
                entry.leaving = Some(now);
                continue;
            }
            if entry.born.is_none() {
                fresh = true;
            } else if !paused {
                entry.age += passed;
            }
            let over = entry
                .toast
                .seconds
                .is_some_and(|stay| entry.age >= f64::from(stay));
            if over && !paused && entry.born.is_some() {
                entry.leaving = Some(now);
                events.push(ToastEvent::Expired(entry.id));
            }
            entry.born.get_or_insert(now);
        }
        // More than a stack holds: the oldest make room.
        let staying = self
            .entries
            .iter()
            .filter(|entry| entry.leaving.is_none())
            .count();
        for entry in self
            .entries
            .iter_mut()
            .filter(|entry| entry.leaving.is_none())
            .take(staying.saturating_sub(MAX_HELD))
        {
            entry.leaving = Some(now);
            events.push(ToastEvent::Expired(entry.id));
        }
        // What has faded out is gone, and so is what left while it was
        // folded or before it was ever drawn.
        self.entries.retain(|entry| {
            entry
                .leaving
                .is_none_or(|since| entry.rects.is_some() && along(since) < 1.0)
        });
        if self.entries.is_empty() {
            self.rest();
            return events;
        }

        // Which show: the newest of those staying, and those fading out;
        // the older ones fold behind them.
        let staying: Vec<usize> = (0..self.entries.len())
            .filter(|&index| self.entries[index].leaving.is_none())
            .collect();
        if staying.len() <= room_for {
            self.unfolded = false;
        }
        let limit = if self.unfolded { MAX_HELD } else { room_for };
        let folded = &staying[..staying.len().saturating_sub(limit)];
        for &index in folded {
            let entry = &mut self.entries[index];
            entry.rects = None;
            entry.shown = None;
        }
        self.folded = folded.len();
        let visible: Vec<usize> = (0..self.entries.len())
            .filter(|index| !folded.contains(index))
            .collect();
        for &index in &visible {
            self.entries[index].shown.get_or_insert(now);
        }

        // Measure, then place from the bottom up: the newest is lowest.
        let laid: Vec<Laid> = ctx.fonts_mut(|fonts| {
            visible
                .iter()
                .map(|&index| {
                    let entry = &self.entries[index];
                    let action =
                        entry.toast.action.as_ref().map(|label| {
                            fonts.layout_no_wrap(label.clone(), font.clone(), theme.text)
                        });
                    let taken = pad.x
                        + icon
                        + gap
                        + action
                            .as_ref()
                            .map_or(0.0, |label| gap + label.size().x + pad.x * 2.0)
                        + tight
                        + control
                        + tight;
                    let text = fonts.layout(
                        entry.toast.text.clone(),
                        font.clone(),
                        theme.text,
                        (width - taken).max(control),
                    );
                    let entered = entry.shown.map_or(0.0, along);
                    let left = entry.leaving.map_or(0.0, along);
                    // A bar for work going on, under the words.
                    let bar = entry
                        .toast
                        .progress
                        .map_or(0.0, |_| tight + ProgressBar::thickness(theme, density));
                    Laid {
                        index,
                        height: text.size().y.max(control) + bar + pad.y * 2.0,
                        text,
                        action,
                        presence: entered * (1.0 - left),
                        entered,
                    }
                })
                .collect()
        });
        let left = (within.center().x - width / 2.0).round();
        let mut bottom = within.bottom() - margin;
        let mut places = vec![Rect::NOTHING; laid.len()];
        for (index, toast) in laid.iter().enumerate().rev() {
            // It rises into its place, and its slot opens and closes with
            // it, so the notices above move over smoothly.
            let rise = (1.0 - toast.entered) * pad.x;
            places[index] = Rect::from_min_size(
                pos2(left, (bottom - toast.height + rise).round()),
                vec2(width, toast.height),
            );
            bottom -= (toast.height + gap) * toast.presence;
        }
        let top_card = places
            .iter()
            .zip(&laid)
            .find(|(_, toast)| self.entries[toast.index].leaving.is_none())
            .map(|(place, _)| *place);

        // The folded ones: the edges of cards behind the oldest shown,
        // and over them a button that says how many; once unfolded, the
        // same button folds them again.
        let step = theme.space(Space::S3);
        let edges: Vec<Rect> = top_card.map_or_else(Vec::new, |card| {
            (1..=self.folded.min(EDGES))
                .map(|level| {
                    let level = level as f32;
                    Rect::from_min_max(
                        pos2(card.left() + pad.x * level, card.top() - step * level),
                        pos2(card.right() - pad.x * level, card.bottom() - step * level),
                    )
                })
                .collect()
        });
        let fold_label = if self.folded > 0 {
            Some((tr!("toast-more", count = self.folded), Icon::ChevronUp))
        } else if self.unfolded {
            Some((tr!("toast-fewer"), Icon::ChevronDown))
        } else {
            None
        };
        let fold_size = (density.min_hit() * 0.8).round();
        let fold = top_card.zip(fold_label).map(|(card, (label, glyph))| {
            let galley = ctx.fonts_mut(|fonts| {
                fonts.layout_no_wrap(
                    label.clone(),
                    theme.text_font(TextRole::Caption),
                    Color32::PLACEHOLDER,
                )
            });
            let above = edges.last().map_or(card.top(), |edge| edge.top());
            let size = vec2(
                galley.size().x + icon + tight + pad.x * 2.0,
                fold_size.max(galley.size().y + tight * 2.0),
            );
            let rect =
                Rect::from_min_size(pos2(card.right() - size.x, above - tight - size.y), size);
            (rect, label, galley, glyph)
        });
        self.fold = fold.as_ref().map(|(rect, ..)| *rect);
        let all = places
            .iter()
            .chain(&edges)
            .chain(fold.as_ref().map(|(rect, ..)| rect))
            .fold(Rect::NOTHING, |all, place| all.union(*place));
        self.area = Some(Rect::from_min_max(
            pos2(within.left(), all.top().min(within.bottom())),
            within.max,
        ));

        // Under a modal dialog the stack draws on the layer below the
        // dialogs' (its scrim dims it and it takes no clicks); else on
        // the notices' own, over what opened before it.
        let order = if modal {
            Layer::FloatingPalette.order()
        } else {
            Layer::Toast.order()
        };
        // The cards take no clicks: what lies under them (a canvas, a
        // timeline) still gets every press, and only their buttons, each
        // on a layer of its own just over the cards, can be pressed.
        let area = Area::new(self.id)
            .order(order)
            .fixed_pos(all.min)
            .constrain(false)
            .fade_in(false)
            .interactable(false)
            .role(egui::accesskit::Role::Alert)
            .accessible_name(tr!("notices"));
        self.layer = Some(area.layer());
        if fresh {
            ctx.move_to_top(area.layer());
        }
        let dismiss = tr!("toast-dismiss");
        let radius = theme.radius(Radius::Lg);
        let surface = theme.surface(3);
        let stack = self.id;
        let mut toggle = false;
        area.show(ctx, |ui| {
            ui.allocate_rect(all, Sense::hover());
            let on_top =
                |id: Id, rect: Rect, opacity: f32, add: &mut dyn FnMut(&Ui) -> Response| {
                    let area = Area::new(id.with("sue-on-top"))
                        .order(order)
                        .fixed_pos(rect.min)
                        .constrain(false)
                        .fade_in(false);
                    let layer = area.layer();
                    let response = area
                        .show(ctx, |ui| {
                            ui.set_opacity(opacity);
                            add(ui)
                        })
                        .inner;
                    ctx.move_to_top(layer);
                    response
                };
            // Behind the cards, the edges of the folded ones, the farthest
            // first.
            let painter = ui.painter();
            for edge in edges.iter().rev() {
                painter.rect(
                    *edge,
                    radius,
                    theme.surface(2),
                    theme.hairline(),
                    StrokeKind::Inside,
                );
            }
            for (toast, place) in laid.iter().zip(&places) {
                let entry = &mut self.entries[toast.index];
                let place = *place;
                let id = stack.with(entry.id);
                let mut child = ui.new_child(UiBuilder::new().max_rect(place).id_salt(id));
                // A press held over the card (not on its buttons), a
                // stroke drawn across it, sees through it to the work
                // under it. A pointer that only rests there (to read it,
                // which stops its clock) keeps it solid.
                let row_top = place.top() + pad.y;
                let action_width = toast
                    .action
                    .as_ref()
                    .map_or(0.0, |label| label.size().x + pad.x * 2.0 + tight);
                let buttons = Rect::from_min_max(
                    pos2(place.right() - tight - control - action_width, row_top),
                    pos2(place.right(), row_top + control),
                );
                let through = !modal
                    && pressed
                    && pointer.is_some_and(|at| place.contains(at) && !buttons.contains(at));
                let clear = motion::hover_t(ctx, id.with("sue-see-through"), through);
                entry.see_through = clear;
                let opacity = toast.presence * (1.0 - SEE_THROUGH * clear);
                child.set_opacity(opacity);
                let body = child.interact(place, id.with("sue-toast"), Sense::hover());
                body.widget_info(|| {
                    WidgetInfo::labeled(Role::Label, true, entry.toast.text.as_str())
                });
                let painter = child.painter().clone();
                painter.add(theme.elevation(Elevation::Floating).as_shape(place, radius));
                painter.rect(place, radius, surface, theme.hairline(), StrokeKind::Inside);
                let row = Rect::from_min_max(
                    pos2(place.left() + pad.x, place.top() + pad.y),
                    pos2(place.right() - tight, place.bottom() - pad.y),
                );
                let glyph = Rect::from_center_size(
                    pos2(row.left() + icon / 2.0, row.top() + control / 2.0),
                    vec2(icon, icon),
                );
                entry.toast.tone.paint(&painter, glyph, theme);
                let lines = toast.text.size().y.max(control);
                let text_at = pos2(
                    glyph.right() + gap,
                    row.top() + (lines - toast.text.size().y) / 2.0,
                );
                painter.galley(text_at, toast.text.clone(), theme.text);
                let close = Rect::from_center_size(
                    pos2(row.right() - control / 2.0, row.top() + control / 2.0),
                    vec2(control, control),
                );
                let action = toast.action.as_ref().map(|label| {
                    let size = vec2(label.size().x + pad.x * 2.0, control);
                    let rect =
                        Rect::from_min_size(pos2(close.left() - tight - size.x, close.top()), size);
                    (rect, label)
                });
                // In reading order, so Tab walks them that way.
                if let Some((rect, label)) = action {
                    let text = entry.toast.action.as_deref().unwrap_or_default();
                    let pressed = on_top(id.with("sue-action-layer"), rect, opacity, &mut |ui| {
                        text_button(ui, id.with("sue-action"), rect, label, text, theme)
                    });
                    if pressed.clicked() && entry.leaving.is_none() {
                        entry.leaving = Some(now);
                        events.push(ToastEvent::Action(entry.id));
                    }
                }
                let closed = on_top(id.with("sue-close-layer"), close, opacity, &mut |ui| {
                    close_button(ui, id.with("sue-close"), close, &dismiss, theme)
                });
                if closed.clicked() && entry.leaving.is_none() {
                    entry.leaving = Some(now);
                    events.push(ToastEvent::Dismissed(entry.id));
                }
                if let Some(fraction) = entry.toast.progress {
                    let thick = ProgressBar::thickness(theme, density);
                    let track = Rect::from_min_max(
                        pos2(text_at.x, row.top() + lines + tight),
                        pos2(
                            row.right() - tight - control / 2.0,
                            row.top() + lines + tight + thick,
                        ),
                    );
                    let mut bar = child.new_child(UiBuilder::new().max_rect(track));
                    ProgressBar::new(fraction)
                        .width(track.width())
                        .label(entry.toast.text.as_str())
                        .show(&mut bar, theme);
                }
                entry.rects = Some(ToastRects {
                    toast: place,
                    action: action.map(|(rect, _)| rect),
                    close,
                });
            }
            if let Some((rect, label, galley, glyph)) = &fold {
                toggle = on_top(stack.with("sue-fold-layer"), *rect, 1.0, &mut |ui| {
                    fold_button(
                        ui,
                        stack.with("sue-fold"),
                        *rect,
                        (label, galley, *glyph),
                        theme,
                    )
                })
                .clicked();
            }
        });
        if toggle {
            self.unfolded = !self.unfolded;
            ctx.request_repaint();
        }

        // Frames: every one while something moves, else only the one in
        // which the next notice leaves (none while the clock stands).
        let moving = laid.iter().any(|toast| {
            self.entries
                .get(toast.index)
                .is_some_and(|entry| entry.leaving.is_some())
                || toast.entered < 1.0
        });
        if moving {
            ctx.request_repaint();
        } else if !paused {
            let next = self
                .entries
                .iter()
                .filter_map(|entry| {
                    let stay = f64::from(entry.toast.seconds?);
                    Some((stay - entry.age).max(0.0))
                })
                .fold(f64::INFINITY, f64::min);
            if next.is_finite() {
                ctx.request_repaint_after_secs(next as f32);
            }
        }
        events
    }
}
