//! Running what a bar item does, and saving the bars.

use super::*;

/// The tool command whose key picks `tool` (`tool.eraser` for the
/// eraser, `tool.pen` for the pen and the pencil), if one has.
#[must_use]
pub(crate) fn tool_command(tool: Tool) -> Option<&'static str> {
    let key = tool.key()?.to_string();
    crate::commands::registry()
        .iter()
        .find(|command| command.name.starts_with("tool.") && command.chords == key)
        .map(|command| command.name)
}

impl WorkspaceBar {
    /// Takes `line` if it is one of the command bar's or Quick Access's.
    pub(crate) fn read(&mut self, line: &str) {
        if line == BAR_WORD {
            self.bar = Some(Vec::new());
        } else if line == QUICK_WORD {
            self.quick = Some(Vec::new());
        } else if let Some(item) = line.strip_prefix(&format!("{BAR_WORD} "))
            && let Some(lines) = self.bar.as_mut()
        {
            lines.push(item.to_owned());
        } else if let Some(item) = line.strip_prefix(&format!("{QUICK_WORD} "))
            && let Some(lines) = self.quick.as_mut()
        {
            lines.push(item.to_owned());
        }
    }

    /// Gives `paint` the bar and Quick Access the workspace held. A
    /// workspace kept before it held them leaves them as they are.
    pub(crate) fn apply(self, paint: &mut SuePaint) {
        if let Some(lines) = self.bar {
            let mut text = vec![BAR_HEADER.to_owned()];
            text.extend(lines);
            if let Some(bar) = bar_from(&text.join("\n")) {
                paint.bar = bar;
            }
        }
        if let Some(lines) = self.quick {
            let mut text = vec![QUICK_HEADER.to_owned()];
            text.extend(lines);
            if let Some(quick) = quick_from(&text.join("\n")) {
                paint.quick_access = quick;
            }
        }
    }

}

impl SuePaint {
    /// Reads the command bar from `command_bar.txt` and Quick Access from
    /// `quick_access.txt` in `folder`.
    pub(crate) fn load_command_bar(&mut self, folder: Option<&Path>) {
        if let Some(bar) = read(folder, COMMAND_BAR_FILE).and_then(|text| bar_from(&text)) {
            self.bar = bar;
        }
        if let Some(quick) = read(folder, QUICK_ACCESS_FILE).and_then(|text| quick_from(&text)) {
            self.quick_access = quick;
        }
    }

    /// Keeps the command bar and Quick Access in their files in `folder`.
    pub(crate) fn save_command_bar(&self, folder: Option<&Path>) -> Result<(), String> {
        write(folder, COMMAND_BAR_FILE, &bar_text(&self.bar))
            .and_then(|()| write(folder, QUICK_ACCESS_FILE, &quick_text(&self.quick_access)))
    }

    /// Keeps the command bar and Quick Access now, after a change made on
    /// them.
    pub(crate) fn save_bars(&self, cx: &mut AppletContext<'_>) {
        let folder = crate::colorsets::folder(cx);
        if let Err(error) = self.save_command_bar(folder.as_deref()) {
            cx.fail(tr!("cannot-keep-the-palettes-settings", error = error));
        }
    }

    /// The command bar's and Quick Access's lines of a workspace.
    pub(crate) fn bar_workspace_lines(&self) -> Vec<String> {
        let mut lines = vec![BAR_WORD.to_owned()];
        let bar = bar_text(&self.bar);
        lines.extend(bar.lines().skip(1).map(|line| format!("{BAR_WORD} {line}")));
        lines.push(QUICK_WORD.to_owned());
        let quick = quick_text(&self.quick_access);
        lines.extend(
            quick
                .lines()
                .skip(1)
                .map(|line| format!("{QUICK_WORD} {line}")),
        );
        lines
    }

    /// Does what a button does.
    pub(crate) fn run_item(&mut self, item: &Item, cx: &mut AppletContext<'_>) {
        match item {
            Item::Command(command) if command == PALETTE_COMMAND => {
                cx.request(sue_wm::ShellRequest::Palette);
            }
            Item::Command(command) => self.run(command, cx),
            Item::Tool(tool) => self.toolbox.pick(*tool),
            Item::SubTool(tool, name) => {
                if let Some(index) = self.sub_tool_index(*tool, name) {
                    self.toolbox.pick(*tool);
                    self.toolbox.pick_sub(*tool, index);
                }
            }
            Item::Color(rgb) => self.set_drawing_color(*rgb),
            Item::AutoAction(name) => {
                if let Some(index) = self.auto.sets.iter().position(|set| &set.name == name) {
                    self.play_auto(index, cx);
                }
            }
            // A popup opens where its button is drawn; a group runs its
            // first item; a line does nothing.
            Item::Group(members) => {
                if let Some(first) = members.first() {
                    let first = first.item.clone();
                    self.run_item(&first, cx);
                }
            }
            Item::Popup(_) | Item::Separator => {}
        }
    }

