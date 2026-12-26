//! The Timeline palette's tracks: a column of names beside the frames,
//! under a ruler. Every track of the timeline has a row: the 2D camera's
//! keys, each animation folder's cels, each layer's clip and keys, and
//! each sound's clip with its waveform. Frames are picked by a click, a
//! drag or Shift and a click; what is picked moves by a drag; a right
//! click opens the commands for that frame.

use crate::find_layers::{FindLayer as _, LayerFacts as _};
use sue_wm::ui::DotPaint;
use egui::{
    Align2, CornerRadius, CursorIcon, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2,
};
use sue_core::EntityId;
use sue_model::{Sequence, Track};
use sue_wm::MenuItem;
use sue_wm::ui::{self as wm_ui, Density, Space, TextRole};
use sue_wm::{AppletContext, Theme};

use super::bar::icon;
use super::view::timeline_scrollbars;
use super::{Action, Press, Thumbs};
use crate::anim;
use crate::anim::editing::{Selection, TrackLabel};
use crate::anim::motion::Ease;
use crate::composite;
use crate::studio::SuePaint;

#[path = "draw_timeline_cells.rs"]
mod draw_timeline_cells;
use draw_timeline_cells::rows;
use draw_timeline_cells::palette_ink;
use draw_timeline_cells::keyed;
use draw_timeline_cells::key_mark;

/// What a row of the timeline shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Camera,
    Cels,
    Layer,
    Audio,
}

/// A row: the track it shows, its kind, where it starts (from the top of
/// the rows, before scrolling) and how tall it is.
#[derive(Clone, Copy, Debug)]
struct Row {
    track: usize,
    kind: Kind,
    top: f32,
    height: f32,
    /// How many folders with rows of their own it is inside.
    depth: usize,
    /// The band over its cels: the strip of its labels (`notes`)
    /// and under it the strip of keys (a folder with keyframes on), 0
    /// when it has neither.
    band: f32,
    /// The strip of named track labels and in-between marks at the top
    /// of the band, 0 when the track has neither.
    notes: f32,
}

/// Where a track sits among the rows: its place in the Layer palette
/// (the top layer highest), how many folders with rows it is inside, and
/// whether a folder around it is folded (so it has no row).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Place {
    stack: Option<usize>,
    depth: usize,
    folded: bool,
    keys: bool,
}

impl SuePaint {

