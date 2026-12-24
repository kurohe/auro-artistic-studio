//! Docking, floating, iconizing and closing palettes.

use super::*;

impl<P: DockPanel> DockLayout<P> {
    /// Starts dragging `panel` from `from`, as its title bar, tab or icon
    /// does; a studio calls it to tear an optional palette off another
    /// palette's tab. Nothing moves until the pointer does.
    pub fn begin_drag(&mut self, panel: P, from: Pos2) {
        if self.drag.is_none() {
            self.drag = Some(Drag::Panel {
                panel,
                from,
                at: from,
            });
        }
    }

    /// Makes column `index` on `side` `width` wide, within what its
    /// palettes allow (as dragging its edge does).
    pub fn set_column_width(&mut self, side: Side, index: usize, width: f32) {
        if let Some(column) = self.columns_mut(side).get_mut(index) {
            let least = column
                .groups
                .iter()
                .flat_map(|group| group.tabs.iter())
                .map(|tab| tab.min_width())
                .fold(least_width(), f32::max);
            column.width = width.clamp(least, 560.0_f32.max(least));
        }
    }

    /// Makes a vertically-scrolling workspace row `height` tall.
    pub fn set_row_height(&mut self, side: Side, index: usize, height: f32) {
        if let Some(column) = self.columns_mut(side).get_mut(index) {
            let least = column
                .groups
                .iter()
                .flat_map(|group| group.tabs.iter())
                .map(|tab| tab.min_height() + 2.0 * GROUP_INSET + TAB_STRIP)
                .fold(least_height(), f32::max);
            column.width = height.clamp(least, 1600.0_f32.max(least));
        }
    }

    /// Where the layout goes back to: `saved` (a default people chose)
    /// unless the layout already is it, then `model`, the layout of the
    /// style in use ([`DockPanel::style_layout`]). `true` when it went to
    /// `saved`.
    pub fn reset(&mut self, saved: Option<&Self>, model: &Self) -> bool {
        let calm = |dock: &Self| {
            let mut dock = dock.clone();
            dock.menu = None;
            dock.popped = None;
            dock.drag = None;
            dock
        };
        let back = saved.map(calm).filter(|saved| *saved != calm(self));
        let to_saved = back.is_some();
        *self = back.unwrap_or_else(|| calm(model));
        to_saved
    }

    /// A palette is being dragged, or a line or edge.
    #[must_use]
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Where `panel` is docked: its holder and its group's place there.
    #[must_use]
    pub fn find(&self, panel: P) -> Option<(Holder, usize)> {
        for side in [Side::Left, Side::Right] {
            for (index, column) in self.columns(side).iter().enumerate() {
                if let Some(group) = column
                    .groups
                    .iter()
                    .position(|group| group.tabs.contains(&panel))
                {
                    return Some((Holder::Column(side, index), group));
                }
            }
        }
        for (holder, groups) in [(Holder::Top, &self.top), (Holder::Bottom, &self.bottom)] {
            if let Some(group) = groups.iter().position(|group| group.tabs.contains(&panel)) {
                return Some((holder, group));
            }
        }
        None
    }

    /// `panel` is somewhere: docked, floating, in a window or in the strip.
    #[must_use]
    pub fn has(&self, panel: P) -> bool {
        self.is_open(panel) || self.iconized.contains(&panel)
    }

    /// `panel` shows by itself: docked, floating or in a window (not just
    /// an icon in the strip).
    #[must_use]
    pub fn is_open(&self, panel: P) -> bool {
        self.find(panel).is_some()
            || self.floating.iter().any(|(found, _)| *found == panel)
            || self.windows.iter().any(|(found, _)| *found == panel)
    }

