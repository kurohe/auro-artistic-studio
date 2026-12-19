//! Studio Mode, Sue Paint's fuller touch layout on phones and tablets,
//! closer to the desktop: a tool column at the left (the menu, swap with
//! the eraser, the pen, the lasso, the object tool, then size and opacity
//! on tall sliders and the color), a row of palettes and a command bar
//! along the bottom, a fullscreen toggle, and the edge key bar: Esc,
//! Ctrl, Shift, Alt, Space and seven keys of your own (T1 to T7, commands
//! kept in the rice).
//!
//! The edge key bar comes in from either side of the canvas. A swipe in
//! from an edge (or a tap on the tab there) brings it in see-through,
//! over the canvas; a second swipe pins it beside the canvas, which
//! makes room for it. A swipe back out, or its close button, puts it
//! away.
//!
//! What fingers do on the canvas is here too ([`Gestures`]): with Draw
//! with Fingers off, a finger moves the view and only the pen draws;
//! two fingers pan, pinch and turn the view as the settings allow.

use egui::TouchPhase;
use sue_rice::{RiceDeclaration, RiceParameter, RiceSchema, RiceValue, SetRiceValue};
use sue_wm::AppletContext;

use crate::studio::SuePaint;

/// How many keys of their own people have.
pub const CUSTOM_KEYS: usize = 7;
/// The commands T1 to T7 run at first.
pub const CUSTOM_DEFAULTS: [&str; CUSTOM_KEYS] = [
    "edit.undo",
    "edit.redo",
    "select.all",
    "select.none",
    "layer.new",
    "view.fit",
    "view.flip_h",
];

/// The rice key of Draw with Fingers: whether a finger on the canvas
/// draws with the tool (Clip Studio Paint's "Use tools with finger").
pub const FINGER_KEY: &str = "sue_paint.finger_draws";
/// The rice key of what a two-finger swipe does: `move` or `none`.
pub const SWIPE_KEY: &str = "sue_paint.two_finger_swipe";
/// The rice key of what a two-finger pinch does: `scale` or `none`.
pub const PINCH_KEY: &str = "sue_paint.two_finger_pinch";
/// The rice key of what turning two fingers does: `rotate` or `none`.
pub const ROTATE_KEY: &str = "sue_paint.two_finger_rotation";

/// The rice key of custom key `index` (0 is T1).
#[must_use]
pub fn custom_key(index: usize) -> String {
    format!("sue_paint.custom_key_{}", index + 1)
}

/// What fingers do on the canvas, as the settings say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Gestures {
    /// A finger draws with the tool; off, it moves the view.
    pub(crate) finger_draws: bool,
    /// Two fingers moving together move the view.
    pub(crate) swipe: bool,
    /// Two fingers pinching zoom the view.
    pub(crate) pinch: bool,
    /// Two fingers turning turn the view.
    pub(crate) rotate: bool,
}

impl Gestures {
    /// The gestures as `rice` has them (each on when it is not set).
    #[must_use]
    pub(crate) fn of(rice: &RiceSchema) -> Self {
        let on = |key: &str| rice.get_str(key) != Some("none");
        Self {
            finger_draws: rice.get_bool(FINGER_KEY).unwrap_or(true),
            swipe: on(SWIPE_KEY),
            pinch: on(PINCH_KEY),
            rotate: on(ROTATE_KEY),
        }
    }
}

/// The settings of the touch gestures, for Settings and the rice file.
#[must_use]
pub(crate) fn declarations() -> Vec<RiceDeclaration> {
    let choice = |value: &str| RiceParameter::EnumChoice {
        value: value.to_owned(),
        options: vec![value.to_owned(), "none".to_owned()],
    };
    vec![
        RiceDeclaration::new(
            FINGER_KEY,
            RiceParameter::Bool { value: true },
            "A finger on the canvas draws with the tool; off, fingers only move, zoom and turn the view and the pen draws (Preferences, Touch gestures)",
        )
        .labeled("Draw with fingers"),
        RiceDeclaration::new(
            SWIPE_KEY,
            choice("move"),
            "What two fingers moving together on the canvas do (Preferences, Touch gestures)",
        )
        .labeled("Two-finger swipe"),
        RiceDeclaration::new(
            PINCH_KEY,
            choice("scale"),
            "What pinching two fingers on the canvas does (Preferences, Touch gestures)",
        )
        .labeled("Two-finger pinch"),
        RiceDeclaration::new(
            ROTATE_KEY,
            choice("rotate"),
            "What turning two fingers on the canvas does (Preferences, Touch gestures)",
        )
        .labeled("Two-finger rotation"),
    ]
}

