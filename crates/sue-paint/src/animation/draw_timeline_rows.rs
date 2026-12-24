// The body of `timeline_ui`'s row loop, included there as one expression.
        for (index, row) in layout.iter().copied().enumerate() {
            let top = rows_top + row.top - down;
            if top > area.bottom() || top + row.height < rows_top {
                continue;
            }
            let track = &sequence.tracks[row.track];
            let name_rect =
                Rect::from_min_size(pos2(names.left(), top), vec2(names.width(), row.height));
            let cells = Rect::from_min_size(
                pos2(frames_area.left(), top),
                vec2(frames_area.width(), row.height),
            );
            if row.kind == Kind::Cels {
                self.anim_ui.cel_rows.push((cells, row.track));
            }
            let chosen = row.track == current_track;
            if chosen {
                names_painter.rect_filled(name_rect, CornerRadius::ZERO, theme.fill_selected());
                cells_painter.rect_filled(cells, CornerRadius::ZERO, theme.fill_hover());
            }
            names_painter.hline(names.x_range(), name_rect.bottom(), theme.hairline());
            cells_painter.hline(frames_area.x_range(), name_rect.bottom(), theme.hairline());
            // The frames picked on this row.
            if let Some(selection) = &selection
                && selection.tracks.contains(&row.track)
            {
                cells_painter.rect_filled(
                    Rect::from_min_max(
                        pos2(column(selection.start), top),
                        pos2(column(selection.end), top + row.height),
                    ),
                    CornerRadius::ZERO,
                    theme.fill_selected(),
                );
            }
            // The name column: the eye, the kind, the name and what shows.
            let line = top + row_size / 2.0;
            let target = keyed(track);
            let locked = target
                .and_then(|layer| cx.world.arena.get_by_id(layer).ok())
                .is_some_and(|entity| {
                    entity
                        .property(sue_model::picture::LOCKED)
                        .and_then(sue_core::Value::as_bool)
                        .unwrap_or(false)
                });
            let visible = target
                .and_then(|layer| cx.world.arena.get_by_id(layer).ok())
                .map_or(!track.muted, |entity| {
                    sue_model::picture::LayerStyle::of(entity).visible
                });
            // The layer's palette color, as a strip at the left of its
            // name and the line of what each cel holds.
            let tint = target
                .and_then(|layer| crate::doc::palette_color(&cx.world.arena, layer))
                .map(palette_ink);
            if let Some(tint) = tint {
                names_painter.rect_filled(
                    Rect::from_min_max(
                        pos2(names.left(), top),
                        pos2(names.left() + theme.space(Space::S2), top + row.height),
                    ),
                    CornerRadius::ZERO,
                    tint,
                );
            }
            let icon_side = density.icon();
            let eye_rect = Rect::from_center_size(
                pos2(names.left() + pad + icon_side / 2.0, line),
                egui::Vec2::splat(row_size),
            );
            if row.kind != Kind::Audio {
                let eye = wm_ui::icon_button(
                    ("timeline-eye", row.track),
                    icon(if visible { "eye" } else { "eye-off" }),
                    &if row.kind == Kind::Cels {
                        tr!("show-or-hide-the-animation-folder")
                    } else {
                        tr!("show-or-hide")
                    },
                )
                .quiet()
                .show_at(ui, eye_rect.intersect(rows_area), theme);
                if eye.clicked() {
                    actions.push(Action::Eye(row.track, !visible));
                }
            }
            let kind_icon = match row.kind {
                Kind::Camera => "film",
                Kind::Cels => "animation-folder",
                Kind::Layer => "layers",
                Kind::Audio => "audio",
            };
            // Inside a folder the rest is indented; a folder holding other
            // rows has its fold arrow, which folds it in the Layer palette
            // too.
            let indent = row.depth as f32 * icon_side;
            // The fold arrows' room, while any row has one.
            let fold_room = if parents.is_empty() { 0.0 } else { icon_side };
            let fold_rect = Rect::from_center_size(
                pos2(eye_rect.right() + indent + fold_room / 2.0, line),
                egui::Vec2::splat(icon_side),
            );
            if let Some(folder) = target.filter(|folder| parents.contains(folder)) {
                let open = crate::doc::is_open(&cx.world.arena, folder);
                let fold = wm_ui::icon_button(
                    ("timeline-fold", row.track),
                    icon(if open { "caret-down" } else { "caret-right" }),
                    &tr!("fold-or-unfold-folder"),
                )
                .quiet()
                .show_at(ui, fold_rect.intersect(rows_area), theme);
                if fold.clicked() {
                    actions.push(Action::Fold(folder, !open));
                }
            }
            let kind_rect = Rect::from_center_size(
                pos2(
                    eye_rect.right() + indent + fold_room + icon_side / 2.0,
                    line,
                ),
                egui::Vec2::splat(icon_side),
            );
            sue_wm::icons::paint(
                &names_painter,
                kind_rect,
                icon(kind_icon),
                theme.text_muted(),
            );
            let cel_now = (row.kind == Kind::Cels)
                .then(|| anim::cel_at(track, sequence.rate, frame))
                .flatten();
            // With keyframes on, the track is the layer's transform
            // (TRV-2), as Clip Studio Paint names it.
            let keyed = anim::setup::track_layer(track)
                .or_else(|| anim::track_folder(track))
                .and_then(|layer| cx.world.arena.get_by_id(layer).ok())
                .is_some_and(anim::motion::keyframes_on);
            let title = match (row.kind, cel_now) {
                (Kind::Cels | Kind::Layer, _) if keyed => format!(
                    "{} : {}",
                    anim::track_name(&cx.world.arena, track),
                    tr!("transform")
                ),
                (Kind::Cels, Some(cel)) => format!(
                    "{} : {}",
                    anim::track_name(&cx.world.arena, track),
                    cx.world
                        .arena
                        .get_by_id(cel)
                        .map_or_else(|_| "?".to_owned(), |entity| entity.name().to_owned())
                ),
                (Kind::Audio, _) if track.muted => format!("{}{}", track.name, tr!("muted")),
                (Kind::Audio, _) => track.name.clone(),
                _ => anim::track_name(&cx.world.arena, track),
            };
            names_painter.text(
                pos2(kind_rect.right() + pad, line),
                Align2::LEFT_CENTER,
                title,
                font.clone(),
                // A locked layer reads as such: its name in the danger
                // color, with the lock beside it.
                if locked {
                    theme.danger()
                } else if chosen {
                    theme.text
                } else {
                    theme.text_muted()
                },
            );
            if locked {
                sue_wm::icons::paint(
                    &names_painter,
                    Rect::from_center_size(
                        pos2(names.right() - pad - icon_side / 2.0, line),
                        egui::Vec2::splat(icon_side),
                    ),
                    icon("lock"),
                    theme.text_muted(),
                );
            }
            let thumb_height = row_size * thumbs.rows();
            if let Some(cel) = cel_now
                && thumb_height > 0.0
            {
                // The cel's picture keeps the canvas's shape.
                let height = thumb_height - pad;
                let rect = Rect::from_min_size(
                    pos2(kind_rect.left(), top + row_size + row.band),
                    vec2(height * aspect, height),
                )
                .intersect(rows_area);
                self.cel_thumb(&names_painter, rect, cel, cx, theme);
            }
            let name_click = ui.interact(
                Rect::from_min_max(pos2(kind_rect.left(), name_rect.top()), name_rect.max)
                    .intersect(rows_area),
                ui.scope_id().with(("timeline-name", row.track)),
                Sense::click(),
            );
            if name_click.clicked() {
                actions.push(Action::Go {
                    track: row.track,
                    frame,
                });
            }

            // The frames: the clips in the palette color, unless Show
            // Palette Color on Clips is off.
            let clip_tint = tint.filter(|_| !self.anim_ui.palette_clips_hidden);
            match row.kind {
                Kind::Cels => {
                    let keys = anim::keys(track, sequence.rate);
                    for (key, (at, cel)) in keys.iter().enumerate() {
                        if *at >= last_seen || *at >= length {
                            continue;
                        }
                        let end = keys
                            .get(key + 1)
                            .map_or(length, |(next, _)| *next)
                            .min(last_seen);
                        let x = column(*at);
                        // A blank key that names a cel to come reads its
                        // name, muted, until the cel is made.
                        let wanted = if cel.is_none() {
                            anim::editing::wanted_cels(track, sequence.rate)
                                .into_iter()
                                .find(|(frame, _)| frame == at)
                                .map(|(_, name)| name)
                        } else {
                            None
                        };
                        let ink = if wanted.is_some() {
                            theme.text_muted()
                        } else {
                            theme.text
                        };
                        let name = cel.map_or_else(
                            || wanted.unwrap_or_else(|| "x".to_owned()),
                            |cel| {
                                cx.world.arena.get_by_id(cel).map_or_else(
                                    |_| "?".to_owned(),
                                    |entity| entity.name().to_owned(),
                                )
                            },
                        );
                        cells_painter.text(
                            pos2(x + pad / 2.0, line + row.band),
                            Align2::LEFT_CENTER,
                            name,
                            font.clone(),
                            ink,
                        );
                        if let Some(cel) = cel {
                            // A line for as long as it shows.
                            cells_painter.hline(
                                (x + pad / 2.0)..=column(end) - pad / 2.0,
                                top + row_size - pad / 2.0 + row.band,
                                clip_tint.map_or_else(
                                    || Stroke::new(theme.hairline().width, theme.text_muted()),
                                    |tint| Stroke::new(thick, tint),
                                ),
                            );
                            if thumb_height > 0.0 {
                                let width = ((end - at) as f32 * step - pad / 2.0)
                                    .clamp(pad, thumb_height * aspect);
                                let rect = Rect::from_min_size(
                                    pos2(x + pad / 4.0, top + row_size + row.band),
                                    vec2(width, thumb_height - pad),
                                );
                                self.cel_thumb(&cells_painter, rect, *cel, cx, theme);
                            }
                        }
                    }
                    // Track labels, in the strip over the cels: an
                    // in-between to draw an open circle, one drawn a
                    // filled circle, a reverse sheet a bar.
                    for (at, label) in anim::editing::track_labels(track) {
                        let center = pos2(column(at) + step / 2.0, top + row.notes / 2.0);
                        let radius = (step / 4.0).min(pad / 2.0 + 1.0);
                        if below.contains(center) {
                            crate::launchers::note_palette_mark(
                                ui.ctx(),
                                &format!("track-label.{}.{at}", row.track),
                                center,
                            );
                        }
                        match label {
                            TrackLabel::InBetween => {
                                cells_painter.dot_stroke(center, radius, Stroke::new(thick, theme.text));
                            }
                            TrackLabel::InBetweenDone => {
                                cells_painter.dot_filled(center, radius, theme.text);
                            }
                            TrackLabel::ReverseSheet => {
                                cells_painter.hline(
                                    (center.x - radius)..=(center.x + radius),
                                    center.y,
                                    Stroke::new(thick, theme.text),
                                );
                            }
                        }
                    }
                    // Named track labels, in their strip over the cels:
                    // the text from their frame, a line under it over
                    // their range.
                    for note in anim::editing::track_notes(track) {
                        let from = column(note.frame);
                        if note.range > 1 {
                            cells_painter.hline(
                                (from + pad / 4.0)..=column(note.frame + note.range) - pad / 4.0,
                                top + row.notes - thick,
                                Stroke::new(thick, theme.text_muted()),
                            );
                        }
                        cells_painter.text(
                            pos2(from + pad / 2.0, top + row.notes / 2.0),
                            Align2::LEFT_CENTER,
                            &note.name,
                            font.clone(),
                            theme.text_muted(),
                        );
                    }
                }
                Kind::Layer => {
                    // Its clips: the frames it shows on.
                    for clip in track.clips() {
                        let from = clip.start.frame(sequence.rate).max(0) as u32;
                        let to = clip.end().frame(sequence.rate).max(0) as u32;
                        let bar = Rect::from_min_max(
                            pos2(column(from) + 1.0, top + pad / 2.0),
                            pos2(column(to) - 1.0, top + row.height - pad / 2.0),
                        );
                        cells_painter.rect_filled(
                            bar,
                            CornerRadius::same(theme.radius(wm_ui::Radius::Xs) as u8),
                            theme.surface(2),
                        );
                        if let Some(tint) = clip_tint {
                            // A band of the palette color along its top.
                            cells_painter.rect_filled(
                                Rect::from_min_size(bar.min, vec2(bar.width(), thick + thick)),
                                CornerRadius::ZERO,
                                tint,
                            );
                        }
                        cells_painter.rect_stroke(
                            bar,
                            CornerRadius::same(theme.radius(wm_ui::Radius::Xs) as u8),
                            Stroke::new(theme.hairline().width, theme.border_strong()),
                            egui::StrokeKind::Inside,
                        );
                    }
                }
                Kind::Camera | Kind::Audio => {}
            }
            // Keys of the camera, a layer or a folder: a mark each, shaped
            // by how it moves on; an animation folder's in the band over
            // its cels. Each names its frame and how it moves on, on hover.
            let mut key_tip: Option<String> = None;
            // Where each mark is, so a press on one drags that keyframe.
            let mut key_spots: Vec<(EntityId, u32, Rect)> = Vec::new();
            if row.kind != Kind::Audio
                && let Some(layer) = target
                && (row.kind == Kind::Camera
                    || cx
                        .world
                        .arena
                        .get_by_id(layer)
                        .is_ok_and(anim::motion::keyframes_on))
            {
                let size = (row_size / 2.0).min(step.max(pad));
                for time in anim::motion::key_times(&cx.world.arena, layer) {
                    let at = time.frame(sequence.rate).max(0) as u32;
                    let ease =
                        anim::motion::ease_at(&cx.world.arena, layer, time).unwrap_or(Ease::Linear);
                    let y = if row.kind == Kind::Cels && row.band > row.notes {
                        top + (row.band + row.notes) / 2.0
                    } else if row.kind == Kind::Cels {
                        top + row.height - row_size / 2.0
                    } else {
                        line
                    };
                    let center = pos2(column(at) + step / 2.0, y);
                    key_mark(&cells_painter, center, size, ease, theme.text);
                    let spot = Rect::from_center_size(center, egui::Vec2::splat(size.max(pad)));
                    key_spots.push((layer, at, spot));
                    if below.contains(center) {
                        crate::launchers::note_palette_mark(
                            ui.ctx(),
                            &format!("keyframe.{}.{at}", row.track),
                            center,
                        );
                    }
                    if hover.is_some_and(|pos| below.contains(pos) && spot.contains(pos)) {
                        key_tip = Some(tr!(
                            "keyframe-at-frame",
                            frame = self.anim_ui.unit.show(at, fps),
                            ease = match ease {
                                Ease::Smooth => tr!("keyframe-smooth"),
                                Ease::Linear => tr!("keyframe-linear"),
                                Ease::Hold => tr!("keyframe-hold"),
                            }
                        ));
                    }
                }
            }
            if row.kind == Kind::Audio {
                // The sound's clip: its name, its waveform, dragged to move.
                let Some(clip) = track.clips().first() else {
                    continue;
                };
                let begin = clip.start.frame(sequence.rate);
                let span = ((clip.duration.seconds() * anim::fps(&sequence)).ceil() as i64).max(1);
                let moved = match self.audio_drag {
                    Some((dragging, from, _)) if dragging == row.track => {
                        ui.ctx().pointer_latest_pos().map_or(0, |pos| {
                            (origin + (pos.x - frames_area.left()) / step).floor() as i64 - from
                        })
                    }
                    _ => 0,
                };
                let shown_at = (begin + moved).max(0);
                let x0 = frames_area.left() + (shown_at as f32 - origin) * step;
                let bar = Rect::from_min_max(
                    pos2(x0, top + pad / 2.0),
                    pos2(x0 + span as f32 * step, top + row.height - pad / 2.0),
                );
                let ink = if track.muted {
                    theme.text_disabled(theme.panel)
                } else {
                    theme.text
                };
                cells_painter.rect_filled(
                    bar,
                    CornerRadius::same(theme.radius(wm_ui::Radius::Sm) as u8),
                    theme.surface(2),
                );
                let wave =
                    Rect::from_min_max(pos2(bar.left(), bar.top() + row_size / 2.0), bar.max)
                        .shrink2(egui::Vec2::Y * half_pad);
                self.waveform(&cells_painter, wave.intersect(below), clip.source, cx, ink);
                cells_painter.text(
                    bar.left_top() + vec2(pad, quarter_row),
                    Align2::LEFT_CENTER,
                    format!(
                        "{}  {}",
                        track.name,
                        tr!(
                            "volume-db",
                            value = format!(
                                "{:+.1}",
                                super::forms::AudioClipForm::decibels(anim::volume_of(clip))
                            )
                        )
                    ),
                    micro.clone(),
                    ink,
                );
                let response = ui.interact(
                    cells.intersect(below),
                    ui.scope_id().with(("timeline-audio", row.track)),
                    Sense::click_and_drag(),
                );
                if response.hovered() {
                    ui.ctx().set_cursor_icon(if response.dragged() {
                        CursorIcon::Grabbing
                    } else {
                        CursorIcon::Grab
                    });
                }
                if response.drag_started()
                    && !panning
                    && let Some(pos) = response.interact_pointer_pos()
                {
                    self.audio_drag = Some((
                        row.track,
                        (origin + (pos.x - frames_area.left()) / step).floor() as i64,
                        begin,
                    ));
                    self.anim_ui.audio_track = Some(row.track);
                }
                if response.dragged() {
                    // The frame it would start on.
                    cells_painter.text(
                        bar.right_center() + Vec2::X * pad,
                        Align2::LEFT_CENTER,
                        self.anim_ui.unit.show(shown_at.max(0) as u32, fps),
                        font.clone(),
                        theme.text,
                    );
                }
                if response.drag_stopped()
                    && let Some((dragging, from, was)) = self.audio_drag.take()
                    && dragging == row.track
                {
                    let to = response.interact_pointer_pos().map_or(was, |pos| {
                        was + (origin + (pos.x - frames_area.left()) / step).floor() as i64 - from
                    });
                    if to != was {
                        audio_drop = Some((row.track, to.max(0)));
                    }
                }
                if response.secondary_clicked() || response.clicked() {
                    self.anim_ui.audio_track = Some(row.track);
                }
                if response.double_clicked() {
                    actions.push(Action::AudioSettings(row.track));
                }
                let items = self.cell_menu(cx, picture, &sequence, row);
                let registry = crate::commands::registry();
                let facts = sue_wm::Facts::of(cx);
                if let Some(picked) = wm_ui::context_menu(
                    ui,
                    &response,
                    &items,
                    &|name| registry.state(self, &facts, name),
                    theme,
                ) {
                    menu_picked = Some(picked);
                }
                continue;
            }

            // Pointer on the frames: click, drag, Shift and click, double
            // click, right click.
            let response = ui.interact(
                cells.intersect(below),
                ui.scope_id().with(("timeline-cells", row.track)),
                Sense::click_and_drag(),
            );
            let response = match key_tip {
                Some(tip) => response.on_hover_text_at_pointer(tip),
                None => response,
            };
            self.cells_keyboard(
                ui,
                &response,
                (row.track, frame, length),
                &mut actions,
                (
                    Rect::from_min_max(
                        pos2(column(frame), top),
                        pos2(column(frame + 1), top + row.height),
                    )
                    .intersect(below),
                    &cells_painter,
                ),
                theme,
            );
            if panning {
                continue;
            }
            let shift_held = ui.input(|input| input.modifiers.shift);
            // A drag starts where the button went down, not where the
            // pointer is once it has moved far enough to be a drag.
            if response.drag_started()
                && let Some(pos) = ui
                    .input(|input| input.pointer.press_origin())
                    .or_else(|| response.interact_pointer_pos())
            {
                let at = at_pointer(pos);
                // What is picked moves (a click picks a cel); a drag from
                // anywhere else picks a box of frames.
                let moving = selection
                    .as_ref()
                    .is_some_and(|selection| selection.contains(row.track, at));
                // The first frame of a cel picked alone: the drag moves
                // where the cel starts, so the cel before it holds longer
                // or shorter.
                let alone = selection.as_ref().is_some_and(|selection| {
                    selection.tracks == [row.track]
                        && selection.start == at
                        && selection.span() == 1
                });
                let key = if alone && row.kind == Kind::Cels {
                    anim::editing::key_moves(&sequence, row.track, at, length)
                        .map(|range| (*range.start(), *range.end()))
                } else {
                    None
                };
                // A press on a keyframe's mark drags that keyframe.
                let keyframe = key_spots
                    .iter()
                    .find(|(_, _, spot)| spot.contains(pos))
                    .map(|(layer, frame, _)| (*layer, *frame));
                self.anim_ui.press = Some(match keyframe {
                    Some((layer, frame)) => Press {
                        track: index,
                        frame,
                        moving: false,
                        key: None,
                        keyframe: Some(layer),
                    },
                    None => Press {
                        track: index,
                        frame: at,
                        moving,
                        key,
                        keyframe: None,
                    },
                });
            }
            if response.clicked()
                && let Some(pos) = response.interact_pointer_pos()
            {
                // The frames keep the keyboard after a click: the arrows
                // step on from the frame picked.
                response.request_focus();
                let at = at_pointer(pos).min(length - 1);
                if shift_held {
                    // Shift and a click picks a run of frames from the
                    // frame shown, across the tracks between.
                    let from_row = layout
                        .iter()
                        .position(|other| other.track == current_track)
                        .unwrap_or(index);
                    let tracks = layout[from_row.min(index)..=from_row.max(index)]
                        .iter()
                        .filter(|other| other.kind != Kind::Audio)
                        .map(|other| other.track)
                        .collect();
                    actions.push(Action::Select(Selection::dragged(tracks, frame, at)));
                } else {
                    // A click picks that frame alone, so a drag from it
                    // moves it; the layer picked until now is kept for a
                    // double click.
                    if !response.double_clicked() {
                        self.anim_ui.picked_before = self.layer();
                    }
                    self.anim_ui.selection = Some(Selection::dragged(vec![row.track], at, at));
                    actions.push(Action::Go {
                        track: row.track,
                        frame: at,
                    });
                }
            }
            if response.double_clicked()
                && row.kind == Kind::Cels
                && let Some(pos) = response.interact_pointer_pos()
            {
                // A double click shows there the layer picked before its
                // first click (which picked the cel shown there).
                let layer =
                    self.anim_ui.picked_before.take().filter(|layer| {
                        anim::may_show(&cx.world.arena, &sequence, row.track, *layer)
                    });
                if let Some(layer) = layer {
                    actions.push(Action::Assign {
                        track: row.track,
                        frame: at_pointer(pos).min(length - 1),
                        cel: Some(layer),
                    });
                }
            }
            if response.secondary_clicked()
                && let Some(pos) = response.interact_pointer_pos()
            {
                let at = at_pointer(pos).min(length - 1);
                let inside = selection
                    .as_ref()
                    .is_some_and(|selection| selection.contains(row.track, at));
                if !inside {
                    self.anim_ui.selection = None;
                }
                if let Some(doc) = self.doc_mut() {
                    doc.track = row.track;
                }
                self.go_to_frame(&cx.world.arena, i64::from(at));
            }
            let items = self.cell_menu(cx, picture, &sequence, row);
            let registry = crate::commands::registry();
            let facts = sue_wm::Facts::of(cx);
            if let Some(picked) = wm_ui::context_menu(
                ui,
                &response,
                &items,
                &|name| registry.state(self, &facts, name),
                theme,
            ) {
                menu_picked = Some(picked);
            }
        }
