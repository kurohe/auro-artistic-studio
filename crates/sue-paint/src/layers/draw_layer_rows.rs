//! The rows of the layer palette.

use super::*;

impl SuePaint {
    /// The rows of the list in `area`, scrolled on their own (`salt`).
    #[allow(clippy::too_many_arguments, reason = "one pane of the list")]
    #[expect(clippy::too_many_lines, reason = "one row and all it shows")]
    pub(super) fn layer_rows(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        salt: &str,
        stack: &[doc::LayerInfo],
        cx: &mut AppletContext<'_>,
        theme: &Theme,
        events: &mut RowEvents,
    ) {
        let metrics = Metrics::of(theme);
        let mut list_ui = child(ui, area, &format!("layer-list-{salt}"));
        let menu = self.layer_row_menu();
        let unlisted = self.unlisted_layer();
        let search = self
            .layer_palette
            .search
            .clone()
            .filter(SearchLayer::is_active);
        let frame = self.doc().map_or(0, |doc| doc.frame);
        let sequence = self
            .picture()
            .and_then(|picture| crate::anim::timeline(&cx.world.arena, picture))
            .cloned();
        sue_wm::ui::ScrollView::vertical(("sue-paint-layers", salt)).show(
            &mut list_ui,
            theme,
            |ui| {
                // A row dragged to the list's top or bottom edge scrolls
                // the list, so it reaches a row that was out of sight.
                let pointer = ui.ctx().pointer_latest_pos();
                if self.layer_drag.is_some()
                    && let Some(at) = pointer
                    && area.x_range().contains(at.x)
                {
                    let step = (metrics.row * 0.4).round();
                    let reach = metrics.row * 0.75;
                    let pull = if (area.top() - reach..area.top() + reach).contains(&at.y) {
                        step
                    } else if (area.bottom() - reach..area.bottom() + reach).contains(&at.y) {
                        -step
                    } else {
                        0.0
                    };
                    if pull != 0.0 {
                        ui.scroll_with_delta(egui::Vec2::DOWN * pull);
                        ui.ctx().request_repaint();
                    }
                }
                let sweeping = self
                    .layer_palette
                    .eye_sweep
                    .as_ref()
                    .map(|sweep| sweep.visible);
                let (pressed, down) = ui.input(|input| {
                    (
                        input.pointer.primary_pressed(),
                        input.pointer.primary_down(),
                    )
                });
                let mut shown = 0_usize;
                for info in stack.iter().rev() {
                    let arena = &cx.world.arena;
                    let around = doc::folders_around(arena, info.id);
                    // A folder Confirm selection made: not listed, its
                    // layers show in its place.
                    // Nor is the selection layer being drawn or moved.
                    if doc::is_hidden_group(arena, info.id) || unlisted == Some(info.id) {
                        continue;
                    }
                    // Searching shows every match, wherever it is; else
                    // layers in a closed folder stay out of sight.
                    if let Some(search) = &search {
                        if !search.matches(arena, info.id) {
                            continue;
                        }
                    } else if around.iter().any(|folder| !doc::is_open(arena, *folder)) {
                        continue;
                    }
                    shown += 1;
                    let depth = if search.is_some() {
                        0
                    } else {
                        around
                            .iter()
                            .filter(|folder| !doc::is_hidden_group(arena, **folder))
                            .count()
                    };
                    // On touch screens a drag scrolls the list instead.
                    let (full, response) = ui.allocate_exact_size(
                        egui::Vec2::new(ui.available_width(), metrics.row),
                        if cx.view.form_factor == sue_platform::FormFactor::Desktop {
                            Sense::click_and_drag()
                        } else {
                            Sense::click()
                        },
                    );
                    if response.drag_started() {
                        events.dragging = Some(info.id);
                    }
                    if response.drag_stopped() {
                        events.dropped = Some(info.id);
                    }
                    // A row out of sight draws nothing and takes no
                    // pointer: a long list costs what shows of it. The
                    // dragged row and the one being renamed go on.
                    if !ui.is_rect_visible(full)
                        && self.layer_drag != Some(info.id)
                        && self.renaming.as_ref().is_none_or(|(id, _)| *id != info.id)
                    {
                        continue;
                    }
                    let is_folder = doc::is_folder(arena, info.id);
                    // Half the gap between two rows: a pointer in the gap
                    // is on the nearer row, and the mark of a drop
                    // between two rows is one line in the middle of it.
                    let between = ui.spacing().item_spacing.y / 2.0;
                    // Where a dragged layer would go, by where in the row
                    // the pointer is: above a layer from its upper half
                    // and below it from its lower half; above a folder
                    // from its top edge and into it from the rest. Only
                    // rows in the list's own part of the screen take it.
                    let drop_here = self
                        .layer_drag
                        .filter(|dragged| *dragged != info.id)
                        .and(ui.ctx().pointer_hover_pos())
                        .filter(|pos| {
                            full.expand2(egui::Vec2::DOWN * between).contains(*pos)
                                && area.contains(*pos)
                        })
                        .map(|pos| {
                            if is_folder && pos.y < full.top() + full.height() * 0.25 {
                                DropPlace::Above
                            } else if is_folder {
                                DropPlace::Into
                            } else if pos.y < full.center().y || info.kind == LayerKind::Paper {
                                // Nothing goes under the paper.
                                DropPlace::Above
                            } else {
                                DropPlace::Below
                            }
                        });
                    if let Some(place) = drop_here {
                        events.onto = Some((info.id, place));
                    }
                    let chosen = Some(info.id) == self.layer();
                    let also = self.doc().is_some_and(|doc| doc.picked.contains(&info.id));
                    let painter = ui.painter().clone();
                    let fill = if chosen {
                        Some(theme.fill_selected())
                    } else if also {
                        Some(theme.fill_pressed())
                    } else if response.hovered() {
                        Some(theme.fill_hover())
                    } else {
                        None
                    };
                    if let Some(fill) = fill {
                        painter.rect_filled(full, CornerRadius::ZERO, fill);
                    }
                    // Secondary text and marks stay readable on the row's
                    // fill in every preset (4.5 to 1).
                    let muted =
                        fill.map_or_else(|| theme.text_muted(), |fill| theme.text_muted_on(fill));
                    painter.hline(full.x_range(), full.bottom(), theme.hairline());
                    // Where a dragged layer would go: into a folder (the
                    // whole row), or right above or below a layer (a line
                    // on that edge).
                    match drop_here {
                        Some(DropPlace::Into) => {
                            painter.rect_stroke(
                                full,
                                theme.radius(Radius::Xs),
                                theme.selected_stroke(),
                                StrokeKind::Inside,
                            );
                        }
                        // Kept inside the list: over the first row and
                        // under the last one the line would be cut off.
                        Some(DropPlace::Above) => {
                            let view = ui.clip_rect();
                            painter.hline(
                                full.x_range(),
                                (full.top() - between).max(view.top() + 1.0),
                                theme.selected_stroke(),
                            );
                        }
                        Some(DropPlace::Below) => {
                            let view = ui.clip_rect();
                            painter.hline(
                                full.x_range(),
                                (full.bottom() + between).min(view.bottom() - 1.0),
                                theme.selected_stroke(),
                            );
                        }
                        None => {}
                    }
                    // The row is a control of its own: Tab reaches it,
                    // Space or Enter picks it, and it is read by its name.
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::Role::ListItem,
                            true,
                            chosen || also,
                            &info.name,
                        )
                    });
                    sue_wm::ui::focus_ring(ui, &response, theme.radius(Radius::Xs), theme);
                    let mid = full.center().y;
                    let cell = metrics.icon + metrics.pad;
                    let lead = Rect::from_min_size(
                        pos2(full.left() + metrics.gap, full.top()),
                        egui::Vec2::new(cell * 2.0, metrics.row),
                    );
                    // The palette color: the cells of the eye, the box and
                    // the button tinted with it (only a label, the picture
                    // never shows it).
                    if let Some(color) = doc::palette_color(arena, info.id) {
                        let [r, g, b] =
                            crate::color::bytes(color.to_space(sue_core::ColorSpace::Srgb).rgb);
                        painter.rect_filled(
                            lead,
                            CornerRadius::ZERO,
                            Color32::from_rgb(r, g, b).linear_multiply(TINT),
                        );
                    }
                    // The eye and the box stand over the palette color
                    // button: two cells, centered in the row together.
                    let top_y =
                        full.top() + ((metrics.row - cell * 2.0) / 2.0).max(0.0) + cell / 2.0;
                    // The strip itself is the button: a click on it (the eye
                    // and the box, drawn after, take their own clicks)
                    // opens Color Settings to choose the palette color.
                    let color_name = tr!("change-palette-color");
                    let color_response = ui.interact(
                        lead,
                        Id::unique(("sue-paint-row-palette", info.id.to_u128())),
                        Sense::click(),
                    );
                    if color_response.hovered() {
                        painter.rect_filled(lead, CornerRadius::ZERO, theme.fill_hover());
                    }
                    color_response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::Button, true, &color_name)
                    });
                    sue_wm::ui::focus_ring(ui, &color_response, theme.radius(Radius::Xs), theme);
                    if tooltip(color_response, &Tip::new(&color_name), theme).clicked() {
                        events.palette = Some(info.id);
                    }
                    // Layer Settings, Display palette colors in parent
                    // folder: a folder's row shows the palette colors of
                    // what it holds, one chip each, at its right.
                    if is_folder
                        && cx
                            .rice()
                            .get_bool(crate::commands::PALETTE_IN_FOLDER)
                            .unwrap_or(false)
                    {
                        let side = (metrics.icon * 0.5).round().max(6.0);
                        let mut right = full.right() - metrics.pad;
                        for (name, color) in Self::palette_colors_inside(arena, info.id) {
                            let chip = Rect::from_min_size(
                                pos2(right - side, mid - side / 2.0),
                                egui::Vec2::splat(side),
                            );
                            painter.rect_filled(chip, theme.radius(Radius::Xs), color);
                            painter.rect_stroke(
                                chip,
                                theme.radius(Radius::Xs),
                                theme.hairline(),
                                StrokeKind::Inside,
                            );
                            let said = tr!("palette-color-inside", name = name.as_str());
                            ui.interact(
                                chip,
                                egui::Id::unique((
                                    "sue-paint-folder-palette",
                                    info.id.to_u128(),
                                    right as i64,
                                )),
                                Sense::hover(),
                            )
                            .widget_info(|| {
                                egui::WidgetInfo::labeled(egui::Role::Image, true, &said)
                            });
                            right -= side + metrics.gap;
                        }
                    }
                    // A draft layer: a dashed bar at the row's left edge.
                    if info.style.draft {
                        let edge = full.left() + metrics.gap;
                        painter.add(egui::Shape::dashed_line(
                            &[pos2(edge, full.top()), pos2(edge, full.bottom())],
                            Stroke::new(Theme::STRONG_STROKE, muted),
                            metrics.pad,
                            metrics.gap,
                        ));
                    }
                    // Visibility: in an animation folder only the cel now
                    // shown has its eye open.
                    let folder = doc::folder_of(arena, info.id)
                        .filter(|folder| crate::anim::is_animation_folder(arena, *folder));
                    let shown_cel = folder.zip(sequence.as_ref()).map(|(folder, sequence)| {
                        crate::anim::cels::shows_at(sequence, folder, info.id, frame)
                    });
                    let visible = shown_cel.unwrap_or(info.style.visible);
                    let eye = Rect::from_center_size(
                        pos2(lead.left() + cell / 2.0, top_y),
                        egui::Vec2::splat(cell),
                    );
                    let eye_name = if visible {
                        tr!("hide-layer")
                    } else {
                        tr!("show-layer")
                    };
                    let eye_response = sue_wm::ui::icon_button(
                        ("sue-paint-eye", info.id.to_u128()),
                        if visible { WmIcon::Eye } else { WmIcon::EyeOff },
                        &eye_name,
                    )
                    .quiet()
                    .show_at(ui, eye, theme);
                    if shown_cel.is_none() {
                        let over = ui.rect_contains_pointer(eye);
                        // On touch screens a drag scrolls the list.
                        let desktop = cx.view.form_factor == sue_platform::FormFactor::Desktop;
                        if desktop && pressed && over && eye_response.is_pointer_button_down_on() {
                            // A press shows or hides at once, and held
                            // it goes on over the eyes it is moved to.
                            events.sweep_from = Some((info.id, !info.style.visible));
                        } else if let Some(visible) = sweeping {
                            if down && over && info.style.visible != visible {
                                events.swept.push(info.id);
                            }
                        } else if eye_response.clicked() {
                            // Space or Enter on the eye.
                            events.toggle = Some((info.id, !info.style.visible));
                        }
                    }
                    // The pen on the layer being edited, a box on the rest
                    // to pick several (a cel locked against keyframes shows
                    // a lock beside the pen).
                    let pick_cell = Rect::from_center_size(
                        pos2(lead.left() + cell * 1.5, top_y),
                        egui::Vec2::splat(cell),
                    );
                    if chosen {
                        sue_wm::icons::paint(
                            &painter,
                            Rect::from_center_size(
                                pick_cell.center(),
                                egui::Vec2::splat(metrics.icon),
                            ),
                            WmIcon::ToolPen,
                            theme.text,
                        );
                    } else {
                        let pick_name = tr!("pick-this-layer", name = info.name.as_str());
                        let check =
                            sue_wm::ui::checkbox(("sue-paint-pick", info.id.to_u128()), "", also)
                                .bare()
                                .show_at(ui, pick_cell, theme);
                        check.widget_info(|| {
                            egui::WidgetInfo::selected(egui::Role::CheckBox, true, also, &pick_name)
                        });
                        if tooltip(
                            check,
                            &Tip::new(&pick_name).shortcut(&tr!("ctrl-click")),
                            theme,
                        )
                        .clicked()
                        {
                            events.also = Some(info.id);
                        }
                    }
                    let mut left = lead.right() + metrics.gap + depth as f32 * metrics.indent;
                    // A folder's open and close arrow and its picture, or
                    // the thumbnail.
                    let thumb =
                        Rect::from_min_size(pos2(left, full.top() + metrics.pad), metrics.thumb);
                    if is_folder {
                        let open = doc::is_open(arena, info.id);
                        let arrow = Rect::from_min_size(
                            pos2(left, mid - cell / 2.0),
                            egui::Vec2::splat(cell),
                        );
                        let arrow_name = if open {
                            tr!("close-the-folder")
                        } else {
                            tr!("open-the-folder")
                        };
                        if sue_wm::ui::icon_button(
                            ("sue-paint-fold", info.id.to_u128()),
                            if open {
                                WmIcon::ChevronDown
                            } else {
                                WmIcon::ChevronRight
                            },
                            &arrow_name,
                        )
                        .quiet()
                        .show_at(ui, arrow, theme)
                        .clicked()
                        {
                            events.fold = Some((info.id, !open));
                        }
                        let animation = crate::anim::is_animation_folder(arena, info.id);
                        let picture_rect = Rect::from_min_size(
                            pos2(arrow.right(), mid - metrics.folder / 2.0),
                            egui::Vec2::splat(metrics.folder),
                        );
                        sue_wm::icons::paint(
                            &painter,
                            picture_rect,
                            if animation {
                                WmIcon::AnimationFolder
                            } else {
                                WmIcon::Folder
                            },
                            theme.text,
                        );
                        left = picture_rect.right() + metrics.pad;
                    } else {
                        self.layer_thumbnail(ui, thumb, info.id, info.revision, cx, theme);
                        left = thumb.right() + metrics.pad;
                        // Ctrl+click on the thumbnail: Selection from Layer. It
                        // takes a click only with Ctrl held, so a plain click
                        // picks the row as anywhere else on it.
                        let command = ui.input(|input| input.modifiers.command);
                        let thumb_response = ui.interact(
                            thumb,
                            Id::unique(("sue-paint-thumb", info.id.to_u128())),
                            if command {
                                Sense::click()
                            } else {
                                Sense::hover()
                            },
                        );
                        let select_name = crate::commands::registry()
                            .label("select.from_layer")
                            .unwrap_or_default();
                        if tooltip(
                            thumb_response,
                            &Tip::new(&select_name).shortcut(&tr!("ctrl-click")),
                            theme,
                        )
                        .clicked()
                            && command
                        {
                            events.select_from = Some(info.id);
                        }
                    }
                    let arena = &cx.world.arena;
                    // The marks at the right end: the lock, the badges of
                    // effects that are on, keyframes. Each tells its name
                    // when the pointer rests on it.
                    let mut right = full.right() - metrics.pad;
                    let mut marks: Vec<(Rect, String)> = Vec::new();
                    let mut mark = |right: &mut f32, icon: WmIcon, color: Color32, name: String| {
                        let at = Rect::from_min_size(
                            pos2(*right - metrics.icon, mid - metrics.icon / 2.0),
                            egui::Vec2::splat(metrics.icon),
                        );
                        sue_wm::icons::paint(&painter, at, icon, color);
                        *right = at.left() - metrics.gap;
                        marks.push((at, name));
                        at
                    };
                    // The lock, a button of its own at the row's right
                    // end: closed while the layer is locked, open (and
                    // quiet) while it is not.
                    let lock_at = Rect::from_center_size(
                        pos2(right - cell / 2.0, mid),
                        egui::Vec2::splat(cell),
                    );
                    right = lock_at.left() - metrics.gap;
                    let lock_name = if info.locked {
                        tr!("unlock-layer")
                    } else {
                        tr!("lock-layer")
                    };
                    let lock_response = sue_wm::ui::icon_button(
                        ("sue-paint-row-lock", info.id.to_u128()),
                        if info.locked {
                            WmIcon::Lock
                        } else {
                            WmIcon::Unlock
                        },
                        &lock_name,
                    )
                    .quiet()
                    .selected(info.locked)
                    .show_at(ui, lock_at, theme);
                    if lock_response.clicked() {
                        events.lock = Some((info.id, !info.locked));
                    }
                    if let Ok(entity) = arena.get_by_id(info.id) {
                        let effects = crate::effects::Effects::of(entity, 72.0);
                        if crate::anim::motion::keyframes_on(entity) {
                            let pen = mark(
                                &mut right,
                                WmIcon::ToolPen,
                                muted,
                                tr!("layer-mark-keyframes"),
                            );
                            let small = Rect::from_min_size(pen.center(), pen.size() / 2.0);
                            sue_wm::icons::paint(&painter, small, WmIcon::Lock, theme.text);
                        }
                        if effects.tone.is_some() {
                            mark(&mut right, WmIcon::Tone, muted, tr!("layer-mark-tone"));
                        }
                        if effects.border.is_some() {
                            mark(
                                &mut right,
                                WmIcon::BorderEffect,
                                muted,
                                tr!("layer-mark-border"),
                            );
                        }
                        if let Some(color) = effects.color {
                            // The layer color, and its sub color beside it.
                            let chips = [
                                (Some(color), tr!("layer-mark-color")),
                                (effects.sub_color, tr!("layer-mark-sub-color")),
                            ];
                            for (rgb, name) in chips.into_iter().rev() {
                                let Some(rgb) = rgb else {
                                    continue;
                                };
                                let [r, g, b] = crate::color::bytes(rgb);
                                let chip = Rect::from_min_size(
                                    pos2(right - metrics.icon / 2.0, mid - metrics.icon / 2.0),
                                    egui::Vec2::new(metrics.icon / 2.0, metrics.icon),
                                );
                                painter.rect_filled(
                                    chip,
                                    theme.radius(Radius::Xs),
                                    Color32::from_rgb(r, g, b),
                                );
                                painter.rect_stroke(
                                    chip,
                                    theme.radius(Radius::Xs),
                                    theme.hairline(),
                                    StrokeKind::Inside,
                                );
                                right = chip.left() - metrics.gap;
                                marks.push((chip, name));
                            }
                        }
                    }
                    if info.style.draft {
                        let edge = full.left() + metrics.gap;
                        marks.push((
                            Rect::from_min_max(
                                pos2(full.left(), full.top()),
                                pos2(edge + metrics.gap, full.bottom()),
                            ),
                            tr!("layer-mark-draft"),
                        ));
                    }
                    for (at, name) in marks {
                        let told = ui.interact(
                            at,
                            Id::unique(("sue-paint-layer-mark", info.id.to_u128(), name.as_str())),
                            Sense::hover(),
                        );
                        told.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::Image, true, &name)
                        });
                        tooltip(told, &Tip::new(&name), theme);
                    }
                    // Text: the mode and opacity over the name.
                    let top_line = match info.kind {
                        LayerKind::Paper => tr!("paper-2"),
                        _ => format!(
                            "{} % {}",
                            sue_lang::number(f64::from(info.style.opacity) * 100.0, 0),
                            sue_lang::translate("model", info.style.blend.label())
                        ),
                    };
                    let width = (right - left).max(0.0);
                    let caption = theme.text_font(TextRole::Caption);
                    painter
                        .with_clip_rect(Rect::from_min_max(
                            pos2(left, full.top()),
                            pos2(right, full.bottom()),
                        ))
                        .text(
                            pos2(left, mid - metrics.gap),
                            Align2::LEFT_BOTTOM,
                            top_line,
                            caption,
                            muted,
                        );
                    let renaming = self
                        .renaming
                        .as_ref()
                        .filter(|(id, _)| *id == info.id)
                        .map(|(_, name)| name.clone());
                    if let Some(mut name) = renaming {
                        let field = Rect::from_min_size(
                            pos2(left, mid),
                            egui::Vec2::new(width, Density::Compact.control_height()),
                        );
                        let edit = sue_wm::ui::text_field(
                            ("sue-paint-rename", info.id.to_u128()),
                            &mut name,
                        )
                        .label(&tr!("change-layer-name-ellipsis"))
                        .show_at(ui, field, theme);
                        // The field takes the keys once, as it opens, with
                        // the whole name selected for typing over; asking
                        // every frame would keep the focus through Enter,
                        // so the new name would never be taken. It asks
                        // once the double click that opened it is over: a
                        // press or release beside the field in the frame
                        // it asks would take the focus straight back.
                        let opened = Id::unique(("sue-paint-rename-opened", info.id.to_u128()));
                        let clicking = ui.input(|input| {
                            input.pointer.any_down() || input.pointer.any_released()
                        });
                        if !clicking
                            && !ui.data(|data| data.get_temp::<bool>(opened).unwrap_or(false))
                        {
                            ui.data_mut(|data| data.insert_temp(opened, true));
                            edit.request_focus();
                            if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), edit.id) {
                                state.cursor.set_char_range(Some(
                                    egui::text::CCursorRange::select_all_str(&name),
                                ));
                                state.store(ui.ctx(), edit.id);
                            }
                        }
                        if edit.lost_focus() {
                            ui.data_mut(|data| data.remove::<bool>(opened));
                            events.rename = Some((
                                info.id,
                                name.clone(),
                                ui.input(|input| input.key_pressed(egui::Key::Escape)),
                            ));
                        }
                        self.renaming = Some((info.id, name));
                    } else {
                        // A rename that ended without the field letting go
                        // (Layer, Change Layer Name moved it to another
                        // layer) leaves no mark, so the next one takes the
                        // keys again.
                        let opened = Id::unique(("sue-paint-rename-opened", info.id.to_u128()));
                        ui.data_mut(|data| data.remove::<bool>(opened));
                        let arena = &cx.world.arena;
                        // An animation folder names the cel it shows now.
                        let shows = (is_folder && crate::anim::is_animation_folder(arena, info.id))
                            .then_some(sequence.as_ref())
                            .flatten()
                            .and_then(|sequence| {
                                let track = crate::anim::track_of(sequence, info.id)?;
                                crate::anim::cel_at(&sequence.tracks[track], sequence.rate, frame)
                            })
                            .and_then(|cel| arena.get_by_id(cel).ok())
                            .map(|cel| cel.name().to_owned());
                        let name = match (shows, doc::is_reference(arena, info.id)) {
                            (Some(cel), _) => {
                                tr!("folder-shows-cel", name = info.name.as_str(), cel = cel)
                            }
                            (None, true) => tr!("reference", name = info.name.as_str()),
                            _ if crate::three::is_3d(arena, info.id) => {
                                tr!("layer-3d-name", name = info.name.as_str())
                            }
                            _ => info.name.clone(),
                        };
                        let name_font = theme.text_font(TextRole::Body);
                        let name_color = if visible { theme.text } else { muted };
                        let name_height = painter
                            .layout_no_wrap(name.clone(), name_font.clone(), name_color)
                            .size()
                            .y;
                        // The mode icon, before the name.
                        let side = metrics.icon + metrics.gap;
                        let name_left = left + side + metrics.gap;
                        painter
                            .with_clip_rect(Rect::from_min_max(
                                pos2(name_left, full.top()),
                                pos2(right, full.bottom()),
                            ))
                            .text(
                                pos2(name_left, mid + metrics.gap),
                                Align2::LEFT_TOP,
                                name,
                                name_font,
                                name_color,
                            );
                        let mode = LayerMode::of(arena, info);
                        let mode_at = Rect::from_center_size(
                            pos2(left + side / 2.0, mid + metrics.gap + name_height / 2.0),
                            egui::Vec2::splat(side),
                        );
                        let mode_name = tr!("layer-mode-now", mode = mode.label());
                        let mode_response = sue_wm::ui::icon_button(
                            ("sue-paint-row-mode", info.id.to_u128()),
                            mode.icon(),
                            &mode_name,
                        )
                        .quiet()
                        .selected(mode != LayerMode::Normal)
                        .show_at(ui, mode_at, theme);
                        if mode_response.clicked() {
                            self.layer_palette.mode_menu =
                                (self.layer_palette.mode_menu != Some(info.id)).then_some(info.id);
                        }
                        if self.layer_palette.mode_menu == Some(info.id) {
                            let mut open = true;
                            let mut picked = None;
                            sue_wm::ui::popover(
                                ui.ctx(),
                                Id::unique(("sue-paint-row-mode-menu", info.id.to_u128())),
                                mode_at,
                                &mut open,
                                theme,
                                |ui| {
                                    for option in LayerMode::ALL {
                                        if !option.fits(info, is_folder) {
                                            continue;
                                        }
                                        if sue_wm::ui::radio(
                                            ("sue-paint-row-mode-option", option.id()),
                                            &option.label(),
                                            option == mode,
                                        )
                                        .show(ui, theme)
                                        .clicked()
                                        {
                                            picked = Some(option);
                                        }
                                    }
                                },
                            );
                            if !open || picked.is_some() {
                                self.layer_palette.mode_menu = None;
                            }
                            if let Some(option) = picked {
                                events.mode = Some((info.id, option));
                            }
                        }
                    }
                    if info.style.clip {
                        // Clipped to the layer below: a line down the left
                        // of its thumbnail.
                        let x = thumb.left() - metrics.gap;
                        painter.vline(
                            x,
                            full.shrink(metrics.pad).y_range(),
                            theme.selected_stroke(),
                        );
                    }
                    let arena = &cx.world.arena;
                    let correction = arena
                        .get_by_id(info.id)
                        .ok()
                        .filter(|entity| entity.class() == doc::CORRECTION)
                        .and_then(|entity| entity.property(doc::CORRECTION_FILTER))
                        .and_then(Value::as_str)
                        .and_then(|text| {
                            crate::filters::Filter::from_text(text)
                                .map(|filter| (filter, text.to_owned()))
                        });
                    let modifiers = ui.input(|input| input.modifiers);
                    if response.double_clicked()
                        && let Some((filter, text)) = correction
                    {
                        // A correction layer's settings, as Clip Studio Paint
                        // opens them on a double-click.
                        events.reopen = Some((info.id, filter, text));
                    } else if response.double_clicked() {
                        self.renaming = Some((info.id, info.name.clone()));
                    } else if response.clicked() && modifiers.shift {
                        events.range = Some(info.id);
                    } else if response.clicked() && modifiers.command {
                        // Ctrl+click picks more layers.
                        events.also = Some(info.id);
                    } else if response.secondary_clicked() && also {
                        // A right click on one of the picked layers keeps
                        // them all picked, so its list acts on every one.
                        events.current = Some(info.id);
                    } else if response.clicked() || response.secondary_clicked() {
                        events.pick = Some(info.id);
                        if let (Some(folder), Some(sequence)) = (folder, sequence.as_ref())
                            && let Some(track) = crate::anim::track_of(sequence, folder)
                            && let Some(start) =
                                crate::anim::cels::first_frame_of(sequence, track, info.id)
                        {
                            events.cel = Some((track, start));
                        }
                    }
                    let state = |command: &str| self.state(command, &Facts::of(cx));
                    response.context_menu(|ui| {
                        if let Some(command) = sue_wm::context_items(ui, &menu, &state) {
                            events.menu = Some(command);
                        }
                    });
                }
                // A search that finds nothing says so, instead of an
                // empty list that looks like a picture with no layers.
                if shown == 0 && search.is_some() {
                    sue_wm::ui::empty_state(
                        ("sue-paint-search-none", salt),
                        &tr!("search-layer-none"),
                    )
                    .icon(WmIcon::Search)
                    .detail(&tr!("search-layer-none-detail"))
                    .show(ui, theme);
                }
            },
        );
    }
}
