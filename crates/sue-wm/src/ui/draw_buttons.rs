//! Buttons: what a person presses to make something happen.
//!
//! - [`button`]: a labelled button in one of four kinds
//!   ([`ButtonKind`]): primary for the one thing a page or dialog is
//!   for, secondary for everything beside it, ghost where a frame would
//!   be noise (toolbars, rows), danger for what deletes or cannot be
//!   undone.
//! - [`toggle_button`]: a button that stays lit while something is on.
//! - [`icon_button`]: a square button that shows only an icon. Its name
//!   is read out and shown on hover.
//! - [`split_button`]: a button with a second, narrow half that opens a
//!   menu of related actions.
//! - [`link`]: a line of text that leads somewhere.
//!
//! Every one of them reads its sizes from the [`Density`] of the `Ui` it
//! is shown in, takes its colors from the [`Theme`], draws the focus
//! ring, tells assistive technology what it is, moves through
//! [`motion`] and is named by a salt its caller gives it: the salt, and
//! not the place it happens to be drawn at, is what keeps its focus and
//! its motion from frame to frame. Two controls in the same `Ui` need
//! different salts.
//!
//! A control does nothing by itself: `show` returns the
//! [`Response`], and `clicked()` on it is the press.
//!
//! [`sheet`] draws all of them, in every state, for review.

use crate::ui::DotPaint;
use std::sync::Arc;

use egui::text::{LayoutJob, TextWrapping};
use egui::{
    AsIdSalt, Color32, CornerRadius, CursorIcon, FontId, Galley, Id, IdSalt, Painter, Pos2, Rect,
    Response, Role, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};

use super::{Density, Radius, Space, TextRole, contrast, focus, motion, nested_radius};
use crate::Theme;
use crate::icons::{self, Icon, IconStyle};

/// How far a solid fill moves toward its ink under the pointer.
const SOLID_HOVER: f32 = 0.13;

/// How far a solid fill moves toward its ink while pressed.
const SOLID_PRESS: f32 = 0.26;

/// How far the fill of what is chosen moves toward the text color under
/// the pointer.
const CHOSEN_HOVER: f32 = 0.1;

/// How far the fill of what is chosen moves toward the text color while
/// pressed.
const CHOSEN_PRESS: f32 = 0.2;

/// The gap between a split button's two halves and the ends of the line
/// that parts them, as a share of the height.
const DIVIDER_INSET: f32 = 0.25;

/// `from` moved the share `t` of the way to `to`.
pub(super) fn mix(from: Color32, to: Color32, t: f32) -> Color32 {
    from.lerp_to_gamma(to, t.clamp(0.0, 1.0))
}

/// The color of text and icons on a solid `fill`: the page color or the
/// text color, whichever reads better on it.
pub(super) fn ink_on(fill: Color32, theme: &Theme) -> Color32 {
    if contrast(theme.void, fill) >= contrast(theme.text, fill) {
        theme.void
    } else {
        theme.text
    }
}

/// The text and icons of a control that cannot be used now. A control
/// does not know which surface it lies on, so this is the disabled color
/// that reads best on the page, on panels and on cards at once.
pub(super) fn disabled_ink(theme: &Theme) -> Color32 {
    let worst = |ink: Color32| {
        (0..=2)
            .map(|level| contrast(ink, theme.surface(level)))
            .fold(f32::INFINITY, f32::min)
    };
    (0..=2)
        .map(|level| theme.text_disabled(theme.surface(level)))
        .max_by(|a, b| worst(*a).total_cmp(&worst(*b)))
        .unwrap_or(theme.muted)
}

/// The outline of a control at rest: between a hairline and the strong
/// border, so it frames the control without shouting.
pub(super) fn edge(theme: &Theme) -> Color32 {
    mix(theme.border, theme.border_strong(), 0.5)
}

/// What a control looks like at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Visual {
    /// It can be used.
    pub enabled: bool,
    /// How far it is on its way to its look under the pointer, 0 to 1.
    pub hover: f32,
    /// The pointer is held down on it.
    pub pressed: bool,
    /// The opacity of its focus ring, 0 to 1.
    pub focus: f32,
}

impl Visual {
    /// Nothing is happening to it.
    pub(super) const REST: Self = Self {
        enabled: true,
        hover: 0.0,
        pressed: false,
        focus: 0.0,
    };

