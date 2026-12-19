//! Dots: the round marks of the interface (knobs, handles, radio marks,
//! status rings) drawn as squares, so every surface costs the same on a
//! low-spec machine. A dot of `radius` is a square `2 * radius` across.

use egui::{Color32, CornerRadius, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};

/// Square dots on a painter, in place of circles.
pub trait DotPaint {
    /// A filled dot of `radius` on `center`.
    fn dot_filled(&self, center: Pos2, radius: f32, color: Color32);
    /// A dot of `radius` on `center`, outlined with `stroke` on its edge.
    fn dot_stroke(&self, center: Pos2, radius: f32, stroke: impl Into<Stroke>);
}

impl DotPaint for Painter {
    fn dot_filled(&self, center: Pos2, radius: f32, color: Color32) {
        self.rect_filled(square(center, radius), CornerRadius::ZERO, color);
    }

    fn dot_stroke(&self, center: Pos2, radius: f32, stroke: impl Into<Stroke>) {
        self.rect_stroke(
            square(center, radius),
            CornerRadius::ZERO,
            stroke,
            StrokeKind::Middle,
        );
    }
}

/// The square of a dot: `2 * radius` on each side, on `center`.
fn square(center: Pos2, radius: f32) -> Rect {
    Rect::from_center_size(center, Vec2::splat(radius + radius))
}
