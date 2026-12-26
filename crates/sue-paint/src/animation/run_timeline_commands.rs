//! What the timeline commands do.

use crate::find_layers::{FindLayer as _, LayerFacts as _};
use super::*;

// ----- Run: cels and keys ----------------------------------------------------

/// New Animation Cel: into the animation folder picked (or the one the
/// picked cel is in, or the timeline's current one), as its top cel; with
/// no folder, into a new one.
pub(super) fn cel_new(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let Some(here) = paint.here(cx.world.current()) else {
        return;
    };
    let folder = here
        .timeline
        .as_ref()
        .and_then(|(sequence, _)| paint.cel_target(cx.world.current(), sequence, here.track));
    let folder = match folder {
        Some(folder) => folder,
        None => {
            let opened = here.timeline.is_none();
            let (edit, folder, _) = anim::add_folder(cx.world.current(), here.picture, paint.layer());
            if !SuePaint::apply(cx, edit) {
                return;
            }
            if opened {
                paint.panels.timeline = true;
            }
            folder
        }
    };
    match anim::new_cel(cx.world.current(), here.picture, folder, here.frame) {
        Ok((edit, cel)) => {
            if SuePaint::apply(cx, edit) {
                let track = paint
                    .timeline_here(cx.world.current())
                    .and_then(|(_, sequence, _)| anim::track_of(&sequence, folder));
                if let Some(doc) = paint.doc_mut() {
                    doc.layer = Some(cel);
                    doc.track = track.unwrap_or(doc.track);
                }
            }
        }
        Err(error) => cx.fail(error),
    }
}

/// Assign Animation Cel and Add Keyframe: the current track shows the
/// current layer from the current frame on.
pub(super) fn cel_assign(paint: &mut SuePaint, cx: &mut AppletContext<'_>, call: Call<'_>) {
    let Some(here) = paint.here(cx.world.current()) else {
        return;
    };
    let (Some((sequence, length)), Some(layer)) =
        (here.timeline, paint.doc().and_then(|doc| doc.layer))
    else {
        cx.fail(tr!("make-timeline-pick-layer-first"));
        return;
    };
    if !anim::may_show(cx.world.current(), &sequence, here.track, layer) {
        cx.notify(tr!("only-cels-of-this-animation-folder"));
        return;
    }
    let sequence = anim::assign(
        &sequence,
        here.track,
        here.frame,
        Some(layer),
        here.picture,
        length,
    );
    // The undo step reads as the menu item that made it.
    let label = if call.name == "anim.key.add" {
        tr!("add-keyframe")
    } else {
        tr!("assign-animation-cel")
    };
    SuePaint::apply(cx, anim::set(here.picture, sequence, &label));
}

/// Delete Keyframe: the current track's key on the current frame goes.
pub(super) fn key_delete(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let Some(here) = paint.here(cx.world.current()) else {
        return;
    };
    if let Some((sequence, length)) = here.timeline {
        let sequence = anim::unassign(&sequence, here.track, here.frame, length);
        SuePaint::apply(
            cx,
            anim::set(here.picture, sequence, &tr!("delete-keyframe")),
        );
    }
}

/// Insert Frame and Delete Frame: every track moves by one frame from the
/// current one, and the timeline grows or shrinks with it.
pub(super) fn frame_insert_delete(paint: &mut SuePaint, cx: &mut AppletContext<'_>, call: Call<'_>) {
    let Some(here) = paint.here(cx.world.current()) else {
        return;
    };
    let Some((sequence, length)) = here.timeline else {
        return;
    };
    // Insert Frame asks how many first (panels/timeline/edit.rs).
    if call.name == "anim.frame.insert" {
        paint.ask_insert_frames(cx);
        return;
    }
    let (by, new_length) = (-1, length.saturating_sub(1).max(1));
    let sequence = anim::shift(&sequence, here.frame, by, new_length);
    let edit = Edit::new(if by > 0 {
        tr!("insert-frame")
    } else {
        tr!("delete-frame")
    })
    .then(sue_core::txn::SetExtension::set(here.picture, sequence))
    .then(SetProperty::new(
        here.picture,
        anim::LENGTH,
        i64::from(new_length),
    ));
    SuePaint::apply(cx, edit);
}

