//! Figure, camera and light properties.

use super::*;

impl SuePaint {
    /// A drawing figure's body shape, as Clip Studio Paint's: its type,
    /// height and head to body ratio (which may follow the height), the
    /// body part and the body shape chart, and Initialize.
    pub(super) fn body_rows(&mut self, ui: &mut Ui, theme: &Theme, body: &mut crate::figure::Body) -> Slid {
        use crate::figure::{Body, Build, PARTS};
        let mut slid = Slid::default();
        ui::section(ui, theme, &tr!("body-shape"), |ui| {
            let types: Vec<String> = Build::ALL
                .iter()
                .map(|build| crate::localize(build.name()))
                .collect();
            let chosen = Build::ALL.iter().position(|build| *build == body.build);
            let picked = ui::segmented("sue-paint-figure-build", &types, chosen)
                .full_width()
                .show(ui, theme);
            let response = ui::tooltip(picked.response, &Tip::new(&tr!("body-type")), theme);
            drop(response);
            if let Some(build) = picked.picked.and_then(|at| Build::ALL.get(at)) {
                body.build = *build;
                slid.changed = true;
                slid.released = true;
            }
            let mut height = body.height;
            let moved = slide(
                ui,
                theme,
                "sue-paint-figure-height",
                &tr!("height-2"),
                &mut height,
                Body::HEIGHTS,
                &tr!("cm"),
                0,
            );
            if moved.changed {
                *body = body.with_height(height);
            }
            slid |= moved;
            slid |= slide(
                ui,
                theme,
                "sue-paint-figure-heads",
                &tr!("head-to-body-ratio"),
                &mut body.heads,
                Body::RATIOS,
                "",
                1,
            );
            if check(
                ui,
                theme,
                "sue-paint-figure-follow",
                &tr!("adjust-head-to-body-ratio-with-height"),
                &mut body.follow,
            ) {
                if body.follow {
                    body.heads = Body::heads_for(body.height);
                }
                slid.changed = true;
                slid.released = true;
            }
            let parts: Vec<String> = PARTS.iter().map(|part| crate::localize(part)).collect();
            let mut part = self.figure_part.min(PARTS.len() - 1);
            let response = ui::dropdown("sue-paint-figure-part", &mut part, &parts)
                .label(&tr!("body-part"))
                .show(ui, theme);
            let response = ui::tooltip(response, &Tip::new(&tr!("body-part")), theme);
            if response.changed() {
                self.figure_part = part;
            }
            slid |= shape_chart(ui, theme, part, &mut body.shape.0[part]);
            ui.horizontal(|ui| {
                self.three_command_button(
                    ui,
                    theme,
                    "figure.body.initialize",
                    &tr!("initialize-body-shape"),
                );
            });
        });
        slid
    }

