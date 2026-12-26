//! Whether timeline commands are enabled or ticked.

use super::*;

/// Show Edited Cel Only, and back: the cel being drawn shows in its
/// animation folder, whichever cel the frame shows (a cel locked as the
/// editing target, or picked in the Layer palette away from its frame).
pub(super) fn edited_only(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if folder_track(paint, cx.world.current()).is_some() {
        paint.edited_cel_only = !paint.edited_cel_only;
    }
}

/// Checked while on; grayed without an animation folder to show a cel of.
pub(super) fn edited_only_state(paint: &SuePaint, facts: &Facts<'_>, _: Call<'_>) -> ItemState {
    ItemState {
        enabled: folder_track(paint, facts.document).is_some(),
        checked: Some(paint.edited_cel_only),
    }
}

/// Check Cel Motion by Key Input: the frames from two cels back up to the
/// playhead play once, so the drawing is seen moving into the cel being
/// drawn. Check Surrounding Cels by Key Input: each press shows the cel
/// before, then the cel after, then the playhead's own frame again. The
/// playhead stays; moving it ends the look.
pub(super) fn cel_peek(paint: &mut SuePaint, cx: &mut AppletContext<'_>, call: Call<'_>) {
    let Some((sequence, track)) = folder_track(paint, cx.world.current()) else {
        return;
    };
    let Some(frame) = paint.doc().map(|doc| doc.frame) else {
        return;
    };
    let track = &sequence.tracks[track];
    let now = cx.view.now;
    let surrounding = call.name == "anim.cel.check_surrounding";
    paint.cel_peek = match paint.cel_peek.take() {
        // A press while the cels around show moves on to the next.
        Some(mut peek) if surrounding && peek.from == frame && peek.turn.is_some() => {
            let next = peek.turn.map_or(0, |at| at + 1);
            (next < peek.frames.len()).then(|| {
                peek.turn = Some(next);
                peek
            })
        }
        _ if surrounding => {
            crate::panels::timeline::CelPeek::surrounding(track, sequence.rate, frame, now)
        }
        _ => crate::panels::timeline::CelPeek::motion(track, sequence.rate, frame, now),
    };
}

/// Works on an animation folder's track with cels around the playhead.
pub(super) fn peek_state(paint: &SuePaint, facts: &Facts<'_>, _: Call<'_>) -> ItemState {
    super::super::when(
        folder_track(paint, facts.document).is_some_and(|(sequence, track)| {
            anim::keys(&sequence.tracks[track], sequence.rate).len() > 1
        }),
    )
}

/// Delete Keyframe from Layer: the current layer's key (or the 2D
/// camera's) at the frame shown goes.
pub(super) fn key_layer_delete(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.delete_key_here(cx);
}

/// Playback Settings, Render 2D Camera: the canvas shows the frame as the
/// 2D cameras see it, or the whole canvas with their frames over it.
pub(super) fn playback_camera(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let Some(here) = paint.here(cx.world.current()) else {
        return;
    };
    let mut playback = anim::setup::Playback::of(cx.world.current(), here.picture);
    playback.render_camera = !playback.render_camera;
    SuePaint::apply(cx, playback.apply(here.picture));
}

pub(super) fn render_camera_state(paint: &SuePaint, facts: &Facts<'_>, _: Call<'_>) -> ItemState {
    flag(
        paint
            .picture()
            .is_some_and(|picture| anim::setup::Playback::of(facts.document, picture).render_camera),
    )
}

/// Audio Scrubbing: moving through the frames by hand plays the sound of
/// each frame reached.
pub(super) fn audio_scrub(paint: &mut SuePaint, _: &mut AppletContext<'_>, _: Call<'_>) {
    paint.anim_ui.scrub = !paint.anim_ui.scrub;
}

/// Show Palette Color on Clips: each track's clip in its layer's palette
/// color, or not.
pub(super) fn palette_clips(paint: &mut SuePaint, _: &mut AppletContext<'_>, _: Call<'_>) {
    paint.anim_ui.palette_clips_hidden = !paint.anim_ui.palette_clips_hidden;
}

/// Checked while the clips show their palette colors.
pub(super) fn palette_clips_on(paint: &SuePaint, _: &Facts<'_>, _: Call<'_>) -> ItemState {
    flag(!paint.anim_ui.palette_clips_hidden)
}

/// Checked while Audio Scrubbing is on.
pub(super) fn scrub_on(paint: &SuePaint, _: &Facts<'_>, _: Call<'_>) -> ItemState {
    flag(paint.anim_ui.scrub)
}

/// The timeline beside the one shown, before it (`anim.timeline.prev`)
/// or after it, in the picker's order: none past either end.
pub(super) fn timeline_beside(paint: &SuePaint, arena: &sue_core::Document, name: &str) -> Option<EntityId> {
    let picture = paint.picture()?;
    let timelines = anim::setup::timelines(arena, picture);
    let shown = timelines.iter().position(|entry| entry.aside.is_none())?;
    let to = if name == "anim.timeline.prev" {
        shown.checked_sub(1)?
    } else {
        shown + 1
    };
    timelines.get(to)?.aside
}

/// Go to Previous Timeline, Go to Next Timeline.
pub(super) fn timeline_step(paint: &mut SuePaint, cx: &mut AppletContext<'_>, call: Call<'_>) {
    if let Some(aside) = timeline_beside(paint, cx.world.current(), call.name) {
        paint.timeline_action(cx, crate::panels::timeline::Action::Switch(aside));
    }
}

/// Grayed where there is no timeline that way.
pub(super) fn timeline_step_state(paint: &SuePaint, facts: &Facts<'_>, call: Call<'_>) -> ItemState {
    super::super::when(timeline_beside(paint, facts.document, call.name).is_some())
}
