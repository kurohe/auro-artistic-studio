//! The New window.

use super::*;

/// The Preset list (with the animation presets when making an
/// animation), Delete preset, and the Unit.
pub(super) fn preset_row(ui: &mut Ui, new: &mut NewDialog, theme: &Theme) {
    let animation = new.project == Project::Animation;
    let mut presets = new_presets();
    for own in &new.own {
        presets.add(own.preset());
    }
    let mut names = vec![tr!("custom")];
    let anims = if animation {
        animation_presets().to_vec()
    } else {
        Vec::new()
    };
    names.extend(anims.iter().map(AnimationPreset::name));
    let library: Vec<Preset> = presets.for_target(NEW_PRESET_TARGET).cloned().collect();
    names.extend(library.iter().map(|preset| preset.name.clone()));
    let mut chosen = new
        .preset
        .as_ref()
        .and_then(|shown| names.iter().position(|name| name == shown))
        .unwrap_or(0);
    let name = bare(tr!("preset"));
    let response = dropdown("sue-paint-preset", &mut chosen, &names)
        .label(&name)
        .show(ui, theme);
    if tip(response, &name, "", theme).changed() {
        if chosen == 0 {
            new.preset = None;
        } else if let Some(preset) = anims.get(chosen - 1) {
            new.apply_animation(preset);
        } else if let Some(preset) = library.get(chosen - 1 - anims.len()) {
            new.apply_preset(preset);
        }
    }
    // Delete takes away a preset registered here (Register preset is in
    // the footer).
    let own = new
        .preset
        .as_ref()
        .is_some_and(|name| new.own.iter().any(|preset| preset.name == *name));
    let delete = if own {
        tr!("delete-preset")
    } else {
        tr!("delete-preset-own-only")
    };
    let response = icon_button("sue-paint-new-delete-preset", Icon::Delete, &delete)
        .enabled(own)
        .show(ui, theme);
    if response.clicked() {
        new.preset_action = Some(false);
    }
    let units: Vec<&str> = Unit::ALL.iter().map(|unit| unit.label()).collect();
    let mut unit = Unit::ALL
        .iter()
        .position(|unit| *unit == new.unit)
        .unwrap_or(0);
    let name = bare(tr!("unit"));
    let response = dropdown("sue-paint-unit", &mut unit, &units)
        .label(&name)
        .show(ui, theme);
    if tip(response, &name, "", theme).changed() {
        new.unit = Unit::ALL[unit];
    }
}

/// The Canvas group of a picture or a comic: width and height with the
/// paper sizes, resolution, expression color, paper color.
pub(super) fn canvas_ui(form: &mut FormGrid<'_, '_>, new: &mut NewDialog, theme: &Theme) {
    form.section(&tr!("canvas"));
    size_rows(form, new, theme);
    let name = bare(tr!("basic-expression-color"));
    form.row(&name, |ui| {
        let colors: Vec<String> = Expression::ALL.iter().map(|e| e.label()).collect();
        let chosen = Expression::ALL
            .iter()
            .position(|expression| *expression == new.expression);
        let strip = segmented("sue-paint-color-mode", &colors, chosen).show(ui, theme);
        tip(strip.response, &name, "", theme);
        if let Some(picked) = strip.picked {
            new.expression = Expression::ALL[picked];
        }
    });
    if new.expression == Expression::Monochrome {
        // Which inks a monochrome work draws, and its tones' lines an
        // inch.
        form.row(&tr!("mono-drawing-colors"), |ui| {
            let black = tr!("mono-black");
            check(
                ui,
                "sue-paint-new-mono-black",
                &mut new.mono_black,
                &black,
                "",
                theme,
            );
            let white = tr!("mono-white");
            check(
                ui,
                "sue-paint-new-mono-white",
                &mut new.mono_white,
                &white,
                "",
                theme,
            );
            if !new.mono_black && !new.mono_white {
                new.mono_black = true;
            }
        });
        let name = tr!("default-tone-frequency");
        form.row(&name, |ui| {
            let lpi = tr!("lpi");
            let reads = Reads {
                range: 5.0..=300.0,
                decimals: 1,
                suffix: &lpi,
            };
            number(
                ui,
                "sue-paint-new-frequency",
                &mut new.frequency,
                &reads,
                &name,
                theme,
            );
        });
    }
}

