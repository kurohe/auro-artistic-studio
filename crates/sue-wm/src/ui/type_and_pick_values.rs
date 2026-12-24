//! Inputs: the controls a person types a value into or picks one from.
//!
//! - [`text_field`]: one line of text.
//! - [`search_field`]: a text field with a magnifier before it and a
//!   button that clears it.
//! - [`number_field`]: a number, dragged sideways or typed, with a unit
//!   after it. The arrow keys step it while it is being typed in.
//! - [`dropdown`]: one of a list of answers, picked from a list that
//!   opens under it. The wheel over it steps through the answers and each
//!   step takes effect at once, so whatever the answer drives shows it
//!   live (a blend mode, a font).
//! - [`combo`]: a text field that also offers a list of answers, for
//!   values that are usually one of a few but may be anything (a size in
//!   points).
//!
//! Like every component of [`crate::ui`], each reads its sizes from the
//! [`Density`] of its `Ui` and its colors from the [`Theme`], shows where
//! keyboard focus is, tells assistive technology what it is and what it
//! holds, moves through [`motion`] and is named by a salt its caller
//! gives it: the salt, and not the place it is drawn at, keeps its focus,
//! what is being typed and whether its list is open from frame to frame.
//! Two controls in the same `Ui` need different salts.
//!
//! A field that is being typed in shows it by its outline, in the focus
//! color and twice as thick; that is its focus ring.
//!
//! [`sheet`] draws all of them, in every state, for review.

use crate::ui::DotPaint;
use std::ops::RangeInclusive;

use egui::AsIdSalt;
use egui::text::CCursorRange;
use egui::{
    Align2, Area, Color32, CursorIcon, Event, EventFilter, Frame, Id, IdSalt, Key,
    Margin, Modifiers, MouseWheelUnit, Painter, Pos2, Rect, Response, RichText, Role, ScrollArea,
    Sense, Shape, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};

use super::{Density, Elevation, Layer, Radius, Space, TextRole, focus, motion};
use crate::Theme;
use crate::icons::{self, Icon};

pub(super) use super::button::{disabled_ink, hit_rect, line, paint_chevron};

/// How long the pointer has to rest on a dropdown before the wheel steps
/// it rather than scrolling the page, in seconds. A page scrolled with the
/// wheel goes on scrolling when a dropdown passes under the pointer.
pub const WHEEL_SETTLE: f64 = 0.2;

/// How many points a trackpad has to scroll over a dropdown to step it
/// once, at the density's row height.
const POINTS_PER_STEP: f32 = 1.0;

/// How far the outline of a field moves toward the text color under the
/// pointer.
const EDGE_HOVER: f32 = 0.5;

/// How far the fill of a raised control moves toward the hover fill
/// while the pointer is on it.
const RAISED_HOVER: f32 = 1.0;

/// How many rows the list of a dropdown shows at most before it scrolls.
const LIST_ROWS: usize = 12;

// ----- Shared with the sliders ----------------------------------------------

/// `from` moved the share `t` of the way to `to`.
pub(super) fn mix(from: Color32, to: Color32, t: f32) -> Color32 {
    from.lerp_to_gamma(to, t.clamp(0.0, 1.0))
}

/// The id of the control its caller named `salt`, in `ui`: stable from
/// frame to frame wherever in `ui` it is drawn.
pub(super) fn control_id(ui: &Ui, salt: IdSalt) -> Id {
    ui.scope_id().with_salt(salt)
}

/// What a control looks like at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Look {
    /// It can be used.
    pub enabled: bool,
    /// How far it is on its way to its look under the pointer, 0 to 1.
    pub hover: f32,
    /// The pointer is held down on it (or it is being dragged).
    pub pressed: bool,
    /// How far it is on its way to its look while it is being typed in or
    /// its list is open, 0 to 1.
    pub active: f32,
    /// The opacity of its focus ring, 0 to 1.
    pub focus: f32,
    /// What is typed in it is not a value it can take.
    pub invalid: bool,
}

impl Look {
    /// Nothing is happening to it.
    pub(super) const REST: Self = Self {
        enabled: true,
        hover: 0.0,
        pressed: false,
        active: 0.0,
        focus: 0.0,
        invalid: false,
    };

    /// Under the pointer.
    pub(super) const HOVER: Self = Self {
        hover: 1.0,
        ..Self::REST
    };

