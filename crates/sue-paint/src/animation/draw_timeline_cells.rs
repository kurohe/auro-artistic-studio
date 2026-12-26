//! Rows, keys, cels and waveforms of the timeline.

use crate::find_layers::{FindLayer as _, LayerFacts as _};
use super::*;

/// The kind of `track`.
pub(super) fn kind_of(track: &Track) -> Kind {
    if track.kind == anim::AUDIO {
        Kind::Audio
    } else if anim::setup::is_camera_track(track) {
        Kind::Camera
    } else if track.kind == anim::CELS {
        Kind::Cels
    } else {
        Kind::Layer
    }
}

/// The rows of `sequence` laid out with rows `row` tall and cel pictures
/// `thumbs` rows tall: the camera first, then the layers and folders in
/// the Layer palette's order and nesting (`place` says where a track
/// sits; tracks with no place keep their order after them, and a track
/// in a folded folder has no row), the sounds last. An animation folder
/// with keyframes on has a band of keys over its cels.
pub(super) fn rows(
    sequence: &Sequence,
    row: f32,
    thumbs: Thumbs,
    place: impl Fn(&Track) -> Place,
) -> Vec<Row> {
    let mut out = Vec::new();
    let mut top = 0.0;
    let mut pictured: Vec<usize> = (0..sequence.tracks.len())
        .filter(|index| kind_of(&sequence.tracks[*index]) != Kind::Audio)
        .filter(|index| !place(&sequence.tracks[*index]).folded)
        .collect();
    pictured.sort_by_key(|index| {
        let track = &sequence.tracks[*index];
        (
            kind_of(track) != Kind::Camera,
            place(track)
                .stack
                .map_or(usize::MAX, |place| usize::MAX - 1 - place),
        )
    });
    let order = pictured.into_iter().chain(anim::audio_tracks(sequence));
    for track in order {
        let kind = kind_of(&sequence.tracks[track]);
        let at = place(&sequence.tracks[track]);
        // Named track labels and in-between marks get a strip of their
        // own over the cels (as in Clip Studio Paint), so they never run
        // over a cel's name or picture.
        let notes = if kind == Kind::Cels
            && (!anim::editing::track_notes(&sequence.tracks[track]).is_empty()
                || !anim::editing::track_labels(&sequence.tracks[track]).is_empty())
        {
            row
        } else {
            0.0
        };
        let band = notes
            + if kind == Kind::Cels && at.keys {
                row
            } else {
                0.0
            };
        let height = band
            + match kind {
                Kind::Cels => row * (1.0 + thumbs.rows()),
                Kind::Audio => row * 1.5,
                Kind::Camera | Kind::Layer => row,
            };
        out.push(Row {
            track,
            kind,
            top,
            height,
            depth: if kind == Kind::Audio { 0 } else { at.depth },
            band,
            notes,
        });
        top += height;
    }
    out
}

/// A layer's palette color as the timeline draws it (the person's own
/// color, opaque).
pub(super) fn palette_ink(color: sue_core::Color) -> egui::Color32 {
    let [r, g, b] = color
        .to_space(sue_core::ColorSpace::Srgb)
        .rgb
        .map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8);
    egui::Color32::from_rgb(r, g, b)
}

/// The entity whose keyframes a row shows: the camera folder, a layer's
/// own, or the animation folder's.
pub(super) fn keyed(track: &Track) -> Option<EntityId> {
    anim::track_folder(track).or_else(|| anim::setup::track_layer(track))
}

/// A key's mark at `at`: Smooth a diamond, Linear a diamond outline, Hold
/// a square, so the three read apart without color.
pub(super) fn key_mark(painter: &egui::Painter, at: Pos2, size: f32, ease: Ease, ink: egui::Color32) {
    let half = size / 2.0;
    let (across, down) = (Vec2::X * half, Vec2::Y * half);
    let diamond = vec![at - down, at + across, at + down, at - across];
    let width = size / 6.0;
    let pen = Stroke::new(width, ink);
    match ease {
        Ease::Smooth => {
            painter.add(Shape::convex_polygon(diamond, ink, pen));
        }
        Ease::Linear => {
            painter.add(Shape::closed_line(diamond, pen));
        }
        Ease::Hold => {
            let side = size * 0.75;
            let square = Rect::from_center_size(at, egui::Vec2::splat(side));
            painter.rect_filled(square, CornerRadius::ZERO, ink);
        }
    }
}