    /// Takes `panel` out of wherever it is (closed for good too, so it can
    /// be placed again); groups and columns left empty go. To take it
    /// away for good, [`Self::close`] it.
    pub fn remove(&mut self, panel: P) {
        if let Some(at) = self.iconized.iter().position(|found| *found == panel)
            && !self.icon_joined.contains(&panel)
            && let Some(next) = self.iconized.get(at + 1)
        {
            // The next icon of its group leads the group now.
            let next = *next;
            self.icon_joined.retain(|found| *found != next);
        }
        self.icon_joined.retain(|found| *found != panel);
        self.closed.retain(|found| *found != panel);
        let take = |groups: &mut Vec<Group<P>>| {
            for group in groups.iter_mut() {
                if let Some(at) = group.tabs.iter().position(|tab| *tab == panel) {
                    group.tabs.remove(at);
                    if at < group.active {
                        group.active -= 1;
                    }
                    group.active = group.active.min(group.tabs.len().saturating_sub(1));
                }
            }
            groups.retain(|group| !group.tabs.is_empty());
        };
        for column in self.left.iter_mut().chain(self.right.iter_mut()) {
            take(&mut column.groups);
        }
        take(&mut self.top);
        take(&mut self.bottom);
        self.left.retain(|column| !column.groups.is_empty());
        self.right.retain(|column| !column.groups.is_empty());
        self.floating.retain(|(found, _)| *found != panel);
        self.windows.retain(|(found, _)| *found != panel);
        self.iconized.retain(|found| *found != panel);
        if self.popped == Some(panel) {
            self.popped = None;
        }
    }

    /// Docks `panel` on `side`: in a column of its own for a palette of
    /// fixed width, else as a group at the bottom of the innermost wide
    /// column.
    pub fn dock(&mut self, panel: P, side: Side) {
        self.remove(panel);
        self.hidden[side.index()] = false;
        let columns = self.columns_mut(side);
        if let Some(width) = panel.fixed_width() {
            columns.push(Column::of(&[(panel, 1.0)], width));
            return;
        }
        let wide = columns
            .iter_mut()
            .rev()
            .find(|column| column.groups.iter().all(|group| !group.fixed()));
        match wide {
            Some(column) => {
                let share = 1.0 / (column.groups.len() as f32 + 1.0);
                column.groups.push(Group::one(panel, share.max(0.2)));
            }
            None => columns.push(Column::of(&[(panel, 1.0)], 260.0)),
        }
    }

    /// Floats `panel` in a window at `at`.
    pub fn float(&mut self, panel: P, at: Pos2) {
        // Nothing floats: a palette asked to is docked, as in a tiling
        // window manager.
        let _ = at;
        self.dock(panel, Side::Right);
    }

    /// Collapses `panel` to an icon in the strip.
    pub fn iconize(&mut self, panel: P) {
        self.remove(panel);
        self.iconized.push(panel);
    }

    /// Keeps [`Self::icon_joined`] in strip order, so equal layouts
    /// compare equal however they were made.
    pub(super) fn tidy_icons(&mut self) {
        let joined = std::mem::take(&mut self.icon_joined);
        self.icon_joined = self
            .iconized
            .iter()
            .copied()
            .filter(|panel| joined.contains(panel))
            .collect();
    }

    /// Puts collapsed `panel` into `anchor`'s icon group, as its last icon
    /// (as dropping one collapsed icon on another does). Nothing happens
    /// unless `anchor` is collapsed and is not `panel`.
    pub fn join_icon(&mut self, panel: P, anchor: P) {
        if panel == anchor || !self.iconized.contains(&anchor) {
            return;
        }
        self.remove(panel);
        let groups = self.icon_groups();
        let Some(group) = groups.iter().find(|group| group.contains(&anchor)) else {
            return;
        };
        let last = group[group.len() - 1];
        let at = self
            .iconized
            .iter()
            .position(|found| *found == last)
            .map_or(self.iconized.len(), |at| at + 1);
        self.iconized.insert(at, panel);
        self.icon_joined.push(panel);
        self.tidy_icons();
    }

    /// The collapsed palettes in their icon groups, in strip order.
    #[must_use]
    pub fn icon_groups(&self) -> Vec<Vec<P>> {
        let mut groups: Vec<Vec<P>> = Vec::new();
        for panel in &self.iconized {
            match groups.last_mut() {
                Some(group) if self.icon_joined.contains(panel) => group.push(*panel),
                _ => groups.push(vec![*panel]),
            }
        }
        groups
    }

    /// Closes `panel` for good: it leaves the layout, and reading the
    /// layout again or filling in missing palettes does not bring it back
    /// until it is placed again.
    pub fn close(&mut self, panel: P) {
        self.remove(panel);
        // Closed from its own menu: the menu goes with it.
        if self.menu == Some(panel) {
            self.menu = None;
        }
        self.closed.push(panel);
    }