/// Select Previous Cel and Select Next Cel: to the current track's key
/// before or after the current frame.
pub(super) fn cel_step(paint: &mut SuePaint, cx: &mut AppletContext<'_>, call: Call<'_>) {
    let Some(here) = paint.here(cx.world.current()) else {
        return;
    };
    if let Some((sequence, _)) = &here.timeline
        && let Some(doc) = paint.doc()
        && let Some(track) = sequence.tracks.get(doc.track)
    {
        let keys = anim::keys(track, sequence.rate);
        let at = doc.frame;
        let to = if call.name == "anim.cel.prev" {
            keys.iter().rev().find(|(key, _)| *key < at)
        } else {
            keys.iter().find(|(key, _)| *key > at)
        };
        if let Some((frame, _)) = to {
            paint.cel_lock = None;
            paint.go_to_frame(cx.world.current(), i64::from(*frame));
        }
    }
}

/// Lock Current Animation Cel as Editing Target, and back.
pub(super) fn cel_lock(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if paint.here(cx.world.current()).is_none() {
        return;
    }
    paint.cel_lock = match paint.cel_lock {
        Some(_) => None,
        None => paint.editing_cel(cx.world.current()),
    };
}

// ----- Run: the 2D camera ----------------------------------------------------

/// A camera key at the current frame, from the camera as it is shown.
pub(super) fn camera_key(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if paint.here(cx.world.current()).is_none() {
        return;
    }
    if let Some(folder) = paint.camera_folder(cx.world.current()) {
        let camera = paint.camera_now(cx.world.current(), folder);
        let (_, time) = paint.frame_time(cx.world.current());
        let edit = crate::camera::key(cx.world.current(), folder, time, camera);
        SuePaint::apply(cx, edit);
        paint.camera_pending = None;
    }
}

/// The camera key at the current frame goes.
pub(super) fn camera_unkey(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if paint.here(cx.world.current()).is_none() {
        return;
    }
    if let Some(folder) = paint.camera_folder(cx.world.current()) {
        let (_, time) = paint.frame_time(cx.world.current());
        if let Some(edit) = crate::camera::delete_key(cx.world.current(), folder, time) {
            SuePaint::apply(cx, edit);
        }
        paint.camera_pending = None;
    }
}

/// The camera value Tool Property set: keyed alone at its frame, as one
/// step, with the ease the camera's keys there have (Linear when none).
pub(super) fn camera_value_set(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let Some((folder, frame, channel, value)) = paint.camera_value.take() else {
        return;
    };
    paint.camera_pending = None;
    let arena = cx.world.current();
    if paint.here(arena).is_none() || paint.doc().is_none_or(|doc| doc.frame != frame) {
        return;
    }
    let (_, time) = paint.frame_time(arena);
    let ease = anim::motion::ease_at(arena, folder, time).unwrap_or(anim::motion::Ease::Linear);
    let edit = crate::camera::key_value(arena, folder, channel, time, value, ease);
    SuePaint::apply(cx, edit);
}

