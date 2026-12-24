//! The cards of files and what a click on them does.

use super::*;

/// Each item's picture, made in the background: its texture and size, or
/// `None` while it is not ready.
pub(super) fn picture_textures(
    shown: &[Item],
    thumbs: &mut Thumbs,
    cx: &mut AppletContext<'_>,
) -> Vec<Option<(egui::TextureId, [u32; 2])>> {
    shown
        .iter()
        .map(|item| {
            let studio = item.studio.as_ref();
            thumbs.get_for(&item.path, studio).and_then(|(at, thumb)| {
                let key = texture_key(&item.path.display().to_string());
                cx.textures
                    .texture(key, at.max(1), thumb.size, 4, &thumb.pixels, false)
                    .map(|texture| (texture, thumb.size))
            })
        })
        .collect()
}

/// Records where each card of `drawn` and each of kept work's two buttons
/// are, and its context menu; the clicks it gets are collected into
/// `clicks` for [`take_clicks`].
#[expect(
    clippy::too_many_arguments,
    reason = "one step of drawing the cards; its parts are the browser's"
)]
pub(super) fn card_spots(
    ui: &mut Ui,
    shown: &[Item],
    drawn: Vec<(usize, Option<Click>, egui::Response)>,
    view: View,
    theme: &Theme,
    options: &mut Browse,
    cx: &mut AppletContext<'_>,
    clicks: &mut Vec<(usize, Click)>,
) {
    for (index, click, response) in drawn {
        let item = &shown[index];
        options
            .drawn
            .push((Spot::Card(item.key.clone()), response.rect));
        options.focus.push(response.clone());
        if let ProjectKey::Kept(id) = &item.key {
            let [recover, discard] = kept_buttons(ui, &response, view, theme);
            options.drawn.push((Spot::Recover(id.clone()), recover));
            options.drawn.push((Spot::Discard(id.clone()), discard));
        }
        if let Some(click) = click {
            clicks.push((index, click));
        }
        response.context_menu(|ui| {
                    if ui.button(tr!("start-open")).clicked() {
                        clicks.push((index, Click::Open));
                        ui.close();
                    }
                    if ui.button(tr!("start-show-in-folder")).clicked() {
                        cx.request(ShellRequest::Command(format!(
                            "reveal-file:{}",
                            item.path.display()
                        )));
                        ui.close();
                    }
                    if ui.button(tr!("start-details")).clicked() {
                        clicks.push((index, Click::Details));
                        ui.close();
                    }
                });
    }
}

/// The text bar that tags the file its + was pressed on: tags typed with
/// spaces between them. Enter adds them (a tag that is not a label yet
/// becomes one), Escape gives it back.
pub(super) fn tag_bar(
    ui: &mut Ui,
    all: &[Item],
    options: &mut Browse,
    cx: &mut AppletContext<'_>,
    theme: &Theme,
) {
    let Some((key, _)) = options.tagging.clone() else {
        return;
    };
    let Some(item) = all.iter().find(|item| item.key == key).cloned() else {
        options.tagging = None;
        return;
    };
    let Some((_, text)) = options.tagging.as_mut() else {
        return;
    };
    let (mut apply, mut cancel) = (false, false);
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(format!("{} {}", tr!("start-tags-for"), item.title))
                .color(theme.muted)
                .size(theme.ui_size),
        );
        let response = ui.add(
            egui::TextEdit::singleline(text)
                .hint_text(tr!("start-tags-hint"))
                .desired_width(f32::INFINITY)
                .font(theme.font(theme.ui_size)),
        );
        response.request_focus();
        ui.input(|input| {
            apply |= input.key_pressed(egui::Key::Enter);
            cancel |= input.key_pressed(egui::Key::Escape);
        });
    });
    if cancel {
        options.tagging = None;
    } else if apply {
        let typed = options.tagging.take().map(|(_, text)| text).unwrap_or_default();
        let mut wanted: Vec<String> = Vec::new();
        for tag in typed.split_whitespace().map(tag_key) {
            let built_in = ["favorite", "picture", "project", "unsaved"].contains(&tag.as_str());
            if !tag.is_empty() && !built_in && !wanted.contains(&tag) {
                wanted.push(tag);
            }
        }
        // The text is the file's whole list of tags: one that is no longer
        // in it is taken off the file (and gone, if no file wears it).
        for label in tags_of(&item, cx.work) {
            if !wanted.contains(&tag_key(&label)) {
                cx.request(ShellRequest::Labels(LabelEdit::Mark {
                    path: item.path.clone(),
                    label,
                    on: false,
                }));
            }
        }
        let have = tags_of(&item, cx.work);
        for tag in wanted {
            if have.iter().any(|label| tag_key(label) == tag) {
                continue;
            }
            let label = cx
                .work
                .labels()
                .iter()
                .find(|label| tag_key(label) == tag)
                .cloned()
                .unwrap_or(tag);
            cx.request(ShellRequest::Labels(LabelEdit::Add(label.clone())));
            cx.request(ShellRequest::Labels(LabelEdit::Mark {
                path: item.path.clone(),
                label,
                on: true,
            }));
        }
    }
}

