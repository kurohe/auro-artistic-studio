//! Drop targets, grips, tabs and splitters.

use super::*;

impl<P: DockPanel> DockLayout<P> {
    /// Where `moving` would go if dropped at `at`, and the rect to light
    /// up for it.
    #[must_use]
    pub fn drop_at(&self, laid: &Laid<P>, at: Pos2, moving: P) -> (Target<P>, Rect) {
        let fixed = moving.fixed_width().is_some();
        for strip in [laid.strip, laid.left_strip].into_iter().flatten() {
            if strip.contains(at) {
                return (Target::Icon, strip);
            }
        }
        // A folded or closed row takes the palette into the row.
        let rows = [
            (Row::Top, laid.top_strip.as_ref().map(|strip| strip.rect)),
            (
                Row::Bottom,
                laid.bottom_strip.as_ref().map(|strip| strip.rect),
            ),
        ]
        .into_iter()
        .filter_map(|(row, rect)| Some((row, rect?)))
        .chain(laid.row_handles.iter().copied());
        for (row, rect) in rows {
            if rect.contains(at) {
                let target = match row {
                    Row::Top => Target::Top,
                    Row::Bottom => Target::Bottom,
                };
                return (target, rect);
            }
        }
        for group in &laid.groups {
            if !group.rect.contains(at) {
                continue;
            }
            let anchor = group.active;
            let joins = !fixed
                && !moving.canvas()
                && group
                    .tabs
                    .iter()
                    .all(|tab| tab.fixed_width().is_none() && !tab.canvas());
            if joins && let Some(found) = header_drop(group, at) {
                return found;
            }
            let rect = group.rect;
            match group.holder {
                Holder::WorkspaceRow(side, column) => {
                    let whole = laid.columns.iter()
                        .find(|(found, index, _)| *found == side && *index == column)
                        .map_or(rect, |(_, _, whole)| *whole);
                    // The top and bottom lips make a new row; the middle
                    // places a window beside another window in this row.
                    if at.y - whole.top() < EDGE_DROP {
                        // Right-side columns are laid in reverse order, so
                        // their visually upper lip is inward in the stored
                        // list; left-side columns are not reversed.
                        return (
                            Target::Column {
                                side,
                                beside: Some((anchor, side == Side::Right)),
                            },
                            Rect::from_min_size(whole.min, vec2(whole.width(), EDGE_DROP * 2.0)),
                        );
                    }
                    if whole.bottom() - at.y < EDGE_DROP {
                        return (
                            Target::Column {
                                side,
                                beside: Some((anchor, side == Side::Left)),
                            },
                            Rect::from_min_size(pos2(whole.left(), whole.bottom() - EDGE_DROP * 2.0),
                                vec2(whole.width(), EDGE_DROP * 2.0)),
                        );
                    }
                    let t = (at.x - rect.left()) / rect.width().max(1.0);
                    let quarter = rect.width() * 0.3;
                    if t < 0.25 || (!joins && t < 0.5) {
                        return (
                            Target::Beside { anchor, after: false },
                            Rect::from_min_size(rect.min, vec2(quarter, rect.height())),
                        );
                    }
                    if t > 0.75 {
                        return (
                            Target::Beside { anchor, after: true },
                            Rect::from_min_max(pos2(rect.right() - quarter, rect.top()), rect.max),
                        );
                    }
                    return (Target::Join { anchor, before: false }, rect);
                }
                Holder::Column(side, column) => {
                    let whole = laid
                        .columns
                        .iter()
                        .find(|(found, index, _)| *found == side && *index == column)
                        .map_or(rect, |(_, _, whole)| *whole);
                    let band = vec2(EDGE_DROP * 2.0, rect.height());
                    if at.x - whole.left() < EDGE_DROP {
                        return (
                            Target::Column {
                                side,
                                beside: Some((anchor, side == Side::Right)),
                            },
                            Rect::from_min_size(pos2(whole.left(), rect.top()), band),
                        );
                    }
                    if whole.right() - at.x < EDGE_DROP {
                        return (
                            Target::Column {
                                side,
                                beside: Some((anchor, side == Side::Left)),
                            },
                            Rect::from_min_size(pos2(whole.right() - band.x, rect.top()), band),
                        );
                    }
                    let t = (at.y - rect.top()) / rect.height().max(1.0);
                    let quarter = rect.height() * 0.3;
                    if t < 0.25 || (!joins && t < 0.5) {
                        return (
                            Target::Beside {
                                anchor,
                                after: false,
                            },
                            Rect::from_min_size(rect.min, vec2(rect.width(), quarter)),
                        );
                    }
                    if t > 0.75 || !joins {
                        return (
                            Target::Beside {
                                anchor,
                                after: true,
                            },
                            Rect::from_min_max(
                                pos2(rect.left(), rect.bottom() - quarter),
                                rect.max,
                            ),
                        );
                    }
                    return (
                        Target::Join {
                            anchor,
                            before: false,
                        },
                        rect,
                    );
                }
                Holder::Top | Holder::Bottom => {
                    let t = (at.x - rect.left()) / rect.width().max(1.0);
                    let quarter = rect.width() * 0.3;
                    if t < 0.25 || (!joins && t < 0.5) {
                        return (
                            Target::Beside {
                                anchor,
                                after: false,
                            },
                            Rect::from_min_size(rect.min, vec2(quarter, rect.height())),
                        );
                    }
                    if t > 0.75 || !joins {
                        return (
                            Target::Beside {
                                anchor,
                                after: true,
                            },
                            Rect::from_min_max(pos2(rect.right() - quarter, rect.top()), rect.max),
                        );
                    }
                    return (
                        Target::Join {
                            anchor,
                            before: false,
                        },
                        rect,
                    );
                }
            }
        }
        let center = laid.center;
        // In the scrolling workspace the canvas is a row of its own that
        // nothing tiles into or around: a palette let go on it floats.
        if center.contains(at) && !laid.workspace {
            let band = 48.0;
            if at.x < center.left() + band {
                return (
                    Target::Column {
                        side: Side::Left,
                        beside: None,
                    },
                    Rect::from_min_size(center.min, vec2(band, center.height())),
                );
            }
            if at.x > center.right() - band {
                return (
                    Target::Column {
                        side: Side::Right,
                        beside: None,
                    },
                    Rect::from_min_max(pos2(center.right() - band, center.top()), center.max),
                );
            }
            if at.y > center.bottom() - band {
                return (
                    Target::Bottom,
                    Rect::from_min_max(pos2(center.left(), center.bottom() - band), center.max),
                );
            }
            if at.y < center.top() + band {
                return (
                    Target::Top,
                    Rect::from_min_size(center.min, vec2(center.width(), band)),
                );
            }
        }
        let min = at - vec2(30.0, 10.0);
        (
            Target::Float(min),
            Rect::from_min_size(min, moving.float_size()),
        )
    }

