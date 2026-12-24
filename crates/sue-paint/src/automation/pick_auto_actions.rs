//! Picking and keying auto actions.

use super::*;

impl SuePaint {
    /// Reads a shared set (`auto-import`), adding its sets after the
    /// others and using the first; or writes the set in use
    /// (`auto-export`). `true` when `purpose` was one of these.
    pub(crate) fn auto_picked(
        &mut self,
        purpose: &str,
        path: &std::path::Path,
        cx: &mut AppletContext<'_>,
    ) -> bool {
        match purpose {
            "auto-export" => {
                let set = ActionSet {
                    name: self.auto.set_name.clone(),
                    actions: self.auto.sets.clone(),
                };
                let text = AutoActions::write_sets(std::slice::from_ref(&set), 0);
                match sue_platform::fs::write(path, text) {
                    Ok(()) => cx.notify(tr!("auto-set-exported", name = set.name)),
                    Err(error) => cx.fail(tr!("auto-cannot-write", error = error.to_string())),
                }
                true
            }
            "auto-import" => {
                match sue_platform::fs::read_to_string(path) {
                    Ok(text) if text.lines().next().map(str::trim) == Some(HEADER) => {
                        let (read, _) = AutoActions::read_sets(&text);
                        let mut sets = self.auto.all_sets();
                        let first = sets.len();
                        let names: Vec<String> = read.iter().map(|set| set.name.clone()).collect();
                        sets.extend(read);
                        if names.is_empty() {
                            cx.fail(tr!("auto-not-a-set-file"));
                        } else {
                            self.auto.take_sets(AutoActions::unique(sets), first);
                            self.save_auto(cx);
                            cx.notify(tr!("auto-set-imported", name = names.join(", ")));
                        }
                    }
                    Ok(_) => cx.fail(tr!("auto-not-a-set-file")),
                    Err(error) => cx.fail(tr!("auto-cannot-read", error = error.to_string())),
                }
                true
            }
            _ => false,
        }
    }

    /// The keys people gave Auto Actions (`auto.run.<id>` in the
    /// studio's keys without a default): the actions whose key was
    /// pressed this frame, played.
    pub(crate) fn auto_keys(&mut self, ctx: &egui::Context, cx: &mut AppletContext<'_>) {
        let sparse = sue_wm::shortcuts::SparseKeys::read(cx.rice(), crate::studio::KEYS_SECTION);
        let ids: Vec<String> = self
            .auto
            .all_sets()
            .into_iter()
            .flat_map(|set| set.actions)
            .map(|action| action.id)
            .collect();
        let pressed: Vec<String> = ctx.input_mut(|input| {
            ids.into_iter()
                .filter(|id| {
                    sparse
                        .get(&format!("{RUN_PREFIX}{id}"))
                        .is_some_and(|chords| sue_wm::keys::consume(input, chords))
                })
                .collect()
        });
        for id in pressed {
            self.play_auto_id(&id, cx);
        }
    }

    /// The Keyboard Shortcuts group of the Auto Actions, so each can be
    /// given a key in Settings.
    pub(crate) fn auto_key_group(&self) -> sue_wm::KeyGroup {
        sue_wm::KeyGroup {
            title: tr!("auto-actions"),
            commands: self
                .auto
                .all_sets()
                .into_iter()
                .flat_map(|set| {
                    let set_name = set.name;
                    set.actions
                        .into_iter()
                        .map(move |action| sue_wm::KeyCommand {
                            command: format!("{RUN_PREFIX}{}", action.id),
                            label: tr!(
                                "auto-key-label",
                                set = set_name.clone(),
                                name = action.name
                            ),
                            defaults: sue_rice::Keybinds::default(),
                        })
                })
                .collect(),
        }
    }