/// The key button of one camera value (the argument is its channel, one
/// of `camera::VALUES`): keys it alone at the frame shown as it stands,
/// or takes its key there away.
pub(super) fn camera_value_key(paint: &mut SuePaint, cx: &mut AppletContext<'_>, call: Call<'_>) {
    let Some(channel) = crate::camera::VALUES
        .iter()
        .copied()
        .find(|channel| *channel == call.arg)
    else {
        return;
    };
    if paint.here(cx.world.current()).is_none() {
        return;
    }
    let Some(folder) = paint.camera_folder(cx.world.current()) else {
        return;
    };
    let arena = cx.world.current();
    let (frame, time) = paint.frame_time(arena);
    let edit = if crate::camera::keyed(arena, folder, channel, time) {
        crate::camera::delete_value_key(arena, folder, channel, time)
    } else {
        let size = paint
            .picture()
            .and_then(|_| sue_model::picture::size(arena))
            .unwrap_or([0, 0]);
        let mut values = crate::camera::values(arena, folder, Some(time), size);
        // What is shown: a value being set, else a camera being moved.
        if let Some((pending, at, camera)) = paint.camera_pending
            && pending == folder
            && at == frame
        {
            let center = crate::camera::unswung_at(arena, folder, time, &camera);
            values[..4].copy_from_slice(&[
                f64::from(center[0]),
                f64::from(center[1]),
                f64::from(camera.scale),
                f64::from(camera.angle),
            ]);
        }
        if let Some((pending, at, was, value)) = paint.camera_value
            && pending == folder
            && at == frame
            && let Some(index) = crate::camera::VALUES.iter().position(|key| *key == was)
        {
            values[index] = value;
        }
        let index = crate::camera::VALUES
            .iter()
            .position(|key| *key == channel)
            .unwrap_or(0);
        let ease = anim::motion::ease_at(arena, folder, time).unwrap_or(anim::motion::Ease::Linear);
        Some(crate::camera::key_value(
            arena,
            folder,
            channel,
            time,
            values[index],
            ease,
        ))
    };
    if let Some(edit) = edit {
        SuePaint::apply(cx, edit);
    }
    paint.camera_value = None;
    paint.camera_pending = None;
}

// ----- Run: onion skin and playback ----------------------------------------

/// Enable Onion Skin, and back.
pub(super) fn onion(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if paint.here(cx.world.current()).is_some() {
        paint.onion = !paint.onion;
    }
}

/// Onion Skin Settings, in a dialog.
pub(super) fn onion_settings(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if let Some(here) = paint.here(cx.world.current()) {
        paint.dialog = Some(crate::dialogs::Dialog::Onion(anim::Onion::of(
            cx.world.current(),
            here.picture,
        )));
    }
}

/// Play, and Stop while it plays.
pub(super) fn play(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if paint.here(cx.world.current()).is_none() {
        return;
    }
    let now = cx.view.now;
    if let Some(doc) = paint.doc_mut() {
        doc.playing = match doc.playing {
            Some(_) => None,
            None => Some((now, doc.frame)),
        };
    }
}

/// Loop playback, and back.
pub(super) fn looping(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if paint.here(cx.world.current()).is_some() {
        paint.looping = !paint.looping;
    }
}

/// Go to Start, Go to End, Previous Frame and Next Frame.
pub(super) fn go(paint: &mut SuePaint, cx: &mut AppletContext<'_>, call: Call<'_>) {
    let Some(here) = paint.here(cx.world.current()) else {
        return;
    };
    let to = match call.name {
        "anim.first" => 0,
        "anim.last" => -1,
        "anim.prev" => i64::from(here.frame) - 1,
        _ => i64::from(here.frame) + 1,
    };
    paint.go_to_frame(cx.world.current(), to);
}

// ----- Run: the light table --------------------------------------------------

/// Enable Light Table, and back.
pub(super) fn light_table(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if paint.here(cx.world.current()).is_some() {
        paint.light_table = !paint.light_table;
    }
}

/// The picked layer goes on the light table of the cel being drawn.
pub(super) fn light_register(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if paint.here(cx.world.current()).is_none() {
        return;
    }
    let (Some(cel), Some(layer)) = (paint.editing_cel(cx.world.current()), paint.layer()) else {
        cx.notify(tr!("go-frame-cel-give-light-table"));
        return;
    };
    if cel == layer {
        cx.notify(tr!("pick-layer-trace-layer-palette-then"));
    } else if anim::light_table(cx.world.current(), cel).contains(&layer) {
        cx.notify(tr!("layer-cels-light-table-already"));
    } else {
        // Last on the table, after the layers already on it.
        let order = cx.world.current()
            .relations()
            .next_order(cel, anim::LIGHT_TABLE);
        let edit = Edit::new(tr!("register-to-light-table")).then(Relate::new(
            Relation::new(cel, anim::LIGHT_TABLE, layer).ordered(order),
        ));
        if SuePaint::apply(cx, edit) {
            paint.light_table = true;
            // Its entry is picked in the Animation Cels palette, its
            // opacity and colors at hand.
            paint.anim_ui.cels.picked = Some((
                crate::panels::cels::Table {
                    from: cel,
                    general: false,
                },
                layer,
            ));
        }
    }
}