/// Acts on the clicks [`card_spots`] collected: opens, ticks, favorites,
/// details, and the two steps of a discard. Returns what the host must do.
pub(super) fn take_clicks(
    clicks: Vec<(usize, Click)>,
    shown: &[Item],
    state: &mut ProjectsState,
    options: &mut Browse,
    cx: &mut AppletContext<'_>,
) -> Vec<Event> {
    let mut events = Vec::new();
    for (index, click) in clicks {
        let Some(item) = shown.get(index) else {
            continue;
        };
        match click {
            Click::Open | Click::Recover => {
                options.discard_armed = None;
                events.push(Event::Open(item.clone()));
            }
            Click::Choose => {
                if !state.chosen.remove(&item.key) {
                    state.chosen.insert(item.key.clone());
                }
                state.armed = false;
            }
            Click::Favorite => cx.request(ShellRequest::Labels(LabelEdit::Favorite {
                path: item.path.clone(),
                on: !item.favorite,
            })),
            Click::Details => events.push(Event::Details(item.key.clone())),
            Click::Tag => {
                // The bar opens holding the file's tags, to add to or cut from.
                let mut typed = tags_of(item, cx.work)
                    .iter()
                    .map(|label| tag_key(label))
                    .collect::<Vec<_>>()
                    .join(" ");
                if !typed.is_empty() {
                    typed.push(' ');
                }
                options.tagging = Some((item.key.clone(), typed));
            }
            Click::Discard => {
                if let ProjectKey::Kept(id) = &item.key {
                    if options.discard_armed.as_deref() == Some(id.as_str()) {
                        options.discard_armed = None;
                        forget(item, cx);
                    } else {
                        options.discard_armed = Some(id.clone());
                    }
                }
            }
        }
    }
    events
}

/// The words of the button that takes work off the browser: kept (unsaved)
/// work is discarded, anything else is only taken off the list. `armed`
/// once it was clicked and asks again.
pub(super) fn remove_text(kept: bool, armed: bool) -> String {
    match (kept, armed) {
        (true, false) => tr!("start-discard"),
        (true, true) => tr!("start-really-discard"),
        (false, false) => tr!("start-remove-from-list"),
        (false, true) => tr!("start-really-remove"),
    }
}

/// What a click on a card of [`cards`] asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Click {
    /// Open it (a click on the card).
    Open,
    /// Tick it, or take its tick away.
    Choose,
    /// Make it a favorite, or not.
    Favorite,
    /// Add tags to it.
    Tag,
    /// Say what it is.
    Details,
    /// Bring kept work back.
    Recover,
    /// Throw kept work away (asks once more first).
    Discard,
}

/// How [`cards`] draws.
pub(super) struct Shape {
    pub(super) view: View,
    /// Cards carry a tick box for the toolbar's actions.
    pub(super) tick: bool,
    /// The kept work whose Discard asks again.
    pub(super) armed: Option<String>,
    /// The most lanes (columns) of cards to lay out, however wide the
    /// room is (the feed); `None` fits as many as the width allows.
    pub(super) lanes: Option<usize>,
}

