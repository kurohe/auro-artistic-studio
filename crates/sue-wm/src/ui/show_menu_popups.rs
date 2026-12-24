//! Drawing menus and their keys.

use super::*;

impl MenuState {
    /// Answers this frame's keys. Returns what they decided.
    pub(super) fn keys(&mut self, ctx: &Context, request: &MenuRequest<'_>) -> Option<MenuEvent> {
        let level = self
            .cursor
            .map_or(self.path.len(), |(level, _)| level.min(self.path.len()));
        let items = items_at(request.items, &self.path[..level])?;
        let at = self
            .cursor
            .filter(|(cursor_level, index)| *cursor_level == level && *index < items.len())
            .map(|(_, index)| index);
        // Take the keys a menu answers, and everything typed, out of the
        // input: nothing drawn after the menu acts on them too.
        let (typed, now, mut pressed) = ctx.input_mut(|input| {
            let mut typed = String::new();
            input.events.retain(|event| match event {
                Event::Text(text) => {
                    typed.push_str(text);
                    false
                }
                _ => true,
            });
            let keys = [
                Key::ArrowDown,
                Key::ArrowUp,
                Key::ArrowLeft,
                Key::ArrowRight,
                Key::Home,
                Key::End,
                Key::Enter,
                Key::Space,
                Key::Escape,
            ]
            .map(|key| (key, input.consume_key(Modifiers::NONE, key)));
            (typed, (input.time * 1000.0).max(0.0) as u64, keys)
        });
        let mut hit = |key: Key| {
            pressed
                .iter_mut()
                .find(|(known, _)| *known == key)
                .is_some_and(|(_, down)| std::mem::take(down))
        };
        let go = |state: &mut Self, index: Option<usize>| {
            if let Some(index) = index {
                state.cursor = Some((level, index));
                state.path.truncate(level);
                state.by_key = true;
                state.reveal = true;
            }
        };

        // Type-ahead. A space joins a word being typed; alone it picks.
        let mut space_typed = false;
        for letter in typed.chars().flat_map(char::to_lowercase) {
            if now.saturating_sub(self.typed_at) > TYPE_AHEAD_MS {
                self.typed.clear();
            }
            if letter.is_control() || (letter == ' ' && self.typed.is_empty()) {
                continue;
            }
            space_typed |= letter == ' ';
            self.typed.push(letter);
            self.typed_at = now;
            let found = type_ahead(items, at, &self.typed);
            go(self, found);
        }
        let at = self
            .cursor
            .filter(|(cursor_level, _)| *cursor_level == level)
            .map(|(_, index)| index);

        if hit(Key::ArrowDown) {
            go(self, step(items, at, true));
        }
        if hit(Key::ArrowUp) {
            go(self, step(items, at, false));
        }
        if hit(Key::Home) {
            go(self, step(items, None, true));
        }
        if hit(Key::End) {
            go(self, step(items, None, false));
        }
        let at = self
            .cursor
            .filter(|(cursor_level, _)| *cursor_level == level)
            .map(|(_, index)| index);
        let item = at.and_then(|index| items.get(index));
        let usable = item.is_some_and(|item| state_of(item, request.state).enabled);
        let enter = hit(Key::Enter);
        let space = hit(Key::Space) && !space_typed;
        let right = hit(Key::ArrowRight);
        let left = hit(Key::ArrowLeft);
        let escape = hit(Key::Escape);
        // Into a nested menu, the keyboard on its first row.
        let into = |state: &mut Self, index: usize, nested: &[MenuItem]| {
            state.open_nested(level, index);
            state.cursor = step(nested, None, true).map(|first| (level + 1, first));
            state.by_key = true;
            state.reveal = true;
        };
        if enter || space {
            match (at, item) {
                (Some(_), Some(MenuItem::Action { command, .. })) if usable => {
                    return Some(MenuEvent::Picked(command.clone()));
                }
                (Some(index), Some(MenuItem::Sub { items: nested, .. })) if usable => {
                    into(self, index, nested);
                }
                _ => {}
            }
        }
        if right {
            match (at, item) {
                (Some(index), Some(MenuItem::Sub { items: nested, .. })) if usable => {
                    into(self, index, nested);
                }
                _ => return Some(MenuEvent::Next),
            }
        }
        if left || escape {
            if level > 0 {
                // Out of the nested menu, back on the row that opened it.
                self.cursor = Some((level - 1, self.path[level - 1]));
                self.path.truncate(level - 1);
                self.by_key = true;
                self.reveal = true;
            } else if escape {
                return Some(MenuEvent::Closed);
            } else {
                return Some(MenuEvent::Previous);
            }
        }
        None
    }

