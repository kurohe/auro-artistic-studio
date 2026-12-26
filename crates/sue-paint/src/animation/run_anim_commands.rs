//! The Storyboard menu's animation commands, and those of the timeline, the cels
//! and the light table palettes: one registry entry each, with its own
//! run and its own state.
//!
//! The studio runs these before the registry (`run` in `mod.rs` and the
//! Timeline palette's buttons call [`SuePaint::anim_command`]), so the
//! entries are found by name here as well as through the registry.

use sue_core::txn::{Relate, SetProperty};
use sue_core::{Document, EntityId, Relation};
use sue_model::Sequence;
use sue_wm::{AppletContext, Call, Command, Facts, FilePick, Flags, ItemState, ShellRequest};

use super::{doc_open, flag};
use crate::anim;
use crate::panels::timeline::Edit;
use crate::studio::SuePaint;

#[path = "run_timeline_commands.rs"]
mod run_timeline_commands;
#[path = "tell_timeline_command_states.rs"]
mod tell_timeline_command_states;
use run_timeline_commands::cel_new;
use run_timeline_commands::cel_assign;
use run_timeline_commands::key_delete;
use run_timeline_commands::frame_insert_delete;
use run_timeline_commands::cel_step;
use run_timeline_commands::cel_lock;
use run_timeline_commands::camera_key;
use run_timeline_commands::camera_unkey;
use run_timeline_commands::camera_value_set;
use run_timeline_commands::camera_value_key;
use run_timeline_commands::onion;
use run_timeline_commands::onion_settings;
use run_timeline_commands::play;
use run_timeline_commands::looping;
use run_timeline_commands::go;
use run_timeline_commands::light_table;
use run_timeline_commands::light_register;
use run_timeline_commands::light_reverse;
use run_timeline_commands::light_color;
use run_timeline_commands::light_general;
use run_timeline_commands::light_opacity_target;
use run_timeline_commands::light_tool;
use run_timeline_commands::light_reset;
use run_timeline_commands::light_register_general;
use run_timeline_commands::light_file;
use run_timeline_commands::light_cel;
use run_timeline_commands::light_deregister;
use run_timeline_commands::light_clear;
use run_timeline_commands::rename_cels;
use run_timeline_commands::on_timeline;
use run_timeline_commands::timeline_on;
use run_timeline_commands::onion_on;
use run_timeline_commands::loop_on;
use run_timeline_commands::light_table_on;
use run_timeline_commands::light_color_on;
use run_timeline_commands::light_cel_on;
use run_timeline_commands::light_general_on;
use run_timeline_commands::opacity_general_on;
use run_timeline_commands::light_tool_on;
use run_timeline_commands::cel_locked;
use run_timeline_commands::timeline_settings;
use run_timeline_commands::timeline_switch;
use run_timeline_commands::zoom;
use run_timeline_commands::edit_frames;
use run_timeline_commands::clip;
use run_timeline_commands::label;
use run_timeline_commands::track_note;
use run_timeline_commands::cel_assign_many;
use run_timeline_commands::cel_create_supported;
use run_timeline_commands::key_edit_keyed;
use run_timeline_commands::edit_keyed_on;
use run_timeline_commands::track_label;
use run_timeline_commands::play_range;
use run_timeline_commands::thumbnails;
use run_timeline_commands::thumbnails_state;
use run_timeline_commands::time_unit;
use run_timeline_commands::time_unit_state;
use run_timeline_commands::cel_show;
use run_timeline_commands::cel_place;
use run_timeline_commands::key_layer;
use run_timeline_commands::key_ease;
use run_timeline_commands::key_delete_all;
use run_timeline_commands::keyframes;
use run_timeline_commands::keyframes_state;
use run_timeline_commands::audio_settings;
use run_timeline_commands::audio_track;
use run_timeline_commands::export_audio;
use run_timeline_commands::has_sound;
use run_timeline_commands::can_paste;
use run_timeline_commands::c;
use run_timeline_commands::folder_track;
use tell_timeline_command_states::edited_only;
use tell_timeline_command_states::edited_only_state;
use tell_timeline_command_states::cel_peek;
use tell_timeline_command_states::peek_state;
use tell_timeline_command_states::key_layer_delete;
use tell_timeline_command_states::playback_camera;
use tell_timeline_command_states::render_camera_state;
use tell_timeline_command_states::audio_scrub;
use tell_timeline_command_states::palette_clips;
use tell_timeline_command_states::palette_clips_on;
use tell_timeline_command_states::scrub_on;
use tell_timeline_command_states::timeline_step;
use tell_timeline_command_states::timeline_step_state;