/// Sets the switch `key` in the rice, so Settings shows it too.
pub(crate) fn set_bool(cx: &mut AppletContext<'_>, key: &str, on: bool) {
    if let Err(error) = cx.edit_rice(SetRiceValue::new(key, RiceValue::Bool(on))) {
        cx.fail(error.to_string());
    }
}

/// `true` when the window's touch `id` is a finger: as the system said,
/// else (where it does not say) a touch that reports no force, which a
/// pen always does.
#[must_use]
pub(crate) fn is_finger(id: u64, force: Option<f32>) -> bool {
    sue_platform::stylus::touch_is_pen(id).map_or(force.is_none(), |pen| !pen)
}

/// Where the edge key bar is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum KeyBar {
    /// Away: only its tab shows at the edge.
    #[default]
    Hidden,
    /// In, see-through, over the canvas.
    Peek,
    /// Pinned beside the canvas, which makes room for it.
    Pinned,
}

/// The side of the canvas the edge key bar comes in from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Edge {
    Left,
    #[default]
    Right,
}

/// Studio Mode's state between frames, and what fingers are doing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Touch {
    /// Only the canvas shows.
    pub(crate) fullscreen: bool,
    /// The edge key bar.
    pub(crate) bar: KeyBar,
    /// The side it is on.
    pub(crate) edge: Edge,
    /// The modifier keys latched on, as if held.
    pub(crate) ctrl: bool,
    pub(crate) shift: bool,
    pub(crate) alt: bool,
    pub(crate) space: bool,
    /// The touch the pointer follows is a finger, until a press on the
    /// canvas reads it.
    pub(crate) finger: bool,
    /// A swipe in from an edge under way: the edge and where it began.
    swipe: Option<(Edge, f32)>,
}

impl Touch {
    /// The latched modifiers, to add to the keyboard's.
    #[must_use]
    pub(crate) fn modifiers(&self) -> egui::Modifiers {
        egui::Modifiers {
            alt: self.alt,
            ctrl: self.ctrl,
            shift: self.shift,
            mac_cmd: false,
            command: self.ctrl,
        }
    }
}

impl SuePaint {
    /// A touch on the canvas, after the canvas has counted it: the first
    /// finger down tells whether the pointer it moves is a finger. Once
    /// every touch has lifted, the pointer is no finger's any more, so a
    /// mouse press after a touch the canvas did not take still draws.
    pub(crate) fn touch_seen(&mut self, id: u64, phase: TouchPhase, force: Option<f32>) {
        match phase {
            TouchPhase::Start if self.touches.len() == 1 => {
                self.touch.finger = is_finger(id, force);
            }
            TouchPhase::End | TouchPhase::Cancel if self.touches.is_empty() => {
                self.touch.finger = false;
            }
            _ => {}
        }
    }

    /// A press on the canvas: `true` when it is a finger's and fingers do
    /// not draw, so the press moves the view instead of using the tool.
    pub(crate) fn finger_moves_view(&mut self, cx: &AppletContext<'_>) -> bool {
        std::mem::take(&mut self.touch.finger) && !Gestures::of(cx.rice()).finger_draws
    }

    /// The command custom key `index` runs, as the rice has it.
    pub(crate) fn custom_command(&self, index: usize, cx: &AppletContext<'_>) -> String {
        cx.rice()
            .get_str(&custom_key(index))
            .map(str::trim)
            .filter(|command| !command.is_empty())
            .unwrap_or(CUSTOM_DEFAULTS.get(index).copied().unwrap_or(""))
            .to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latched_keys_count_as_held_until_let_go() {
        let mut touch = Touch {
            ctrl: true,
            shift: true,
            space: true,
            ..Touch::default()
        };
        let held = touch.modifiers();
        assert!(held.ctrl && held.command && held.shift && !held.alt);
        assert_eq!(custom_key(0), "sue_paint.custom_key_1");
        assert_eq!(CUSTOM_DEFAULTS.len(), CUSTOM_KEYS);
    }

    #[test]
    fn gestures_follow_the_settings_and_default_on() {
        let mut rice = RiceSchema::new();
        rice.register_all(&declarations()).unwrap();
        let all = Gestures::of(&rice);
        assert!(all.finger_draws && all.swipe && all.pinch && all.rotate);
        rice.set(FINGER_KEY, RiceValue::Bool(false)).unwrap();
        rice.set(PINCH_KEY, RiceValue::Text("none".to_owned()))
            .unwrap();
        let some = Gestures::of(&rice);
        assert!(!some.finger_draws && some.swipe && !some.pinch && some.rotate);
    }
}