/// The light table's layers in the reverse order.
pub(super) fn light_reverse(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if paint.here(cx.world.current()).is_none() {
        return;
    }
    if let Some(cel) = paint.editing_cel(cx.world.current())
        && anim::light_table(cx.world.current(), cel).len() > 1
    {
        SuePaint::apply(cx, anim::reversed(cx.world.current(), cel));
    }
}

/// The light table's color mode, and back.
pub(super) fn light_color(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if paint.here(cx.world.current()).is_some() {
        paint.light_color = !paint.light_color;
    }
}

/// Show the general light table, and back; showing it turns the light
/// table on.
pub(super) fn light_general(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if paint.here(cx.world.current()).is_none() {
        return;
    }
    paint.light_general = !paint.light_general;
    if paint.light_general {
        paint.light_table = true;
    }
}

/// Switch Opacity Target, and back.
pub(super) fn light_opacity_target(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if paint.here(cx.world.current()).is_some() {
        paint.opacity_general = !paint.opacity_general;
    }
}

/// The Light Table tool, and back.
pub(super) fn light_tool(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if paint.here(cx.world.current()).is_none() {
        return;
    }
    paint.light_tool = !paint.light_tool;
    if paint.light_tool {
        cx.notify(tr!("light-table-tool-handles"));
    }
}

/// Every layer on the light tables back where it was placed first.
pub(super) fn light_reset(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let Some(here) = paint.here(cx.world.current()) else {
        return;
    };
    let mut layers = paint
        .editing_cel(cx.world.current())
        .map(|cel| anim::light_table(cx.world.current(), cel))
        .unwrap_or_default();
    layers.extend(anim::general_light_table(cx.world.current(), here.picture));
    let edit = anim::reset_places(cx.world.current(), &layers);
    if !edit.is_empty() {
        SuePaint::apply(cx, edit);
    }
}

/// The picked layer goes on the general light table.
pub(super) fn light_register_general(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let Some(here) = paint.here(cx.world.current()) else {
        return;
    };
    let Some(layer) = paint.layer() else {
        cx.notify(tr!("pick-layer-trace-layer-palette-then"));
        return;
    };
    if anim::general_light_table(cx.world.current(), here.picture).contains(&layer) {
        cx.notify(tr!("layer-cels-light-table-already"));
    } else if SuePaint::apply(cx, anim::register_general(here.picture, layer)) {
        paint.light_table = true;
        paint.light_general = true;
    }
}

/// Select and Register File: a picture file picked to go on the light
/// table of the cel being drawn.
pub(super) fn light_file(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if paint.here(cx.world.current()).is_none() {
        return;
    }
    if paint.editing_cel(cx.world.current()).is_none() {
        cx.notify(tr!("go-frame-cel-see-light-table"));
        return;
    }
    let start = paint
        .last_dir
        .clone()
        .or_else(|| cx.catalog.folders.get("home").cloned());
    cx.request(ShellRequest::PickFile(
        FilePick::open(
            Some(sue_wm::AppletId::new(crate::ID).expect("a valid id")),
            "light-table-file",
            &tr!("select-and-register-file"),
        )
        .extensions(&["png", "jpg", "jpeg", "webp", "jxl", "bmp", "tif", "tiff"])
        .starting_in(start),
    ));
}

/// Show the cel's light table, and back.
pub(super) fn light_cel(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if paint.here(cx.world.current()).is_some() {
        paint.light_cel = !paint.light_cel;
    }
}

