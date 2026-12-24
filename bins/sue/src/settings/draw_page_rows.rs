impl Settings {
    fn item(&mut self, ui: &mut Ui, item: &SettingsItem, needle: &str, cx: &mut AppletContext<'_>) {
        let theme = cx.theme.clone();
        match item {
            SettingsItem::Param(_) | SettingsItem::Section(_) => {
                let entries: Vec<RiceEntry> = entries_of(cx.rice(), item)
                    .into_iter()
                    .filter(|entry| matches(entry, needle, &self.words))
                    .cloned()
                    .collect();
                for entry in entries {
                    self.param_row(ui, &entry, cx);
                }
            }
            SettingsItem::Fact(id) if needle.is_empty() => {
                if let Some((label, value)) = cx.catalog.facts.get(id).cloned() {
                    ui.horizontal_wrapped(|ui| {
                        words(ui, &label, TextRole::Body, true, &theme);
                        words(ui, &value, TextRole::Body, false, &theme);
                    });
                    ui.add_space(theme.space(Space::S3));
                }
            }
            SettingsItem::Note(text) if needle.is_empty() => {
                words(ui, text, TextRole::Body, true, &theme);
                ui.add_space(theme.space(Space::S3));
            }
            SettingsItem::Table(id) if needle.is_empty() => {
                if let Some(table) = cx.catalog.tables.get(id).cloned() {
                    if table.rows.is_empty() {
                        words(ui, &table.empty, TextRole::Body, true, &theme);
                    } else {
                        egui::Grid::new(("sue-table", id.as_str()))
                            .striped(false)
                            .spacing([theme.space(Space::S6), theme.space(Space::S2)])
                            .show(ui, |ui| {
                                for column in &table.columns {
                                    ui::heading(ui, column, &theme);
                                }
                                ui.end_row();
                                for row in &table.rows {
                                    for cell in row {
                                        words(ui, cell, TextRole::Body, false, &theme);
                                    }
                                    ui.end_row();
                                }
                            });
                    }
                    ui.add_space(theme.space(Space::S3));
                }
            }
            SettingsItem::Actions(buttons) if needle.is_empty() => {
                ui.horizontal_wrapped(|ui| {
                    for button in buttons {
                        let response = ui::button(
                            ("sue-settings-action", button.command.as_str()),
                            &button.label,
                        )
                        .show(ui, &theme);
                        if ui::tooltip(response, &Tip::new(&button.label), &theme).clicked() {
                            match &button.applet {
                                // A studio's own dialog: over the studio,
                                // with Settings out of the way.
                                Some(applet) => {
                                    if let Ok(applet) = sue_wm::AppletId::new(applet) {
                                        cx.request(ShellRequest::CloseWindow);
                                        cx.request(ShellRequest::Open(applet.clone()));
                                        cx.request(ShellRequest::AppletCommand {
                                            applet,
                                            command: button.command.clone(),
                                        });
                                    }
                                }
                                None => {
                                    cx.request(ShellRequest::Command(button.command.clone()));
                                }
                            }
                        }
                    }
                });
                ui.add_space(theme.space(Space::S3));
            }
            SettingsItem::Keys(id) => self.keys_ui(ui, id, needle, cx),
            SettingsItem::Icons if needle.is_empty() => self.icons_ui(ui, cx),
            SettingsItem::Packages if needle.is_empty() => self.packages_ui(ui, cx),
            _ => {}
        }
    }
}

/// What a number's controls did this frame.
#[derive(Clone, Copy, PartialEq, Eq)]
enum NumberChange {
    None,
    /// Typed, stepped by a key or clicked: one undo step.
    Set,
    /// Dragged: a preview.
    Dragged,
    /// A drag ended: the preview becomes one undo step.
    Released,
}

/// A number's edit: live while dragged, one undo step on release.
fn number_edit(
    change: NumberChange,
    path: String,
    value: RiceValue,
    changed: bool,
) -> Option<Edit> {
    match change {
        NumberChange::Released => Some(Edit::Release(path)),
        NumberChange::Dragged if changed => Some(Edit::Preview(path, value)),
        NumberChange::Set if changed => Some(Edit::Set(path, value)),
        _ => None,
    }
}

impl SueApplet for Settings {
    fn manifest(&self) -> AppletManifest {
        let mut manifest = AppletManifest::new(
            ID,
            "Settings",
            AppletRole::Window,
            sue_wm::icons::Icon::Settings,
        )
        .localized("settings");
        manifest.summary = "Everything you can change in Auro Artistic Studio.".to_owned();
        manifest
    }

