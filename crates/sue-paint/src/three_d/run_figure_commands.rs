//! The 3D drawing figure's commands: Reset pose, Reset part, Pin joint,
//! and the 3D object's Put on the ground, resets and preset angles.
//!
//! Every entry has its own `run` and `state`, its label key in
//! `paint.ftl`, its icon from `sue_wm::icons` and its flags. None ships
//! with a key (Clip Studio Paint gives these none either); each can be
//! given one in the shortcut settings, the hidden pose commands too
//! through Auto Actions and scripts.

use crate::find_layers::{FindLayer as _, LayerFacts as _};
use sue_core::Document;
use sue_wm::icons::Icon;
use sue_wm::{AppletContext, Call, Command, Facts, Flags, ItemState};

use crate::studio::SuePaint;

/// The group's commands that Auto Actions may record: all of them. A test
/// holds it to the flags of the table, which Auto Actions read.
#[cfg_attr(not(test), allow(dead_code))]
pub(super) const RECORDABLE: [&str; 8] = [
    "figure.reset",
    "figure.reset_part",
    "figure.pin",
    "figure.object.ground",
    "figure.object.reset_position",
    "figure.object.reset_angle",
    "figure.object.reset_scale",
    "figure.object.angle.",
];

/// The group's commands that leave the canvas (quit, print or open a
/// system dialog): none.
#[cfg_attr(not(test), allow(dead_code))]
pub(super) const LEAVES_CANVAS: [&str; 0] = [];

/// Reset pose: the figure back to its kind's first preset.
fn reset(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.pose_figure(cx, |_, body| Some(body.standing()));
}

/// Reset part: the picked joint and everything hanging from it back as
/// the figure's first pose holds them.
fn reset_part(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let Some(joint) = paint.figure_joint else {
        cx.notify(tr!("pick-a-joint-first"));
        return;
    };
    paint.pose_figure(cx, |now, body| {
        let standing = body.standing();
        let mut next = now.clone();
        for part in crate::figure::hanging(&body.joints(), joint) {
            if let (Some(turn), Some(rest)) = (next.0.get_mut(part), standing.0.get(part)) {
                *turn = *rest;
            }
        }
        Some(next)
    });
}

/// Pin joint: the picked hand or foot kept where it is while the rest
/// of the body is posed, or freed again.
fn pin(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.toggle_pin(cx);
}

/// Put on the ground: the current 3D layer's object lowered or lifted so
/// it stands on the ground.
fn ground(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.ground_object(cx);
}

/// Reset position: the current 3D layer's object back where it was made.
fn reset_position(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.place_object(cx, &tr!("reset-position"), |now, _| {
        Some(crate::three::Placement {
            position: [0.0; 3],
            ..now
        })
    });
}

/// Reset angle: the current 3D layer's object turned back as made.
fn reset_angle(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.place_object(cx, &tr!("reset-angle"), |now, _| {
        Some(crate::three::Placement {
            turn: [0.0; 3],
            ..now
        })
    });
}

/// Reset scale: the current 3D layer's object back to its size as made.
fn reset_scale(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.place_object(cx, &tr!("reset-scale"), |now, _| {
        Some(crate::three::Placement { scale: 1.0, ..now })
    });
}

/// `figure.object.angle.<n>`: the current 3D layer's object turned to
/// angle `n` of [`crate::three::ANGLES`].
fn angle(paint: &mut SuePaint, cx: &mut AppletContext<'_>, call: Call<'_>) {
    let Some((_, turn)) = call
        .arg
        .parse::<usize>()
        .ok()
        .and_then(|index| crate::three::ANGLES.get(index))
    else {
        return;
    };
    paint.place_object(cx, &tr!("object-angle"), |now, _| {
        Some(crate::three::Placement { turn: *turn, ..now })
    });
}

/// Works while the current layer is a 3D layer with an object.
fn on_object(paint: &SuePaint, facts: &Facts<'_>, _: Call<'_>) -> ItemState {
    super::when(paint.object_3d(facts.document).is_some())
}

/// `figure.object.angle.<n>` works while the current layer is a 3D layer
/// and there is an angle `n`.
fn on_angle(paint: &SuePaint, facts: &Facts<'_>, call: Call<'_>) -> ItemState {
    super::when(
        paint.object_3d(facts.document).is_some()
            && call
                .arg
                .parse::<usize>()
                .is_ok_and(|index| index < crate::three::ANGLES.len()),
    )
}

/// The body of the drawing figure, hand or head on the current layer.
fn current_body(paint: &SuePaint, arena: &Document) -> Option<crate::figure::Body> {
    let model = crate::figure::of_layer(arena, paint.layer()?)?;
    arena.find_layer(model).ok().map(crate::figure::Body::of)
}

