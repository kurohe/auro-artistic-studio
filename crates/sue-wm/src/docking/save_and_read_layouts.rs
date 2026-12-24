//! Layouts as lines of text.

use super::*;

impl<P: DockPanel> DockLayout<P> {
    // ----- Lines ------------------------------------------------------------

    /// The layout as lines of text: each column with its width and groups,
    /// the top and bottom rows, the floating palettes, those in windows of
    /// their own, the collapsed ones, the folded and closed sides and rows,
    /// which collapsed palettes share an icon group and which palettes
    /// were closed for good. A group reads `weight:key+key@active`.
    #[must_use]
    pub fn to_lines(&self) -> Vec<String> {
        let group = |group: &Group<P>| {
            let keys: Vec<&str> = group.tabs.iter().map(|tab| tab.key()).collect();
            let active = if group.active > 0 {
                format!("@{}", group.active)
            } else {
                String::new()
            };
            format!("{}:{}{active}", group.weight, keys.join("+"))
        };
        let mut out = Vec::new();
        for side in [Side::Left, Side::Right] {
            for column in self.columns(side) {
                let groups: Vec<String> = column.groups.iter().map(group).collect();
                out.push(format!(
                    "column {} {} {}",
                    side.name(),
                    column.width,
                    groups.join(" ")
                ));
            }
        }
        for (name, height, row) in [
            ("top", self.top_height, &self.top),
            ("bottom", self.bottom_height, &self.bottom),
        ] {
            let groups: Vec<String> = row.iter().map(group).collect();
            out.push(
                format!("{name} {height} {}", groups.join(" "))
                    .trim_end()
                    .to_owned(),
            );
        }
        for (name, list) in [("float", &self.floating), ("window", &self.windows)] {
            for (panel, rect) in list {
                out.push(format!(
                    "{name} {} {} {} {} {}",
                    rect.min.x,
                    rect.min.y,
                    rect.width(),
                    rect.height(),
                    panel.key()
                ));
            }
        }
        for panel in &self.iconized {
            out.push(format!("icon {}", panel.key()));
        }
        for side in [Side::Left, Side::Right] {
            if self.folded[side.index()] {
                out.push(format!("fold {}", side.name()));
            }
            if self.hidden[side.index()] {
                out.push(format!("hide {}", side.name()));
            }
        }
        // Lines older readers skip: their palettes still read as above.
        for row in [Row::Top, Row::Bottom] {
            if self.row_folded[row.index()] {
                out.push(format!("fold {}", row.name()));
            }
            if self.row_hidden[row.index()] {
                out.push(format!("hide {}", row.name()));
            }
        }
        for panel in &self.iconized {
            if self.icon_joined.contains(panel) {
                out.push(format!("icon-join {}", panel.key()));
            }
        }
        for panel in &self.closed {
            out.push(format!("close {}", panel.key()));
        }
        out
    }

    /// A layout from [`Self::to_lines`], or from the older lines that
    /// named one palette per group (`left 236 Title=0.44,Title=0.3`, and
    /// `timeline` for the bottom's height). Lines it does not know are
    /// skipped, and palettes it lacks go where the default layout has
    /// them. `None` when no palette is placed or closed.
    #[must_use]
    pub fn from_lines(lines: &[String]) -> Option<Self> {
        Self::from_lines_with(lines, &P::default_layout())
    }