    fn picked(
        &mut self,
        pick: &sue_wm::FilePick,
        path: &std::path::Path,
        cx: &mut AppletContext<'_>,
    ) {
        self.icons.picked(pick, path, cx);
        self.packages.picked(pick, path, cx);
    }

    fn navigate(&mut self, target: &str) -> bool {
        // A deep link shows its page, not the last search.
        self.pending = Some(target.to_owned());
        self.filter.clear();
        self.notice = None;
        true
    }

    fn captures_keys(&self) -> bool {
        self.recording.is_some()
    }

    fn window_ui(&mut self, ui: &mut Ui, cx: &mut AppletContext<'_>) {
        let theme = cx.theme.clone();
        let pages = all_pages(cx.catalog, cx.rice());
        Recorder::of(ui.ctx()).arm(self.recording.is_some(), ui.ctx().cumulative_pass_nr());
        self.words = pages
            .iter()
            .flat_map(|page| page.search.iter().cloned())
            .collect();
        // A page by its id opens it; anything else shows the list of pages.
        if let Some(target) = self.pending.take() {
            match pages.iter().position(|page| page.answers(&target)) {
                Some(index) => {
                    self.page = index;
                    self.opened = true;
                }
                None => self.opened = false,
            }
        }
        self.page = self.page.min(pages.len().saturating_sub(1));
        let full = ui.max_rect();
        let form = cx.view.form_factor;
        // Fingers get the touch sizes on a phone and a tablet: rows and
        // controls 44 points tall.
        let density = match form {
            FormFactor::Desktop => Density::of(ui),
            FormFactor::Tablet | FormFactor::Mobile => Density::Touch,
        };
        density.scope(ui, |ui| self.sheet_ui(ui, full, form, &pages, cx, &theme));
    }
}

impl Settings {
    /// The window's body at the density chosen for the screen.
    fn sheet_ui(
        &mut self,
        ui: &mut Ui,
        full: egui::Rect,
        form: FormFactor,
        pages: &[SettingsPage],
        cx: &mut AppletContext<'_>,
        theme: &Theme,
    ) {
        let margin = theme.space(Space::S5);
        // An upright phone, or any sheet too narrow for two panes, lists
        // the pages and opens one at a time; wider sheets (a phone on its
        // side too) keep the list at the left, sized to the sheet.
        let upright = full.height() >= full.width();
        let narrow = full.width() < theme.space(Space::S9) * 14.0;
        if (form == FormFactor::Mobile && upright) || narrow {
            self.stacked = true;
            let mut body = ui.new_child(egui::UiBuilder::new().max_rect(full.shrink(margin)));
            if self.opened || !self.filter.trim().is_empty() {
                if back_row(&mut body, theme) {
                    self.opened = false;
                    self.filter.clear();
                }
                self.page_ui(&mut body, pages, cx);
            } else {
                self.filter_box(&mut body, theme);
                body.add_space(theme.space(Space::S4));
                ScrollView::vertical("sue-settings-list").show(&mut body, theme, |ui| {
                    if let Some(index) = page_list(ui, pages, None, true, theme) {
                        self.page = index;
                        self.opened = true;
                    }
                });
            }
            return;
        }
        self.stacked = false;
        let width = if form == FormFactor::Desktop {
            theme.settings_sidebar_width
        } else {
            (full.width() * 0.3).clamp(theme.space(Space::S9) * 4.5, theme.space(Space::S9) * 7.5)
        };
        let sidebar = egui::Rect::from_min_size(full.min, vec2(width, full.height()));
        let pane = egui::Rect::from_min_max(egui::pos2(sidebar.right(), full.top()), full.max);
        ui.painter()
            .rect_filled(sidebar, egui::CornerRadius::ZERO, theme.surface(1));
        ui.painter()
            .vline(sidebar.right(), full.y_range(), theme.hairline());

        let mut side =
            ui.new_child(egui::UiBuilder::new().max_rect(sidebar.shrink(theme.space(Space::S4))));
        side.spacing_mut().item_spacing.y = theme.space(Space::S1);
        let chosen = self.filter.trim().is_empty().then_some(self.page);
        ScrollView::vertical("sue-settings-pages").show(&mut side, theme, |ui| {
            if let Some(index) = page_list(ui, pages, chosen, false, theme) {
                self.page = index;
                self.filter.clear();
            }
        });

        let mut right = ui.new_child(egui::UiBuilder::new().max_rect(pane.shrink(margin)));
        self.filter_box(&mut right, theme);
        right.add_space(theme.space(Space::S4));
        self.page_ui(&mut right, pages, cx);
    }
}