    // ----- Interaction --------------------------------------------------------

    /// Lets people drag `panel` from `rect` (its title bar, tab or icon).
    /// It senses drags only: call it before drawing what sits in `rect`,
    /// so buttons there stay on top and keep their clicks.
    pub fn grip(&mut self, ui: &Ui, rect: Rect, panel: P, salt: &str) {
        let response = ui.interact(
            rect,
            Id::unique(("sue-dock-grip", salt, panel.key())),
            Sense::drag(),
        );
        if response.drag_started()
            && let Some(from) = response.interact_pointer_pos()
        {
            self.begin_drag(panel, from);
        }
    }

    /// A group's header, when it has one: its tabs through the shared
    /// tab strip ([`crate::ui::TabStrip`]), each its palette's icon and
    /// name, the one showing underlined. When the names do not all fit,
    /// the tabs give up their names for their icons (the one showing
    /// last), and a tab without its name shows it on hover: no name is
    /// ever cut short. A click shows a tab, the arrow keys walk them, a
    /// drag moves one to another place in the strip and out of it onto
    /// the dock. A lone palette's tab only clicks, so a drag on it moves
    /// the palette at once, by the grip under the header
    /// ([`Self::grip`]).
    ///
    /// Returns where each tab was laid, for [`Self::drop_at`]: the caller
    /// puts them in the group's [`LaidGroup::tab_rects`].
    pub fn tabs_ui(
        &mut self,
        ui: &mut Ui,
        group: &LaidGroup<P>,
        face: &dyn Fn(P) -> TabFace,
        theme: &Theme,
    ) -> Vec<(P, Rect)> {
        if group.tab_rects.is_empty() {
            return Vec::new();
        }
        let strip = Rect::from_min_size(group.rect.min, vec2(group.rect.width(), TAB_STRIP));
        ui.painter().rect_filled(strip, 0.0, theme.pill);
        let inset = group.active.header_inset().min(strip.width());
        let area = Rect::from_min_max(pos2(strip.left() + inset, strip.top()), strip.max);
        // The header lays out in a room of at least `HEADER_ROOM` and what
        // does not fit the strip is clipped: a tab strip given less than
        // its margins would be a negative size, and egui panics on one.
        const HEADER_ROOM: f32 = 120.0;
        let room = Rect::from_min_size(
            area.min,
            vec2(area.width().max(HEADER_ROOM), area.height().max(0.0)),
        );
        let faces: Vec<TabFace> = group.tabs.iter().map(|tab| face(*tab)).collect();
        let tabs: Vec<Tab<'_>> = group
            .tabs
            .iter()
            .zip(&faces)
            .map(|(tab, face)| {
                let made = Tab::new(("sue-dock-tab", tab.key()), &face.name).shortcut(&face.keys);
                match face.icon {
                    Some(icon) => made.icon(icon),
                    None => made,
                }
            })
            .collect();
        let chosen = group
            .tabs
            .iter()
            .position(|tab| *tab == group.active)
            .unwrap_or(0);
        let many = group.tabs.len() > 1;
        let label = faces[chosen].name.clone();
        let output = ui
            .scope_builder(
                egui::UiBuilder::new()
                    .id_salt(("sue-dock-header", group.holder, group.index))
                    .max_rect(room)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                |ui| {
                    ui.set_clip_rect(area.intersect(ui.clip_rect()));
                    Density::Compact.scope(ui, |ui| {
                        TabStrip::new(("sue-dock-tabs", group.holder, group.index), &tabs, chosen)
                            .reorder(many)
                            .tear(many)
                            .label(&label)
                            .show(ui, theme)
                    })
                },
            )
            .inner;
        // The hairline under the whole header, the menu's room too.
        ui.painter().hline(
            strip.x_range(),
            strip.bottom() - theme.border_width / 2.0,
            theme.hairline(),
        );
        if let Some(index) = output.chosen {
            self.choose(group.tabs[index]);
        }
        if let Some((from, to)) = output.moved {
            let moving = group.tabs[from];
            let drop = match group.tabs.get(to + usize::from(to > from)) {
                Some(anchor) => Target::Join {
                    anchor: *anchor,
                    before: true,
                },
                None => Target::Join {
                    anchor: group.tabs[to],
                    before: false,
                },
            };
            self.put(moving, drop);
            // The palette showing stays: a tab moved is not chosen.
            self.choose(group.active);
        }
        if let Some((index, at)) = output.torn {
            self.begin_drag(group.tabs[index], at);
        }
        let places: Vec<(P, Rect)> = group.tabs.iter().copied().zip(output.places).collect();
        let pass = ui.ctx().cumulative_pass_nr();
        ui.data_mut(|data| {
            for ((tab, place), face) in places.iter().zip(&faces) {
                data.insert_temp(tab_place_id(tab.key()), (pass, *place));
                data.insert_temp(tab_name_id(&face.name), (pass, *place));
            }
        });
        places
    }

