//! Placing every column, row and strip in the window.

use super::*;

impl<P: DockPanel> DockLayout<P> {
    // ----- Layout -----------------------------------------------------------

    /// Lays a studio out as a Niri-like vertical strip: each stored column
    /// becomes one horizontal row, rows stack above and below the full-width
    /// work area, and the work area is the separator between both sides.
    /// `scroll_y` is owned by the studio so the shared dock remains reusable.
    pub fn layout_vertical_strip(
        &self,
        body: Rect,
        shown: &dyn Fn(P) -> bool,
        scroll_y: f32,
    ) -> Laid<P> {
        const ROW_GAP: f32 = 12.0;
        let mut laid = Laid {
            groups: Vec::new(),
            workspace: true,
            scroll_max: 0.0,
            columns: Vec::new(),
            splits: Vec::new(),
            edges: Vec::new(),
            strip: None,
            icons: Vec::new(),
            left_strip: None,
            left_icons: Vec::new(),
            handles: Vec::new(),
            top: None,
            bottom: None,
            center: body,
            icon_groups: Vec::new(),
            left_icon_groups: Vec::new(),
            top_strip: None,
            bottom_strip: None,
            row_handles: Vec::new(),
        };
        let mut y = body.top();

        let top_groups: Vec<usize> = self.top.iter().enumerate()
            .filter(|(_, group)| group.current(shown).is_some())
            .map(|(index, _)| index).collect();
        if !top_groups.is_empty() {
            let height = self.top_height.max(40.0);
            let row = Rect::from_min_size(pos2(body.left(), y - scroll_y), vec2(body.width(), height));
            self.lay_row(&mut laid, Holder::Top, &top_groups, row, shown);
            laid.top = Some(row);
            y += height + ROW_GAP;
        }

        let lay_columns = |side: Side, columns: &[Column<P>], y: &mut f32, laid: &mut Laid<P>| {
            // Stored right columns run from the outer edge inward. After
            // the canvas, lay them in the opposite order so the innermost
            // row is the first one encountered below the canvas.
            let order: Vec<usize> = if side == Side::Right {
                (0..columns.len()).rev().collect()
            } else {
                (0..columns.len()).collect()
            };
            for column_index in order {
                let column = &columns[column_index];
                let open: Vec<usize> = column.groups.iter().enumerate()
                    .filter(|(_, group)| group.current(shown).is_some())
                    .map(|(index, _)| index).collect();
                if open.is_empty() {
                    continue;
                }
                let needed = open.iter().map(|index| {
                    column.groups[*index].visible(shown).iter()
                        .map(|panel| panel.min_height() + 2.0 * GROUP_INSET
                            + if has_header(&column.groups[*index].visible(shown)) { TAB_STRIP } else { 0.0 })
                        .fold(0.0, f32::max)
                }).fold(least_height(), f32::max);
                // A row that holds the canvas is as tall as the window.
                let holds_canvas = open.iter().any(|index| {
                    column.groups[*index].visible(shown).iter().any(|panel| panel.canvas())
                });
                let height = if holds_canvas {
                    body.height().max(needed)
                } else {
                    column.width.max(needed).clamp(least_height(), 1600.0_f32.max(needed))
                };
                let row = Rect::from_min_size(pos2(body.left(), *y - scroll_y), vec2(body.width(), height));
                laid.columns.push((side, column_index, row));

                let content = Rect::from_min_max(pos2(row.left(), row.top() + COLUMN_BAR), row.max);
                let entries: Vec<(f32, f32)> = open.iter().map(|index| {
                    let tabs = column.groups[*index].visible(shown);
                    let least = tabs.iter().map(|panel| panel.min_width()).fold(least_width(), f32::max)
                        + 2.0 * GROUP_INSET;
                    (column.groups[*index].weight, least)
                }).collect();
                let widths = share(content.width(), &entries);
                let holder = Holder::WorkspaceRow(side, column_index);
                let mut left = content.left();
                for (at, (group_index, width)) in open.iter().zip(&widths).enumerate() {
                    let piece = Rect::from_min_size(pos2(left, content.top()), vec2(*width, content.height()));
                    if let Some(group) = lay_group(holder, *group_index, &column.groups[*group_index], piece, shown) {
                        laid.groups.push(group);
                    }
                    left = piece.right();
                    if let Some(next) = open.get(at + 1) {
                        laid.splits.push(Split {
                            holder,
                            upper: *group_index,
                            lower: *next,
                            rect: Rect::from_center_size(pos2(left, content.center().y), vec2(6.0, content.height())),
                            span: content.width(),
                        });
                    }
                }
                laid.edges.push((side, column_index, Rect::from_center_size(
                    pos2(row.center().x, row.bottom()), vec2(row.width(), 6.0)
                )));
                *y += height + ROW_GAP;
            }
        };

        lay_columns(Side::Left, &self.left, &mut y, &mut laid);

        lay_columns(Side::Right, &self.right, &mut y, &mut laid);

        let bottom_groups: Vec<usize> = self.bottom.iter().enumerate()
            .filter(|(_, group)| group.current(shown).is_some())
            .map(|(index, _)| index).collect();
        if !bottom_groups.is_empty() {
            let height = self.bottom_height.max(BOTTOM_LEAST);
            let row = Rect::from_min_size(pos2(body.left(), y - scroll_y), vec2(body.width(), height));
            self.lay_row(&mut laid, Holder::Bottom, &bottom_groups, row, shown);
            laid.bottom = Some(row);
            y += height;
        } else {
            // No row follows the last one: no gap either.
            y -= ROW_GAP;
        }

        // The canvas is a tile like the others; where it sits is the work
        // area (nowhere, for a dock without one).
        laid.center = laid
            .groups
            .iter()
            .find(|group| group.active.canvas())
            .map_or(Rect::NOTHING, |group| group.body);
        laid.scroll_max = (y - body.top() - body.height()).max(0.0);
        laid
    }