/// Works while the current layer holds a drawing figure, hand or head.
fn on_figure(paint: &SuePaint, facts: &Facts<'_>, _: Call<'_>) -> ItemState {
    super::when(current_body(paint, facts.document).is_some())
}

impl SuePaint {
    /// Poses the drawing figure of the current layer as `next` says,
    /// given its pose and body now, as one undo step. `None` leaves it.
    fn pose_figure(
        &mut self,
        cx: &mut AppletContext<'_>,
        next: impl FnOnce(&crate::figure::Pose, &crate::figure::Body) -> Option<crate::figure::Pose>,
    ) {
        let Some(layer) = self.layer() else {
            return;
        };
        let Some(model) = crate::figure::of_layer(cx.world.current(), layer) else {
            cx.notify(tr!("pick-a-drawing-figure-layer"));
            return;
        };
        let Some(entity) = cx.world.current().find_layer(model).ok() else {
            return;
        };
        let (now, body) = (
            crate::figure::Pose::of(entity),
            crate::figure::Body::of(entity),
        );
        let Some(next) = next(&now, &body) else {
            return;
        };
        if let Some(edit) = crate::figure::set_pose(cx.world.current(), layer, &next, &tr!("pose")) {
            Self::apply(cx, edit);
        }
    }
}

/// A command of this group, recordable, that works as `state` says.
const fn c(
    name: &'static str,
    label: &'static str,
    icon: Icon,
    run: fn(&mut SuePaint, &mut AppletContext<'_>, Call<'_>),
    state: fn(&SuePaint, &Facts<'_>, Call<'_>) -> ItemState,
) -> Command<SuePaint> {
    Command::new(name, label, "figure", run)
        .icon(icon.name())
        .with(Flags::RECORDABLE)
        .state(state)
}

pub(super) const COMMANDS: &[Command<SuePaint>] = &[
    c("figure.reset", "reset-pose", Icon::Reset, reset, on_figure).with(Flags::HIDDEN),
    c(
        "figure.reset_part",
        "reset-part",
        Icon::Reset,
        reset_part,
        on_figure,
    )
    .with(Flags::HIDDEN),
    c("figure.pin", "pin-joint", Icon::Reset, pin, on_figure).with(Flags::HIDDEN),
    c(
        "figure.object.ground",
        "put-on-ground",
        Icon::ArrowDown,
        ground,
        on_object,
    ),
    c(
        "figure.object.reset_position",
        "reset-position",
        Icon::Reset,
        reset_position,
        on_object,
    ),
    c(
        "figure.object.reset_angle",
        "reset-angle",
        Icon::Reset,
        reset_angle,
        on_object,
    ),
    c(
        "figure.object.reset_scale",
        "reset-scale",
        Icon::Reset,
        reset_scale,
        on_object,
    ),
    c(
        "figure.object.angle.",
        "object-angles",
        Icon::RotateRight,
        angle,
        on_angle,
    )
    .with(Flags::FAMILY.with(Flags::HIDDEN)),
];

#[cfg(test)]
mod tests {
    use sue_wm::Flags;
    use sue_wm::icons::Icon;

    use super::{COMMANDS, LEAVES_CANVAS, RECORDABLE};

    #[test]
    fn the_lists_say_what_the_flags_say() {
        for command in COMMANDS {
            let name = command.name;
            assert_eq!(
                command.flags.has(Flags::RECORDABLE),
                RECORDABLE.contains(&name),
                "{name}"
            );
            assert_eq!(
                command.flags.has(Flags::LEAVES_CANVAS),
                LEAVES_CANVAS.contains(&name),
                "{name}"
            );
        }
        for name in RECORDABLE.iter().chain(&LEAVES_CANVAS) {
            assert!(
                COMMANDS.iter().any(|command| command.name == *name),
                "{name}"
            );
        }
    }

    #[test]
    fn every_command_has_an_icon_of_the_set() {
        for command in COMMANDS {
            assert!(
                Icon::from_name(command.icon).is_some(),
                "{}: {:?}",
                command.name,
                command.icon
            );
            assert_eq!(command.group, "figure", "{}", command.name);
        }
    }

    #[test]
    fn the_names_are_the_ones_saved_before() {
        let names: Vec<&str> = COMMANDS.iter().map(|command| command.name).collect();
        assert_eq!(names, RECORDABLE);
        let family: Vec<&str> = COMMANDS
            .iter()
            .filter(|command| command.is_family())
            .map(|command| command.name)
            .collect();
        assert_eq!(family, ["figure.object.angle."]);
    }
}