/// Width, height (with the paper sizes and the swap button) and
/// resolution, as rows of `form`.
pub(super) fn size_rows(form: &mut sue_wm::ui::FormGrid<'_, '_>, new: &mut NewDialog, theme: &Theme) {
    let name = bare(tr!("width"));
    form.row(&name, |ui| {
        if length_field(
            ui,
            "sue-paint-new-width",
            &mut new.width,
            new.unit,
            new.dpi,
            &name,
            theme,
        ) {
            new.size = 0;
            new.preset = None;
        }
        let swap = tr!("swap-width-and-height");
        if icon_button("sue-paint-new-swap", Icon::Swap, &swap)
            .show(ui, theme)
            .clicked()
        {
            std::mem::swap(&mut new.width, &mut new.height);
            new.size = 0;
        }
        if new.project != Project::Animation {
            let sizes: Vec<String> = SIZES
                .iter()
                .map(|(name, ..)| crate::localize(name))
                .collect();
            let mut size = new.size;
            let label = tr!("paper-size");
            let response = dropdown("sue-paint-size", &mut size, &sizes)
                .label(&label)
                .show(ui, theme);
            if tip(response, &label, "", theme).changed() && size > 0 {
                let (_, width, height, dpi) = SIZES[size];
                new.width = width;
                new.height = height;
                new.dpi = dpi;
                new.size = size;
                new.preset = None;
            }
        }
    });
    let name = bare(tr!("height"));
    form.row(&name, |ui| {
        if length_field(
            ui,
            "sue-paint-new-height",
            &mut new.height,
            new.unit,
            new.dpi,
            &name,
            theme,
        ) {
            new.size = 0;
            new.preset = None;
        }
    });
    let name = bare(tr!("resolution"));
    form.row(&name, |ui| {
        let dpi = tr!("dpi");
        let reads = Reads {
            range: 1.0..=2400.0,
            decimals: 0,
            suffix: &dpi,
        };
        number(ui, "sue-paint-new-dpi", &mut new.dpi, &reads, &name, theme);
        // The common resolutions, with the one set now in its place among
        // them when it is not one of them (a preset's 192), so the list
        // always shows what the canvas gets.
        let mut common: Vec<f64> = vec![72.0, 150.0, 300.0, 350.0, 600.0, 1200.0];
        if !common.contains(&new.dpi) {
            common.push(new.dpi);
            common.sort_by(f64::total_cmp);
        }
        let names: Vec<String> = common.iter().map(|dpi| format!("{dpi}")).collect();
        let mut chosen = common
            .iter()
            .position(|value| *value == new.dpi)
            .unwrap_or_default();
        let label = tr!("common-resolutions");
        let response = dropdown("sue-paint-dpi", &mut chosen, &names)
            .label(&label)
            .show(ui, theme);
        if tip(response, &label, "", theme).changed()
            && let Some(value) = common.get(chosen)
        {
            new.dpi = *value;
        }
    });
}

/// Create moving illustration: an illustration with a timeline, its
/// frame rate and playback time.
pub(super) fn moving_ui(form: &mut FormGrid<'_, '_>, new: &mut NewDialog, theme: &Theme) {
    form.wide(|ui| {
        let name = tr!("create-animated-illustration");
        let help = tr!("animated-illustration-hint");
        check(
            ui,
            "sue-paint-new-moving",
            &mut new.moving,
            &name,
            &help,
            theme,
        );
    });
    if new.moving {
        rate_and_time(form, new, theme);
    } else {
        form.wide(|ui| note(ui, &tr!("animated-illustration-hint"), theme));
    }
}

/// Template: a check box and the templates to start from (Sue Paint's
/// frame templates and the ones registered with Edit, Register Material,
/// Template).
pub(super) fn template_ui(form: &mut FormGrid<'_, '_>, new: &mut NewDialog, theme: &Theme) {
    form.wide(|ui| {
        let name = tr!("template");
        let help = tr!("new-template-hint");
        check(
            ui,
            "sue-paint-new-template",
            &mut new.template,
            &name,
            &help,
            theme,
        );
        ui.add_enabled_ui(new.template && !new.templates.is_empty(), |ui| {
            let names: Vec<String> = new
                .templates
                .iter()
                .map(|(_, name)| crate::localize(name))
                .collect();
            let label = bare(tr!("new-template-pick"));
            let response = dropdown(
                "sue-paint-new-template-pick",
                &mut new.template_pick,
                &names,
            )
            .label(&label)
            .show(ui, theme);
            tip(response, &label, "", theme);
        });
    });
}