/// The list of Settings pages, one row each; returns the one clicked.
/// `arrows` marks each row as opening a page (on a phone).
fn page_list(
    ui: &mut Ui,
    pages: &[SettingsPage],
    chosen: Option<usize>,
    arrows: bool,
    theme: &Theme,
) -> Option<usize> {
    let mut clicked = None;
    for (index, page) in pages.iter().enumerate() {
        let on = chosen == Some(index);
        let row = ui::list_row(("sue-settings-page", page.id.as_str()), &page.title)
            .selected(on)
            .show(ui, theme);
        let rect = row.response.rect;
        if arrows {
            let side = Density::of(ui).icon();
            let mark = egui::Rect::from_center_size(
                egui::pos2(
                    rect.right() - theme.space(Space::S4) - side / 2.0,
                    rect.center().y,
                ),
                egui::Vec2::splat(side),
            );
            sue_wm::icons::paint(ui.painter(), mark, Icon::ChevronRight, theme.text_muted());
        }
        let help = tr!("open-page-hint");
        let response = ui::tooltip(row.response, &Tip::new(&page.title).help(&help), theme);
        if response.clicked() {
            clicked = Some(index);
        }
    }
    clicked
}

/// A phone's way back to the list of pages; `true` when tapped.
fn back_row(ui: &mut Ui, theme: &Theme) -> bool {
    let label = tr!("all-settings");
    let row = ui::list_row("sue-settings-back", &label)
        .icon(Icon::ChevronLeft)
        .show(ui, theme);
    ui::tooltip(row.response, &Tip::new(&label), theme).clicked()
}

/// `true` while `group` is to be shown: always, or while the setting it
/// waits for holds its value.
fn shows(group: &SettingsGroup, rice: &RiceSchema) -> bool {
    group
        .when
        .as_ref()
        .is_none_or(|(path, value)| rice.get_str(path) == Some(value.as_str()))
}

impl Settings {
    /// `true` when `item` has something the lower-cased `needle` finds.
    fn item_finds(&self, item: &SettingsItem, needle: &str, cx: &AppletContext<'_>) -> bool {
        match item {
            SettingsItem::Keys(id) => cx.catalog.keymap(id).is_some_and(|map| {
                let resolved = keys::resolve(cx.rice(), map, &cx.catalog.keymaps);
                map.groups.iter().any(|group| {
                    group.commands.iter().any(|command| {
                        let chords = resolved
                            .rows
                            .iter()
                            .find(|(name, _)| name == &command.command)
                            .map(|(_, chords)| chords.clone())
                            .unwrap_or_default();
                        keys::finds(
                            needle,
                            &group.title,
                            &command.label,
                            &command.command,
                            &chords,
                        )
                    })
                })
            }),
            _ => entries_of(cx.rice(), item)
                .iter()
                .any(|entry| matches(entry, needle, &self.words)),
        }
    }

    /// A group's title that opens and closes it; `true` while it is open.
    /// `closed` is how it starts; a filter opens every group it finds.
    fn fold(&mut self, ui: &mut Ui, key: &str, title: &str, closed: bool, theme: &Theme) -> bool {
        let flipped = self.flipped.contains(key);
        let open = !closed || flipped;
        let row = ui::tree_row(("sue-settings-fold", key), title)
            .expanded(open)
            .show(ui, theme);
        let help = if open {
            tr!("fold-close-hint")
        } else {
            tr!("fold-open-hint")
        };
        let response = ui::tooltip(row.response, &Tip::new(title).help(&help), theme);
        if (response.clicked() || row.toggled) && closed {
            if flipped {
                self.flipped.remove(key);
            } else {
                self.flipped.insert(key.to_owned());
            }
        }
        open
    }

    fn filter_box(&mut self, ui: &mut Ui, theme: &Theme) {
        let hint = tr!("filter-settings-ellipsis");
        let name = tr!("filter-settings");
        let response = ui::search_field("sue-settings-filter", &mut self.filter)
            .hint(&hint)
            .label(&name)
            .show(ui, theme);
        let help = tr!("filter-settings-hint");
        ui::tooltip(response, &Tip::new(&name).help(&help), theme);
    }