    /// Lays everything out in `body`; `shown` says which palettes may show
    /// and `hide` (0 to 1) slides the columns out to their edges and the
    /// bottom row down.
    pub fn layout(&self, body: Rect, shown: &dyn Fn(P) -> bool, hide: f32) -> Laid<P> {
        set_screen(body.size());
        // The top row, across the whole window, while there is room.
        let open_row = |row: &[Group<P>]| -> Vec<usize> {
            row.iter()
                .enumerate()
                .filter(|(_, group)| group.current(shown).is_some())
                .map(|(index, _)| index)
                .collect()
        };
        // A row's open groups as icon groups, while it is folded.
        let row_icons = |row: &[Group<P>], open: &[usize]| -> Vec<Vec<P>> {
            open.iter().map(|at| row[*at].visible(shown)).collect()
        };
        let top_groups = open_row(&self.top);
        let mut top_row = None;
        let mut top_strip = None;
        let mut row_handles = Vec::new();
        let body = if !top_groups.is_empty() && body.height() > least_height() * 2.0 {
            let closed = self.row_hidden[Row::Top.index()];
            let folded = self.row_folded[Row::Top.index()];
            let height = if closed {
                HANDLE
            } else if folded {
                STRIP
            } else {
                self.top_height.min(body.height() - 200.0).max(24.0)
            };
            let top = body.top() - hide * height;
            let row = Rect::from_min_max(pos2(body.left(), top), pos2(body.right(), top + height));
            if closed {
                row_handles.push((Row::Top, row));
            } else if folded {
                top_strip = Some(IconStrip {
                    rect: row,
                    groups: row_icons(&self.top, &top_groups),
                });
            } else {
                top_row = Some(row);
            }
            Rect::from_min_max(pos2(body.left(), row.bottom()), body.max)
        } else {
            body
        };
        let open_groups = |column: &Column<P>| -> Vec<usize> {
            column
                .groups
                .iter()
                .enumerate()
                .filter(|(_, group)| group.current(shown).is_some())
                .map(|(index, _)| index)
                .collect()
        };
        let visible_tabs = |column: &Column<P>| -> Vec<P> {
            column
                .groups
                .iter()
                .flat_map(|group| group.visible(shown))
                .collect()
        };
        // Every column is as wide as people made it, at least as wide as
        // its palettes need.
        let width_of = |column: &Column<P>| -> f32 {
            visible_tabs(column)
                .iter()
                .map(|panel| panel.min_width())
                .fold(column.width, f32::max)
        };
        // Columns that show anything, and their widths. A closed side shows
        // nothing; a folded side keeps its anchored columns and folds the
        // rest into icons.
        let visible_groups = |column: &Column<P>| -> Vec<Vec<P>> {
            column
                .groups
                .iter()
                .map(|group| group.visible(shown))
                .filter(|tabs| !tabs.is_empty())
                .collect()
        };
        let mut sides: Vec<(Side, usize, f32, bool)> = Vec::new();
        let mut left_icon_groups: Vec<Vec<P>> = Vec::new();
        let mut folded_right: Vec<Vec<P>> = Vec::new();
        for side in [Side::Left, Side::Right] {
            if self.hidden[side.index()] {
                continue;
            }
            for (index, column) in self.columns(side).iter().enumerate() {
                if open_groups(column).is_empty() {
                    continue;
                }
                if self.folded[side.index()] && !column.anchored() {
                    let into = if side == Side::Left {
                        &mut left_icon_groups
                    } else {
                        &mut folded_right
                    };
                    into.extend(visible_groups(column));
                } else {
                    sides.push((side, index, width_of(column), true));
                }
            }
        }
        let mut icon_groups: Vec<Vec<P>> = if self.hidden[1] {
            Vec::new()
        } else {
            self.icon_groups()
                .into_iter()
                .map(|group| group.into_iter().filter(|panel| shown(*panel)).collect())
                .filter(|group: &Vec<P>| !group.is_empty())
                .collect()
        };
        icon_groups.extend(folded_right);
        // Too narrow: the widest columns collapse to icons (never the
        // anchored ones).
        loop {
            let used: f32 = sides
                .iter()
                .filter(|(_, _, _, open)| *open)
                .map(|(_, _, width, _)| width)
                .sum();
            let strip = if icon_groups.is_empty() { 0.0 } else { STRIP }
                + if left_icon_groups.is_empty() {
                    0.0
                } else {
                    STRIP
                };
            if used + strip + least_width() <= body.width() {
                break;
            }
            let widest = sides
                .iter_mut()
                .filter(|(side, index, _, open)| *open && !self.columns(*side)[*index].anchored())
                .max_by(|a, b| a.2.total_cmp(&b.2));
            let Some(widest) = widest else {
                break;
            };
            widest.3 = false;
            icon_groups.extend(visible_groups(&self.columns(widest.0)[widest.1]));
        }
        if self.fill_width {
            let used: f32 = sides
                .iter()
                .filter(|(_, _, _, open)| *open)
                .map(|(_, _, width, _)| width)
                .sum();
            let strip = if icon_groups.is_empty() { 0.0 } else { STRIP }
                + if left_icon_groups.is_empty() {
                    0.0
                } else {
                    STRIP
                };
            let handles = [self.hidden[0], self.hidden[1]]
                .iter()
                .filter(|hidden| **hidden)
                .count() as f32
                * HANDLE;
            let spare = body.width() - used - strip - handles;
            if spare > 0.0 {
                let target = sides
                    .iter()
                    .rposition(|(side, _, _, open)| *open && *side == Side::Right)
                    .or_else(|| sides.iter().rposition(|(_, _, _, open)| *open));
                if let Some(at) = target {
                    sides[at].2 += spare;
                }
            }
        }
        let icons: Vec<P> = icon_groups.iter().flatten().copied().collect();
        let left_icons: Vec<P> = left_icon_groups.iter().flatten().copied().collect();
        let open = |side: Side| -> Vec<(usize, f32)> {
            sides
                .iter()
                .filter(|(found, _, _, open)| *found == side && *open)
                .map(|(_, index, width, _)| (*index, *width))
                .collect()
        };
        let (left, right) = (open(Side::Left), open(Side::Right));
        // A folded side keeps its strip, even empty, for its arrows.
        let strip_width = if icons.is_empty() && !(self.folded[1] && !self.hidden[1]) {
            0.0
        } else {
            STRIP
        };
        let left_strip_width = if self.folded[0] && !self.hidden[0] {
            STRIP
        } else {
            0.0
        };
        let left_handle = if self.hidden[0] { HANDLE } else { 0.0 };
        let right_handle = if self.hidden[1] { HANDLE } else { 0.0 };
        let left_total: f32 = left.iter().map(|(_, width)| width).sum::<f32>() + left_strip_width;
        let right_total: f32 = right.iter().map(|(_, width)| width).sum::<f32>() + strip_width;
        let mut laid = Laid {
            groups: Vec::new(),
            workspace: false,
            scroll_max: 0.0,
            columns: Vec::new(),
            splits: Vec::new(),
            edges: Vec::new(),
            strip: None,
            icons,
            left_strip: None,
            left_icons,
            handles: Vec::new(),
            top: top_row,
            bottom: None,
            center: body,
            icon_groups,
            left_icon_groups,
            top_strip,
            bottom_strip: None,
            row_handles,
        };
        if let Some(row) = top_row {
            self.lay_row(&mut laid, Holder::Top, &top_groups, row, shown);
        }
        if self.hidden[0] {
            laid.handles.push((
                Side::Left,
                Rect::from_min_max(body.min, pos2(body.left() + HANDLE, body.bottom())),
            ));
        }
        if self.hidden[1] {
            laid.handles.push((
                Side::Right,
                Rect::from_min_max(pos2(body.right() - HANDLE, body.top()), body.max),
            ));
        }
        let place_column = |laid: &mut Laid<P>, side: Side, index: usize, rect: Rect| {
            let column = &self.columns(side)[index];
            laid.columns.push((side, index, rect));
            let rect = Rect::from_min_max(pos2(rect.left(), rect.top() + COLUMN_BAR), rect.max);
            let groups = open_groups(column);
            let entries: Vec<(f32, f32)> = groups
                .iter()
                .map(|at| {
                    let group = &column.groups[*at];
                    let tabs = group.visible(shown);
                    let least = tabs.iter().map(|tab| tab.min_height()).fold(0.0, f32::max)
                        + if has_header(&tabs) { TAB_STRIP } else { 0.0 };
                    (group.weight, least)
                })
                .collect();
            let heights = share(rect.height(), &entries);
            let holder = Holder::Column(side, index);
            let mut top = rect.top();
            for (at, (group, height)) in groups.iter().zip(&heights).enumerate() {
                let piece =
                    Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), *height));
                if let Some(found) = lay_group(holder, *group, &column.groups[*group], piece, shown)
                {
                    laid.groups.push(found);
                }
                top = piece.bottom();
                if let Some(lower) = groups.get(at + 1) {
                    laid.splits.push(Split {
                        holder,
                        upper: *group,
                        lower: *lower,
                        rect: Rect::from_center_size(
                            pos2(rect.center().x, top),
                            vec2(rect.width(), 6.0),
                        ),
                        span: rect.height(),
                    });
                }
            }
            // Every column resizes; a tool strip grows into more columns.
            let x = match side {
                Side::Left => rect.right(),
                Side::Right => rect.left(),
            };
            laid.edges.push((
                side,
                index,
                Rect::from_center_size(pos2(x, rect.center().y), vec2(6.0, rect.height())),
            ));
        };
        let mut x = body.left() + left_handle - hide * left_total;
        if left_strip_width > 0.0 {
            laid.left_strip = Some(Rect::from_min_max(
                pos2(x, body.top()),
                pos2(x + STRIP, body.bottom()),
            ));
            x += STRIP;
        }
        for (index, width) in &left {
            let rect = Rect::from_min_max(pos2(x, body.top()), pos2(x + width, body.bottom()));
            place_column(&mut laid, Side::Left, *index, rect);
            x = rect.right();
        }
        let center_left = x;
        let mut x = body.right() - right_handle + hide * right_total;
        if strip_width > 0.0 {
            laid.strip = Some(Rect::from_min_max(
                pos2(x - STRIP, body.top()),
                pos2(x, body.bottom()),
            ));
            x -= STRIP;
        }
        for (index, width) in &right {
            let rect = Rect::from_min_max(pos2(x - width, body.top()), pos2(x, body.bottom()));
            place_column(&mut laid, Side::Right, *index, rect);
            x = rect.left();
        }
        laid.center = Rect::from_min_max(
            pos2(center_left, body.top()),
            pos2(x.max(center_left), body.bottom()),
        );
        // The bottom row, under the work area, while there is room.
        let center = laid.center;
        let bottom: Vec<usize> = self
            .bottom
            .iter()
            .enumerate()
            .filter(|(_, group)| group.current(shown).is_some())
            .map(|(index, _)| index)
            .collect();
        let at_bottom = |height: f32| {
            let top = center.bottom() - height * (1.0 - hide);
            Rect::from_min_max(pos2(center.left(), top), pos2(center.right(), top + height))
        };
        let closed = self.row_hidden[Row::Bottom.index()];
        let folded = self.row_folded[Row::Bottom.index()];
        if bottom.is_empty() || center.width() <= least_width() {
            // No row.
        } else if closed || folded {
            // A thin bar that opens the row again, or its icons.
            if center.height() > STRIP + least_height() {
                let bar = at_bottom(if closed { HANDLE } else { STRIP });
                if closed {
                    laid.row_handles.push((Row::Bottom, bar));
                } else {
                    laid.bottom_strip = Some(IconStrip {
                        rect: bar,
                        groups: row_icons(&self.bottom, &bottom),
                    });
                }
                laid.center.max.y = bar.top();
            }
        } else if center.height() > least_height() * 2.0 {
            let height = self
                .bottom_height
                .min((center.height() - least_height()).max(least_height()))
                .max(least_height());
            let row = at_bottom(height);
            self.lay_row(&mut laid, Holder::Bottom, &bottom, row, shown);
            laid.bottom = Some(row);
            laid.center.max.y = row.top();
        }
        laid
    }

    /// The groups `open` of a row (top or bottom) side by side in `row`,
    /// sharing its width by weight, and the lines between them.
    pub(super) fn lay_row(
        &self,
        laid: &mut Laid<P>,
        holder: Holder,
        open: &[usize],
        row: Rect,
        shown: &dyn Fn(P) -> bool,
    ) {
        let groups = match holder {
            Holder::Top => &self.top,
            _ => &self.bottom,
        };
        let entries: Vec<(f32, f32)> = open
            .iter()
            .map(|at| {
                let least = groups[*at]
                    .tabs
                    .iter()
                    .map(|tab| tab.min_width())
                    .fold(least_width(), f32::max)
                    .min(120.0);
                (groups[*at].weight, least)
            })
            .collect();
        let widths = share(row.width(), &entries);
        let mut left = row.left();
        for (at, (group, width)) in open.iter().zip(&widths).enumerate() {
            let piece = Rect::from_min_size(pos2(left, row.top()), vec2(*width, row.height()));
            if let Some(found) = lay_group(holder, *group, &groups[*group], piece, shown) {
                laid.groups.push(found);
            }
            left = piece.right();
            if let Some(next) = open.get(at + 1) {
                laid.splits.push(Split {
                    holder,
                    upper: *group,
                    lower: *next,
                    rect: Rect::from_center_size(
                        pos2(left, row.center().y),
                        vec2(6.0, row.height()),
                    ),
                    span: row.width(),
                });
            }
        }
    }
}