/// The picked layer leaves the light table of the cel being drawn.
pub(super) fn light_deregister(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if paint.here(cx.world.current()).is_none() {
        return;
    }
    if let (Some(cel), Some(layer)) = (paint.editing_cel(cx.world.current()), paint.layer())
        && anim::light_table(cx.world.current(), cel).contains(&layer)
    {
        SuePaint::apply(cx, anim::deregister(cel, &[layer]));
    } else {
        cx.notify(tr!("pick-registered-layer-to-deregister"));
    }
}

/// Every layer leaves the light table of the cel being drawn.
pub(super) fn light_clear(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if paint.here(cx.world.current()).is_none() {
        return;
    }
    if let Some(cel) = paint.editing_cel(cx.world.current()) {
        let layers = anim::light_table(cx.world.current(), cel);
        if !layers.is_empty() {
            SuePaint::apply(cx, anim::deregister(cel, &layers));
        }
    }
}

// ----- Run: naming cels --------------------------------------------------------

/// The cels of `folder` in timeline order: those its track shows, in the
/// order they first show, then the ones it does not show, bottom first.
pub(super) fn in_timeline_order(
    arena: &Document,
    picture: EntityId,
    sequence: &Sequence,
    folder: EntityId,
) -> Vec<EntityId> {
    let cels = anim::cels(arena, picture, folder);
    let mut order: Vec<EntityId> = Vec::with_capacity(cels.len());
    if let Some(track) = anim::track_of(sequence, folder) {
        for (_, cel) in anim::keys(&sequence.tracks[track], sequence.rate) {
            if let Some(cel) = cel
                && cels.contains(&cel)
                && !order.contains(&cel)
            {
                order.push(cel);
            }
        }
    }
    let unshown: Vec<EntityId> = cels
        .into_iter()
        .filter(|cel| !order.contains(cel))
        .collect();
    order.extend(unshown);
    order
}

/// The edit that names `cels` 1, 2, 3 and so on in their order, leaving
/// alone a cel that already has its number; empty when every one has.
pub(super) fn numbered(arena: &Document, cels: &[EntityId], label: &str) -> Edit {
    let mut edit = Edit::new(label);
    for (index, cel) in cels.iter().enumerate() {
        let name = (index + 1).to_string();
        if arena
            .find_layer(*cel)
            .is_ok_and(|entity| entity.name() != name)
        {
            edit = edit.then(sue_core::txn::Rename::new(*cel, name));
        }
    }
    edit
}

/// Rename in Timeline Order and Rename in Layer Order: the cels of the
/// animation folder picked (or of the current track's) are named 1, 2, 3
/// and so on, as one undo step. In timeline order the cels the track
/// shows come first, in the order they first show; in layer order the
/// bottom cel is 1.
pub(super) fn rename_cels(paint: &mut SuePaint, cx: &mut AppletContext<'_>, call: Call<'_>) {
    let Some(here) = paint.here(cx.world.current()) else {
        return;
    };
    let Some((sequence, _)) = &here.timeline else {
        cx.fail(tr!("make-timeline-first-animation-timeline-new"));
        return;
    };
    let arena = cx.world.current();
    let Some(folder) = paint.cel_target(arena, sequence, here.track) else {
        cx.notify(tr!("no-animation-folder-to-rename-cels"));
        return;
    };
    let (cels, label) = if call.name == "anim.cel.rename_layer" {
        (
            anim::cels(arena, here.picture, folder),
            tr!("rename-in-layer-order"),
        )
    } else {
        (
            in_timeline_order(arena, here.picture, sequence, folder),
            tr!("rename-in-timeline-order"),
        )
    };
    let edit = numbered(arena, &cels, &label);
    if !edit.is_empty() {
        SuePaint::apply(cx, edit);
    }
}

// ----- State -----------------------------------------------------------------

/// Works while the canvas has a timeline.
pub(super) fn on_timeline(paint: &SuePaint, facts: &Facts<'_>, _: Call<'_>) -> ItemState {
    super::super::when(paint.timeline_here(facts.document).is_some())
}

