//! Small geometry the canvas tools share: lines kept to an angle.

use egui::Pos2;

/// The direction `angle` (radians) of a line kept to its steps: every
/// `step_degrees` when the sub tool has a Step of angle, else every 45
/// degrees while Shift is held; `None` when it runs freely.
pub(crate) fn snapped_angle(angle: f32, step_degrees: f32, shift: bool) -> Option<f32> {
    let step = if step_degrees > 0.0 {
        step_degrees.to_radians()
    } else if shift {
        std::f32::consts::FRAC_PI_4
    } else {
        return None;
    };
    Some((angle / step).round() * step)
}

/// `to` kept to every `step_degrees` (Step of angle), or to every 45
/// degrees while Shift is held, from `from`.
pub(crate) fn line_constrained(
    from: [f32; 2],
    to: [f32; 2],
    step_degrees: f32,
    shift: bool,
) -> [f32; 2] {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let Some(angle) = snapped_angle(dy.atan2(dx), step_degrees, shift) else {
        return to;
    };
    let length = dx.hypot(dy);
    [
        from[0] + angle.cos() * length,
        from[1] + angle.sin() * length,
    ]
}