/// Frame rate and playback time, as rows of `form`.
pub(super) fn rate_and_time(form: &mut sue_wm::ui::FormGrid<'_, '_>, new: &mut NewDialog, theme: &Theme) {
    let fps = tr!("fps");
    let name = bare(tr!("frame-rate-2"));
    form.row(&name, |ui| {
        count_field(
            ui,
            "sue-paint-new-fps",
            &mut new.fps,
            1..=120,
            &fps,
            &name,
            theme,
        );
    });
    let name = bare(tr!("playback-time"));
    form.row(&name, |ui| {
        match new.time_unit {
            TimeUnit::Frames => {
                count_field(
                    ui,
                    "sue-paint-new-frames",
                    &mut new.frames,
                    1..=100_000,
                    "",
                    &name,
                    theme,
                );
            }
            TimeUnit::SecondsFrames => {
                let rate = new.fps.max(1);
                let (mut seconds, mut rest) = (new.frames / rate, new.frames % rate);
                let s = tr!("seconds-short");
                let f = tr!("frames-short");
                let changed = count_field(
                    ui,
                    "sue-paint-new-seconds",
                    &mut seconds,
                    0..=3600,
                    &s,
                    &name,
                    theme,
                ) | count_field(
                    ui,
                    "sue-paint-new-rest",
                    &mut rest,
                    0..=rate - 1,
                    &f,
                    &name,
                    theme,
                );
                if changed {
                    new.frames = (seconds * rate + rest).max(1);
                }
            }
        }
        let units = [tr!("time-unit-frames"), tr!("time-unit-seconds-frames")];
        let mut unit = usize::from(new.time_unit == TimeUnit::SecondsFrames);
        let label = tr!("playback-time-unit");
        let response = dropdown("sue-paint-new-time-unit", &mut unit, &units)
            .label(&label)
            .show(ui, theme);
        if tip(response, &label, "", theme).changed() {
            new.time_unit = if unit == 1 {
                TimeUnit::SecondsFrames
            } else {
                TimeUnit::Frames
            };
        }
    });
    form.wide(|ui| {
        note(ui, &playback_line(new.frames, new.fps), theme);
    });
}

/// The playback time as people read it: seconds and frames, and the
/// count of frames.
pub(crate) fn playback_line(frames: u32, fps: u32) -> String {
    let rate = fps.max(1);
    tr!(
        "playback-time-line",
        seconds = frames / rate,
        frames = frames % rate,
        total = frames
    )
}

/// An animation's left column: the output frame with its preview, the
/// title-safe area, the overflow frame and the blank space.
pub(super) fn output_frame_ui(ui: &mut Ui, new: &mut NewDialog, theme: &Theme) {
    form_grid(ui, "sue-paint-new-output", theme, |form| {
        form.section(&tr!("size-of-output-frame"));
        size_rows(form, new, theme);
        form.wide(|ui| preview(ui, new, theme));
        form.wide(|ui| {
            let name = tr!("title-safe-area");
            let help = tr!("title-safe-area-hint");
            check(
                ui,
                "sue-paint-new-title-safe",
                &mut new.title_safe,
                &name,
                &help,
                theme,
            );
        });
        form.wide(|ui| {
            let name = tr!("overflow-frame");
            let help = tr!("overflow-frame-hint");
            let mut on = new.overflow.is_some();
            if check(ui, "sue-paint-new-overflow", &mut on, &name, &help, theme) {
                new.overflow = on.then(|| {
                    let [width, height] = new.canvas_size();
                    ([width, height], 4)
                });
            }
        });
        if let Some((size, anchor)) = &mut new.overflow {
            let px = tr!("px");
            for (index, name) in [tr!("overflow-width"), tr!("overflow-height")]
                .into_iter()
                .enumerate()
            {
                form.row(&name, |ui| {
                    count_field(
                        ui,
                        &format!("sue-paint-new-overflow-{index}"),
                        &mut size[index],
                        1..=doc::MAX_SIDE,
                        &px,
                        &name,
                        theme,
                    );
                });
            }
            form.row(&bare(tr!("reference-point")), |ui| {
                anchor_ui(ui, "sue-paint-new-overflow-anchor", anchor, theme);
            });
            // The output frame moved from the reference point, as Clip
            // Studio Paint's Offset X and Offset Y.
            let side = i64::from(doc::MAX_SIDE);
            for (index, name) in [tr!("offset-x"), tr!("offset-y")].into_iter().enumerate() {
                form.row(&name, |ui| {
                    let mut typed = f64::from(new.overflow_offset[index]);
                    let reads = Reads {
                        range: -(side as f64)..=side as f64,
                        decimals: 0,
                        suffix: &px,
                    };
                    let salt = format!("sue-paint-new-overflow-offset-{index}");
                    if number(ui, &salt, &mut typed, &reads, &name, theme) {
                        new.overflow_offset[index] = typed.round() as i32;
                    }
                });
            }
            // The output frame fits inside the overflow frame.
            size[0] = size[0].max(new.width);
            size[1] = size[1].max(new.height);
        } else {
            form.section(&tr!("blank-space"));
            let px = tr!("px");
            // Two to a row (top with bottom, left with right): four rows
            // of their own pushed Record timelapse out of a small
            // window.
            let names = [
                tr!("blank-top"),
                tr!("blank-bottom"),
                tr!("blank-left"),
                tr!("blank-right"),
            ];
            for pair in [[0_usize, 1], [2, 3]] {
                form.row(&names[pair[0]], |ui| {
                    for index in pair {
                        if index == pair[1] {
                            label(ui, &names[index], theme);
                        }
                        if count_field(
                            ui,
                            &format!("sue-paint-new-blank-{index}"),
                            &mut new.blank[index],
                            0..=doc::MAX_SIDE,
                            &px,
                            &names[index],
                            theme,
                        ) {
                            new.preset = None;
                        }
                    }
                });
            }
        }
    });
}