/// Checked while the timeline is on.
pub(super) fn timeline_on(paint: &SuePaint, _: &Facts<'_>, _: Call<'_>) -> ItemState {
    flag(paint.timeline_on)
}

/// Checked while onion skin is on.
pub(super) fn onion_on(paint: &SuePaint, _: &Facts<'_>, _: Call<'_>) -> ItemState {
    flag(paint.onion)
}

/// Checked while playback loops.
pub(super) fn loop_on(paint: &SuePaint, _: &Facts<'_>, _: Call<'_>) -> ItemState {
    flag(paint.looping)
}

/// Checked while the light table is on.
pub(super) fn light_table_on(paint: &SuePaint, _: &Facts<'_>, _: Call<'_>) -> ItemState {
    flag(paint.light_table)
}

/// Checked in the light table's color mode.
pub(super) fn light_color_on(paint: &SuePaint, _: &Facts<'_>, _: Call<'_>) -> ItemState {
    flag(paint.light_color)
}

/// Checked while the cel's light table shows.
pub(super) fn light_cel_on(paint: &SuePaint, _: &Facts<'_>, _: Call<'_>) -> ItemState {
    flag(paint.light_cel)
}

/// Checked while the general light table shows.
pub(super) fn light_general_on(paint: &SuePaint, _: &Facts<'_>, _: Call<'_>) -> ItemState {
    flag(paint.light_general)
}

/// Checked while the opacity acts on the general light table.
pub(super) fn opacity_general_on(paint: &SuePaint, _: &Facts<'_>, _: Call<'_>) -> ItemState {
    flag(paint.opacity_general)
}

/// Checked while the Light Table tool is on.
pub(super) fn light_tool_on(paint: &SuePaint, _: &Facts<'_>, _: Call<'_>) -> ItemState {
    flag(paint.light_tool)
}

/// Checked while a cel is locked as the editing target.
pub(super) fn cel_locked(paint: &SuePaint, _: &Facts<'_>, _: Call<'_>) -> ItemState {
    flag(paint.cel_lock.is_some())
}

// ----- Run: the Timeline palette's own (P4-7) --------------------------------

/// Change Settings: the timeline's name, rate, length, playback range,
/// scene, shot and division line.
pub(super) fn timeline_settings(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.ask_timeline_form(cx, false);
}

/// Shows the timeline kept aside in the entity named by the argument.
pub(super) fn timeline_switch(paint: &mut SuePaint, cx: &mut AppletContext<'_>, call: Call<'_>) {
    if let Ok(aside) = call.arg.parse::<EntityId>() {
        paint.timeline_action(cx, crate::panels::timeline::Action::Switch(aside));
    }
}

/// Zooms the frames in or out.
pub(super) fn zoom(paint: &mut SuePaint, _: &mut AppletContext<'_>, call: Call<'_>) {
    let view = &mut paint.timeline_view;
    let step = view.step.or(view.fitted).unwrap_or(15.0);
    let factor = if call.name == "anim.zoom_in" {
        1.25
    } else {
        1.0 / 1.25
    };
    view.zoom_at(step, 0.0, factor);
}

/// Cut, Copy, Paste and Delete of the frames picked on the timeline.
pub(super) fn edit_frames(paint: &mut SuePaint, cx: &mut AppletContext<'_>, call: Call<'_>) {
    let what = call.name.trim_start_matches("anim.edit.");
    paint.timeline_clipboard(cx, what);
}

/// Split Clip, Merge Clips, Set as First and Last Displayed Frame.
pub(super) fn clip(paint: &mut SuePaint, cx: &mut AppletContext<'_>, call: Call<'_>) {
    let what = call.name.trim_start_matches("anim.clip.");
    paint.timeline_clip(cx, what);
}

/// A timeline label at the frame shown, in a dialog.
pub(super) fn label(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if paint.timeline_here(cx.world.current()).is_some() {
        paint.ask_label(cx);
    } else {
        cx.fail(tr!("make-timeline-first-animation-timeline-new"));
    }
}