    /// The states a review sheet shows, with their names.
    pub(super) const STATES: [(&'static str, Self); 5] = [
        ("Rest", Self::REST),
        (
            "Hover",
            Self {
                hover: 1.0,
                ..Self::REST
            },
        ),
        (
            "Pressed",
            Self {
                hover: 1.0,
                pressed: true,
                ..Self::REST
            },
        ),
        (
            "Focus",
            Self {
                focus: 1.0,
                ..Self::REST
            },
        ),
        (
            "Disabled",
            Self {
                enabled: false,
                ..Self::REST
            },
        ),
    ];

    /// The look of the control behind `response` now. Its hover fill and
    /// its focus ring fade at the fast pace.
    pub(super) fn of(ui: &Ui, response: &Response, enabled: bool) -> Self {
        let ctx = ui.ctx();
        let pressed = enabled && response.is_pointer_button_down_on();
        let hovered = enabled && (response.hovered() || pressed);
        let focused = enabled && focus::focus_visible(ctx) && response.has_focus();
        Self {
            enabled,
            hover: motion::hover_t(ctx, response.id.with("sue-hover"), hovered),
            pressed,
            focus: motion::hover_t(ctx, response.id.with("sue-focus-ring"), focused),
        }
    }
}

/// `rect`, grown about its middle until no side is shorter than `least`.
pub(super) fn hit_rect(rect: Rect, least: f32) -> Rect {
    let grow = ((Vec2::splat(least) - rect.size()) / 2.0).max(Vec2::ZERO);
    rect.expand2(grow)
}

/// The id of the control its caller named `salt`, in `ui`.
pub(super) fn control_id(ui: &Ui, salt: IdSalt) -> Id {
    ui.scope_id().with_salt(salt)
}

/// Senses clicks on the control `id` drawn at `rect`. What it can be
/// hit on is never smaller than the density's least hit area, also where
/// the drawing is; the response keeps `rect`. A control that is not
/// `enabled` (or lies in a disabled `Ui`) takes neither clicks nor focus.
pub(super) fn interact(ui: &Ui, rect: Rect, id: Id, enabled: bool) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let least = Density::of(ui).min_hit();
    ui.interact(hit_rect(rect, least), id, sense)
        .with_new_rect(rect)
}

/// Takes `size` in the layout of `ui`.
pub(super) fn place(ui: &mut Ui, size: Vec2) -> Rect {
    ui.allocate_space(size).1
}

/// One line of `text` in `font`, cut short with an ellipsis where it is
/// wider than `width`. Its color is given when it is painted.
pub(super) fn line(painter: &Painter, text: &str, font: FontId, width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, Color32::PLACEHOLDER);
    if width.is_finite() {
        job.wrap = TextWrapping::truncate_at_width(width.max(0.0));
    }
    painter.layout_job(job)
}

/// Paints `galley` with its left edge at `left`, centered on the height
/// `middle`.
pub(super) fn paint_line(
    painter: &Painter,
    left: f32,
    middle: f32,
    galley: Arc<Galley>,
    ink: Color32,
) {
    let top = middle - galley.size().y / 2.0;
    painter.galley(pos2(left, top), galley, ink);
}

/// Paints a chevron `size` wide about `center`, pointing down, or up
/// when `flip` is 1.
pub(super) fn paint_chevron(painter: &Painter, center: Pos2, size: f32, flip: f32, ink: Color32) {
    let half = size / 2.0;
    let rise = size * 0.25 * (1.0 - 2.0 * flip.clamp(0.0, 1.0));
    painter.line(
        vec![
            pos2(center.x - half, center.y - rise),
            pos2(center.x, center.y + rise),
            pos2(center.x + half, center.y - rise),
        ],
        Stroke::new(icons::weight(size * 2.0), ink),
    );
}

/// Paints the mark of what cannot be undone into the square `rect`: a
/// ring with a stem over a dot.
fn paint_alert(painter: &Painter, rect: Rect, ink: Color32) {
    let side = rect.width().min(rect.height());
    let pen = icons::weight(side);
    let center = rect.center();
    let radius = side * 0.44 - pen / 2.0;
    painter.dot_stroke(center, radius, Stroke::new(pen, ink));
    painter.line_segment(
        [
            pos2(center.x, center.y - radius * 0.52),
            pos2(center.x, center.y + radius * 0.1),
        ],
        Stroke::new(pen, ink),
    );
    painter.dot_filled(pos2(center.x, center.y + radius * 0.5), pen * 0.62, ink);
}