    /// The open page's title and its groups of settings, or every page's
    /// settings that match the filter.
    fn page_ui(&mut self, ui: &mut Ui, pages: &[SettingsPage], cx: &mut AppletContext<'_>) {
        let theme = cx.theme.clone();
        let needle = self.filter.trim().to_lowercase();
        let title = if needle.is_empty() {
            pages
                .get(self.page)
                .map_or_else(String::new, |page| page.title.clone())
        } else {
            tr!("results-for", filter = self.filter.trim())
        };
        words(ui, &title, TextRole::Heading, false, &theme);
        if let Some(error) = self.error.clone() {
            ui.horizontal_wrapped(|ui| {
                let side = theme.text_size(TextRole::Body);
                let (mark, _) = ui.allocate_exact_size(egui::Vec2::splat(side), Sense::hover());
                sue_wm::icons::paint(ui.painter(), mark, Icon::Warning, theme.text);
                words(ui, &error, TextRole::Body, false, &theme);
            });
        }
        if let Some(notice) = self.notice.clone() {
            words(ui, &notice, TextRole::Body, false, &theme);
        }
        // Back to how Sue ships: this page, or everything (asked twice).
        if needle.is_empty()
            && let Some(page) = pages.get(self.page)
        {
            self.reset_buttons(ui, page, cx);
        }
        ui.add_space(theme.space(Space::S2));
        let shown: Vec<&SettingsPage> = if needle.is_empty() {
            pages.get(self.page).into_iter().collect()
        } else {
            pages.iter().collect()
        };
        let salt = ("sue-settings-scroll", self.page, needle.is_empty());
        ScrollView::vertical(salt).show(ui, &theme, |ui| {
            // A gutter at the right for the scroll bar, which lies over
            // what it scrolls.
            ui.set_max_width(ui.available_width() - theme.space(Space::S4));
            for page in shown {
                for group in &page.groups {
                    if !shows(group, cx.rice()) {
                        continue;
                    }
                    let visible = needle.is_empty()
                        || group
                            .items
                            .iter()
                            .any(|item| self.item_finds(item, &needle, cx));
                    if !visible {
                        continue;
                    }
                    ui.add_space(theme.space(Space::S4));
                    if group.advanced {
                        let key = format!("{}/{}", page.id, group.title);
                        if !self.fold(ui, &key, &group.title, needle.is_empty(), &theme) {
                            continue;
                        }
                    } else {
                        ui::heading(ui, &group.title.to_uppercase(), &theme);
                    }
                    ui.add_space(theme.space(Space::S2));
                    for item in &group.items {
                        self.item(ui, item, &needle, cx);
                    }
                }
            }
        });
    }

    /// Reset This Page and Reset All Settings (asked twice).
    fn reset_buttons(&mut self, ui: &mut Ui, page: &SettingsPage, cx: &mut AppletContext<'_>) {
        let theme = cx.theme.clone();
        let on_page: Vec<RiceEntry> = page
            .groups
            .iter()
            .flat_map(|group| &group.items)
            .flat_map(|item| entries_of(cx.rice(), item))
            .cloned()
            .collect();
        let page_changes = changed(&on_page, cx.rice());
        let all_changes = changed(cx.rice().entries(), cx.rice());
        let mut reset = None;
        ui.add_space(theme.space(Space::S2));
        ui.horizontal_wrapped(|ui| {
            let label = tr!("settings-reset-page");
            let help = tr!("settings-reset-page-hint");
            if ui::button("sue-settings-reset-page", &label)
                .ghost()
                .icon(Icon::Reset)
                .enabled(!page_changes.is_empty())
                .hint(&help)
                .show(ui, &theme)
                .clicked()
            {
                reset = Some(page_changes.clone());
            }
            let label = if self.confirm_reset {
                tr!("settings-reset-all-confirm")
            } else {
                tr!("settings-reset-all")
            };
            let help = tr!("settings-reset-all-hint");
            let button = ui::button("sue-settings-reset-all", &label)
                .enabled(!all_changes.is_empty())
                .hint(&help);
            let button = if self.confirm_reset {
                button.danger()
            } else {
                button.ghost()
            };
            if button.show(ui, &theme).clicked() {
                if self.confirm_reset {
                    reset = Some(all_changes.clone());
                    self.confirm_reset = false;
                } else {
                    self.confirm_reset = true;
                }
            }
        });
        if let Some(reset) = reset {
            self.reset(cx, reset);
        }
    }
}