/// A small picture of the canvas: the paper, and in an animation the
/// output frame inside the blank space or the overflow frame.
pub(super) fn preview(ui: &mut Ui, new: &NewDialog, theme: &Theme) {
    let [width, height] = new.canvas_size();
    let room = theme.space(Space::S9) * 3.0;
    let aspect = width.max(1) as f32 / height.max(1) as f32;
    let shape = if aspect >= 1.0 {
        egui::Vec2::new(room, room / aspect)
    } else {
        egui::Vec2::new(room * aspect, room)
    };
    let (rect, _) = ui.allocate_exact_size(shape, egui::Sense::hover());
    let fill = theme.surface(2);
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::ZERO, fill);
    ui.painter().rect_stroke(
        rect,
        egui::CornerRadius::ZERO,
        theme.hairline(),
        egui::StrokeKind::Outside,
    );
    if let Some(frame) = new.output_frame() {
        let [x, y, w, h] = frame.rect().map(|value| value as f32);
        let scale = rect.width() / width.max(1) as f32;
        let inner = egui::Rect::from_min_size(
            rect.min + egui::Vec2::new(x, y) * scale,
            egui::Vec2::new(w, h) * scale,
        );
        // What lies outside the output frame (the blank space or the
        // overflow frame) is dimmed, so the frame reads at a glance on
        // any paper.
        let painter = ui.painter();
        let outside = [
            egui::Rect::from_min_max(rect.min, egui::pos2(rect.max.x, inner.min.y)),
            egui::Rect::from_min_max(egui::pos2(rect.min.x, inner.max.y), rect.max),
            egui::Rect::from_min_max(
                egui::pos2(rect.min.x, inner.min.y),
                egui::pos2(inner.min.x, inner.max.y),
            ),
            egui::Rect::from_min_max(
                egui::pos2(inner.max.x, inner.min.y),
                egui::pos2(rect.max.x, inner.max.y),
            ),
        ];
        for part in outside {
            if part.is_positive() {
                painter.rect_filled(part, egui::CornerRadius::ZERO, theme.scrim());
            }
        }
        let width = theme.selected_stroke().width;
        painter.rect_stroke(
            inner,
            egui::CornerRadius::ZERO,
            egui::Stroke::new(width, theme.border_strong_on(fill)),
            egui::StrokeKind::Inside,
        );
        if new.title_safe {
            // The title-safe area: the middle 80 percent of the frame,
            // where words stay clear of any screen's edge.
            let safe = egui::Rect::from_center_size(inner.center(), inner.size() * TITLE_SAFE);
            painter.rect_stroke(
                safe,
                egui::CornerRadius::ZERO,
                egui::Stroke::new(width, theme.text_muted_on(fill)),
                egui::StrokeKind::Inside,
            );
        }
    }
}