    /// Draws the open menu and its open nested menus over everything, and
    /// answers the pointer and the keyboard. A closed menu draws nothing
    /// and answers [`MenuEvent::Closed`].
    pub fn show(&mut self, ctx: &Context, request: &MenuRequest<'_>, theme: &Theme) -> MenuEvent {
        if !self.open {
            self.idle(ctx);
            return MenuEvent::Closed;
        }
        let first_frame = !self.shown;
        if first_frame {
            // The menu holds the keyboard while it is open.
            self.shown = true;
            self.focus_before = ctx.memory(|memory| memory.focused());
        }
        if let Some(id) = ctx.memory(|memory| memory.focused()) {
            ctx.memory_mut(|memory| memory.surrender_focus(id));
        }
        // Rows may have gone since the last frame.
        while !self.path.is_empty() && items_at(request.items, &self.path).is_none() {
            self.path.pop();
        }
        if self
            .cursor
            .is_some_and(|(level, _)| level > self.path.len())
        {
            self.cursor = None;
        }

        // Whether the keyboard's row shows its ring follows the keys of
        // this frame, which the menu is about to take.
        focus::focus_visible(ctx);
        let decided = self.keys(ctx, request);
        match decided {
            Some(MenuEvent::Picked(_) | MenuEvent::Closed) => {
                self.finish(ctx);
                return decided.unwrap_or(MenuEvent::Closed);
            }
            // The rows are about to change: there is nothing to draw.
            Some(MenuEvent::Previous | MenuEvent::Next) => {
                return decided.unwrap_or(MenuEvent::Open);
            }
            _ => {}
        }

        let memo_id = request.id.with(("sue-menu-memo", self.serial));
        let before: Memo = ctx.data(|data| data.get_temp(memo_id)).unwrap_or_default();
        let (at, velocity, any_click, now) = ctx.input(|input| {
            (
                input.pointer.latest_pos(),
                input.pointer.velocity(),
                input.pointer.any_click(),
                input.time,
            )
        });
        let pointer = Pointer {
            at,
            acts: !self.by_key || (at.is_some() && at != before.pointer),
            velocity,
        };

        let mut rects = Vec::new();
        let mut picked = None;
        let mut cursor_row = None;
        let mut anchor = Anchor::Root(request.anchor);
        let mut level = 0;
        while let Some(items) = items_at(request.items, &self.path[..level.min(self.path.len())]) {
            if level > self.path.len() {
                break;
            }
            let drawn = self.popup(ctx, request, level, items, anchor, &pointer, &before, theme);
            rects.push(drawn.rect);
            if drawn.picked.is_some() {
                picked = drawn.picked;
            }
            if let Some(row) = drawn.cursor_row {
                cursor_row = Some((drawn.rect, row));
            }
            if level >= self.path.len() {
                break;
            }
            let Some(row) = drawn.open_row else {
                self.path.truncate(level);
                break;
            };
            anchor = Anchor::Nested {
                parent: drawn.rect,
                row,
            };
            level += 1;
        }
        self.reveal = false;

        // The note of the row the cursor rests on.
        let mut rest = None;
        if let (Some(cursor), Some((menu, row))) = (self.cursor, cursor_row)
            && let Some(MenuItem::Action { note, .. }) =
                items_at(request.items, &self.path[..cursor.0.min(self.path.len())])
                    .and_then(|items| items.get(cursor.1))
            && !note.is_empty()
        {
            let since = before
                .rest
                .filter(|(rested, _)| *rested == cursor)
                .map_or(now, |(_, since)| since);
            rest = Some((cursor, since));
            let delay = f64::from(ctx.global_style().interaction.tooltip_delay);
            let waited = now - since;
            if waited >= delay {
                let beside = Rect::from_x_y_ranges(menu.x_range(), row.y_range());
                tip_beside(
                    ctx,
                    request.id.with("sue-menu-note"),
                    beside,
                    Side::Right,
                    &Tip::new("").help(note),
                    theme,
                );
            } else {
                ctx.request_repaint_after_secs((delay - waited) as f32);
            }
        }

        let inside = at.is_some_and(|at| {
            request.owner.contains(at) || rects.iter().any(|rect| rect.contains(at))
        });
        ctx.data_mut(|data| {
            data.insert_temp(
                memo_id,
                Memo {
                    pointer: at,
                    rects,
                    rest,
                },
            );
        });
        if let Some(command) = picked {
            self.finish(ctx);
            return MenuEvent::Picked(command);
        }
        // The click that opened the menu does not close it.
        if any_click && !inside && !first_frame {
            self.finish(ctx);
            return MenuEvent::Closed;
        }
        MenuEvent::Open
    }