    /// Where the sub tool `name` of `tool` is among its sub tools now.
    pub(super) fn sub_tool_index(&self, tool: Tool, name: &str) -> Option<usize> {
        self.toolbox
            .subs(tool)
            .iter()
            .position(|sub| sub.name == name)
    }

    /// Whether a button can be pressed now, and whether it is on.
    pub(crate) fn item_state(&self, item: &Item, cx: &AppletContext<'_>) -> (bool, bool) {
        match item {
            Item::Command(command) if command == PALETTE_COMMAND => (true, false),
            Item::Command(command) => {
                let state = self.state(command, &sue_wm::Facts::of(cx));
                (state.enabled, state.checked == Some(true))
            }
            Item::Tool(tool) => (true, self.toolbox.tool() == *tool),
            Item::SubTool(tool, name) => match self.sub_tool_index(*tool, name) {
                Some(index) => (
                    true,
                    self.toolbox.tool() == *tool && self.toolbox.picked(*tool) == index,
                ),
                None => (false, false),
            },
            Item::Color(rgb) => (true, self.drawing_color() == *rgb),
            Item::AutoAction(name) => (self.auto.sets.iter().any(|set| &set.name == name), false),
            Item::Group(members) => members
                .first()
                .map_or((false, false), |first| self.item_state(&first.item, cx)),
            Item::Popup(_) | Item::Separator => (true, false),
        }
    }

    /// The key that runs `item` now, as menus show it (`Ctrl+Z`); empty
    /// for none.
    pub(crate) fn item_keys(&self, item: &Item, cx: &AppletContext<'_>) -> String {
        let command = match item {
            Item::Command(command) => command.as_str(),
            // A tool's key is the one of its tool command (E for the
            // eraser), as people set it in Shortcut Settings.
            Item::Tool(tool) => match tool_command(*tool) {
                Some(command) => command,
                None => return String::new(),
            },
            _ => return String::new(),
        };
        crate::key_lookup::keys_with_menus(&self.menus, command, cx.rice())
    }

    /// Takes a shared command bar or Quick Access file (Import in their
    /// settings): `true` when `purpose` was one of theirs.
    pub(crate) fn bar_picked(
        &mut self,
        purpose: &str,
        path: &Path,
        cx: &mut AppletContext<'_>,
    ) -> bool {
        match purpose {
            "bar-import" | "quick-import" => {
                match sue_platform::fs::read_to_string(path) {
                    Ok(text) => {
                        let read = if purpose == "bar-import" {
                            bar_from(&text).map(|bar| self.bar = bar)
                        } else {
                            quick_from(&text).map(|quick| self.quick_access = quick)
                        };
                        if read.is_some() {
                            self.save_bars(cx);
                        } else {
                            cx.fail(tr!("not-a-bar-file"));
                        }
                    }
                    Err(error) => cx.fail(tr!("cannot-read-it", error = error)),
                }
                true
            }
            "bar-export" | "quick-export" => {
                let text = if purpose == "bar-export" {
                    bar_text(&self.bar)
                } else {
                    quick_text(&self.quick_access)
                };
                match sue_platform::fs::write(path, text) {
                    Ok(()) => cx.saved(path, tr!("command-bar-file")),
                    Err(error) => cx.fail(tr!("cannot-write-it", error = error.to_string())),
                }
                true
            }
            _ => false,
        }
    }

    /// The buttons of `holder`.
    #[must_use]
    pub(crate) fn holder_items(&self, holder: Holder) -> &[Slot] {
        match holder {
            Holder::CommandBar => &self.bar.items,
            Holder::QuickAccess(set) => self
                .quick_access
                .sets
                .get(set)
                .map_or(&[], |set| set.items.as_slice()),
        }
    }

    /// The buttons of `holder`, to change.
    pub(crate) fn holder_items_mut(&mut self, holder: Holder) -> Option<&mut Vec<Slot>> {
        match holder {
            Holder::CommandBar => Some(&mut self.bar.items),
            Holder::QuickAccess(set) => self
                .quick_access
                .sets
                .get_mut(set)
                .map(|set| &mut set.items),
        }
    }

    /// How buttons of `holder` move.
    #[must_use]
    pub(crate) fn holder_reorder(&self, holder: Holder) -> Reorder {
        match holder {
            Holder::CommandBar => self.bar.reorder,
            Holder::QuickAccess(_) => self.quick_access.reorder,
        }
    }

    /// Sets how buttons of `holder` move.
    pub(crate) fn set_holder_reorder(&mut self, holder: Holder, reorder: Reorder) {
        match holder {
            Holder::CommandBar => self.bar.reorder = reorder,
            Holder::QuickAccess(_) => self.quick_access.reorder = reorder,
        }
    }