/// Lays the cards of `shown` out as `shape` says, in the width there is:
/// thumbnail cards that fill the rows evenly, or list rows. Each card's
/// text ends before its buttons. Returns every card's click, if any, and
/// its response.
pub(super) fn cards(
    ui: &mut Ui,
    shown: &[Item],
    pictures: &[Option<(egui::TextureId, [u32; 2])>],
    studios: &[Studio<'_>],
    shape: &Shape,
    state: &ProjectsState,
    theme: &Theme,
) -> Vec<(usize, Option<Click>, egui::Response)> {
    let now = unix_now();
    let density = Density::of(ui);
    let width = ui.available_width();
    let gap = theme.space(Space::S5);
    let (favorite, details, select) = (
        tr!("start-favorite"),
        tr!("start-details"),
        tr!("start-select-all"),
    );
    let add_tags = tr!("start-add-tags");
    let (recover, discard, really) = (
        tr!("recover"),
        tr!("start-discard"),
        tr!("start-really-discard"),
    );
    let mut drawn = Vec::new();
    let mut one = |ui: &mut Ui, index: usize, size: Option<Vec2>| {
        let item = &shown[index];
        let detail = format!("{}  {}", kind_label(item, studios), ago(item.when, now));
        let chosen = state.chosen.contains(&item.key);
        let actions = match &item.key {
            ProjectKey::Kept(id) => {
                let armed = shape.armed.as_deref() == Some(id.as_str());
                vec![
                    RowAction::new(Icon::Recover, &recover),
                    RowAction::new(Icon::Delete, if armed { &really } else { &discard }).on(armed),
                ]
            }
            ProjectKey::File(_) => vec![
                RowAction::new(Icon::Heart, &favorite).on(item.favorite),
                RowAction::new(Icon::Details, &details),
                RowAction::new(Icon::Plus, &add_tags),
            ],
        };
        let picture = pictures.get(index).copied().flatten();
        let (response, ticked, action) = match size {
            None => {
                let leading = picture.map_or(Leading::Icon(item.kind.icon()), |(texture, _)| {
                    Leading::Picture(texture)
                });
                let row = ListRow::new(("sue-files-row", &item.key), &item.title)
                    .detail(&detail)
                    .leading(leading)
                    .actions(&actions)
                    .selected(chosen)
                    .width(width)
                    .show(ui, theme);
                (row.response, false, row.action)
            }
            Some(size) => {
                let thumbnail = picture.map_or(
                    Thumbnail::Placeholder(item.kind.icon()),
                    |(texture, size)| Thumbnail::Picture(texture, size),
                );
                let mut card = ThumbnailCard::new(("sue-files-card", &item.key), &item.title)
                    .detail(&detail)
                    .thumbnail(thumbnail)
                    .actions(&actions)
                    .selected(chosen)
                    .size(size);
                if shape.tick {
                    card = card.tick(chosen, &select);
                }
                let out = card.show(ui, theme);
                (out.response, out.ticked, out.action)
            }
        };
        let hover = item.path.display().to_string();
        let kept = matches!(item.key, ProjectKey::Kept(_));
        let click = if ticked {
            Some(Click::Choose)
        } else if let Some(action) = action {
            Some(match (kept, action) {
                (true, 0) => Click::Recover,
                (true, _) => Click::Discard,
                (false, 0) => Click::Favorite,
                (false, 1) => Click::Details,
                (false, _) => Click::Tag,
            })
        } else if response.clicked() {
            Some(
                if response
                    .ctx
                    .input(|input| input.modifiers.command || input.modifiers.shift)
                {
                    Click::Choose
                } else {
                    Click::Open
                },
            )
        } else {
            None
        };
        let response = response.on_hover_text(hover);
        drawn.push((index, click, response));
    };
    if shape.view == View::List {
        ui.spacing_mut().item_spacing.y = theme.space(Space::S1);
        for index in 0..shown.len() {
            one(ui, index, None);
        }
        return drawn;
    }
    // As many columns as cards of the view's smallest width fit, each
    // stretched so that the rows end flush.
    let least = if shape.view == View::Large {
        theme.space(Space::S9) * 4.5
    } else {
        theme.space(Space::S9) * 3.0
    };
    let fit = ((width + gap) / (least + gap)).floor().max(1.0) as usize;
    let columns = match shape.lanes {
        Some(lanes) => lanes.min(fit).max(1),
        None => fit,
    };
    let card_width = ((width - gap * (columns - 1) as f32) / columns as f32).floor();
    let footer = ListRow::height(theme, density, true);
    let size = vec2(card_width, (card_width * 0.75).round() + footer);
    let mut index = 0;
    while index < shown.len() {
        let end = (index + columns).min(shown.len());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for at in index..end {
                one(ui, at, Some(size));
            }
        });
        ui.add_space(gap);
        index = end;
    }
    drawn
}

/// Where a kept card's two buttons are, Recover then Discard: the
/// actions of a thumbnail card's footer, or of a list row's end, which
/// lie from the right edge leftward in squares of the density's least
/// hit.
pub(super) fn kept_buttons(ui: &Ui, response: &egui::Response, view: View, theme: &Theme) -> [Rect; 2] {
    let density = Density::of(ui);
    let rect = response.rect;
    let band = ListRow::height(theme, density, true).min(rect.height());
    let middle = if view == View::List {
        rect.center().y
    } else {
        rect.bottom() - band / 2.0
    };
    let side = density.min_hit().min(band);
    let right = rect.right() - theme.space(Space::S2);
    let at = |from_right: f32| {
        Rect::from_center_size(
            pos2(right - side * from_right - side / 2.0, middle),
            Vec2::splat(side),
        )
    };
    [at(1.0), at(0.0)]
}