/// What a button is for, which decides how much it stands out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ButtonKind {
    /// The one thing a page or a dialog is for: solid, in the text color.
    Primary,
    /// Everything beside it: a quiet fill with an outline.
    #[default]
    Secondary,
    /// No frame until the pointer is over it: toolbars and rows.
    Ghost,
    /// What deletes or cannot be undone: outlined in the danger color
    /// and marked, solid under the pointer. The shipped themes are
    /// monochrome, so it is the mark and the outline that tell it apart,
    /// never color alone.
    Danger,
}

impl ButtonKind {
    /// Every kind.
    pub const ALL: [Self; 4] = [Self::Primary, Self::Secondary, Self::Ghost, Self::Danger];
}

/// The colors of a button at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Skin {
    /// What fills it.
    pub fill: Color32,
    /// Its outline.
    pub stroke: Stroke,
    /// Its text and icon.
    pub ink: Color32,
}

/// The skin of a button of `kind`, chosen (`on`) or not, in the state
/// `visual`.
pub(super) fn skin(kind: ButtonKind, on: bool, theme: &Theme, visual: Visual) -> Skin {
    let hairline = theme.border_width;
    if !visual.enabled {
        let ink = disabled_ink(theme);
        return match (on, kind) {
            (true, _) => {
                let fill = mix(theme.surface(1), theme.fill_selected(), 0.5);
                Skin {
                    fill,
                    stroke: Stroke::new(hairline, ink),
                    ink: theme.text_disabled(fill),
                }
            }
            (false, ButtonKind::Primary) => {
                let fill = mix(theme.surface(1), theme.text, 0.14);
                Skin {
                    fill,
                    stroke: Stroke::NONE,
                    ink: theme.text_disabled(fill),
                }
            }
            (false, ButtonKind::Secondary) => Skin {
                fill: Color32::TRANSPARENT,
                stroke: Stroke::new(hairline, theme.border),
                ink,
            },
            (false, ButtonKind::Ghost) => Skin {
                fill: Color32::TRANSPARENT,
                stroke: Stroke::NONE,
                ink,
            },
            (false, ButtonKind::Danger) => Skin {
                fill: Color32::TRANSPARENT,
                stroke: Stroke::new(hairline, ink),
                ink,
            },
        };
    }
    let hover = visual.hover.clamp(0.0, 1.0);
    if on {
        return Skin {
            fill: chosen_fill(theme, visual),
            stroke: theme.hairline_active(),
            ink: theme.text,
        };
    }
    match kind {
        ButtonKind::Primary => {
            let solid = theme.text;
            let ink = ink_on(solid, theme);
            let dip = if visual.pressed {
                SOLID_PRESS
            } else {
                SOLID_HOVER * hover
            };
            Skin {
                fill: mix(solid, ink, dip),
                stroke: Stroke::NONE,
                ink,
            }
        }
        ButtonKind::Secondary => Skin {
            fill: if visual.pressed {
                theme.fill_pressed()
            } else {
                mix(theme.surface(2), theme.fill_hover(), hover)
            },
            stroke: Stroke::new(hairline, mix(edge(theme), theme.border_strong(), hover)),
            ink: theme.text,
        },
        ButtonKind::Ghost => Skin {
            fill: if visual.pressed {
                theme.fill_pressed()
            } else {
                theme.fill_hover().gamma_multiply(hover)
            },
            stroke: Stroke::NONE,
            ink: theme.text,
        },
        ButtonKind::Danger => {
            let danger = theme.danger();
            let inverse = ink_on(danger, theme);
            let fill = if visual.pressed {
                mix(danger, inverse, SOLID_PRESS)
            } else {
                danger.gamma_multiply(hover)
            };
            // The label takes whichever of the two inks reads better on
            // the fill as it is now. Blending the inks along with the
            // fill would make them meet halfway, where the label would
            // vanish for a moment on every hover.
            let seen = theme.surface(1).blend(fill);
            Skin {
                fill,
                stroke: Stroke::new(Theme::STRONG_STROKE * 0.75, danger),
                ink: if contrast(danger, seen) >= contrast(inverse, seen) {
                    danger
                } else {
                    inverse
                },
            }
        }
    }
}