/// Turns the wheel over `body` into a scroll of a vertical strip (see
/// [`DockLayout::layout_vertical_strip`]): `scroll_y` moves and stays within
/// `0..=scroll_max`. The wheel is taken here, before anything under it
/// sees it. Returns `true` when the strip moved, so the caller lays it out
/// again.
pub fn strip_wheel(ui: &Ui, body: Rect, scroll_y: &mut f32, scroll_max: f32) -> bool {
    let hovered = ui
        .input(|input| input.pointer.hover_pos())
        .is_some_and(|point| body.contains(point));
    if !hovered {
        *scroll_y = (*scroll_y).clamp(0.0, scroll_max.max(0.0));
        return false;
    }
    let delta = ui.input_mut(|input| std::mem::take(&mut input.smooth_scroll_delta.y));
    if delta == 0.0 {
        return false;
    }
    *scroll_y = (*scroll_y - delta).clamp(0.0, scroll_max.max(0.0));
    true
}

/// A thin, draggable scroll bar down the right of `body` for a vertical
/// strip: the thumb is the visible fraction of the whole strip. Drawn
/// only when there is something to scroll; `salt` keeps its id apart from
/// other strips'.
pub fn strip_scrollbar(
    ui: &mut Ui,
    body: Rect,
    scroll_y: &mut f32,
    scroll_max: f32,
    theme: &Theme,
    salt: &str,
) {
    if scroll_max <= 0.0 {
        return;
    }
    let track = Rect::from_min_max(
        pos2(body.right() - 7.0, body.top() + 4.0),
        pos2(body.right() - 3.0, body.bottom() - 4.0),
    );
    let content = body.height() + scroll_max;
    let thumb_height = (track.height() * body.height() / content).clamp(24.0, track.height());
    let travel = (track.height() - thumb_height).max(0.0);
    let thumb_top = track.top() + travel * (*scroll_y / scroll_max).clamp(0.0, 1.0);
    let thumb = Rect::from_min_size(
        pos2(track.left(), thumb_top),
        vec2(track.width(), thumb_height),
    );
    ui.painter().rect_filled(track, 2.0, theme.void);
    ui.painter().rect_filled(thumb, 2.0, theme.border_active);
    let response = ui.interact(
        track,
        Id::unique(("sue-dock-scrollbar", salt)),
        Sense::click_and_drag(),
    );
    if (response.dragged() || response.clicked())
        && let Some(point) = ui.input(|input| input.pointer.interact_pos())
    {
        let fraction = ((point.y - track.top() - thumb_height * 0.5) / travel.max(1.0))
            .clamp(0.0, 1.0);
        *scroll_y = fraction * scroll_max;
    }
}