/// A named label on the current track at the frame shown, in a dialog.
pub(super) fn track_note(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.ask_track_note(cx);
}

/// Assign Multiple Cels: asks which cels show from the frame shown on.
pub(super) fn cel_assign_many(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.ask_assign_many(cx);
}

/// Create All Supported Cels: the cels the frames name, made.
pub(super) fn cel_create_supported(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if paint.timeline_here(cx.world.current()).is_some() {
        paint.create_supported_cels(cx);
    }
}

/// Edit Layers with Active Keyframes, and back.
pub(super) fn key_edit_keyed(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if paint.here(cx.world.current()).is_some() {
        paint.edit_keyed = !paint.edit_keyed;
    }
}

/// Checked while layers with keyframes on take strokes.
pub(super) fn edit_keyed_on(paint: &SuePaint, _: &Facts<'_>, _: Call<'_>) -> ItemState {
    flag(paint.edit_keyed)
}

/// A track label at the frame shown (the argument names its kind).
pub(super) fn track_label(paint: &mut SuePaint, cx: &mut AppletContext<'_>, call: Call<'_>) {
    paint.timeline_track_label(cx, call.name.trim_start_matches("anim.track_label."));
}

/// The playback range starts or ends at the frame shown, or is cleared.
pub(super) fn play_range(paint: &mut SuePaint, cx: &mut AppletContext<'_>, call: Call<'_>) {
    let what = call.name.trim_start_matches("anim.play_range.");
    paint.timeline_play_range(cx, what);
}

/// How big the cels' pictures are on the timeline.
pub(super) fn thumbnails(paint: &mut SuePaint, _: &mut AppletContext<'_>, call: Call<'_>) {
    if let Some(size) =
        crate::panels::timeline::Thumbs::from_name(call.name.trim_start_matches("anim.thumbnails."))
    {
        paint.anim_ui.thumbs = size;
    }
}

pub(super) fn thumbnails_state(paint: &SuePaint, _: &Facts<'_>, call: Call<'_>) -> ItemState {
    let size = crate::panels::timeline::Thumbs::from_name(
        call.name.trim_start_matches("anim.thumbnails."),
    );
    flag(size == Some(paint.anim_ui.thumbs))
}

/// How times read on the timeline.
pub(super) fn time_unit(paint: &mut SuePaint, _: &mut AppletContext<'_>, call: Call<'_>) {
    if let Some(unit) = crate::panels::timeline::TimeUnit::from_name(
        call.name.trim_start_matches("anim.time_unit."),
    ) {
        paint.anim_ui.unit = unit;
    }
}

pub(super) fn time_unit_state(paint: &SuePaint, _: &Facts<'_>, call: Call<'_>) -> ItemState {
    let unit = crate::panels::timeline::TimeUnit::from_name(
        call.name.trim_start_matches("anim.time_unit."),
    );
    flag(unit == Some(paint.anim_ui.unit))
}

/// Shows a cel (by its id) or a blank on the current track from the frame
/// shown: the cel names of the timeline's right-click menu.
pub(super) fn cel_show(paint: &mut SuePaint, cx: &mut AppletContext<'_>, call: Call<'_>) {
    let Some(doc) = paint.doc() else {
        return;
    };
    let (track, frame) = (doc.track, doc.frame);
    let cel = if call.arg == "blank" {
        None
    } else {
        match call.arg.parse::<EntityId>() {
            Ok(cel) => Some(cel),
            Err(_) => return,
        }
    };
    paint.timeline_action(
        cx,
        crate::panels::timeline::Action::Assign { track, frame, cel },
    );
}

/// Place Layer Here: the layer named by the command's end shows on the
/// current track from the current frame on, going into the track's
/// animation folder first when it is not one of its cels.
pub(super) fn cel_place(paint: &mut SuePaint, cx: &mut AppletContext<'_>, call: Call<'_>) {
    let (Some(doc), Ok(layer)) = (paint.doc(), call.arg.parse::<EntityId>()) else {
        return;
    };
    let (track, frame) = (doc.track, doc.frame);
    paint.place_layer_on_cel(cx, track, frame, layer);
}