    /// A drawing figure's pose, as Clip Studio Paint's: a preset pose,
    /// Flip pose and Reset pose, the scanners, and the picked joint's turns.
    pub(super) fn figure_properties(
        &mut self,
        ui: &mut Ui,
        layer: sue_core::EntityId,
        pose: &crate::figure::Pose,
        body: &crate::figure::Body,
        arena: &sue_core::Arena,
        theme: &Theme,
    ) {
        let joints = body.joints();
        let mut next: Option<crate::figure::Pose> = None;
        let mut released = false;
        ui::section(ui, theme, &tr!("pose"), |ui| {
            let names: Vec<String> = std::iter::once(tr!("choose-a-pose"))
                .chain(body.presets().iter().map(|name| crate::localize(name)))
                .collect();
            let mut chosen = 0;
            let response = ui::dropdown(("sue-paint-figure-preset", layer), &mut chosen, &names)
                .label(&tr!("pose"))
                .show(ui, theme);
            let response = ui::tooltip(response, &Tip::new(&tr!("pose")), theme);
            if response.changed()
                && let Some(index) = chosen.checked_sub(1)
            {
                next = Some(body.preset(index));
                released = true;
            }
            ui.horizontal(|ui| {
                self.command_icon(
                    ui,
                    theme,
                    "figure.flip",
                    Icon::FlipHorizontal,
                    &tr!("flip-pose"),
                );
                self.command_icon(ui, theme, "figure.reset", Icon::Reset, &tr!("reset-pose"));
            });
            // The Hand Scanner: the camera poses its hand, live.
            if body.kind != crate::figure::Kind::Head {
                self.three_command_button(
                    ui,
                    theme,
                    "figure.hand_scanner_camera",
                    &tr!("hand-scanner-camera"),
                );
            }
            // Pose Scanner and Hand Scanner: a photo poses it.
            match body.kind {
                crate::figure::Kind::Body => {
                    self.three_command_button(
                        ui,
                        theme,
                        "figure.pose_scanner",
                        &tr!("pose-scanner"),
                    );
                }
                crate::figure::Kind::Hand => {
                    self.three_command_button(
                        ui,
                        theme,
                        "figure.hand_scanner",
                        &tr!("hand-scanner"),
                    );
                }
                crate::figure::Kind::Head | crate::figure::Kind::Imported => {}
            }
            let names: Vec<String> = std::iter::once(tr!("none"))
                .chain(joints.iter().map(|joint| crate::localize(joint.name)))
                .collect();
            let mut chosen = self
                .figure_joint
                .filter(|joint| *joint < joints.len())
                .map_or(0, |joint| joint + 1);
            let response = ui::dropdown(("sue-paint-figure-joint", layer), &mut chosen, &names)
                .label(&tr!("joint"))
                .show(ui, theme);
            let response = ui::tooltip(response, &Tip::new(&tr!("joint")), theme);
            if response.changed() {
                self.figure_joint = chosen.checked_sub(1);
            }
            if let Some(joint) = self
                .figure_joint
                .filter(|joint| *joint < joints.len() && *joint < pose.0.len())
            {
                let mut turned = pose.clone();
                for (axis, name) in [tr!("bend"), tr!("twist"), tr!("swing")].iter().enumerate() {
                    let moved = slide(
                        ui,
                        theme,
                        ("sue-paint-figure-turn", axis),
                        name,
                        &mut turned.0[joint][axis],
                        -180.0..=180.0,
                        &tr!("deg"),
                        0,
                    );
                    released |= moved.released;
                }
                if turned != *pose {
                    next = Some(if self.figure_limits {
                        crate::figure::limited(&turned, body)
                    } else {
                        turned
                    });
                }
            }
            ui.label(
                egui::RichText::new(tr!("drag-body-part-bend-shift-twists"))
                    .font(theme.text_font(TextRole::Caption))
                    .color(theme.text_muted()),
            );
        });
        if let Some(next) = next {
            if self
                .pose_before
                .as_ref()
                .is_none_or(|(id, _, _)| *id != layer)
            {
                let before = crate::doc::raster(arena, layer)
                    .and_then(|raster| raster.bytes())
                    .map(<[u8]>::to_vec)
                    .unwrap_or_default();
                self.pose_before = Some((layer, pose.clone(), before));
            }
            self.pending_pose = Some((layer, next));
        }
        if self.pose_before.is_some() && (released || !held(ui)) {
            self.pose_release = true;
        }
    }