impl SuePaint {
    /// The keyboard on a row's frames: Tab reaches them (the row becomes
    /// the current track), Left and Right step the frame, Home and End go
    /// to the first and the last, Enter or Space picks the frame shown.
    /// While they hold keyboard focus, the frame shown on the row has the
    /// focus ring (`cell`, drawn with `painter`).
    pub(super) fn cells_keyboard(
        &mut self,
        ui: &Ui,
        response: &egui::Response,
        (track, frame, length): (usize, u32, u32),
        actions: &mut Vec<Action>,
        (cell, painter): (Rect, &egui::Painter),
        theme: &Theme,
    ) {
        if response.gained_focus()
            && let Some(doc) = self.doc_mut()
        {
            doc.track = track;
        }
        if !response.has_focus() {
            return;
        }
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                response.id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            );
        });
        let last = length.saturating_sub(1);
        let (left, right, home, end, pick) = ui.input(|input| {
            (
                input.key_pressed(egui::Key::ArrowLeft),
                input.key_pressed(egui::Key::ArrowRight),
                input.key_pressed(egui::Key::Home),
                input.key_pressed(egui::Key::End),
                input.key_pressed(egui::Key::Enter) || input.key_pressed(egui::Key::Space),
            )
        });
        let to = if home {
            Some(0)
        } else if end {
            Some(last)
        } else if left {
            frame.checked_sub(1)
        } else if right {
            (frame < last).then_some(frame + 1)
        } else {
            None
        };
        if let Some(to) = to {
            actions.push(Action::Go { track, frame: to });
        }
        if pick {
            self.anim_ui.selection = Some(Selection::dragged(vec![track], frame, frame));
        }
        if wm_ui::focus_visible(ui.ctx()) && cell.is_positive() {
            wm_ui::paint_focus_ring(
                painter,
                cell.shrink(theme.space(Space::S1)),
                theme.radius(wm_ui::Radius::Xs),
                1.0,
                theme,
            );
        }
    }

    /// The picture of `id` in `rect` (kept to its aspect, over the
    /// checkerboard of clear), from the same thumbnails the layer palette
    /// keeps.
    pub(crate) fn cel_thumb(
        &mut self,
        painter: &egui::Painter,
        rect: Rect,
        id: EntityId,
        cx: &mut AppletContext<'_>,
        theme: &Theme,
    ) {
        let Ok(entity) = cx.world.current().find_layer(id) else {
            return;
        };
        let revision = entity.revision();
        let pixels_wanted = [
            (rect.width() * 2.0).ceil().max(1.0) as u32,
            (rect.height() * 2.0).ceil().max(1.0) as u32,
        ];
        if self
            .thumbs
            .get(&id)
            .is_none_or(|(had, _, _)| *had != revision)
            && let Some((pixels, size)) =
                composite::thumbnail(cx.world.current(), id, pixels_wanted.map(|side| side.max(96)))
        {
            self.thumbs.insert(id, (revision, pixels, size));
        }
        let Some((revision, pixels, size)) = self.thumbs.get(&id) else {
            return;
        };
        let aspect = size[0] as f32 / size[1].max(1) as f32;
        let fit = if aspect > rect.width() / rect.height() {
            egui::Vec2::new(rect.width(), rect.width() / aspect)
        } else {
            egui::Vec2::new(rect.height() * aspect, rect.height())
        };
        let image = Rect::from_min_size(rect.min, fit);
        let cell = theme.space(Space::S1);
        sue_wm::checker_fill(painter, image, 0.0, cell);
        if let Some(texture) = cx.textures.texture(
            crate::studio::texture_key(id, 0x7448_554d_4253),
            *revision,
            *size,
            4,
            pixels,
            false,
        ) {
            // A picture drawn as it is: no tint.
            let as_it_is: egui::Color32 = egui::Rgba::WHITE.into();
            painter.image(
                texture,
                image,
                Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                as_it_is,
            );
        }
        painter.rect_stroke(
            image,
            CornerRadius::ZERO,
            theme.hairline(),
            egui::StrokeKind::Outside,
        );
    }

    /// The waveform of the sound `source` across `rect`, from its peaks
    /// (kept until the sound changes).
    pub(super) fn waveform(
        &mut self,
        painter: &egui::Painter,
        rect: Rect,
        source: EntityId,
        cx: &AppletContext<'_>,
        ink: egui::Color32,
    ) {
        let Ok(entity) = cx.world.current().find_layer(source) else {
            return;
        };
        let revision = entity.revision();
        if self
            .anim_ui
            .peaks
            .get(&source)
            .is_none_or(|(had, _)| *had != revision)
            && let Some(pcm) = entity
                .component(sue_core::ComponentKind::PCMFloat1D)
                .and_then(|component| component.as_pcm())
        {
            // Enough columns for a wide clip; drawn thinned to the room.
            let peaks = super::super::audio::peaks(pcm, 2048);
            self.anim_ui.peaks.insert(source, (revision, peaks));
        }
        let Some((_, peaks)) = self.anim_ui.peaks.get(&source) else {
            return;
        };
        let columns = rect.width().max(1.0) as usize;
        let middle = rect.center().y;
        let half = rect.height() / 2.0;
        let width = painter.pixels_per_point().recip().max(1.0);
        let pen = Stroke::new(width, ink);
        for column in 0..columns {
            let peak = peaks[column * peaks.len() / columns.max(1)].min(1.0);
            let x = rect.left() + column as f32 + 0.5;
            let reach = (peak * half).max(half / 16.0);
            painter.line_segment([pos2(x, middle - reach), pos2(x, middle + reach)], pen);
        }
    }

    /// The commands a right click on a frame of `row` offers, Clip Studio
    /// Paint's list: the folder's cels by name, then New Animation Cel,
    /// Delete, Cut, Copy, Paste, the clips, labels, keys and frames.
    pub(super) fn cell_menu(
        &self,
        cx: &AppletContext<'_>,
        picture: EntityId,
        sequence: &Sequence,
        row: Row,
    ) -> Vec<MenuItem> {
        let item = |command: &str| {
            let label = crate::commands::registry()
                .label(command)
                .unwrap_or_else(|| command.to_owned());
            MenuItem::action(label, command).key(crate::key_lookup::all_chords(&cx.world.rice, command))
        };
        let arena = cx.world.current();
        let mut items = Vec::new();
        match row.kind {
            Kind::Audio => {
                return vec![
                    item("anim.audio.settings"),
                    item("anim.audio.mute"),
                    MenuItem::Separator,
                    item("anim.audio.delete"),
                ];
            }
            Kind::Cels => {
                if let Some(folder) = anim::track_folder(&sequence.tracks[row.track]) {
                    for cel in anim::cels(arena, picture, folder).into_iter().rev() {
                        if let Ok(entity) = arena.find_layer(cel) {
                            items.push(MenuItem::action(
                                entity.name().to_owned(),
                                format!("anim.cel.show.{cel}"),
                            ));
                        }
                    }
                }
                items.push(MenuItem::action(tr!("blank-cel"), "anim.cel.show.blank"));
                items.push(MenuItem::Separator);
                items.push(item("anim.cel.new"));
                items.push(item("anim.cel.assign"));
                // Place Layer Here: a layer from outside the folder
                // becomes its cel, shown from this frame on.
                let folder = anim::track_folder(&sequence.tracks[row.track]);
                let outside: Vec<MenuItem> = crate::doc::layers(arena)
                    .into_iter()
                    .rev()
                    .filter(|info| {
                        Some(info.id) != folder
                            && crate::doc::folder_of(arena, info.id) != folder
                            && folder.is_none_or(|folder| {
                                !crate::doc::folders_around(arena, folder).contains(&info.id)
                            })
                    })
                    .take(40)
                    .map(|info| MenuItem::action(info.name, format!("anim.cel.place.{}", info.id)))
                    .collect();
                if folder.is_some() && !outside.is_empty() {
                    items.push(MenuItem::Sub {
                        label: tr!("place-layer-here"),
                        items: outside,
                    });
                }
                items.push(MenuItem::Separator);
            }
            Kind::Camera | Kind::Layer => {}
        }
        // The keyframe commands: on a camera or a layer's row, and on an
        // animation folder's whose keyframes are on.
        let keyed = row.kind != Kind::Cels
            || anim::track_folder(&sequence.tracks[row.track])
                .and_then(|folder| arena.find_layer(folder).ok())
                .is_some_and(anim::motion::keyframes_on);
        if keyed {
            items.push(item("anim.key.layer"));
            items.push(MenuItem::Sub {
                label: tr!("keyframe-interpolation"),
                items: Ease::ALL
                    .iter()
                    .map(|ease| item(&format!("anim.key.ease.{}", ease.name())))
                    .collect(),
            });
            items.push(item("anim.key.layer_delete"));
            items.push(MenuItem::Separator);
        }
        items.extend([
            item("anim.edit.delete"),
            item("anim.edit.cut"),
            item("anim.edit.copy"),
            item("anim.edit.paste"),
            MenuItem::Separator,
            item("anim.clip.split"),
            item("anim.clip.merge"),
            item("anim.clip.first"),
            item("anim.clip.last"),
            MenuItem::Separator,
        ]);
        if row.kind == Kind::Cels {
            items.push(MenuItem::Sub {
                label: tr!("track-label"),
                items: ["inbetween", "inbetween-done", "reverse-sheet", "none"]
                    .iter()
                    .map(|kind| item(&format!("anim.track_label.{kind}")))
                    .collect(),
            });
        }
        items.extend([
            item("anim.label"),
            MenuItem::Separator,
            item("anim.frame.insert"),
            item("anim.frame.delete"),
            MenuItem::Separator,
            item("anim.play_range.start"),
            item("anim.play_range.end"),
            MenuItem::Separator,
            // As Clip Studio Paint's right click on the timeline offers it.
            MenuItem::Sub {
                label: tr!("thumbnail-size"),
                items: ["none", "smallest", "small", "medium", "large", "largest"]
                    .iter()
                    .map(|size| item(&format!("anim.thumbnails.{size}")))
                    .collect(),
            },
        ]);
        items
    }
}