    /// Held down.
    pub(super) const PRESSED: Self = Self {
        hover: 1.0,
        pressed: true,
        ..Self::REST
    };

    /// Holding keyboard focus.
    pub(super) const FOCUS: Self = Self {
        focus: 1.0,
        ..Self::REST
    };

    /// Being typed in, or open.
    pub(super) const ACTIVE: Self = Self {
        active: 1.0,
        ..Self::REST
    };

    /// Not usable now.
    pub(super) const DISABLED: Self = Self {
        enabled: false,
        ..Self::REST
    };

    /// The look of the control behind `response`, whose hover fill and
    /// focus ring fade at the fast pace. `active` says whether it is being
    /// typed in or open.
    pub(super) fn of(ui: &Ui, response: &Response, enabled: bool, active: bool) -> Self {
        let ctx = ui.ctx();
        let pressed = enabled && response.is_pointer_button_down_on();
        let hovered = enabled && (response.hovered() || pressed);
        let focused = enabled && !active && focus::focus_visible(ctx) && response.has_focus();
        Self {
            enabled,
            hover: motion::hover_t(ctx, response.id.with("sue-hover"), hovered),
            pressed,
            active: motion::hover_t(ctx, response.id.with("sue-active"), enabled && active),
            focus: motion::hover_t(ctx, response.id.with("sue-focus-ring"), focused),
            invalid: false,
        }
    }
}

/// The padding at either end of a field, at `density`.
pub(super) fn side_padding(theme: &Theme, density: Density) -> f32 {
    theme.space(match density {
        Density::Compact => Space::S3,
        Density::Regular => Space::S4,
        Density::Touch => Space::S5,
    })
}

// ----- How fields are painted -------------------------------------------------

/// The two bodies a field can have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Body {
    /// Sunk into the page: what is typed in (text, search, number and
    /// combo fields).
    Inset,
    /// Raised like a button: what opens a list (the dropdown).
    Raised,
}

/// The fill of a field's body in `look`.
fn body_fill(theme: &Theme, body: Body, look: Look) -> Color32 {
    match body {
        Body::Inset => theme.surface(0),
        Body::Raised if !look.enabled => theme.surface(2),
        Body::Raised if look.pressed || look.active > 0.5 => theme.fill_pressed(),
        Body::Raised => mix(
            theme.surface(2),
            theme.fill_hover(),
            look.hover * RAISED_HOVER,
        ),
    }
}

/// The outline of a field's body in `look`: thicker and in the focus
/// color while it is typed in or open.
fn body_edge(theme: &Theme, look: Look) -> Stroke {
    if !look.enabled {
        return Stroke::new(
            theme.border_width,
            mix(theme.border, theme.border_strong(), 0.5),
        );
    }
    if look.invalid {
        return Stroke::new(Theme::STRONG_STROKE, theme.danger());
    }
    let rest = mix(theme.border_strong(), theme.text, look.hover * EDGE_HOVER);
    let width = theme.border_width + (Theme::STRONG_STROKE - theme.border_width) * look.active;
    Stroke::new(width, mix(rest, theme.focus(), look.active))
}

/// The radius of a field `rect` high.
fn field_radius(theme: &Theme, rect: Rect) -> f32 {
    theme.radius(Radius::Md).min(rect.height() / 2.0)
}

/// The body of a field, as one shape.
fn body_shape(theme: &Theme, rect: Rect, body: Body, look: Look) -> Shape {
    Shape::Rect(egui::epaint::RectShape::new(
        rect,
        field_radius(theme, rect),
        body_fill(theme, body, look),
        body_edge(theme, look),
        StrokeKind::Inside,
    ))
}

/// The ink of what a field holds.
fn field_ink(theme: &Theme, look: Look) -> Color32 {
    if look.enabled {
        theme.text
    } else {
        disabled_ink(theme)
    }
}

/// The ink of a field's hint, unit and marks on `fill`.
fn quiet_ink(theme: &Theme, look: Look, fill: Color32) -> Color32 {
    if look.enabled {
        theme.text_muted_on(fill)
    } else {
        disabled_ink(theme)
    }
}