    /// The Object tool's settings for a camera folder: where its camera
    /// stands at this frame, and its keyframes.
    pub(in super::super) fn camera_properties(
        &mut self,
        ui: &mut Ui,
        folder: sue_core::EntityId,
        arena: &sue_core::Arena,
        theme: &Theme,
    ) -> Option<&'static str> {
        let caption = |text: &str| {
            egui::RichText::new(text)
                .font(theme.text_font(TextRole::Caption))
                .color(theme.text_muted())
        };
        ui.spacing_mut().item_spacing.y = theme.space(Space::S2);
        let (frame, time) = self.frame_time(arena);
        let size = self
            .picture()
            .and_then(|picture| arena.get_by_id(picture).ok())
            .and_then(sue_model::picture::size)
            .unwrap_or([0, 0]);
        // The seven values as keyed or set here; a drag of the camera
        // frame on the canvas or a value being set shows what it makes.
        let mut values = crate::camera::values(arena, folder, Some(time), size);
        if let Some((pending, at, camera)) = self.camera_pending
            && pending == folder
            && at == frame
        {
            let center = crate::camera::unswung_at(arena, folder, time, &camera);
            values[0] = f64::from(center[0]);
            values[1] = f64::from(center[1]);
            values[2] = f64::from(camera.scale);
            values[3] = f64::from(camera.angle);
        }
        if let Some((pending, at, channel, value)) = self.camera_value
            && pending == folder
            && at == frame
            && let Some(index) = crate::camera::VALUES.iter().position(|key| *key == channel)
        {
            values[index] = value;
        }
        ui.label(caption(&tr!("camera-at-frame", value = frame + 1)));
        // The whole camera keyed at once, over the values each keyed alone.
        let mut command = None;
        let keys = crate::camera::keys(arena, folder);
        let keyed = keys.contains(&time);
        ui.horizontal(|ui| {
            let (name, run) = if keyed {
                (tr!("update-keyframe"), "anim.camera.key")
            } else {
                (tr!("add-keyframe"), "anim.camera.key")
            };
            let key = self
                .bound
                .first_chord(crate::commands::shortcut_table(), run);
            let response = ui::button("sue-paint-camera-key", &name).show(ui, theme);
            if ui::tooltip(response, &Tip::new(&name).shortcut(&key), theme).clicked() {
                command = Some(run);
            }
            if keyed {
                let name = tr!("delete-keyframe");
                let key = self
                    .bound
                    .first_chord(crate::commands::shortcut_table(), "anim.camera.unkey");
                let response = ui::button("sue-paint-camera-unkey", &name).show(ui, theme);
                if ui::tooltip(response, &Tip::new(&name).shortcut(&key), theme).clicked() {
                    command = Some("anim.camera.unkey");
                }
            }
        });
        // Each value as Clip Studio Paint's Tool Property lists them, how
        // it reads (times shown), its unit, its range, and the key button
        // beside it that keys it alone.
        let row = |channel, name, times, suffix, range, key| CameraRow {
            channel,
            name,
            times,
            suffix,
            range,
            key,
        };
        let any = f64::NEG_INFINITY..=f64::INFINITY;
        let rows = [
            row(
                crate::camera::X,
                tr!("position-x"),
                1.0,
                tr!("px"),
                any.clone(),
                "anim.camera.value_key.camera.x",
            ),
            row(
                crate::camera::Y,
                tr!("position-y"),
                1.0,
                tr!("px"),
                any.clone(),
                "anim.camera.value_key.camera.y",
            ),
            row(
                crate::camera::SCALE,
                tr!("scale"),
                100.0,
                tr!("percent"),
                1.0..=2000.0,
                "anim.camera.value_key.camera.scale",
            ),
            row(
                crate::camera::ANGLE,
                tr!("rotation"),
                180.0 / std::f64::consts::PI,
                tr!("deg"),
                any.clone(),
                "anim.camera.value_key.camera.angle",
            ),
            row(
                crate::camera::PIVOT_X,
                tr!("center-of-rotation-x"),
                1.0,
                tr!("px"),
                any.clone(),
                "anim.camera.value_key.camera.pivot.x",
            ),
            row(
                crate::camera::PIVOT_Y,
                tr!("center-of-rotation-y"),
                1.0,
                tr!("px"),
                any,
                "anim.camera.value_key.camera.pivot.y",
            ),
            row(
                crate::camera::OPACITY,
                tr!("layer-opacity"),
                100.0,
                tr!("percent"),
                0.0..=100.0,
                "anim.camera.value_key.camera.opacity",
            ),
        ];
        let mut set: Option<(&'static str, f64, bool)> = None;
        ui::form_grid(ui, "sue-paint-camera", theme, |grid| {
            for (index, row) in rows.iter().enumerate() {
                let CameraRow {
                    channel,
                    name,
                    times,
                    suffix,
                    range,
                    key: key_command,
                } = row;
                grid.row(name, |ui| {
                    let mut shown = values[index] * times;
                    let response = ui::number_field(("sue-paint-camera", *channel), &mut shown)
                        .label(name)
                        .suffix(suffix)
                        .range(range.clone())
                        .decimals(1)
                        .show(ui, theme);
                    let response = ui::tooltip(response, &Tip::new(name), theme);
                    // A drag of the field shows at once and is keyed once,
                    // when the pointer lets go; typing is keyed on Enter
                    // or when the field is left.
                    let finished = response.drag_stopped()
                        || response.lost_focus()
                        || (response.changed()
                            && !response.dragged()
                            && !response.has_focus()
                            && !response.is_pointer_button_down_on());
                    if response.changed() {
                        set = Some((*channel, shown / times, finished));
                    } else if finished {
                        set = Some((*channel, values[index], true));
                    }
                    let keyed = crate::camera::keyed(arena, folder, channel, time);
                    let tip = if keyed {
                        tr!("unkey-camera-value", name = name.as_str())
                    } else {
                        tr!("key-camera-value", name = name.as_str())
                    };
                    let response =
                        ui::icon_button(("sue-paint-camera-key", *channel), Icon::Keyframe, &tip)
                            .selected(keyed)
                            .show(ui, theme);
                    crate::launchers::note_palette_mark(
                        ui.ctx(),
                        &format!("camera.key.{channel}"),
                        response.rect.center(),
                    );
                    if ui::tooltip(response, &Tip::new(&tip), theme).clicked() {
                        command = Some(*key_command);
                    }
                });
            }
        });
        if let Some((channel, value, finished)) = set {
            let index = crate::camera::VALUES
                .iter()
                .position(|key| *key == channel)
                .unwrap_or(0);
            let editing = self.camera_value.is_some_and(|(pending, at, was, _)| {
                pending == folder && at == frame && was == channel
            });
            // A field left as it was keys nothing.
            if editing || (value - values[index]).abs() > f64::EPSILON {
                values[index] = value;
                self.camera_value = Some((folder, frame, channel, value));
                // The frame on the canvas follows at once.
                self.camera_pending =
                    Some((folder, frame, crate::camera::Camera::from_values(&values)));
                if finished && command.is_none() {
                    command = Some("anim.camera.value_set");
                }
            }
        }
        let rate = self
            .picture()
            .and_then(|picture| crate::anim::timeline(arena, picture))
            .map_or(sue_core::Rate::new(24, 1), |sequence| sequence.rate);
        let frames: Vec<String> = keys
            .iter()
            .map(|time| (time.frame(rate) + 1).to_string())
            .collect();
        ui.label(caption(&if frames.is_empty() {
            tr!("no-keyframes-yet-camera-shows-canvas")
        } else {
            tr!("keyframes-at-frames", value = frames.join(", "))
        }));
        ui.label(caption(&tr!("drag-inside-frame-move-camera-corner")));
        command
    }

}