/// The fill of something chosen (a toggle that is on, a chip that is
/// lit) in the state `visual`. Under the pointer and held down it moves
/// toward the text color, which brightens it in a dark theme; where that
/// would leave the text on it under 4.5 to 1 (the chosen fill of Gray is
/// already close to its text) it moves the other way, so the change is
/// always seen and the label always reads.
pub(super) fn chosen_fill(theme: &Theme, visual: Visual) -> Color32 {
    let chosen = theme.fill_selected();
    let lift = if visual.pressed {
        CHOSEN_PRESS
    } else {
        CHOSEN_HOVER * visual.hover.clamp(0.0, 1.0)
    };
    let toward = mix(chosen, theme.text, lift);
    if contrast(theme.text, toward) >= READS {
        toward
    } else {
        mix(chosen, ink_on(theme.text, theme), lift)
    }
}

/// The contrast text needs on what it lies on.
const READS: f32 = 4.5;

/// How far a button's body sinks in on every side while it is held down.
pub(super) const PRESS_SINK: f32 = 1.0;

/// Paints a button's body: its fill and its outline. Held down, the body
/// sinks in a little, so a press is felt as well as seen.
fn paint_body(painter: &Painter, rect: Rect, radius: f32, skin: &Skin, visual: Visual) {
    let (rect, radius) = if visual.pressed && visual.enabled {
        (rect.shrink(PRESS_SINK), (radius - PRESS_SINK).max(0.0))
    } else {
        (rect, radius)
    };
    painter.rect(rect, radius, skin.fill, skin.stroke, StrokeKind::Inside);
}

/// The space between a button's edge and what it holds.
fn side_padding(theme: &Theme, density: Density) -> f32 {
    theme.space(match density {
        Density::Compact => Space::S4,
        Density::Regular => Space::S5,
        Density::Touch => Space::S6,
    })
}

/// What stands before a button's label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lead {
    /// An icon of the set.
    Icon(Icon),
    /// The mark of what cannot be undone.
    Alert,
}

/// A labelled button. Made by [`button`] and [`toggle_button`].
#[derive(Clone, Debug)]
#[must_use = "a button is drawn by `show`"]
pub struct Button<'a> {
    salt: IdSalt,
    label: &'a str,
    kind: ButtonKind,
    icon: Option<Icon>,
    on: Option<bool>,
    enabled: bool,
    min_width: f32,
    full_width: bool,
    hint: &'a str,
}

/// A secondary button that says `label`. `salt` names it among the
/// controls of its `Ui`.
pub fn button(salt: impl AsIdSalt, label: &str) -> Button<'_> {
    Button {
        salt: IdSalt::new(salt),
        label,
        kind: ButtonKind::Secondary,
        icon: None,
        on: None,
        enabled: true,
        min_width: 0.0,
        full_width: false,
        hint: "",
    }
}

/// A button that stays lit while `on`. A click asks to flip it; the
/// caller does the flipping.
pub fn toggle_button(salt: impl AsIdSalt, label: &str, on: bool) -> Button<'_> {
    Button {
        on: Some(on),
        ..button(salt, label)
    }
}

impl<'a> Button<'a> {
    /// Makes it a button of `kind`.
    pub fn kind(mut self, kind: ButtonKind) -> Self {
        self.kind = kind;
        self
    }

    /// Makes it the primary button.
    pub fn primary(self) -> Self {
        self.kind(ButtonKind::Primary)
    }

    /// Makes it a ghost button.
    pub fn ghost(self) -> Self {
        self.kind(ButtonKind::Ghost)
    }

    /// Makes it a danger button. Without an [`icon`](Self::icon) of its
    /// own it shows the mark of what cannot be undone.
    pub fn danger(self) -> Self {
        self.kind(ButtonKind::Danger)
    }