    /// [`Self::from_lines`], with the palettes the lines lack put where
    /// `model` (the layout of the style in use) has them.
    #[must_use]
    pub fn from_lines_with(lines: &[String], model: &Self) -> Option<Self> {
        let mut dock = Self::empty();
        let mut joined: Vec<P> = Vec::new();
        let group = |text: &str| -> Option<Group<P>> {
            let (weight, rest) = text.split_once(':')?;
            let (keys, active) = match rest.split_once('@') {
                Some((keys, active)) => (keys, active.parse().unwrap_or(0)),
                None => (rest, 0),
            };
            let tabs: Vec<P> = keys.split('+').filter_map(P::named).collect();
            (!tabs.is_empty()).then(|| Group {
                active: active.min(tabs.len() - 1),
                tabs,
                weight: weight.parse().unwrap_or(1.0),
            })
        };
        for line in lines {
            let mut words = line.splitn(3, ' ');
            match (words.next(), words.next(), words.next()) {
                (Some("column"), Some(side @ ("left" | "right")), Some(rest)) => {
                    let mut parts = rest.split(' ');
                    let width = parts.next().and_then(|width| width.parse().ok());
                    let groups: Vec<Group<P>> = parts.filter_map(group).collect();
                    if groups.is_empty() {
                        continue;
                    }
                    let column = Column {
                        groups,
                        width: width.unwrap_or(260.0),
                    };
                    if side == "left" {
                        dock.left.push(column);
                    } else {
                        dock.right.push(column);
                    }
                }
                (Some("bottom"), Some(height), rest) => {
                    if let Ok(height) = height.parse() {
                        dock.bottom_height = height;
                    }
                    dock.bottom
                        .extend(rest.unwrap_or("").split(' ').filter_map(group));
                }
                (Some("top"), Some(height), rest) => {
                    if let Ok(height) = height.parse() {
                        dock.top_height = height;
                    }
                    dock.top
                        .extend(rest.unwrap_or("").split(' ').filter_map(group));
                }
                // Before tabs: one palette per group, by title.
                (Some(side @ ("left" | "right")), Some(width), Some(palettes)) => {
                    let groups: Vec<Group<P>> = palettes
                        .split(',')
                        .filter_map(|entry| {
                            let (title, weight) = entry.split_once('=')?;
                            Some(Group::one(P::named(title)?, weight.parse().ok()?))
                        })
                        .collect();
                    if groups.is_empty() {
                        continue;
                    }
                    let column = Column {
                        groups,
                        width: width.parse().unwrap_or(260.0),
                    };
                    if side == "left" {
                        dock.left.push(column);
                    } else {
                        dock.right.push(column);
                    }
                }
                (Some(what @ ("float" | "window")), Some(x), Some(rest)) => {
                    let parts: Vec<&str> = rest.splitn(4, ' ').collect();
                    if let ([y, w, h, name], Ok(x)) = (parts.as_slice(), x.parse::<f32>())
                        && let (Ok(y), Ok(w), Ok(h), Some(panel)) = (
                            y.parse::<f32>(),
                            w.parse::<f32>(),
                            h.parse::<f32>(),
                            P::named(name),
                        )
                    {
                        // Nothing floats any more: an old layout's floating
                        // and windowed palettes are put where the model has
                        // them, with the ones left unplaced.
                        let _ = (what, panel, Rect::from_min_size(pos2(x, y), vec2(w, h)));
                    }
                }
                (Some("icon"), Some(first), rest) => {
                    let name =
                        rest.map_or_else(|| first.to_owned(), |rest| format!("{first} {rest}"));
                    if let Some(panel) = P::named(&name) {
                        dock.iconized.push(panel);
                    }
                }
                (Some("timeline"), Some(height), None) => {
                    if let Ok(height) = height.parse() {
                        dock.bottom_height = height;
                    }
                }
                (Some(what @ ("fold" | "hide")), Some(side @ ("left" | "right")), None) => {
                    let at = usize::from(side == "right");
                    if what == "fold" {
                        dock.folded[at] = true;
                    } else {
                        dock.hidden[at] = true;
                    }
                }
                (Some(what @ ("fold" | "hide")), Some(row @ ("top" | "bottom")), None) => {
                    let at = usize::from(row == "bottom");
                    if what == "fold" {
                        dock.row_folded[at] = true;
                    } else {
                        dock.row_hidden[at] = true;
                    }
                }
                (Some("icon-join"), Some(name), None) => joined.extend(P::named(name)),
                (Some("close"), Some(name), None) => {
                    if let Some(panel) = P::named(name)
                        && !dock.closed.contains(&panel)
                    {
                        dock.closed.push(panel);
                    }
                }
                _ => {}
            }
        }
        let placed = !dock.left.is_empty()
            || !dock.right.is_empty()
            || !dock.top.is_empty()
            || !dock.bottom.is_empty()
            || !dock.floating.is_empty()
            || !dock.windows.is_empty()
            || !dock.iconized.is_empty()
            || !dock.closed.is_empty();
        // A palette both placed and closed (a hand-edited file) is placed.
        let placed_too: Vec<P> = dock
            .closed
            .iter()
            .copied()
            .filter(|panel| dock.has(*panel))
            .collect();
        dock.closed.retain(|panel| !placed_too.contains(panel));
        dock.icon_joined = joined;
        dock.tidy_icons();
        dock.fill_missing_from(model);
        placed.then_some(dock)
    }
}