/// The light source: where the light comes from, how strong it is and how
/// much reaches the shade, whether it follows the camera, shadows, fog.
pub(super) fn light_rows(ui: &mut Ui, theme: &Theme, view: &mut crate::three::View3D) -> Slid {
    let mut slid = Slid::default();
    ui::section(ui, theme, &tr!("light-source"), |ui| {
        slid |= slide(
            ui,
            theme,
            "sue-paint-3d-light",
            &tr!("light"),
            &mut view.light,
            -180.0..=180.0,
            &tr!("deg"),
            0,
        );
        slid |= slide(
            ui,
            theme,
            "sue-paint-3d-light-height",
            &tr!("light-height"),
            &mut view.light_height,
            -80.0..=89.0,
            &tr!("deg"),
            0,
        );
        slid |= slide(
            ui,
            theme,
            "sue-paint-3d-intensity",
            &tr!("light-intensity"),
            &mut view.intensity,
            0.0..=2.0,
            "",
            2,
        );
        slid |= slide(
            ui,
            theme,
            "sue-paint-3d-ambient",
            &tr!("ambient-light"),
            &mut view.ambient,
            0.0..=1.0,
            "",
            2,
        );
        // Clip Studio Paint 5.0 and 5.1: the light carried on the camera,
        // and fog rising from the foot.
        for (salt, name, on) in [
            (
                "sue-paint-3d-follow",
                tr!("light-follows-camera"),
                &mut view.follow_light,
            ),
            (
                "sue-paint-3d-shadows",
                tr!("cast-shadows"),
                &mut view.shadows,
            ),
            (
                "sue-paint-3d-floor",
                tr!("shadow-on-the-floor"),
                &mut view.floor,
            ),
        ] {
            if check(ui, theme, salt, &name, on) {
                slid.changed = true;
                slid.released = true;
            }
        }
        slid |= slide(
            ui,
            theme,
            "sue-paint-3d-fog",
            &tr!("fog"),
            &mut view.fog,
            0.0..=1.0,
            "",
            2,
        );
        if view.fog > 0.0 {
            slid |= slide(
                ui,
                theme,
                "sue-paint-3d-fog-height",
                &tr!("fog-height"),
                &mut view.fog_height,
                0.0..=1.0,
                "",
                2,
            );
        }
    });
    slid
}