/// Where an Animation command acts: the open picture, its timeline with
/// its length (when it has one), and the frame and track shown.
struct Here {
    picture: EntityId,
    timeline: Option<(Sequence, u32)>,
    frame: u32,
    track: usize,
}

impl SuePaint {
    /// Where an Animation command acts now; `None` with no canvas open,
    /// when no Animation command does anything.
    fn here(&self, arena: &Document) -> Option<Here> {
        let picture = self.picture()?;
        let timeline = self
            .timeline_here(arena)
            .map(|(_, sequence, length)| (sequence, length));
        let (frame, track) = self.doc().map_or((0, 0), |doc| (doc.frame, doc.track));
        Some(Here {
            picture,
            timeline,
            frame,
            track,
        })
    }

    /// Runs an Animation command by its name; `false` if `command` is not
    /// one.
    pub(crate) fn anim_command(&mut self, command: &str, cx: &mut AppletContext<'_>) -> bool {
        if let Some(entry) = COMMANDS.iter().find(|entry| entry.name == command) {
            (entry.run)(
                self,
                cx,
                Call {
                    name: command,
                    arg: "",
                },
            );
            return true;
        }
        // A family (`anim.thumbnails.small`): the entry whose prefix it
        // starts with, the rest its argument.
        if let Some((entry, arg)) = COMMANDS.iter().find_map(|entry| {
            command
                .strip_prefix(entry.name)
                .filter(|arg| entry.flags.has(Flags::FAMILY) && !arg.is_empty())
                .map(|arg| (entry, arg))
        }) {
            (entry.run)(self, cx, Call { name: command, arg });
            return true;
        }
        false
    }
}

// ----- Run: the timeline ----------------------------------------------------

/// New Timeline: a dialog for its name, frame rate, length and the rest
/// (Clip Studio Paint's New timeline). It makes no folder: every layer
/// gets a track. A canvas with a timeline keeps it one pick away.
fn timeline_new(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.ask_timeline_form(cx, true);
}

/// Edit Timeline: its frame rate and length, in a dialog.
fn timeline_edit(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let Some(here) = paint.here(cx.world.current()) else {
        return;
    };
    if let Some((sequence, length)) = &here.timeline {
        paint.dialog = Some(crate::dialogs::Dialog::Timeline(
            anim::fps(sequence).round() as u32,
            *length,
        ));
    } else {
        cx.fail(tr!("make-timeline-first-animation-timeline-new"));
    }
}

/// The exposure sheet, in a dialog.
fn exposure_sheet(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let Some(here) = paint.here(cx.world.current()) else {
        return;
    };
    if here.timeline.is_some() {
        paint.dialog = Some(crate::dialogs::Dialog::Exposure);
    } else {
        cx.fail(tr!("make-timeline-first-animation-timeline-new"));
    }
}

/// Enable Timeline: switches the timeline on and off.
fn timeline_enable(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if paint.here(cx.world.current()).is_some() {
        paint.timeline_on = !paint.timeline_on;
    }
}

// ----- Run: new animation layers ---------------------------------------------

/// New Animation Folder: a layer folder holding its cels, with its
/// timeline track, right above the current layer (Clip Studio Paint's
/// New Animation Folder).
fn layer_folder(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let Some(here) = paint.here(cx.world.current()) else {
        return;
    };
    let opened = here.timeline.is_none();
    let (edit, folder, track) = anim::add_folder(cx.world.current(), here.picture, paint.layer());
    if SuePaint::apply(cx, edit) {
        if opened {
            paint.panels.timeline = true;
        }
        if let Some(doc) = paint.doc_mut() {
            doc.track = track;
            doc.layer = Some(folder);
        }
    }
}

