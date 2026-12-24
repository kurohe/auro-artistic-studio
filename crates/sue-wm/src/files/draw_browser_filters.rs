//! The filter chips and the header.

use super::*;

/// The studio and type chips and the tags.
pub fn filters(
    area: &mut Ui,
    state: &mut ProjectsState,
    studios: &[Studio<'_>],
    all: &[Item],
    cx: &mut AppletContext<'_>,
    theme: &Theme,
) {
    // With two rows of chips, both rows start where the wider name ends.
    let names = (studios.len() > 1).then(|| {
        let font = theme.font(theme.small_size + 1.0);
        let width = [tr!("start-studio"), tr!("start-type")]
            .into_iter()
            .map(|name| {
                area.painter()
                    .layout_no_wrap(name, font.clone(), theme.muted)
                    .size()
                    .x
            })
            .fold(0.0, f32::max);
        // As far from the chips as a lone name is: its gap and a spacing.
        width + 6.0 + area.spacing().item_spacing.x
    });
    // A row's name is as tall as its chips and centred on them (the row
    // learns its height only from the chips that follow it).
    let name = |ui: &mut Ui, text: String| {
        let galley =
            ui.painter()
                .layout_no_wrap(text, theme.font(theme.small_size + 1.0), theme.muted);
        let width = names.unwrap_or(galley.size().x + 6.0);
        let height = page::chip_height(ui, theme).max(galley.size().y);
        let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        let at = pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(at, galley, theme.muted);
    };
    if studios.len() > 1 {
        area.horizontal(|ui| {
            name(ui, tr!("start-studio"));
            for studio in studios {
                let on = state.studios.contains(&studio.id);
                if page::chip(ui, &studio.name, on, theme).clicked() {
                    if on {
                        state.studios.remove(&studio.id);
                    } else {
                        state.studios.insert(studio.id.clone());
                    }
                }
            }
        });
        area.add_space(8.0);
    }
    let labels: Vec<String> = cx.work.labels().iter().cloned().collect();
    area.horizontal_wrapped(|ui| {
        name(ui, tr!("start-type"));
        for kind in Type::ALL {
            let on = state.types.contains(&(kind as u8));
            if page::chip(ui, &type_label(kind, studios), on, theme).clicked() {
                if on {
                    state.types.remove(&(kind as u8));
                } else {
                    state.types.insert(kind as u8);
                }
            }
        }
        // The tags: Favorite, then every label. A tag that is on is the
        // shelf shown; clicking it again shows everything. Right click
        // renames, deletes, or moves the chosen files onto a label.
        if page::chip(ui, &tr!("start-favorite"), state.shelf == Shelf::Favorite, theme).clicked() {
            state.shelf = if state.shelf == Shelf::Favorite {
                Shelf::All
            } else {
                Shelf::Favorite
            };
            state.chosen.clear();
            state.armed = false;
        }
        for label in &labels {
            let tag = Shelf::Label(label.clone());
            if let Some((from, text)) = state.renaming.as_mut()
                && *from == *label
            {
                let response = ui.add(
                    egui::TextEdit::singleline(text)
                        .desired_width(120.0)
                        .font(theme.font(theme.ui_size)),
                );
                response.request_focus();
                let enter = ui.input(|input| input.key_pressed(egui::Key::Enter));
                let escape = ui.input(|input| input.key_pressed(egui::Key::Escape));
                if enter || (response.lost_focus() && !escape) {
                    let to = text.trim().to_owned();
                    if !to.is_empty() && to != *from {
                        cx.request(ShellRequest::Labels(LabelEdit::Rename {
                            from: from.clone(),
                            to: to.clone(),
                        }));
                        state.shelf = Shelf::Label(to);
                    }
                    state.renaming = None;
                } else if escape {
                    state.renaming = None;
                }
                continue;
            }
            let on = state.shelf == tag;
            let chip = page::chip(ui, label, on, theme);
            if chip.clicked() {
                state.shelf = if on { Shelf::All } else { tag.clone() };
                state.chosen.clear();
                state.armed = false;
            }
            chip.context_menu(|ui| {
                if ui
                    .add_enabled(
                        !state.chosen.is_empty(),
                        egui::Button::new(tr!("start-move-chosen-here")),
                    )
                    .clicked()
                {
                    for key in &state.chosen {
                        if let Some(item) = all.iter().find(|item| &item.key == key) {
                            cx.request(ShellRequest::Labels(LabelEdit::Mark {
                                path: item.path.clone(),
                                label: label.clone(),
                                on: true,
                            }));
                        }
                    }
                    ui.close();
                }
                if ui.button(tr!("start-rename-label")).clicked() {
                    state.renaming = Some((label.clone(), label.clone()));
                    ui.close();
                }
                if ui.button(tr!("start-delete-label")).clicked() {
                    cx.request(ShellRequest::Labels(LabelEdit::Remove(label.clone())));
                    ui.close();
                }
            });
        }
        // + makes a new tag, named at once so it can be renamed.
        let (add, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
        if page::icon_button(ui, add, Icon::Plus, &tr!("start-add-label"), false, theme).clicked() {
            let mut name = tr!("start-new-label");
            let mut n = 2;
            while cx.work.labels().contains(&name) {
                name = format!("{} {n}", tr!("start-new-label"));
                n += 1;
            }
            cx.request(ShellRequest::Labels(LabelEdit::Add(name.clone())));
            state.adding = Some(name);
        }
    });
    area.add_space(8.0);
}

/// The browser's header, drawn into `area` (`width` wide): the search,
/// the studio and type chips, and the tags. With `toolbar`, the toolbar
/// (sort, view, select, move, remove) follows. Returns the items shown,
/// after the search, chips and tags have filtered them.
#[expect(
    clippy::too_many_arguments,
    reason = "the browser's header: its parts are the browser's"
)]
pub(super) fn header(
    area: &mut Ui,
    width: f32,
    state: &mut ProjectsState,
    hint: Option<String>,
    compact: bool,
    studios: &[Studio<'_>],
    all: &[Item],
    cx: &mut AppletContext<'_>,
    theme: &Theme,
    toolbar: bool,
) -> Vec<Item> {
    settle_shelf(state, cx);
    search(area, width, state, hint, theme);
    filters(area, state, studios, all, cx, theme);
    let shown = shown(all, state, cx.work);
    state
        .chosen
        .retain(|key| all.iter().any(|item| &item.key == key));
    let chosen: Vec<Item> = shown
        .iter()
        .filter(|item| state.chosen.contains(&item.key))
        .cloned()
        .collect();
    if toolbar {
        toolbar_frame(area, width, theme, |ui| {
        if compact {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                view_buttons(ui, &mut state.view, false, theme);
                ui.add_space(6.0);
                sort_buttons(
                    ui,
                    "sue-paint-start-project-sort",
                    &mut state.sort,
                    &mut state.reversed,
                    &[
                        tr!("start-date-modified"),
                        tr!("start-name"),
                        tr!("start-arranged"),
                    ],
                    theme,
                );
            });
            return;
        }
        let mark = match chosen.len() {
            0 => Chosen::None,
            n if n == shown.len() => Chosen::All,
            _ => Chosen::Some,
        };
        if page::check(ui, &tr!("start-select-all"), mark, theme).clicked() {
            if mark == Chosen::All {
                state.chosen.clear();
            } else {
                state
                    .chosen
                    .extend(shown.iter().map(|item| item.key.clone()));
            }
        }
        ui.add_space(8.0);
        let some = !chosen.is_empty();
        let move_to = page::action(ui, Icon::MoveTo, &tr!("start-move-to"), some, false, theme);
        egui::Popup::menu(&move_to).show(|ui| {
            for label in cx.work.labels() {
                if ui.button(label).clicked() {
                    for item in &chosen {
                        cx.request(ShellRequest::Labels(LabelEdit::Mark {
                            path: item.path.clone(),
                            label: label.clone(),
                            on: true,
                        }));
                    }
                }
            }
            if ui.button(tr!("start-favorite")).clicked() {
                for item in &chosen {
                    cx.request(ShellRequest::Labels(LabelEdit::Favorite {
                        path: item.path.clone(),
                        on: true,
                    }));
                }
            }
        });
        if let Shelf::Label(label) = &state.shelf
            && page::action(
                ui,
                Icon::Tag,
                &tr!("start-take-off-label"),
                some,
                false,
                theme,
            )
            .clicked()
        {
            for item in &chosen {
                cx.request(ShellRequest::Labels(LabelEdit::Mark {
                    path: item.path.clone(),
                    label: label.clone(),
                    on: false,
                }));
            }
        }
        // Unsaved work is thrown away, not just forgotten, so it says so.
        let kept = !chosen.is_empty()
            && chosen
                .iter()
                .all(|item| matches!(item.key, ProjectKey::Kept(_)));
        let text = remove_text(kept, state.armed);
        let mut remove = page::action(ui, Icon::Delete, &text, some, state.armed, theme);
        if !kept {
            remove = remove.on_hover_text(tr!("start-remove-hint"));
        }
        if remove.clicked() {
            if state.armed {
                for item in &chosen {
                    forget(item, cx);
                }
                state.chosen.clear();
                state.armed = false;
            } else {
                state.armed = true;
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            view_buttons(ui, &mut state.view, false, theme);
            ui.add_space(6.0);
            sort_buttons(
                ui,
                "sue-paint-start-project-sort",
                &mut state.sort,
                &mut state.reversed,
                &[
                        tr!("start-date-modified"),
                        tr!("start-name"),
                        tr!("start-arranged"),
                    ],
                theme,
            );
        });
    });
    }
    area.add_space(10.0);

    area.add_space(10.0);
    shown
}