/// The outline: how the model is drawn, the outline's width, where folds
/// draw lines, the lines' color and opacity.
pub(super) fn outline_rows(ui: &mut Ui, theme: &Theme, view: &mut crate::three::View3D) -> Slid {
    let mut slid = Slid::default();
    ui::section(ui, theme, &tr!("outline"), |ui| {
        let styles: Vec<String> = crate::three::STYLES
            .iter()
            .map(|name| crate::localize(name))
            .collect();
        let mut style = usize::from(view.style.min(2));
        let response = ui::dropdown("sue-paint-3d-style", &mut style, &styles)
            .label(&tr!("draw-as"))
            .show(ui, theme);
        let response = ui::tooltip(response, &Tip::new(&tr!("draw-as")), theme);
        if response.changed() {
            view.style = style.min(2) as u8;
            slid.changed = true;
            slid.released = true;
        }
        if view.style > 0 {
            slid |= slide(
                ui,
                theme,
                "sue-paint-3d-line-width",
                &tr!("outline-width"),
                &mut view.line_width,
                0.5..=20.0,
                &tr!("px"),
                1,
            );
            slid |= slide(
                ui,
                theme,
                "sue-paint-3d-crease",
                &tr!("fold-lines-at"),
                &mut view.crease,
                5.0..=170.0,
                &tr!("deg"),
                0,
            );
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(tr!("line-color"))
                        .font(theme.text_font(TextRole::Caption))
                        .color(theme.text_muted()),
                );
                let response = ui.color_edit_button_srgb(&mut view.line_color);
                let response = ui::tooltip(response, &Tip::new(&tr!("line-color")), theme);
                // Kept when the pointer lets go of the picker (see
                // `view3d_properties`), so dragging in it is one step.
                slid.changed |= response.changed();
            });
            slid |= slide(
                ui,
                theme,
                "sue-paint-3d-line-opacity",
                &tr!("line-opacity"),
                &mut view.line_opacity,
                0.0..=1.0,
                "",
                2,
            );
        }
    });
    slid
}

/// `degrees` kept between -180 and 180.
pub(super) fn wrap(degrees: f32) -> f32 {
    (degrees + 180.0).rem_euclid(360.0) - 180.0
}