/// New Camera Folder, made the current layer.
fn layer_camera(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let Some(here) = paint.here(cx.world.current()) else {
        return;
    };
    let (edit, folder) = crate::camera::new_camera(cx.world.current(), here.picture, paint.layer());
    if SuePaint::apply(cx, edit)
        && let Some(doc) = paint.doc_mut()
    {
        doc.layer = Some(folder);
    }
}

/// Clip Studio Paint ships no default key for any Animation command, and
/// neither does Sue: each can be given one in Settings. No Animation
/// command leaves the canvas, so none is flagged
/// [`Flags::LEAVES_CANVAS`]; every one is [`Flags::RECORDABLE`], as
/// Auto Actions always recorded them.
pub(super) const COMMANDS: &[Command<SuePaint>] = &[
    c(
        "anim.timeline.new",
        "new-timeline-ellipsis",
        "timeline-new",
        timeline_new,
    ),
    c(
        "anim.timeline.edit",
        "change-frame-rate-ellipsis",
        "settings",
        timeline_edit,
    ),
    c(
        "anim.exposure_sheet",
        "exposure-sheet-ellipsis",
        "table",
        exposure_sheet,
    ),
    c(
        "anim.timeline.enable",
        "enable-timeline",
        "palette-timeline",
        timeline_enable,
    )
    .state(timeline_on),
    c(
        "anim.layer.folder",
        "animation-folder-2",
        "animation-folder",
        layer_folder,
    ),
    c(
        "anim.layer.camera",
        "camera-folder-2d",
        "film",
        layer_camera,
    ),
    c("anim.cel.new", "new-animation-cel", "cel-new", cel_new),
    c(
        "anim.cel.assign",
        "assign-animation-cel",
        "cel-specify",
        cel_assign,
    ),
    c("anim.key.add", "add-keyframe", "cel-specify", cel_assign),
    c("anim.key.delete", "delete-keyframe", "minus", key_delete),
    c(
        "anim.frame.insert",
        "insert-frame",
        "plus",
        frame_insert_delete,
    ),
    c(
        "anim.frame.delete",
        "delete-frame",
        "delete",
        frame_insert_delete,
    ),
    c("anim.onion", "enable-onion-skin", "onion-skin", onion).state(onion_on),
    c(
        "anim.onion_settings",
        "onion-skin-settings-ellipsis",
        "settings",
        onion_settings,
    ),
    c(
        "anim.light_table",
        "enable-light-table",
        "light-table",
        light_table,
    )
    .state(light_table_on),
    c(
        "anim.light_table.register",
        "register-selected-layer",
        "light-table-add",
        light_register,
    ),
    c(
        "anim.light_table.clear",
        "deregister-all-images-light-table",
        "delete",
        light_clear,
    ),
    c("anim.play", "play-stop", "play", play),
    c("anim.first", "go-to-start", "frame-first", go),
    c("anim.last", "go-to-end", "frame-last", go),
    c("anim.prev", "go-to-previous-frame", "frame-prev", go),
    c("anim.next", "go-to-next-frame", "frame-next", go),
    c("anim.loop", "loop", "loop", looping).state(loop_on),
    c("anim.camera.key", "camera-keyframe", "plus", camera_key),
    c(
        "anim.camera.unkey",
        "delete-camera-keyframe",
        "minus",
        camera_unkey,
    ),
    c(
        "anim.light_table.reverse",
        "reverse-layers-vertically-light-table",
        "reverse",
        light_reverse,
    ),
    c(
        "anim.light_table.color",
        "color-mode",
        "layer-color-mode",
        light_color,
    )
    .state(light_color_on),
    c(
        "anim.light_table.cel",
        "show-cel-light-table",
        "cel",
        light_cel,
    )
    .state(light_cel_on),
    c(
        "anim.light_table.general",
        "show-general-light-table",
        "layers",
        light_general,
    )
    .state(light_general_on),
    c(
        "anim.light_table.opacity_target",
        "switch-opacity-target",
        "layer-opacity-target",
        light_opacity_target,
    )
    .state(opacity_general_on),
    c(
        "anim.light_table.tool",
        "light-table-tool",
        "light-table-tool",
        light_tool,
    )
    .state(light_tool_on),
    c(
        "anim.light_table.reset",
        "reset-position-layers-light-table",
        "reset",
        light_reset,
    ),
    c(
        "anim.light_table.file",
        "select-and-register-file",
        "light-table-file",
        light_file,
    ),
    c(
        "anim.light_table.register_general",
        "register-layer-general-light-table",
        "light-table-add",
        light_register_general,
    ),
    c(
        "anim.light_table.deregister",
        "deregister-selected-light-table",
        "light-table-remove",
        light_deregister,
    ),
    c(
        "anim.cel.lock",
        "lock-cel-editing-target",
        "cel-lock",
        cel_lock,
    )
    .state(cel_locked),
    c(
        "anim.cel.prev",
        "select-previous-cel",
        "chevron-left",
        cel_step,
    ),
    c(
        "anim.cel.next",
        "select-next-cel",
        "chevron-right",
        cel_step,
    ),
    // In the command palette until the Storyboard menu's Edit Track
    // lists them (P3-2).
    c(
        "anim.cel.rename_timeline",
        "rename-in-timeline-order",
        "rename",
        rename_cels,
    )
    .state(on_timeline)
    .with(Flags::PALETTE),
    c(
        "anim.cel.rename_layer",
        "rename-in-layer-order",
        "rename",
        rename_cels,
    )
    .state(on_timeline)
    .with(Flags::PALETTE),
    // The Timeline palette's own (P4-7): its settings, editing the frames
    // and clips, labels, the playback range, how it looks, keys and
    // sound.
    c(
        "anim.timeline.settings",
        "change-settings-ellipsis",
        "settings",
        timeline_settings,
    )
    .state(on_timeline)
    .with(Flags::PALETTE),
    c(
        "anim.timeline.switch.",
        "switch-timeline",
        "timeline-new",
        timeline_switch,
    )
    .state(on_timeline)
    .with(Flags::FAMILY)
    .with(Flags::PALETTE),
    c("anim.zoom_in", "zoom-in", "zoom-in", zoom)
        .state(on_timeline)
        .with(Flags::PALETTE),
    c("anim.zoom_out", "zoom-out", "zoom-out", zoom)
        .state(on_timeline)
        .with(Flags::PALETTE),
    c("anim.edit.cut", "cut-frames", "cut", edit_frames)
        .state(on_timeline)
        .with(Flags::PALETTE),
    c("anim.edit.copy", "copy-frames", "copy", edit_frames)
        .state(on_timeline)
        .with(Flags::PALETTE),
    c("anim.edit.paste", "paste-frames", "paste", edit_frames)
        .state(can_paste)
        .with(Flags::PALETTE),
    c("anim.edit.delete", "delete-frames", "delete", edit_frames)
        .state(on_timeline)
        .with(Flags::PALETTE),
    c("anim.clip.split", "split-clip", "cut", clip)
        .state(on_timeline)
        .with(Flags::PALETTE),
    c("anim.clip.merge", "merge-clips", "layer-merge-down", clip)
        .state(on_timeline)
        .with(Flags::PALETTE),
    c(
        "anim.clip.first",
        "set-as-first-displayed-frame",
        "frame-first",
        clip,
    )
    .state(on_timeline)
    .with(Flags::PALETTE),
    c(
        "anim.clip.last",
        "set-as-last-displayed-frame",
        "frame-last",
        clip,
    )
    .state(on_timeline)
    .with(Flags::PALETTE),
    c("anim.label", "timeline-label-ellipsis", "tag", label)
        .state(on_timeline)
        .with(Flags::PALETTE),
    c("anim.track_note", "track-label-ellipsis", "tag", track_note)
        .state(on_timeline)
        .with(Flags::PALETTE),
    c(
        "anim.track_label.inbetween",
        "track-label-inbetween",
        "tag",
        track_label,
    )
    .state(on_timeline)
    .with(Flags::PALETTE),
    c(
        "anim.track_label.inbetween-done",
        "track-label-inbetween-done",
        "tag",
        track_label,
    )
    .state(on_timeline)
    .with(Flags::PALETTE),
    c(
        "anim.track_label.reverse-sheet",
        "track-label-reverse-sheet",
        "tag",
        track_label,
    )
    .state(on_timeline)
    .with(Flags::PALETTE),
    c(
        "anim.track_label.none",
        "track-label-none",
        "delete",
        track_label,
    )
    .state(on_timeline)
    .with(Flags::PALETTE),
    c(
        "anim.play_range.start",
        "playback-starts-here",
        "frame-first",
        play_range,
    )
    .state(on_timeline)
    .with(Flags::PALETTE),
    c(
        "anim.play_range.end",
        "playback-ends-here",
        "frame-last",
        play_range,
    )
    .state(on_timeline)
    .with(Flags::PALETTE),
    c(
        "anim.play_range.clear",
        "play-every-frame",
        "reset",
        play_range,
    )
    .state(on_timeline)
    .with(Flags::PALETTE),
    c(
        "anim.thumbnails.none",
        "thumbnails-none",
        "view-list",
        thumbnails,
    )
    .state(thumbnails_state)
    .with(Flags::PALETTE),
    c(
        "anim.thumbnails.smallest",
        "thumbnails-smallest",
        "view-grid-small",
        thumbnails,
    )
    .state(thumbnails_state)
    .with(Flags::PALETTE),
    c(
        "anim.thumbnails.small",
        "thumbnails-small",
        "view-grid-small",
        thumbnails,
    )
    .state(thumbnails_state)
    .with(Flags::PALETTE),
    c(
        "anim.thumbnails.medium",
        "thumbnails-medium",
        "view-grid",
        thumbnails,
    )
    .state(thumbnails_state)
    .with(Flags::PALETTE),
    c(
        "anim.thumbnails.large",
        "thumbnails-large",
        "view-grid",
        thumbnails,
    )
    .state(thumbnails_state)
    .with(Flags::PALETTE),
    c(
        "anim.thumbnails.largest",
        "thumbnails-largest",
        "view-grid",
        thumbnails,
    )
    .state(thumbnails_state)
    .with(Flags::PALETTE),
    c(
        "anim.time_unit.frames",
        "time-in-frames",
        "recent",
        time_unit,
    )
    .state(time_unit_state)
    .with(Flags::PALETTE),
    c(
        "anim.time_unit.seconds",
        "time-in-seconds-and-frames",
        "recent",
        time_unit,
    )
    .state(time_unit_state)
    .with(Flags::PALETTE),
    c(
        "anim.time_unit.timecode",
        "time-in-time-code",
        "recent",
        time_unit,
    )
    .state(time_unit_state)
    .with(Flags::PALETTE),
    c("anim.cel.show.", "show-cel", "cel", cel_show)
        .state(on_timeline)
        .with(Flags::FAMILY)
        .with(Flags::PALETTE),
    c("anim.cel.place.", "place-layer-here", "cel", cel_place)
        .state(on_timeline)
        .with(Flags::FAMILY)
        .with(Flags::PALETTE),
    c("anim.key.layer", "add-layer-keyframe", "plus", key_layer)
        .state(on_timeline)
        .with(Flags::PALETTE),
    c("anim.key.ease.smooth", "keyframe-smooth", "edit", key_ease)
        .state(on_timeline)
        .with(Flags::PALETTE),
    c("anim.key.ease.linear", "keyframe-linear", "edit", key_ease)
        .state(on_timeline)
        .with(Flags::PALETTE),
    c("anim.key.ease.hold", "keyframe-hold", "edit", key_ease)
        .state(on_timeline)
        .with(Flags::PALETTE),
    c(
        "anim.key.delete_all",
        "delete-all-keyframes",
        "delete",
        key_delete_all,
    )
    .state(on_timeline)
    .with(Flags::PALETTE),
    c(
        "anim.keyframes",
        "enable-layer-keyframes",
        "film",
        keyframes,
    )
    .state(keyframes_state)
    .with(Flags::PALETTE),
    c(
        "anim.audio.settings",
        "audio-clip-settings-ellipsis",
        "audio",
        audio_settings,
    )
    .state(has_sound)
    .with(Flags::PALETTE),
    c(
        "anim.audio.mute",
        "mute-or-unmute-audio",
        "audio",
        audio_track,
    )
    .state(has_sound)
    .with(Flags::PALETTE),
    c(
        "anim.audio.delete",
        "delete-audio-track",
        "delete",
        audio_track,
    )
    .state(has_sound)
    .with(Flags::PALETTE),
    c(
        "anim.export.audio",
        "export-animation-audio-ellipsis",
        "export",
        export_audio,
    )
    .state(has_sound)
    .with(Flags::PALETTE),
    c("anim.audio.scrub", "audio-scrubbing", "audio", audio_scrub).state(scrub_on),
    c(
        "anim.timeline.prev",
        "go-to-previous-timeline",
        "chevron-left",
        timeline_step,
    )
    .state(timeline_step_state),
    c(
        "anim.timeline.next",
        "go-to-next-timeline",
        "chevron-right",
        timeline_step,
    )
    .state(timeline_step_state),
    c(
        "anim.cel.edited_only",
        "show-edited-cel-only",
        "cel",
        edited_only,
    )
    .state(edited_only_state),
    c(
        "anim.cel.check_motion",
        "check-cel-motion-by-key-input",
        "play",
        cel_peek,
    )
    .state(peek_state),
    c(
        "anim.cel.check_surrounding",
        "check-surrounding-cels-by-key-input",
        "onion-skin",
        cel_peek,
    )
    .state(peek_state),
    c(
        "anim.palette_color.clips",
        "show-palette-color-on-clips",
        "palette-color-set",
        palette_clips,
    )
    .state(palette_clips_on)
    .with(Flags::PALETTE),
    c(
        "anim.key.layer_delete",
        "delete-layer-keyframe",
        "minus",
        key_layer_delete,
    )
    .state(on_timeline)
    .with(Flags::PALETTE),
    c(
        "anim.playback.camera",
        "render-2d-camera",
        "film",
        playback_camera,
    )
    .state(render_camera_state)
    .with(Flags::PALETTE),
    // A key button by each camera value in Tool Property: keys that value
    // alone at the frame shown, or takes its key there away.
    Command::family(
        "anim.camera.value_key.",
        "camera-value-keyframe",
        "anim",
        camera_value_key,
    )
    .icon("keyframe")
    .state(doc_open)
    .with(Flags::RECORDABLE)
    .with(Flags::HIDDEN),
    c(
        "anim.camera.value_set",
        "set-camera-value",
        "keyframe",
        camera_value_set,
    )
    .with(Flags::HIDDEN),
    // Animation, Edit Track: the rest of Clip Studio Paint's entries.
    c(
        "anim.cel.assign_many",
        "assign-multiple-cels-ellipsis",
        "cel-specify",
        cel_assign_many,
    )
    .state(on_timeline)
    .with(Flags::PALETTE),
    c(
        "anim.cel.create_supported",
        "create-all-supported-cels",
        "cel-new",
        cel_create_supported,
    )
    .state(on_timeline)
    .with(Flags::PALETTE),
    c(
        "anim.key.edit_keyed",
        "edit-layers-with-active-keyframes",
        "keyframes",
        key_edit_keyed,
    )
    .state(edit_keyed_on)
    .with(Flags::PALETTE),
];

#[cfg(test)]
#[path = "test_anim.rs"]
mod tests;