    /// Puts `icon` before the label.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Whether it can be pressed. A button that cannot is grayed and
    /// takes neither clicks nor focus.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Makes it at least `width` wide, so that the buttons of a row
    /// match.
    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }

    /// Makes it as wide as the room it is shown in.
    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    /// Shows `hint` when the pointer rests on it.
    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = hint;
        self
    }

    fn lead(&self) -> Option<Lead> {
        match (self.icon, self.kind) {
            (Some(icon), _) => Some(Lead::Icon(icon)),
            (None, ButtonKind::Danger) => Some(Lead::Alert),
            (None, _) => None,
        }
    }

    /// The width its lead takes, with the gap after it.
    fn lead_width(&self, theme: &Theme, density: Density) -> f32 {
        match self.lead() {
            Some(_) if self.label.is_empty() => density.icon(),
            Some(_) => density.icon() + theme.space(Space::S3),
            None => 0.0,
        }
    }

    /// The size it takes when nothing stretches it.
    #[must_use]
    pub fn size(&self, painter: &Painter, theme: &Theme, density: Density) -> Vec2 {
        let height = density.control_height();
        let text = line(
            painter,
            self.label,
            theme.text_font(TextRole::Body),
            f32::INFINITY,
        );
        let width =
            side_padding(theme, density) * 2.0 + self.lead_width(theme, density) + text.size().x;
        vec2(width.max(self.min_width).max(height).ceil(), height)
    }

    /// Shows it in the layout of `ui`.
    pub fn show(self, ui: &mut Ui, theme: &Theme) -> Response {
        let mut size = self.size(ui.painter(), theme, Density::of(ui));
        let room = ui.available_width();
        if self.full_width && room.is_finite() {
            size.x = size.x.max(room);
        }
        let rect = place(ui, size);
        self.show_at(ui, rect, theme)
    }

    /// Shows it at `rect`, where the caller lays things out by hand.
    pub fn show_at(self, ui: &Ui, rect: Rect, theme: &Theme) -> Response {
        let enabled = self.enabled && ui.is_enabled();
        let response = interact(ui, rect, control_id(ui, self.salt), enabled);
        if ui.is_rect_visible(rect) {
            let visual = Visual::of(ui, &response, enabled);
            self.paint(ui.painter(), rect, theme, Density::of(ui), visual);
        }
        let (label, on) = (self.label, self.on);
        response.widget_info(|| match on {
            Some(on) => WidgetInfo::selected(Role::Button, enabled, on, label),
            None => WidgetInfo::labeled(Role::Button, enabled, label),
        });
        if self.hint.is_empty() {
            response
        } else {
            response.on_hover_text(self.hint)
        }
    }

    fn paint(
        &self,
        painter: &Painter,
        rect: Rect,
        theme: &Theme,
        density: Density,
        visual: Visual,
    ) {
        let skin = skin(self.kind, self.on == Some(true), theme, visual);
        let radius = theme.radius(Radius::Md).min(rect.height() / 2.0);
        paint_body(painter, rect, radius, &skin, visual);
        let lead_width = self.lead_width(theme, density);
        let room = rect.width() - side_padding(theme, density) * 2.0 - lead_width;
        let text = line(painter, self.label, theme.text_font(TextRole::Body), room);
        let mut left = rect.center().x - (lead_width + text.size().x) / 2.0;
        if let Some(lead) = self.lead() {
            let side = density.icon();
            let place =
                Rect::from_center_size(pos2(left + side / 2.0, rect.center().y), Vec2::splat(side));
            match lead {
                Lead::Icon(icon) => icons::paint(painter, place, icon, skin.ink),
                Lead::Alert => paint_alert(painter, place, skin.ink),
            }
            left += lead_width;
        }
        paint_line(painter, left, rect.center().y, text, skin.ink);
        focus::paint_focus_ring(painter, rect, radius, visual.focus, theme);
    }
}

/// What the tests of the buttons and the choices drive them with.
#[cfg(test)]
#[path = "testkit_for_draw_buttons.rs"]
pub(super) mod testkit;

#[cfg(test)]
#[path = "test_draw_buttons.rs"]
mod tests;

// The rest of this module, one job to a file.
#[path = "draw_icon_split_and_link_buttons.rs"]
mod draw_icon_split_and_link_buttons;
pub use draw_icon_split_and_link_buttons::*;
#[path = "review_button_sheets.rs"]
mod review_button_sheets;
pub use review_button_sheets::*;