    /// `panel` was closed for good.
    #[must_use]
    pub fn is_closed(&self, panel: P) -> bool {
        self.closed.contains(&panel)
    }

    /// Shows `panel`'s tab in its group.
    pub fn choose(&mut self, panel: P) {
        if let Some((holder, index)) = self.find(panel)
            && let Some(group) = self
                .groups_mut(holder)
                .and_then(|groups| groups.get_mut(index))
            && let Some(at) = group.tabs.iter().position(|tab| *tab == panel)
        {
            group.active = at;
        }
    }

    /// Puts `panel` where `drop` says.
    pub fn put(&mut self, panel: P, drop: Target<P>) {
        match drop {
            Target::Join { anchor, before } if anchor != panel => {
                if self.find(anchor).is_none() {
                    return;
                }
                self.remove(panel);
                let Some((holder, index)) = self.find(anchor) else {
                    return;
                };
                if let Some(group) = self
                    .groups_mut(holder)
                    .and_then(|groups| groups.get_mut(index))
                {
                    let at = if before {
                        group
                            .tabs
                            .iter()
                            .position(|tab| *tab == anchor)
                            .unwrap_or(group.tabs.len())
                    } else {
                        group.tabs.len()
                    };
                    group.tabs.insert(at, panel);
                    group.active = at;
                }
            }
            Target::Beside { anchor, after } if anchor != panel => {
                if self.find(anchor).is_none() {
                    return;
                }
                self.remove(panel);
                let Some((holder, index)) = self.find(anchor) else {
                    return;
                };
                if let Some(groups) = self.groups_mut(holder) {
                    let weight = groups[index].weight.max(0.02) / 2.0;
                    groups[index].weight = weight;
                    groups.insert(index + usize::from(after), Group::one(panel, weight));
                }
            }
            Target::Column { side, beside } => {
                if beside.is_some_and(|(anchor, _)| anchor == panel) {
                    return;
                }
                self.remove(panel);
                self.hidden[side.index()] = false;
                let at = beside.and_then(|(anchor, inward)| match self.find(anchor) {
                    Some((Holder::Column(found, index), _)) if found == side => {
                        Some(index + usize::from(inward))
                    }
                    _ => None,
                });
                let width = panel.fixed_width().unwrap_or(260.0);
                let columns = self.columns_mut(side);
                let at = at.unwrap_or(columns.len()).min(columns.len());
                columns.insert(at, Column::of(&[(panel, 1.0)], width));
            }
            Target::Top => {
                self.remove(panel);
                self.row_hidden[Row::Top.index()] = false;
                self.top_height = self.top_height.max(panel.min_height());
                self.top.push(Group::one(panel, 1.0));
            }
            Target::Bottom => {
                self.remove(panel);
                self.row_hidden[Row::Bottom.index()] = false;
                self.bottom.push(Group::one(panel, 1.0));
            }
            Target::Icon => self.iconize(panel),
            Target::Float(at) => self.float(panel, at),
            Target::Join { .. } | Target::Beside { .. } => {}
        }
    }

    /// Puts every palette the layout lacks where `model` (the layout of
    /// the style in use) has it: a layout saved before the palette
    /// existed. Palettes closed for good (here or in `model`) and optional
    /// ones stay away; one `model` lacks becomes an icon.
    pub fn fill_missing_from(&mut self, model: &Self) {
        // A side people closed stays closed: the palette waits in it.
        let hidden = self.hidden;
        for &panel in P::all() {
            if self.has(panel)
                || self.is_closed(panel)
                || model.is_closed(panel)
                || panel.optional()
            {
                continue;
            }
            match model.find(panel) {
                Some((Holder::Column(side, _) | Holder::WorkspaceRow(side, _), _)) => {
                    self.dock(panel, side);
                }
                Some((Holder::Top, _)) => {
                    self.top_height = self.top_height.max(panel.min_height());
                    self.top.push(Group::one(panel, 1.0));
                }
                Some((Holder::Bottom, _)) => self.bottom.push(Group::one(panel, 1.0)),
                None => match model.floating.iter().find(|(found, _)| *found == panel) {
                    // Nothing floats: it is docked at the right instead.
                    Some(_) => self.dock(panel, Side::Right),
                    None => self.iconized.push(panel),
                },
            }
        }
        self.hidden = hidden;
    }
}