/// An animation's right column: the timeline's name, frame rate,
/// playback time, scene, shot and division line.
pub(super) fn timeline_ui(ui: &mut Ui, new: &mut NewDialog, theme: &Theme) {
    form_grid(ui, "sue-paint-new-timeline", theme, |form| {
        form.section(&tr!("timeline"));
        let name = tr!("timeline-name");
        form.row(&name, |ui| {
            let response = text_field("sue-paint-new-timeline-name", &mut new.timeline)
                .label(&name)
                .show(ui, theme);
            tip(response, &name, "", theme);
        });
        rate_and_time(form, new, theme);
        for (salt, name, value) in [
            ("sue-paint-new-scene", tr!("scene-number"), &mut new.scene),
            ("sue-paint-new-shot", tr!("shot-number"), &mut new.shot),
            (
                "sue-paint-new-division",
                tr!("division-line"),
                &mut new.division,
            ),
        ] {
            form.row(&name, |ui| {
                count_field(ui, salt, value, 1..=9999, "", &name, theme);
            });
        }
    });
}

impl SuePaint {
    /// Makes the new work, then gives it what the dialog set beyond its
    /// canvas (its expression color, a comic's borders, an animation's
    /// output frame and timeline) as one more undo step.
    pub(in super::super) fn new_ok(&mut self, cx: &mut AppletContext<'_>, new: &NewDialog) {
        let spec = new.spec();
        let before = self.picture();
        match new.project {
            Project::Illustration | Project::Webtoon if new.moving => {
                self.make_animation(cx, &spec, new.frames, new.fps);
            }
            Project::Illustration | Project::Webtoon => self.make_picture(cx, &spec),
            Project::Comic | Project::Fanzine | Project::ComicAll => self.make_picture(cx, &spec),
            Project::Animation => self.make_animation(cx, &spec, new.frames, new.fps),
        }
        // Nothing more when the work could not be made.
        let Some(picture) = self.picture().filter(|now| Some(*now) != before) else {
            return;
        };
        if let Some(edit) = settings_edit(&cx.world.arena, picture, new)
            && !edit.is_empty()
        {
            Self::apply(cx, edit);
        }
        // The template's layers go onto the first page, as a step of the
        // new canvas's own history (it is in focus from the next frame).
        if new.template
            && let Some((key, _)) = new.templates.get(new.template_pick)
        {
            self.pending_template = Some(key.clone());
        }
    }

    /// The New dialog, and Register preset or Delete preset when it asks.
    pub(in super::super) fn new_dialog_ui(
        &mut self,
        ui: &mut Ui,
        new: &mut NewDialog,
        cx: &mut AppletContext<'_>,
        theme: &Theme,
    ) -> Outcome {
        new.own.clone_from(&self.canvas_presets);
        new.templates = self
            .templates(cx)
            .into_iter()
            .map(|material| (material.key(), material.name))
            .collect();
        new.template_pick = new.template_pick.min(new.templates.len().saturating_sub(1));
        let outcome = new_ui(ui, new, theme);
        if let Some(register) = new.preset_action.take() {
            self.canvas_preset(cx, new, register);
        }
        outcome
    }

}

/// The edit that gives the new work made from `new` (`picture` is its
/// first page) what the dialog set beyond its canvas.
pub(crate) fn settings_edit(
    arena: &sue_core::Arena,
    picture: EntityId,
    new: &NewDialog,
) -> Option<Edit> {
    let mut edit = Edit::new(tr!("new-work-settings"));
    let pages = [picture];
    if new.expression != Expression::Color {
        for page in &pages {
            edit = edit.then(SetProperty::new(
                *page,
                BASIC_EXPRESSION,
                i64::from(new.expression.index()),
            ));
            // The layer a new work starts with shows in the expression
            // color at once.
            for layer in doc::layers(arena, *page) {
                if layer.kind == sue_model::picture::LayerKind::Raster {
                    edit = edit.then(SetProperty::new(
                        layer.id,
                        crate::effects::EXPRESSION,
                        i64::from(new.expression.index()),
                    ));
                }
            }
            if new.expression == Expression::Monochrome {
                edit = edit
                    .then(SetProperty::new(*page, MONO_BLACK, new.mono_black))
                    .then(SetProperty::new(*page, MONO_WHITE, new.mono_white))
                    .then(SetProperty::new(*page, TONE_FREQUENCY, new.frequency));
            }
        }
    }
    if let Some(frame) = new.output_frame() {
        let settings = Settings {
            name: if new.timeline.trim().is_empty() {
                tr!("timeline-1")
            } else {
                new.timeline.trim().to_owned()
            },
            scene: new.scene,
            shot: new.shot,
            division: new.division.max(1),
            start: 0,
            end: None,
        };
        edit = edit
            .then(frame.apply(picture))
            .then(settings.apply(picture));
    }
    Some(edit)
}