/// Keys the current layer at the frame shown.
pub(super) fn key_layer(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.key_layer_here(cx);
}

/// How the current layer's key at the frame shown moves on.
pub(super) fn key_ease(paint: &mut SuePaint, cx: &mut AppletContext<'_>, call: Call<'_>) {
    paint.ease_here(cx, call.name.trim_start_matches("anim.key.ease."));
}

/// Every key of the current layer taken away (Delete all keyframes).
pub(super) fn key_delete_all(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if let Some(layer) = paint.layer()
        && let Some(edit) = crate::anim::motion::delete_all_keys(cx.world.current(), layer)
    {
        SuePaint::apply(cx, edit);
    }
}

/// Keyframes on or off for the current layer.
pub(super) fn keyframes(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.toggle_keyframes(cx);
}

pub(super) fn keyframes_state(paint: &SuePaint, facts: &Facts<'_>, _: Call<'_>) -> ItemState {
    flag(paint.layer().is_some_and(|layer| {
        facts
            .document
            .find_layer(layer)
            .is_ok_and(anim::motion::keyframes_on)
    }))
}

/// Audio Clip Settings of the audio clip picked.
pub(super) fn audio_settings(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.ask_audio_clip_here(cx);
}

/// Mutes, unmutes or takes away the audio track picked.
pub(super) fn audio_track(paint: &mut SuePaint, cx: &mut AppletContext<'_>, call: Call<'_>) {
    let Some((_, sequence, _)) = paint.timeline_here(cx.world.current()) else {
        return;
    };
    let audio = anim::audio_tracks(&sequence);
    let Some(track) = paint
        .anim_ui
        .audio_track
        .filter(|track| audio.contains(track))
        .or_else(|| audio.first().copied())
    else {
        cx.fail(tr!("pick-an-audio-clip-first"));
        return;
    };
    let action = if call.name == "anim.audio.mute" {
        crate::panels::timeline::Action::AudioMute(track)
    } else {
        paint.anim_ui.audio_track = None;
        crate::panels::timeline::Action::AudioDelete(track)
    };
    paint.timeline_action(cx, action);
}

/// File, Export Animation, Audio: the timeline's sound.
pub(super) fn export_audio(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.ask_export_audio(cx);
}

/// The timeline has sound.
pub(super) fn has_sound(paint: &SuePaint, facts: &Facts<'_>, _: Call<'_>) -> ItemState {
    let sound = paint
        .timeline_here(facts.document)
        .is_some_and(|(_, sequence, _)| !anim::audio_tracks(&sequence).is_empty());
    if sound {
        ItemState::on()
    } else {
        ItemState::off()
    }
}

/// Paste works once something was cut or copied.
pub(super) fn can_paste(paint: &SuePaint, facts: &Facts<'_>, call: Call<'_>) -> ItemState {
    if paint.anim_ui.clipboard.is_empty() {
        ItemState::off()
    } else {
        on_timeline(paint, facts, call)
    }
}

// ----- The table -------------------------------------------------------------

/// A command of this group: it works while a canvas is open, and Auto
/// Actions may record it.
pub(super) const fn c(
    name: &'static str,
    label: &'static str,
    icon: &'static str,
    run: fn(&mut SuePaint, &mut AppletContext<'_>, Call<'_>),
) -> Command<SuePaint> {
    Command::new(name, label, "anim", run)
        .icon(icon)
        .state(doc_open)
        .with(Flags::RECORDABLE)
}

/// The cels of the folder of the current track: its track, when it is an
/// animation folder's.
pub(super) fn folder_track(paint: &SuePaint, arena: &Document) -> Option<(sue_model::Sequence, usize)> {
    let (_, sequence, _) = paint.timeline_here(arena)?;
    let track = paint.doc()?.track;
    anim::folders(&sequence)
        .contains(&track)
        .then_some((sequence, track))
}