/// Paints the mark of a value that cannot be taken into the square
/// `rect`: a ring with a stem over a dot.
fn paint_alert(painter: &Painter, rect: Rect, ink: Color32) {
    let side = rect.width().min(rect.height());
    let pen = icons::weight(side);
    let center = rect.center();
    let radius = side / 2.0 - pen / 2.0;
    painter.dot_stroke(center, radius, Stroke::new(pen, ink));
    painter.line_segment(
        [
            pos2(center.x, center.y - radius * 0.5),
            pos2(center.x, center.y + radius * 0.1),
        ],
        Stroke::new(pen, ink),
    );
    painter.dot_filled(pos2(center.x, center.y + radius * 0.45), pen * 0.6, ink);
}

/// Paints a cross into the square `rect`, under a square hover fill.
fn paint_clear(painter: &Painter, rect: Rect, theme: &Theme, hover: f32, ink: Color32) {
    if hover > 0.0 {
        painter.rect_filled(rect, 0.0, theme.fill_hover().gamma_multiply(hover));
    }
    let arm = rect.width() * 0.2;
    let center = rect.center();
    let stroke = Stroke::new(icons::weight(rect.width()), ink);
    painter.line_segment([center + vec2(-arm, -arm), center + vec2(arm, arm)], stroke);
    painter.line_segment([center + vec2(-arm, arm), center + vec2(arm, -arm)], stroke);
}

/// The square at the right end of a field `rect` that holds its
/// trailing button or mark.
fn trailing_square(rect: Rect) -> Rect {
    Rect::from_min_max(pos2(rect.right() - rect.height(), rect.top()), rect.max)
}

/// The square at the left end of a field `rect` that holds its leading
/// icon, inset by the side padding.
fn leading_square(rect: Rect, theme: &Theme, density: Density) -> Rect {
    let side = density.icon();
    Rect::from_center_size(
        pos2(
            rect.left() + side_padding(theme, density) + side / 2.0,
            rect.center().y,
        ),
        Vec2::splat(side),
    )
}

/// The room left and right of what is typed in a field: the padding, and
/// the icon and buttons at its ends.
fn text_margins(
    rect: Rect,
    theme: &Theme,
    density: Density,
    leading: bool,
    trailing: f32,
) -> (f32, f32) {
    let padding = side_padding(theme, density);
    let left = if leading {
        padding + density.icon() + theme.space(Space::S3)
    } else {
        padding
    };
    let right = if trailing > 0.0 { trailing } else { padding };
    (left.min(rect.width() / 2.0), right.min(rect.width() / 2.0))
}

/// The margin a text edit is given to keep its text between `left` and
/// `right` points from the ends of its field.
fn edit_margin(left: f32, right: f32) -> Margin {
    let points = |value: f32| value.round().clamp(0.0, 127.0) as i8;
    Margin {
        left: points(left),
        right: points(right),
        top: 0,
        bottom: 0,
    }
}

/// The text field's caret, drawn in a review sheet where no text edit
/// draws its own.
fn paint_caret(painter: &Painter, x: f32, rect: Rect, theme: &Theme) {
    let height = theme.text_size(TextRole::Body) * 1.2;
    painter.line_segment(
        [
            pos2(x, rect.center().y - height / 2.0),
            pos2(x, rect.center().y + height / 2.0),
        ],
        Stroke::new(2.0, theme.text),
    );
}

/// The width of a field asked to be `width` wide, or of the room in
/// `ui`.
fn field_width(ui: &Ui, width: Option<f32>, density: Density) -> f32 {
    let least = density.control_height() * 2.0;
    match width {
        Some(width) => width.max(least),
        None => {
            let room = ui.available_width();
            if room.is_finite() {
                room.max(least)
            } else {
                least * 4.0
            }
        }
    }
}

#[cfg(test)]
#[path = "test_inputs.rs"]
pub(super) mod tests;

// The rest of this module, one job to a file.
#[path = "type_text_fields.rs"]
mod type_text_fields;
pub use type_text_fields::*;
#[path = "type_number_fields.rs"]
mod type_number_fields;
pub use type_number_fields::*;
#[path = "open_pick_lists.rs"]
mod open_pick_lists;
use open_pick_lists::*;
#[path = "pick_from_dropdowns.rs"]
mod pick_from_dropdowns;
pub use pick_from_dropdowns::*;
#[path = "pick_from_combos.rs"]
mod pick_from_combos;
pub use pick_from_combos::*;
#[path = "review_input_sheets.rs"]
mod review_input_sheets;
pub use review_input_sheets::*;
