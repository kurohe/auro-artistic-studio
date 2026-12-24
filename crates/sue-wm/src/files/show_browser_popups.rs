//! The project and transfers popups.

use super::*;

/// What a project is, with what can be done to it, as a popup (or a
/// sheet over the whole screen when `full`). `armed` is `true` once
/// Remove from List (Discard, for kept work) was clicked and asks again.
/// Returns how the popup ended, and `true` when Open was chosen.
#[expect(
    clippy::too_many_arguments,
    reason = "the popup reads the browser state its caller keeps in separate fields, and borrows two of them mutably"
)]
pub fn project_popup(
    ctx: &egui::Context,
    full: bool,
    item: &Item,
    thumbs: &mut Thumbs,
    armed: &mut bool,
    studios: &[Studio<'_>],
    cx: &mut AppletContext<'_>,
    theme: &Theme,
) -> (PopupOutcome, bool) {
    let now = unix_now();
    let mut close = false;
    let mut open = false;
    let studio = item.studio.as_ref();
    let picture = thumbs.get_for(&item.path, studio).and_then(|(at, thumb)| {
        cx.textures
            .texture(
                texture_key(&item.path.display().to_string()),
                at.max(1),
                thumb.size,
                4,
                &thumb.pixels,
                false,
            )
            .map(|texture| (texture, thumb.size))
    });
    let was_armed = *armed;
    let mut arm = None;
    let outcome = show(
        full,
        ctx,
        "project",
        &item.title,
        vec2(480.0, 620.0),
        theme,
        |ui| {
            preview(ui, picture, item.kind.icon(), theme);
            page::gap(ui);
            let rows = [
                Row::new(Some(Icon::Draw), tr!("start-open"), Trailing::More),
                Row::new(
                    Some(Icon::Folder),
                    tr!("start-show-in-folder"),
                    Trailing::External,
                ),
            ];
            match page::group(ui, &rows, theme) {
                Some(0) => {
                    open = true;
                    close = true;
                }
                Some(1) => cx.request(ShellRequest::Command(format!(
                    "reveal-file:{}",
                    item.path.display()
                ))),
                _ => {}
            }
            page::gap(ui);
            let mut rows = vec![Row::new(
                Some(Icon::Heart),
                tr!("start-favorite"),
                Trailing::Switch(item.favorite),
            )];
            let labels = cx.work.labels().to_vec();
            rows.extend(labels.iter().map(|label| {
                Row::new(
                    Some(Icon::Tag),
                    label.clone(),
                    Trailing::Switch(cx.work.has_label(&item.path, label)),
                )
            }));
            match page::group(ui, &rows, theme) {
                Some(0) => cx.request(ShellRequest::Labels(LabelEdit::Favorite {
                    path: item.path.clone(),
                    on: !item.favorite,
                })),
                Some(index) => {
                    if let Some(label) = labels.get(index - 1) {
                        cx.request(ShellRequest::Labels(LabelEdit::Mark {
                            path: item.path.clone(),
                            label: label.clone(),
                            on: !cx.work.has_label(&item.path, label),
                        }));
                    }
                }
                None => {}
            }
            page::gap(ui);
            let rows = [
                Row::new(
                    None,
                    tr!("start-kind"),
                    Trailing::Text(kind_label(item, studios)),
                ),
                Row::new(
                    None,
                    tr!("start-last-worked-on"),
                    Trailing::Text(ago(item.when, now)),
                ),
                Row::new(None, tr!("start-where"), Trailing::None)
                    .detail(item.path.display().to_string()),
            ];
            page::group(ui, &rows, theme);
            page::gap(ui);
            let kept = matches!(item.key, ProjectKey::Kept(_));
            let text = remove_text(kept, was_armed);
            let mut row = Row::new(Some(Icon::Delete), text, Trailing::None);
            if !kept {
                row = row.detail(tr!("start-remove-hint"));
            }
            let rows = [row];
            if page::group(ui, &rows, theme).is_some() {
                if was_armed {
                    forget(item, cx);
                    close = true;
                } else {
                    arm = Some(true);
                }
            }
        },
    );
    if let Some(on) = arm {
        *armed = on;
    }
    let outcome = if close { PopupOutcome::Closed } else { outcome };
    (outcome, open)
}

/// The Data Transfers popup: what Sue brought in, wrote out and copied in
/// this run, still going or done.
pub fn transfers_popup(
    full: bool,
    ctx: &egui::Context,
    cx: &mut AppletContext<'_>,
    theme: &Theme,
) -> PopupOutcome {
    let now = unix_now();
    show(
        full,
        ctx,
        "transfers",
        &tr!("files-transfers"),
        vec2(760.0, 560.0),
        theme,
        |ui| {
            let finished = cx
                .transfers
                .list()
                .iter()
                .filter(|transfer| transfer.finished())
                .count();
            ui.horizontal(|ui| {
                if page::action(
                    ui,
                    Icon::Delete,
                    &tr!("start-clear-completed"),
                    finished > 0,
                    false,
                    theme,
                )
                .clicked()
                {
                    cx.transfers.clear_completed();
                }
            });
            ui.add_space(12.0);
            if cx.transfers.list().is_empty() {
                ui.add_space(30.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new(tr!("start-no-transfers"))
                            .color(theme.muted)
                            .size(theme.ui_size),
                    );
                });
                return;
            }
            let width = ui.available_width();
            let mut cancel = None;
            for transfer in cx.transfers.list() {
                let (rect, _) = ui.allocate_exact_size(vec2(width, 46.0), Sense::hover());
                let painter = ui.painter();
                painter.rect(
                    rect,
                    0.0,
                    theme.pill,
                    theme.hairline(),
                    egui::StrokeKind::Inside,
                );
                let glyph = match transfer.kind {
                    TransferKind::Import => Icon::Folder,
                    TransferKind::Export => Icon::External,
                    TransferKind::Copy => Icon::Transfers,
                };
                page::square_icon(
                    painter,
                    Rect::from_center_size(
                        pos2(rect.left() + 20.0, rect.center().y),
                        Vec2::splat(18.0),
                    ),
                    glyph,
                    theme.text,
                );
                painter.with_clip_rect(rect.shrink(1.0)).text(
                    pos2(rect.left() + 40.0, rect.top() + 15.0),
                    egui::Align2::LEFT_CENTER,
                    format!("{}  {}", transfer.kind.label(), transfer.label),
                    theme.font(theme.ui_size),
                    theme.text,
                );
                let place = transfer
                    .path
                    .as_ref()
                    .map(|path| path.display().to_string())
                    .unwrap_or_default();
                painter
                    .with_clip_rect(Rect::from_min_max(
                        rect.min,
                        pos2(rect.right() - 200.0, rect.bottom()),
                    ))
                    .text(
                        pos2(rect.left() + 40.0, rect.top() + 32.0),
                        egui::Align2::LEFT_CENTER,
                        place,
                        theme.font(theme.small_size),
                        theme.muted,
                    );
                let state = match &transfer.state {
                    TransferState::Running(_) => tr!("start-transfer-running"),
                    TransferState::Done => {
                        tr!("start-transfer-done", when = ago(transfer.started, now))
                    }
                    TransferState::Failed(why) => tr!("start-transfer-failed", why = why.clone()),
                    TransferState::Cancelled => tr!("start-transfer-cancelled"),
                };
                painter.text(
                    pos2(rect.right() - 14.0, rect.top() + 15.0),
                    egui::Align2::RIGHT_CENTER,
                    state,
                    theme.font(theme.small_size),
                    theme.muted,
                );
                if let TransferState::Running(fraction) = transfer.state {
                    let mut bar = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(
                        pos2(rect.right() - 190.0, rect.top() + 29.0),
                        vec2(140.0, 8.0),
                    )));
                    page::progress(&mut bar, 140.0, fraction, theme);
                    let stop = Rect::from_center_size(
                        pos2(rect.right() - 24.0, rect.top() + 32.0),
                        Vec2::splat(18.0),
                    );
                    if page::icon_button(ui, stop, Icon::Close, &tr!("start-cancel"), false, theme)
                        .clicked()
                    {
                        cancel = Some(transfer.id);
                    }
                }
                ui.add_space(4.0);
            }
            if let Some(id) = cancel {
                cx.transfers.cancel(id);
            }
        },
    )
}