    /// `true` while the dock draws `palette` itself: showing, and the tab
    /// in front of its group (or floating, in a window, or opened beside
    /// the strip). A palette behind another tab or out of the layout is
    /// not drawn, so a button may pop it up.
    #[must_use]
    pub(crate) fn palette_drawn(&self, palette: Palette) -> bool {
        if !self.palette_showing(palette) {
            return false;
        }
        let dock = &self.dock;
        let groups = dock
            .left
            .iter()
            .chain(&dock.right)
            .flat_map(|column| &column.groups)
            .chain(&dock.top)
            .chain(&dock.bottom);
        let mut docked = false;
        for group in groups {
            if let Some(place) = group.tabs.iter().position(|tab| *tab == palette) {
                docked = true;
                let shown = |tab: &&Palette| tab.shown(&self.panels);
                let front = group
                    .tabs
                    .get(group.active)
                    .filter(shown)
                    .or_else(|| group.tabs.iter().find(shown));
                if front.is_some_and(|tab| *tab == group.tabs[place]) {
                    return true;
                }
            }
        }
        // Not in a column or row: floating, in a window or popped out.
        !docked
    }

}

/// Window, Quick Access, New Set (its palette menu): a new empty set,
/// shown.
pub(crate) fn new_quick_set(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: sue_wm::Call<'_>) {
    paint.quick_access.add_set();
    paint.save_bars(cx);
}

/// Delete Set: the set showing goes; the last one stays.
pub(crate) fn delete_quick_set(
    paint: &mut SuePaint,
    cx: &mut AppletContext<'_>,
    _: sue_wm::Call<'_>,
) {
    if paint.quick_access.delete_set() {
        paint.save_bars(cx);
    }
}

/// Delete Set works while there is more than one set.
pub(crate) fn delete_quick_set_state(
    paint: &SuePaint,
    _: &sue_wm::Facts<'_>,
    _: sue_wm::Call<'_>,
) -> sue_wm::ItemState {
    if paint.quick_access.sets.len() > 1 {
        sue_wm::ItemState::on()
    } else {
        sue_wm::ItemState::off()
    }
}

/// Quick Access Settings: the settings dialog, for the set showing.
pub(crate) fn quick_access_settings(
    paint: &mut SuePaint,
    _: &mut AppletContext<'_>,
    _: sue_wm::Call<'_>,
) {
    paint.dialog = Some(crate::dialogs::Dialog::CommandBar(
        crate::dialogs::BarDialog::new(crate::dialogs::BarTarget::QuickAccess),
    ));
}

/// Where the command bar's button `index` was drawn in the last frame of
/// `ctx`: for the snapshots, which click it.
#[must_use]
pub fn bar_button_rect(ctx: &egui::Context, index: usize) -> Option<egui::Rect> {
    let id = egui::Id::unique(("sue-paint-bar-button", Holder::CommandBar, index));
    ctx.read_response(id).map(|response| response.rect)
}

impl SuePaint {
    /// The routes of the snapshots: `bar/sample` puts a button of every
    /// kind on the command bar; `bar/icons/<n>`, `bar/group/<n>` and
    /// `bar/popup/<n>` open the popover of its button `n`; `bar/close`
    /// closes it, and `bar/default` puts Sue Paint's own buttons back.
    pub(crate) fn bar_navigate(&mut self, route: &str) -> bool {
        let rest = route.strip_prefix("bar/").unwrap_or(route);
        let open = |kind| {
            rest.rsplit('/')
                .next()
                .and_then(|index| index.parse::<usize>().ok())
                .map(|index| (kind, Holder::CommandBar, index, egui::Rect::NOTHING))
        };
        match rest {
            "sample" => {
                let mut items = Bar::default().items;
                items.extend([
                    Slot::of(Item::Separator),
                    Slot::of(Item::Tool(Tool::Pen)),
                    Slot::of(Item::Tool(Tool::Eraser)),
                    Slot::of(Item::SubTool(Tool::Pen, "G-pen".to_owned())),
                    Slot::of(Item::Popup(Palette::ColorSlider)),
                    Slot::of(Item::Separator),
                    Slot::of(Item::Color([0x1d, 0x1d, 0x1f])),
                    Slot::of(Item::Group(vec![
                        Slot::of(Item::Color([0xd6, 0x45, 0x45])),
                        Slot::of(Item::Color([0x3a, 0x7b, 0xd5])),
                    ])),
                ]);
                if let Some(first) = self.auto.sets.first() {
                    items.push(Slot::of(Item::AutoAction(first.name.clone())));
                }
                self.bar.items = items;
                true
            }
            "default" => {
                self.bar = Bar::default();
                self.bar_ui.open = None;
                true
            }
            "close" => {
                self.bar_ui.open = None;
                true
            }
            icons if icons.starts_with("icons/") => {
                self.bar_ui.open = open(Popover::Icon);
                true
            }
            group if group.starts_with("group/") => {
                self.bar_ui.open = open(Popover::Group);
                true
            }
            popup if popup.starts_with("popup/") => {
                self.bar_ui.open = open(Popover::Palette);
                true
            }
            _ => false,
        }
    }
}