    /// Dragging columns' edges, the lines between groups and the bottom
    /// row's top edge. `salt` names the dock's owner: two docks drawn in
    /// one frame must not share widget ids, or egui sees one widget
    /// change layers.
    pub fn splitters(&mut self, ui: &mut Ui, laid: &Laid<P>, theme: &Theme, salt: &str) {
        let pointer = ui.input(|input| input.pointer.interact_pos());
        let lit = Stroke::new(2.0, theme.border_active);
        if let Some(row) = laid.bottom {
            let pass = ui.ctx().cumulative_pass_nr();
            ui.data_mut(|data| data.insert_temp(super::bottom_row_id(), (pass, row)));
        }
        for (side, column, rect) in &laid.edges {
            let response = ui.interact(
                *rect,
                Id::unique(("sue-dock-edge", salt, *side, *column)),
                Sense::drag(),
            );
            if laid.workspace {
                if response.hovered() || response.dragged() {
                    ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
                    ui.painter().hline(rect.x_range(), rect.center().y, lit);
                }
                if response.drag_started()
                    && let (Some(point), Some(found)) = (pointer, self.columns(*side).get(*column))
                {
                    self.drag = Some(Drag::Edge {
                        side: *side,
                        column: *column,
                        from: point.y,
                        width: found.width,
                        vertical: true,
                    });
                }
            } else {
                if response.hovered() || response.dragged() {
                    ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                    ui.painter().vline(rect.center().x, rect.y_range(), lit);
                }
                if response.drag_started()
                    && let (Some(point), Some(found)) = (pointer, self.columns(*side).get(*column))
                {
                    self.drag = Some(Drag::Edge {
                        side: *side,
                        column: *column,
                        from: point.x,
                        width: found.width,
                        vertical: false,
                    });
                }
            }
        }
        for split in &laid.splits {
            let response = ui.interact(
                split.rect,
                Id::unique(("sue-dock-split", salt, split.holder, split.upper)),
                Sense::drag(),
            );
            let across = split.holder.is_row();
            if response.hovered() || response.dragged() {
                if across {
                    ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                    ui.painter()
                        .vline(split.rect.center().x, split.rect.y_range(), lit);
                } else {
                    ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
                    ui.painter()
                        .hline(split.rect.x_range(), split.rect.center().y, lit);
                }
            }
            if response.drag_started()
                && let Some(point) = pointer
                && let Some(groups) = self.groups_mut(split.holder)
            {
                let weight = |at: usize| groups.get(at).map_or(0.5, |group| group.weight);
                let total: f32 = groups.iter().map(|group| group.weight.max(0.01)).sum();
                self.drag = Some(Drag::Split {
                    holder: split.holder,
                    upper: split.upper,
                    lower: split.lower,
                    from: if across { point.x } else { point.y },
                    weights: (weight(split.upper), weight(split.lower)),
                    per_point: total / split.span.max(1.0),
                });
            }
        }
        if let Some(row) = laid.bottom {
            let pass = ui.ctx().cumulative_pass_nr();
            ui.ctx().data_mut(|data| {
                data.insert_temp(Id::unique("sue-dock-bottom-row"), (pass, row));
            });
            let top = row.top();
            let rect =
                Rect::from_x_y_ranges(row.x_range(), egui::Rangef::new(top - 3.0, top + 3.0));
            let response = ui.interact(
                rect,
                Id::unique(("sue-dock-bottom-edge", salt)),
                Sense::drag(),
            );
            if response.hovered() || response.dragged() {
                ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
                ui.painter().hline(row.x_range(), top, lit);
            }
            if response.drag_started()
                && let Some(point) = pointer
            {
                // From the height drawn (a stored height taller than the
                // window allows is drawn shorter), up to the room the
                // layout gives the row.
                let room = row.bottom() - laid.center.top() - BOTTOM_LEAVES;
                self.drag = Some(Drag::Bottom {
                    from: point.y,
                    height: row.height(),
                    most: room.max(least_height()),
                });
            }
        }
        if let Some(row) = laid.top {
            let edge = row.bottom();
            let rect =
                Rect::from_x_y_ranges(row.x_range(), egui::Rangef::new(edge - 3.0, edge + 3.0));
            let response = ui.interact(
                rect,
                Id::unique(("sue-dock-top-edge", salt)),
                Sense::drag(),
            );
            if response.hovered() || response.dragged() {
                ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
                ui.painter().hline(row.x_range(), edge, lit);
            }
            if response.drag_started()
                && let Some(point) = pointer
            {
                self.drag = Some(Drag::Top {
                    from: point.y,
                    height: self.top_height,
                });
            }
        }
        let down = ui.input(|input| input.pointer.primary_down());
        match (self.drag, pointer) {
            (
                Some(Drag::Edge {
                    side,
                    column,
                    from,
                    width,
                    vertical,
                }),
                Some(point),
            ) if down => {
                if vertical {
                    self.set_row_height(side, column, width + point.y - from);
                } else {
                    let delta = match side {
                        Side::Left => point.x - from,
                        Side::Right => from - point.x,
                    };
                    self.set_column_width(side, column, width + delta);
                }
            }
            (
                Some(Drag::Split {
                    holder,
                    upper,
                    lower,
                    from,
                    weights,
                    per_point,
                }),
                Some(point),
            ) if down => {
                let now = if holder.is_row() { point.x } else { point.y };
                let moved = (now - from) * per_point;
                let least = LEAST_SHARE;
                let up = (weights.0 + moved).max(least);
                let low = (weights.0 + weights.1 - up).max(least);
                if let Some(groups) = self.groups_mut(holder) {
                    if let Some(group) = groups.get_mut(upper) {
                        group.weight = weights.0 + weights.1 - low;
                    }
                    if let Some(group) = groups.get_mut(lower) {
                        group.weight = low;
                    }
                }
            }
            (Some(Drag::Bottom { from, height, most }), Some(point)) if down => {
                self.bottom_height = (height + from - point.y).clamp(least_height(), most.max(least_height()));
            }
            (Some(Drag::Top { from, height }), Some(point)) if down => {
                let least = self
                    .top
                    .iter()
                    .flat_map(|group| group.tabs.iter())
                    .map(|tab| tab.min_height())
                    .fold(least_height(), f32::max)
                    .min(90.0);
                self.top_height = (height + point.y - from).clamp(least, 520.0_f32.max(least));
            }
            (Some(Drag::Panel { .. }), _) => {}
            (Some(_), _) if !down => self.drag = None,
            _ => {}
        }
    }