    /// The Auto Action palette.
    pub(crate) fn auto_tab(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        cx: &mut AppletContext<'_>,
        theme: &Theme,
    ) {
        let density = Density::of(ui);
        let pad = theme.space(Space::S3);
        let gap = theme.space(Space::S2);
        let body = body.shrink(pad);
        let control = density.control_height();
        let button = density.icon_button();
        let mut inner = crate::panels::child(ui, body, "auto-action");
        let mut changed = false;
        // The set picker, or the set's name being typed.
        let picker = Rect::from_min_size(body.min, vec2(body.width(), control));
        if let Some(mut typed) = self.auto.renaming_set.take() {
            let name = tr!("auto-set-name");
            let response = sue_wm::ui::text_field("sue-paint-auto-set-name", &mut typed)
                .label(&name)
                .show_at(&mut inner, picker, theme);
            // Looked at before focus is asked for again, so Enter, Tab or
            // a click elsewhere ends the typing.
            let lost = response.lost_focus();
            if !lost {
                response.request_focus();
            }
            if lost {
                let typed = typed.trim().to_owned();
                if !typed.is_empty() {
                    self.auto.set_name = typed;
                    changed = true;
                }
            } else {
                self.auto.renaming_set = Some(typed);
            }
        } else {
            let names = self.auto.set_names();
            let mut chosen = self.auto.in_use;
            let label = tr!("auto-set");
            let response = sue_wm::ui::dropdown("sue-paint-auto-set", &mut chosen, &names)
                .label(&label)
                .show_at(&mut inner, picker, theme);
            sue_wm::ui::tooltip(response, &Tip::new(&label), theme);
            if chosen != self.auto.in_use {
                self.auto.use_set(chosen);
                changed = true;
            }
        }
        // The actions, each with its steps when unfolded.
        let list = Rect::from_min_max(
            pos2(body.left(), picker.bottom() + gap),
            pos2(body.right(), body.bottom() - button - gap),
        );
        let mut list_ui = crate::panels::child(ui, list, "auto-action-list");
        let mut play = None;
        let recording = self.auto.recording;
        let recording_note = tr!("auto-recording");
        let off_note = tr!("auto-off");
        if self.auto.sets.is_empty() {
            sue_wm::ui::empty_state("sue-paint-auto-empty", &tr!("auto-empty"))
                .show(&mut list_ui, theme);
        }
        let menus = self.menus.clone();
        let row_height = sue_wm::ui::ListRow::height(theme, density, false);
        sue_wm::ui::ScrollView::vertical("sue-paint-auto")
            .on(theme.panel)
            .show(&mut list_ui, theme, |ui| {
                let auto = &mut self.auto;
                for index in 0..auto.sets.len() {
                    let action = &auto.sets[index];
                    let open = auto.open.contains(&action.id);
                    let chosen = index == auto.selected && auto.step.is_none();
                    let mut action_on = !action.off;
                    let mut toggled = false;
                    let mut clicked = false;
                    let mut double = false;
                    let renaming = auto
                        .renaming
                        .as_ref()
                        .filter(|(at, _)| *at == index)
                        .is_some();
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width(), row_height),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            let check = sue_wm::ui::checkbox(
                                ("sue-paint-auto-on", &action.id),
                                &action.name,
                                action_on,
                            )
                            .bare()
                            .show(ui, theme);
                            let check = sue_wm::ui::tooltip(
                                check,
                                &Tip::new(&tr!("auto-turn-on-off", name = action.name.clone())),
                                theme,
                            );
                            if check.clicked() {
                                action_on = !action_on;
                            }
                            if renaming {
                                if let Some((_, typed)) = auto.renaming.as_mut() {
                                    let response =
                                        sue_wm::ui::text_field("sue-paint-auto-rename", typed)
                                            .show(ui, theme);
                                    let lost = response.lost_focus();
                                    if !lost {
                                        response.request_focus();
                                    }
                                    if lost {
                                        clicked = true;
                                    }
                                }
                                return;
                            }
                            let note = if recording == Some(index) {
                                Some(recording_note.as_str())
                            } else if action.off {
                                Some(off_note.as_str())
                            } else {
                                None
                            };
                            let output =
                                TreeRow::new(("sue-paint-auto-row", &action.id), &action.name)
                                    .expanded(open)
                                    .selected(chosen)
                                    .row(|row| match note {
                                        Some(note) => row.note(note),
                                        None => row,
                                    })
                                    .show(ui, theme);
                            toggled = output.toggled;
                            clicked = output.response.clicked();
                            double = output.response.double_clicked();
                        },
                    );
                    if renaming && clicked {
                        if let Some((at, typed)) = auto.renaming.take() {
                            let typed = typed.trim().to_owned();
                            if let Some(action) = auto.sets.get_mut(at)
                                && !typed.is_empty()
                            {
                                action.name = typed;
                                changed = true;
                            }
                        }
                        continue;
                    }
                    let id = auto.sets[index].id.clone();
                    if action_on == auto.sets[index].off {
                        auto.sets[index].off = !action_on;
                        changed = true;
                    }
                    if toggled {
                        if open {
                            auto.open.retain(|known| *known != id);
                        } else {
                            auto.open.push(id.clone());
                        }
                    }
                    if clicked {
                        auto.selected = index;
                        auto.step = None;
                    }
                    if double {
                        play = Some(index);
                    }
                    if open == toggled {
                        continue;
                    }
                    let steps = auto.sets[index].steps.clone();
                    for (step, command) in steps.iter().enumerate() {
                        let label = crate::menus::label_of(&menus, command)
                            .map(str::to_owned)
                            .or_else(|| crate::commands::registry().label(command))
                            .unwrap_or_else(|| command.clone());
                        let on = auto.sets[index].step_on(step);
                        ui.allocate_ui_with_layout(
                            vec2(ui.available_width(), row_height),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                let check = sue_wm::ui::checkbox(
                                    ("sue-paint-auto-step-on", &id, step),
                                    &label,
                                    on,
                                )
                                .bare()
                                .show(ui, theme);
                                let check = sue_wm::ui::tooltip(
                                    check,
                                    &Tip::new(&tr!("auto-turn-step-on-off", name = label.clone())),
                                    theme,
                                );
                                if check.clicked() {
                                    auto.sets[index].set_step(step, !on);
                                    changed = true;
                                }
                                // Whether its dialog shows while playing:
                                // only a step with a dialog (its command
                                // ends in "...", as menus show it) takes
                                // the box; the others show it dimmed.
                                let shows = auto.sets[index].shows_dialog(step);
                                let has_dialog = label.ends_with("...")
                                    || shows
                                    || auto.sets[index].settings(step).is_some();
                                let dialog_name = tr!("auto-show-dialog-of", name = label.clone());
                                let dialog = ui
                                    .add_enabled_ui(has_dialog, |ui| {
                                        sue_wm::ui::checkbox(
                                            ("sue-paint-auto-step-dialog", &id, step),
                                            "",
                                            shows,
                                        )
                                        .bare()
                                        .show(ui, theme)
                                    })
                                    .inner;
                                dialog.widget_info(|| {
                                    egui::WidgetInfo::selected(
                                        egui::Role::CheckBox,
                                        has_dialog,
                                        shows,
                                        &dialog_name,
                                    )
                                });
                                let dialog = sue_wm::ui::tooltip(
                                    dialog,
                                    &Tip::new(&dialog_name).help(&tr!("auto-show-dialog-help")),
                                    theme,
                                );
                                if has_dialog && dialog.clicked() {
                                    auto.sets[index].set_dialog(step, !shows);
                                    changed = true;
                                }
                                let chosen = auto.selected == index && auto.step == Some(step);
                                let row = TreeRow::new(("sue-paint-auto-step", &id, step), &label)
                                    .depth(1)
                                    .selected(chosen)
                                    .row(|row| if on { row } else { row.note(&off_note) })
                                    .show(ui, theme);
                                if row.response.clicked() {
                                    auto.selected = index;
                                    auto.step = Some(step);
                                }
                            },
                        );
                    }
                }
            });
        // The four buttons: Record (Stop while recording), Play, New,
        // Delete.
        let row = Rect::from_min_size(
            pos2(body.left(), body.bottom() - button),
            vec2(body.width(), button),
        );
        let buttons = crate::panels::child(ui, row, "auto-action-buttons");
        let mut x = row.left();
        let place = |x: f32| Rect::from_min_size(pos2(x, row.top()), vec2(button, button));
        {
            let look = self.command_look("auto.record", Icon::RadioOn, cx);
            let (icon, name) = if self.auto.recording.is_some() {
                (Icon::Stop, tr!("stop"))
            } else {
                (Icon::RadioOn, look.name.clone())
            };
            let response = sue_wm::ui::icon_button("sue-paint-auto-record", icon, &name)
                .selected(self.auto.recording.is_some())
                .enabled(look.enabled)
                .shortcut(&look.keys)
                .show_at(&buttons, place(x), theme);
            if response.clicked() {
                self.run("auto.record", cx);
            }
            x += button + gap;
        }
        for (command, icon) in [
            ("auto.play", Icon::Play),
            ("auto.new", Icon::Plus),
            ("auto.delete", Icon::Delete),
        ] {
            self.command_button(&buttons, place(x), command, icon, cx, theme);
            x += button + gap;
        }
        if let Some(index) = play {
            self.play_auto(index, cx);
        }
        if changed {
            self.save_auto(cx);
        }
    }
}