    /// One menu of the open ones.
    #[allow(clippy::too_many_arguments, reason = "one popup of a nested menu")]
    #[expect(clippy::too_many_lines, reason = "one menu, row by row")]
    pub(super) fn popup(
        &mut self,
        ctx: &Context,
        request: &MenuRequest<'_>,
        level: usize,
        items: &[MenuItem],
        anchor: Anchor,
        pointer: &Pointer,
        before: &Memo,
        theme: &Theme,
    ) -> Drawn {
        let font = theme.text_font(TextRole::Body);
        // For a finger: taller rows, and no keyboard shortcuts to read.
        let touch = request.density == Density::Touch;
        let row_height = request.density.row();
        let pad = theme.space(Space::S2);
        let screen = ctx.content_rect().shrink(2.0);
        let width = ctx
            .fonts_mut(|fonts| {
                items
                    .iter()
                    .map(|item| {
                        let label = fonts
                            .layout_no_wrap(item.label().to_owned(), font.clone(), theme.text)
                            .size()
                            .x;
                        let right = match item {
                            MenuItem::Action { shortcut, .. } if !shortcut.is_empty() && !touch => {
                                fonts
                                    .layout_no_wrap(shortcut.clone(), font.clone(), theme.text)
                                    .size()
                                    .x
                                    + 32.0
                            }
                            MenuItem::Sub { .. } => 28.0,
                            _ => 0.0,
                        };
                        label + right + 44.0
                    })
                    .fold(MIN_WIDTH, f32::max)
            })
            .min(screen.width());
        let height_of = |item: &MenuItem| {
            if selectable(item) { row_height } else { GAP }
        };
        let full = items.iter().map(height_of).sum::<f32>() + pad * 2.0;

        // Where it goes, and how much of it fits.
        let (origin, height) = match anchor {
            Anchor::Root(at) => {
                let x = at.x.min(screen.right() - width).max(screen.left());
                let top = at.y.clamp(screen.top(), screen.bottom());
                let below = screen.bottom() - top;
                if full <= below {
                    (pos2(x, top), full)
                } else if full <= screen.height() {
                    // It fits the window, not the room under what opened
                    // it: it moves up just enough to show whole, rather
                    // than hide rows behind a scroll.
                    (pos2(x, screen.bottom() - full), full)
                } else if below >= (row_height * 6.0).min(full) {
                    // It keeps its place under what opened it and scrolls.
                    (pos2(x, top), below)
                } else {
                    let height = full.min(screen.height());
                    (pos2(x, screen.bottom() - height), height)
                }
            }
            Anchor::Nested { parent, row } => {
                let after = parent.right() - 2.0;
                let x = if after + width <= screen.right() {
                    after
                } else {
                    // No room at the right: it opens to the left.
                    (parent.left() + 2.0 - width).max(screen.left())
                };
                let height = full.min(screen.height());
                let y = (row.top() - pad)
                    .min(screen.bottom() - height)
                    .max(screen.top());
                (pos2(x, y), height)
            }
        };
        let area = Rect::from_min_size(origin, vec2(width, height));
        let overflow = (full - height).max(0.0);
        let own_path = self.path[..level.min(self.path.len())].to_vec();
        let scroll_id = request
            .id
            .with(("sue-menu-scroll", self.serial, own_path.clone()));
        let mut offset: f32 = if overflow > 0.0 {
            ctx.data(|data| data.get_temp(scroll_id)).unwrap_or(0.0)
        } else {
            0.0
        };

        // Keep the keyboard's row in view.
        if self.reveal
            && overflow > 0.0
            && let Some((cursor_level, cursor)) = self.cursor
            && cursor_level == level
        {
            let top = pad + items.iter().take(cursor).map(height_of).sum::<f32>();
            let bottom = top + row_height;
            if step(items, None, true) == Some(cursor) {
                offset = 0.0;
            } else if step(items, None, false) == Some(cursor) {
                offset = overflow;
            } else {
                // Clear of the strips and of the fade under them.
                let margin = STRIP + FADE;
                offset = offset.min(top - margin).max(bottom + margin - height);
            }
        }

        let surface = theme.surface(3);
        // The radii of the token table: menus round as dialogs and the
        // menus egui draws, their rows as chips.
        let radius = theme.radius(Radius::Xl);
        let row_radius = theme
            .radius(Radius::Sm)
            .min(super::super::nested_radius(radius, pad));
        let disabled = theme.text_disabled(surface);
        let muted = theme.text_muted_on(surface);
        // The row under the pointer or the keyboard. The hover fill is
        // nearly the menu's own surface in some themes, so it is the fill
        // of what is chosen, and keys on it read on it.
        let lit_fill = theme.fill_selected();
        let lit_muted = theme.text_muted_on(lit_fill);
        let stroke_width = theme.icon_stroke(16.0);
        let mut open_row = None;
        let mut cursor_row = None;
        let mut picked = None;
        let layer = Layer::Popover.id(request.id.with(("sue-menu-popup", level)));
        Area::new(layer.id)
            .order(layer.order)
            .fixed_pos(origin)
            .constrain(false)
            .fade_in(false)
            .sense(Sense::hover())
            .show(ctx, |ui| {
                let painter = ui.painter().clone();
                painter.add(
                    theme
                        .elevation(Elevation::Floating)
                        .as_shape(area, CornerRadius::same(radius.round() as u8)),
                );
                painter.rect_filled(area, radius, surface);
                painter.rect_stroke(area, radius, theme.hairline(), StrokeKind::Inside);
                ui.allocate_rect(area, Sense::hover());

                if overflow > 0.0 {
                    // A finger drags the rows; the wheel rolls them.
                    let drag = ui.interact(
                        area,
                        request.id.with(("sue-menu-drag", level)),
                        Sense::drag(),
                    );
                    offset -= drag.drag_delta().y;
                    let over = pointer.at.is_some_and(|at| area.contains(at))
                        && pointer.at.and_then(|at| ctx.layer_id_at(at)) == Some(layer);
                    if over {
                        offset -=
                            ctx.input_mut(|input| std::mem::take(&mut input.smooth_scroll_delta.y));
                    }
                    offset = offset.clamp(0.0, overflow);
                    // The pointer resting on a strip scrolls toward it.
                    let speed = row_height * STRIP_ROWS_PER_SECOND;
                    let dt = ctx.input(|input| input.stable_dt).min(0.1);
                    let top_strip =
                        Rect::from_min_max(area.min, pos2(area.right(), area.top() + STRIP));
                    let bottom_strip =
                        Rect::from_min_max(pos2(area.left(), area.bottom() - STRIP), area.max);
                    if over && let Some(at) = pointer.at {
                        if offset > 0.0 && top_strip.contains(at) {
                            offset = (offset - speed * dt).max(0.0);
                            ctx.request_repaint();
                        } else if offset < overflow && bottom_strip.contains(at) {
                            offset = (offset + speed * dt).min(overflow);
                            ctx.request_repaint();
                        }
                    }
                }
                let more_above = offset > 0.5;
                let more_below = offset < overflow - 0.5;
                // The rows show between the strips.
                let view = Rect::from_min_max(
                    pos2(
                        area.left(),
                        area.top() + if more_above { STRIP } else { 0.0 },
                    ),
                    pos2(
                        area.right(),
                        area.bottom() - if more_below { STRIP } else { 0.0 },
                    ),
                );
                let rows = painter.with_clip_rect(view.intersect(painter.clip_rect()));
                let show_ring = self.by_key && focus::focus_visible(ctx);

                let mut y = area.top() + pad - offset;
                for (index, item) in items.iter().enumerate() {
                    if !selectable(item) {
                        rows.hline(
                            (area.left() + pad * 2.0)..=(area.right() - pad * 2.0),
                            y + GAP / 2.0,
                            theme.hairline(),
                        );
                        y += GAP;
                        continue;
                    }
                    let row = Rect::from_min_size(
                        pos2(area.left() + pad, y),
                        vec2(width - pad * 2.0, row_height),
                    );
                    y += row_height;
                    let is_sub = matches!(item, MenuItem::Sub { .. });
                    let is_open = is_sub && self.path.get(level) == Some(&index);
                    if is_open {
                        open_row = Some(row);
                    }
                    if !row.intersects(view) {
                        continue;
                    }
                    let item_state = state_of(item, request.state);
                    let response = ui.interact(
                        row.intersect(view),
                        request.id.with(("sue-menu-item", &own_path, index)),
                        Sense::click(),
                    );
                    response.widget_info(|| {
                        let role = if is_sub {
                            egui::Role::MenuItem
                        } else if item_state.checked.is_some() {
                            egui::Role::MenuItemCheckBox
                        } else {
                            egui::Role::MenuItem
                        };
                        match item_state.checked {
                            Some(checked) => WidgetInfo::selected(
                                role,
                                item_state.enabled,
                                checked,
                                item.label(),
                            ),
                            None => WidgetInfo::labeled(role, item_state.enabled, item.label()),
                        }
                    });

                    if response.hovered() && pointer.acts {
                        // On its way to the open nested menu, the pointer
                        // crosses other rows without choosing them.
                        let travelling = self.path.get(level).is_some_and(|open| *open != index)
                            && pointer.velocity.length() > TRAVEL_SPEED
                            && before.rects.get(level + 1).is_some_and(|nested| {
                                pointer.at.is_some_and(|at| {
                                    nested.intersects_ray(at, pointer.velocity.normalized())
                                })
                            });
                        if travelling {
                            ctx.request_repaint();
                        } else {
                            self.cursor = Some((level, index));
                            self.by_key = false;
                            if is_sub && item_state.enabled {
                                if self.path.get(level) != Some(&index) {
                                    self.open_nested(level, index);
                                    // Opened this frame: drawn this frame too,
                                    // or the loop of levels shuts it again.
                                    open_row = Some(row);
                                }
                            } else {
                                self.path.truncate(level);
                            }
                        }
                    }
                    if response.clicked() {
                        self.cursor = Some((level, index));
                        self.by_key = false;
                        match item {
                            MenuItem::Action { command, .. } if item_state.enabled => {
                                picked = Some(command.clone());
                            }
                            MenuItem::Sub { .. } if item_state.enabled => {
                                self.open_nested(level, index);
                                open_row = Some(row);
                            }
                            _ => {}
                        }
                    }

                    let is_cursor = self.cursor == Some((level, index));
                    let is_open = is_sub && self.path.get(level) == Some(&index);
                    if is_cursor {
                        cursor_row = Some(row);
                    }
                    let lit = (is_cursor || is_open) && item_state.enabled;
                    if lit {
                        rows.rect_filled(row, row_radius, lit_fill);
                    }
                    if is_cursor && show_ring {
                        // Inside the row, so that the rows beside it and
                        // the edge of the menu stay clear.
                        rows.rect_stroke(row, row_radius, theme.focus_stroke(), StrokeKind::Inside);
                    }
                    let color = if item_state.enabled {
                        theme.text
                    } else {
                        disabled
                    };
                    if item_state.checked == Some(true) {
                        let mark = row.left_center() + vec2(MARK / 2.0, 0.0);
                        rows.line(
                            vec![
                                mark + vec2(-4.0, 0.0),
                                mark + vec2(-1.0, 3.5),
                                mark + vec2(5.0, -4.0),
                            ],
                            Stroke::new(stroke_width, color),
                        );
                    }
                    rows.text(
                        row.left_center() + vec2(MARK, 0.0),
                        Align2::LEFT_CENTER,
                        item.label(),
                        font.clone(),
                        color,
                    );
                    match item {
                        MenuItem::Action { shortcut, .. } => {
                            if !shortcut.is_empty() && !touch {
                                rows.text(
                                    row.right_center() - vec2(10.0, 0.0),
                                    Align2::RIGHT_CENTER,
                                    shortcut,
                                    font.clone(),
                                    match (item_state.enabled, lit) {
                                        (false, _) => disabled,
                                        (true, true) => lit_muted,
                                        (true, false) => muted,
                                    },
                                );
                            }
                        }
                        MenuItem::Sub { .. } => {
                            let tip = row.right_center() - vec2(12.0, 0.0);
                            rows.line(
                                vec![tip + vec2(-3.5, -4.0), tip, tip + vec2(-3.5, 4.0)],
                                Stroke::new(stroke_width, color),
                            );
                        }
                        MenuItem::Separator => {}
                    }
                }

                // The strips: more rows this way.
                let strip = |up: bool| {
                    let rect = if up {
                        Rect::from_min_max(area.min, pos2(area.right(), area.top() + STRIP))
                    } else {
                        Rect::from_min_max(pos2(area.left(), area.bottom() - STRIP), area.max)
                    }
                    .shrink2(vec2(1.0, 0.0));
                    let round = (radius - 1.0).max(0.0).round() as u8;
                    let corners = if up {
                        CornerRadius {
                            nw: round,
                            ne: round,
                            sw: 0,
                            se: 0,
                        }
                    } else {
                        CornerRadius {
                            nw: 0,
                            ne: 0,
                            sw: round,
                            se: round,
                        }
                    };
                    let rect = if up {
                        rect.with_min_y(rect.top() + 1.0)
                    } else {
                        rect.with_max_y(rect.bottom() - 1.0)
                    };
                    painter.rect_filled(rect, corners, surface);
                    // Where the rows pass under the strip they fade out,
                    // so a row cut by the strip shows no slivers of text.
                    let edge = if up { rect.bottom() } else { rect.top() };
                    let far = if up { edge + FADE } else { edge - FADE };
                    let clear = egui::Color32::TRANSPARENT;
                    let mut fade = egui::Mesh::default();
                    fade.colored_vertex(pos2(rect.left(), edge), surface);
                    fade.colored_vertex(pos2(rect.right(), edge), surface);
                    fade.colored_vertex(pos2(rect.right(), far), clear);
                    fade.colored_vertex(pos2(rect.left(), far), clear);
                    fade.add_triangle(0, 1, 2);
                    fade.add_triangle(0, 2, 3);
                    painter.add(fade);
                    let middle = rect.center();
                    let lift = if up { -2.0 } else { 2.0 };
                    painter.line(
                        vec![
                            middle + vec2(-4.5, -lift),
                            middle + vec2(0.0, lift),
                            middle + vec2(4.5, -lift),
                        ],
                        Stroke::new(stroke_width, muted),
                    );
                };
                if more_above {
                    strip(true);
                }
                if more_below {
                    strip(false);
                }
            });
        if overflow > 0.0 {
            ctx.data_mut(|data| data.insert_temp(scroll_id, offset));
        }
        // A cursor row behind a strip is not in view.
        Drawn {
            rect: area,
            open_row,
            cursor_row,
            picked,
        }
    }
}