    /// While a palette is dragged: lights up where it would go and, when
    /// it is let go, puts it there. Call it after the palettes, the
    /// splitters and the floating windows.
    pub fn drop_ui(&mut self, ui: &Ui, laid: &Laid<P>, title: &dyn Fn(P) -> String, theme: &Theme) {
        let Some(Drag::Panel { panel, from, at }) = self.drag else {
            return;
        };
        let (seen, down) =
            ui.input(|input| (input.pointer.latest_pos(), input.pointer.primary_down()));
        let at = seen.unwrap_or(at);
        self.drag = Some(Drag::Panel { panel, from, at });
        if (at - from).length() < DRAG_START {
            if !down {
                self.drag = None;
            }
            return;
        }
        let (drop, target) = self.drop_at(laid, at, panel);
        if !down {
            self.drag = None;
            let floating = self.floating.iter().any(|(found, _)| *found == panel);
            // A floating window moves by its own title bar.
            if !(floating && matches!(drop, Target::Float(_))) {
                self.put(panel, drop);
            }
            return;
        }
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        // A floating palette dragged by its header moves its own window
        // ([`Self::panel_drag`]): nothing more to show until it is over
        // a place it docks in.
        if matches!(drop, Target::Float(_))
            && self.floating.iter().any(|(found, _)| *found == panel)
        {
            return;
        }
        let painter = ui
            .ctx()
            .layer_painter(LayerId::new(Order::Tooltip, Id::unique("sue-dock-drop")));
        painter.rect_filled(target, 0.0, theme.border_active.gamma_multiply(0.25));
        painter.rect_stroke(
            target,
            0.0,
            Stroke::new(2.0, theme.border_active),
            StrokeKind::Inside,
        );
        let label = painter.layout_no_wrap(title(panel), theme.font(theme.small_size), theme.text);
        let ghost = Rect::from_min_size(at + vec2(14.0, 14.0), label.size() + vec2(16.0, 8.0));
        painter.rect_filled(ghost, theme.control_radius, theme.panel);
        painter.rect_stroke(
            ghost,
            theme.control_radius,
            theme.hairline(),
            StrokeKind::Inside,
        );
        painter.galley(
            Align2::LEFT_CENTER
                .align_size_within_rect(label.size(), ghost.shrink2(vec2(8.0, 0.0)))
                .min,
            label,
            Color32::PLACEHOLDER,
        );
    }
}