    /// The tracks of the Timeline palette, in `area` under its bar.
    #[expect(
        clippy::too_many_lines,
        reason = "the whole frames area, drawn in order"
    )]
    pub(crate) fn timeline_ui(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        cx: &mut AppletContext<'_>,
        theme: &Theme,
    ) {
        let density = Density::of(ui);
        let row_size = density.row();
        let pad = theme.space(Space::S3);
        let half_pad = theme.space(Space::S2) * 0.75;
        let quarter_row = density.row() / 4.0;
        let line_width = theme.hairline().width;
        let thick = line_width * 2.0;
        let names_width = row_size * 7.0;
        let names = Rect::from_min_max(area.min, pos2(area.left() + names_width, area.bottom()));
        ui.painter()
            .vline(names.right(), area.y_range(), theme.hairline());
        let Some((picture, sequence, length, previewing)) = self.timeline_shown(cx.world.current())
        else {
            // No timeline yet: say how to make one, with the button.
            let inner = names.shrink(pad);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
            child.label(
                egui::RichText::new(tr!("this-canvas-has-no-timeline"))
                    .font(theme.text_font(TextRole::Caption))
                    .color(theme.text_muted()),
            );
            let name = self.button_name(cx, "anim.timeline.new");
            if wm_ui::button("timeline-make", &name)
                .icon(icon("timeline-new"))
                .show(&mut child, theme)
                .clicked()
            {
                self.anim_command("anim.timeline.new", cx);
            }
            return;
        };
        let arena = cx.world.current();
        let (frame, current_track) = self.doc().map_or((0, 0), |doc| (doc.frame, doc.track));
        let fps = anim::fps(&sequence).round().max(1.0) as u32;
        let settings = anim::setup::Settings::of(arena, picture);
        let (play_start, play_end) = settings.range(length);
        let thumbs = self.anim_ui.thumbs;
        let stack = sue_model::picture::layers(arena, picture);
        // The folders that have rows: a layer inside one is indented under
        // it, and has no row while it is folded (as in the Layer palette).
        let with_rows: Vec<EntityId> = sequence.tracks.iter().filter_map(keyed).collect();
        let place_of = |layer: EntityId| {
            let around: Vec<EntityId> = crate::doc::folders_around(arena, layer)
                .into_iter()
                .filter(|folder| with_rows.contains(folder))
                .collect();
            (
                around.len(),
                around
                    .iter()
                    .any(|folder| !crate::doc::is_open(arena, *folder)),
            )
        };
        let layout = rows(&sequence, row_size, thumbs, |track| {
            let Some(layer) = keyed(track) else {
                return Place::default();
            };
            let (depth, folded) = place_of(layer);
            Place {
                stack: stack.iter().position(|id| *id == layer),
                depth,
                folded,
                keys: track.kind == anim::CELS
                    && arena.find_layer(layer).is_ok_and(anim::motion::keyframes_on),
            }
        });
        // The folders whose rows have rows inside them: they fold.
        let parents: Vec<EntityId> = with_rows
            .iter()
            .copied()
            .filter(|folder| {
                crate::doc::is_folder(arena, *folder)
                    && with_rows
                        .iter()
                        .any(|layer| crate::doc::folders_around(arena, *layer).contains(folder))
            })
            .collect();
        let ruler = row_size * 1.5;
        let ruler_half = ruler / 2.0;
        // The shape of the cels' pictures: the canvas's, kept in reason.
        let aspect = sue_model::picture::size(arena)
            .map_or(1.0, |[w, h]| (w as f32 / h.max(1) as f32).clamp(0.5, 2.5));
        let frames_area = Rect::from_min_max(pos2(names.right(), area.top()), area.max);
        let content = ruler + layout.last().map_or(0.0, |row| row.top + row.height);
        let mut step = self.timeline_view.step(frames_area.width(), length);
        if self.timeline_view.step.is_none() {
            self.timeline_view.fitted = Some(step);
        }
        // Over the frames, as Clip Studio Paint: the wheel zooms around the
        // pointer, Shift and the wheel pan, Alt and the wheel scroll the
        // tracks, Space and a drag or the middle button pan.
        let (hover, wheel, shift, alt, space, middle, primary, motion) = ui.input(|input| {
            (
                input.pointer.hover_pos(),
                input.smooth_scroll_delta,
                input.modifiers.shift,
                input.modifiers.alt,
                input.key_down(egui::Key::Space),
                input.pointer.middle_down(),
                input.pointer.primary_down(),
                input.pointer.delta(),
            )
        });
        let over = hover.filter(|_| ui.rect_contains_pointer(frames_area));
        let panning = over.is_some() && (middle || (space && primary));
        if let Some(pos) = over {
            if panning {
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                self.timeline_view.pan(motion.x, step);
                self.timeline_view.scroll(motion.y);
            } else if space {
                ui.ctx().set_cursor_icon(CursorIcon::Grab);
            }
            if wheel != egui::Vec2::ZERO {
                step =
                    self.timeline_view
                        .wheel(step, pos.x - frames_area.left(), wheel, shift, alt);
                // The timeline took the wheel: nothing under it scrolls.
                ui.input_mut(|input| input.smooth_scroll_delta = egui::Vec2::ZERO);
            }
        }
        let shown = self.timeline_view.settle(
            frame,
            length,
            frames_area.width(),
            step,
            content,
            area.height(),
        );
        let origin = self.timeline_view.first;
        let down = self.timeline_view.down;
        let first = origin.floor() as u32;
        // The ruler numbers frames past the end too, so the last frame
        // shown is the frames' right edge, not the timeline's.
        let last_seen = first + shown + 1;
        let column = |at: u32| frames_area.left() + (at as f32 - origin) * step;
        let at_pointer = |pos: Pos2| (origin + (pos.x - frames_area.left()) / step).max(0.0) as u32;
        let font = theme.text_font(TextRole::Caption);
        let micro = theme.text_font(TextRole::Micro);
        let painter = ui.painter().with_clip_rect(frames_area);
        let ruler_rect = Rect::from_min_max(
            frames_area.min,
            pos2(frames_area.right(), frames_area.top() + ruler),
        );
        let below = Rect::from_min_max(
            pos2(frames_area.left(), ruler_rect.bottom()),
            frames_area.max,
        );
        let half_ruler = ruler_rect.top() + ruler / 2.0;

        // ----- The timeline picker, at the left of the ruler.
        let picker = Rect::from_min_max(
            names.min + egui::Vec2::splat(half_pad),
            pos2(names.right() - half_pad, names.top() + ruler - half_pad),
        );
        let timelines = anim::setup::timelines(arena, picture);
        let titles: Vec<String> = timelines.iter().map(|entry| entry.name.clone()).collect();
        let mut chosen = timelines
            .iter()
            .position(|entry| entry.aside.is_none())
            .unwrap_or(0);
        let mut actions: Vec<Action> = Vec::new();
        {
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(picker)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            Density::Compact.scope(&mut child, |ui| {
                if wm_ui::dropdown("timeline-picker", &mut chosen, &titles)
                    .label(&tr!("timeline-list"))
                    .width(picker.width())
                    .show(ui, theme)
                    .changed()
                    && let Some(aside) = timelines.get(chosen).and_then(|entry| entry.aside)
                {
                    actions.push(Action::Switch(aside));
                }
            });
        }

        // ----- The ruler: seconds, division lines, numbered frames, labels
        // and the playback range.
        let division = settings.division.max(1);
        let every = {
            let wanted = ((row_size / step).ceil() as u32).max(1);
            if wanted <= 1 {
                1
            } else {
                wanted.div_ceil(division) * division
            }
        };
        for second in (first / fps)..=(last_seen / fps) {
            let (from, to) = (second * fps, (second + 1) * fps);
            if second % 2 == 1 {
                painter.rect_filled(
                    Rect::from_min_max(
                        pos2(column(from), half_ruler),
                        pos2(column(to), frames_area.bottom()),
                    ),
                    CornerRadius::ZERO,
                    theme.fill_hover(),
                );
            }
            painter.vline(
                column(from),
                ruler_rect.top()..=half_ruler,
                theme.hairline(),
            );
            painter.text(
                pos2(
                    column(from) + pad / 2.0,
                    (ruler_rect.top() + half_ruler) / 2.0,
                ),
                Align2::LEFT_CENTER,
                format!("{second}s"),
                micro.clone(),
                theme.text_muted(),
            );
        }
        for at in first..last_seen {
            let x = column(at);
            let division_line = at % division == 0;
            painter.vline(
                x,
                below.y_range(),
                if division_line {
                    theme.hairline()
                } else {
                    Stroke::new(theme.hairline().width, theme.fill_hover())
                },
            );
            if at % every == 0 || every == 1 {
                // Clear of the playback range's first handle (as wide as
                // `pad`), which sits on the same frame.
                let clear = if at == play_start { pad } else { 0.0 };
                painter.text(
                    pos2(x + pad / 2.0 + clear, half_ruler + ruler / 4.0),
                    Align2::LEFT_CENTER,
                    self.anim_ui.unit.show(at, fps),
                    micro.clone(),
                    if at < length {
                        theme.text
                    } else {
                        theme.text_disabled(theme.panel)
                    },
                );
            }
        }
        // Left of frame 1 the ruler goes on, numbered 0, -1 and on when
        // it counts frames (seconds and timecode have no time before the
        // first), and shaded like what lies past the end.
        let numbered = self.anim_ui.unit == super::TimeUnit::Frames;
        if origin < 0.0 {
            let before = origin.floor() as i64;
            for at in before..0 {
                let x = frames_area.left() + (at as f32 - origin) * step;
                painter.vline(
                    x,
                    below.y_range(),
                    Stroke::new(theme.hairline().width, theme.fill_hover()),
                );
                if numbered && (at.rem_euclid(i64::from(every)) == 0 || every == 1) {
                    painter.text(
                        pos2(x + pad / 2.0, half_ruler + ruler / 4.0),
                        Align2::LEFT_CENTER,
                        (at + 1).to_string(),
                        micro.clone(),
                        theme.text_disabled(theme.panel),
                    );
                }
            }
            painter.rect_filled(
                Rect::from_min_max(
                    pos2(frames_area.left(), half_ruler),
                    pos2(column(0), frames_area.bottom()),
                ),
                CornerRadius::ZERO,
                theme.scrim(),
            );
        }
        painter.hline(frames_area.x_range(), half_ruler, theme.hairline());
        painter.hline(frames_area.x_range(), ruler_rect.bottom(), theme.hairline());
        // What lies past the end is shaded.
        if (length as f32) < origin + shown as f32 {
            painter.rect_filled(
                Rect::from_min_max(pos2(column(length), half_ruler), frames_area.max),
                CornerRadius::ZERO,
                theme.scrim(),
            );
        }
        // A click or drag on the ruler goes to that frame; hovering it
        // names the frame under the pointer. It is sensed before the
        // playback range's two handles, so a press on a handle drags the
        // handle (the widget sensed last is on top).
        let ruler_response = ui.interact(
            ruler_rect,
            ui.scope_id().with("timeline-ruler"),
            Sense::click_and_drag(),
        );
        // The playback range: the frames outside it are shaded on the
        // ruler, and its two ends are handles.
        let marker_width = pad;
        let start_x = column(play_start);
        let end_x = column(play_end + 1);
        for (from, to) in [
            (frames_area.left(), start_x),
            (end_x, column(length.max(play_end + 1))),
        ] {
            if to > from {
                painter.rect_filled(
                    Rect::from_min_max(pos2(from, half_ruler), pos2(to, ruler_rect.bottom())),
                    CornerRadius::ZERO,
                    theme.scrim(),
                );
            }
        }
        let markers = [
            (
                true,
                Rect::from_min_max(
                    pos2(start_x, half_ruler),
                    pos2(start_x + marker_width, ruler_rect.bottom()),
                ),
            ),
            (
                false,
                Rect::from_min_max(
                    pos2(end_x - marker_width, half_ruler),
                    pos2(end_x, ruler_rect.bottom()),
                ),
            ),
        ];
        let mut on_marker = false;
        for (start, rect) in markers {
            let response = ui
                .interact(
                    rect.intersect(ruler_rect),
                    ui.scope_id().with(("timeline-play-marker", start)),
                    Sense::drag(),
                )
                .on_hover_text(if start {
                    tr!("drag-to-set-the-first-frame-played")
                } else {
                    tr!("drag-to-set-the-last-frame-played")
                });
            let lit = response.hovered() || response.dragged();
            on_marker |= lit;
            painter.rect_filled(
                rect,
                CornerRadius::same(theme.radius(wm_ui::Radius::Xs) as u8),
                if lit { theme.text } else { theme.text_muted() },
            );
            if response.drag_started() {
                self.anim_ui.marker = Some(start);
            }
            if response.dragged()
                && let Some(pos) = response.interact_pointer_pos()
            {
                ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                let to = at_pointer(pos);
                let to = if start { to } else { to.saturating_sub(1) };
                self.drag_play_marker(cx, start, to);
            }
            if response.drag_stopped() {
                self.anim_ui.marker = None;
                self.end_play_marker(cx);
            }
        }
        // Timeline labels: a tag and the name over their frame.
        for label in anim::setup::labels(cx.world.current(), picture) {
            let x = column(label.frame);
            sue_wm::icons::paint(
                &painter,
                Rect::from_min_size(pos2(x, ruler_rect.top()), egui::Vec2::splat(ruler_half)),
                icon("tag"),
                theme.text,
            );
            painter.text(
                pos2(x + ruler / 2.0, (ruler_rect.top() + half_ruler) / 2.0),
                Align2::LEFT_CENTER,
                label.name,
                micro.clone(),
                theme.text,
            );
        }
        // A click or drag on the ruler goes to that frame; hovering it
        // names the frame under the pointer.
        if !on_marker && let Some(pos) = ruler_response.hover_pos() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            let at = at_pointer(pos);
            ruler_response.clone().on_hover_text_at_pointer(tr!(
                "frame-under-the-pointer",
                value = self.anim_ui.unit.show(at, fps)
            ));
        }
        if self.anim_ui.marker.is_none()
            && !panning
            && (ruler_response.clicked() || ruler_response.dragged())
            && let Some(pos) = ruler_response.interact_pointer_pos()
        {
            self.go_to_frame(cx.world.current(), i64::from(at_pointer(pos).min(length - 1)));
        }

        // ----- The rows.
        let rows_top = area.top() + ruler;
        let rows_area = Rect::from_min_max(pos2(names.left(), rows_top), names.max);
        let names_painter = ui.painter().with_clip_rect(rows_area);
        let cells_painter = painter.with_clip_rect(below);
        let selection = self.anim_ui.selection.clone();
        let press = self.anim_ui.press;
        let hover_frame = hover.filter(|pos| below.contains(*pos)).map(at_pointer);
        let row_at = |y: f32| {
            layout.iter().position(|row| {
                y >= rows_top + row.top - down && y < rows_top + row.top - down + row.height
            })
        };
        let hovered_row = hover.and_then(|pos| row_at(pos.y));
        let mut menu_picked: Option<String> = None;
        self.anim_ui.cel_rows.clear();
        self.anim_ui.frames_at = Some((frames_area.left(), origin, step, length));
        let mut audio_drop: Option<(usize, i64)> = None;
        include!("draw_timeline_rows.rs");

        // ----- A drag across the frames: a box of frames picked, or what
        // is picked moved, a line and the frame it lands on shown.
        if let Some(press) = press {
            let held = ui.input(|input| input.pointer.primary_down());
            let at = hover_frame.unwrap_or(press.frame);
            let row_now = hovered_row.unwrap_or(press.track);
            if let Some(layer) = press.keyframe {
                // Where the keyframe would go: a line and its frame.
                let to = at.min(length - 1);
                let x = column(to);
                cells_painter.vline(x, below.y_range(), Stroke::new(thick, theme.focus()));
                cells_painter.text(
                    pos2(x + pad / 2.0, below.top() + pad),
                    Align2::LEFT_TOP,
                    self.anim_ui.unit.show(to, fps),
                    font.clone(),
                    theme.text,
                );
                if !held {
                    actions.push(Action::MoveKeyframe {
                        layer,
                        from: press.frame,
                        to,
                    });
                    self.anim_ui.press = None;
                }
            } else if let Some((low, high)) = press.key {
                // Where the cel would start: a line and its frame.
                let to = at.clamp(low, high);
                let x = column(to);
                cells_painter.vline(x, below.y_range(), Stroke::new(thick, theme.focus()));
                cells_painter.text(
                    pos2(x + pad / 2.0, below.top() + pad),
                    Align2::LEFT_TOP,
                    self.anim_ui.unit.show(to, fps),
                    font.clone(),
                    theme.text,
                );
                if !held {
                    if let Some(row) = layout.get(press.track) {
                        actions.push(Action::MoveKey {
                            track: row.track,
                            from: press.frame,
                            to,
                        });
                    }
                    self.anim_ui.press = None;
                }
            } else if press.moving {
                if let Some(selection) = &selection {
                    let to = (i64::from(selection.start) + i64::from(at) - i64::from(press.frame))
                        .max(0) as u32;
                    let x = column(to);
                    cells_painter.vline(x, below.y_range(), Stroke::new(thick, theme.focus()));
                    cells_painter.text(
                        pos2(x + pad / 2.0, below.top() + pad),
                        Align2::LEFT_TOP,
                        self.anim_ui.unit.show(to, fps),
                        font.clone(),
                        theme.text,
                    );
                    if !held {
                        actions.push(Action::MoveTo(to));
                        self.anim_ui.press = None;
                    }
                } else {
                    self.anim_ui.press = None;
                }
            } else {
                let (low, high) = (press.track.min(row_now), press.track.max(row_now));
                let tracks: Vec<usize> = layout[low..=high.min(layout.len() - 1)]
                    .iter()
                    .filter(|row| row.kind != Kind::Audio)
                    .map(|row| row.track)
                    .collect();
                if (at != press.frame || row_now != press.track || !held) && !tracks.is_empty() {
                    self.anim_ui.selection = Some(Selection::dragged(
                        tracks.clone(),
                        press.frame.min(length - 1),
                        at.min(length - 1),
                    ));
                }
                if !held {
                    self.anim_ui.press = None;
                    if let Some(selection) = self.anim_ui.selection.clone()
                        && selection.span() > 1
                    {
                        actions.push(Action::Select(selection));
                    }
                }
            }
        }

        // ----- Insert Frame's Preview: the frames it adds, outlined.
        if previewing && let Some((from, count)) = self.insert_preview() {
            let added = Rect::from_min_max(
                pos2(column(from), below.top()),
                pos2(column(from + count), below.bottom()),
            );
            painter.rect_filled(added, CornerRadius::ZERO, theme.fill_selected());
            painter.rect_stroke(
                added,
                CornerRadius::ZERO,
                Stroke::new(thick, theme.focus()),
                egui::StrokeKind::Inside,
            );
        }

        // ----- The frame shown: a bar down the frames in the accent, its
        // number in the head.
        let current = Rect::from_min_size(
            pos2(column(frame), half_ruler),
            vec2(step.max(half_pad), frames_area.bottom() - half_ruler),
        );
        let head = Rect::from_min_max(
            current.min,
            pos2(
                current.left() + current.width().max(row_size),
                half_ruler + ruler_half,
            ),
        );
        painter.rect_filled(
            Rect::from_min_size(current.min, vec2(thick, current.height())),
            CornerRadius::ZERO,
            theme.border_active,
        );
        painter.rect_filled(
            head,
            CornerRadius::same(theme.radius(wm_ui::Radius::Xs) as u8),
            theme.border_active,
        );
        // Its number in whichever of the text and the panel colors reads
        // best on the head's fill.
        let ink = if wm_ui::contrast(theme.text, theme.border_active)
            >= wm_ui::contrast(theme.panel, theme.border_active)
        {
            theme.text
        } else {
            theme.panel
        };
        painter.text(
            head.center(),
            Align2::CENTER_CENTER,
            self.anim_ui.unit.show(frame, fps),
            micro,
            ink,
        );

        timeline_scrollbars(
            ui,
            &mut self.timeline_view,
            below,
            (length, shown),
            (content - ruler, area.height() - ruler),
            theme,
        );
        if let Some((track, to)) = audio_drop {
            actions.push(Action::AudioTo(track, to));
        }
        for action in actions {
            self.timeline_action(cx, action);
        }
        if let Some(command) = menu_picked {
            self.anim_command(&command, cx);
        }
    }
}
