//! Dialogs, sheets and forms: the one way Sue asks for something.
//!
//! - [`Dialog`] is the host of every dialog: a title, the caller's body
//!   and a footer whose buttons always stand in the same order. It dims
//!   what is behind it, keeps keyboard focus inside, answers Escape and
//!   Enter, and is drawn either inside the window ([`DialogHost::Embedded`])
//!   or as a window of its own with Sue's frame ([`DialogHost::Window`]).
//! - [`confirm`] is a dialog that asks one question.
//! - [`Sheet`] rises from the bottom edge and is dragged down to send it
//!   away: the dialog of phones and tablets.
//! - [`form_grid`] and [`form_row`] lay out labelled controls.
//!
//! The footer's order, from the leading edge: an extra action on its own
//! (Reset, Help), then, together at the trailing edge, the button that
//! accepts, an alternate answer (Do Not Save), and Cancel last. OK and
//! Cancel are read from the language database.
//!
//! Enter accepts while no control holds keyboard focus, and so does
//! Enter in a one-line text field, which gives focus up. A focused
//! button, check box or slider takes Enter itself. Escape cancels unless
//! a menu or a dropdown list is open, which Escape closes first.

use egui::{
    Align2, Area, Color32, Context, CornerRadius, Frame, Id, InnerResponse, Key, Margin, Modifiers,
    Pos2, Rect, Response, Role, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, UiKind,
    ViewportBuilder, ViewportCommand, ViewportId, WidgetInfo, pos2, vec2,
};

use super::focus::focus_ring;
use super::motion::{self, Motion, Pace};
use super::toast::{Tone, close_button};
use super::tokens::{Density, Elevation, Layer, Radius, Space, TextRole, contrast};
use crate::{SpringDamper, Theme};

/// How wide a dialog is when it does not say, in points.
const WIDTH: f32 = 440.0;

/// How wide a sheet gets on a wide screen, in points.
const SHEET_WIDTH: f32 = 560.0;

/// The share of its height a sheet has to be dragged down to leave.
const SHEET_LEAVES: f32 = 0.25;

/// A flick down at this speed (points a second) sends a sheet away too.
const SHEET_FLICK: f32 = 700.0;

/// Where a dialog is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DialogHost {
    /// Inside the window, over a scrim.
    #[default]
    Embedded,
    /// In a window of its own, which can be moved anywhere. Where the
    /// system gives Sue one window only (phones, the browser) it is
    /// drawn embedded.
    Window,
}

/// What a dialog was answered with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Answer {
    /// The button that accepts (OK, Save), or Enter.
    Accept,
    /// The other answer (Do Not Save).
    Alternate,
    /// Cancel, the close button, Escape, or closing the window.
    Cancel,
    /// The extra action at the leading edge (Reset).
    Extra,
}

impl Answer {
    /// The answers in the order their buttons stand, from the leading
    /// edge to the trailing one.
    pub const ORDER: [Self; 4] = [Self::Extra, Self::Accept, Self::Alternate, Self::Cancel];
}

/// What showing a dialog gave.
#[derive(Clone, Debug)]
pub struct DialogResponse<R> {
    /// What the body returned.
    pub inner: R,
    /// The answer, in the frame it is given.
    pub answer: Option<Answer>,
    /// Where the dialog was drawn, in the window it was drawn in.
    pub rect: Rect,
    /// Where its footer buttons were drawn.
    buttons: Vec<(Answer, Rect)>,
}

impl<R> DialogResponse<R> {
    /// Where the button of `answer` was drawn, when the dialog has it.
    #[must_use]
    pub fn button_rect(&self, answer: Answer) -> Option<Rect> {
        self.buttons
            .iter()
            .find(|(of, _)| *of == answer)
            .map(|(_, rect)| *rect)
    }
}

/// How a footer button is drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// The button that accepts: filled with the text color.
    Primary,
    /// The button that accepts in a dialog that destroys: filled with
    /// the danger color (the text color in the shipped themes).
    Danger,
    /// Every other button: a quiet fill and an outline.
    Secondary,
}

/// A dialog. Build it, then [`show`](Self::show) it every frame while it
/// is open.
#[derive(Clone, Debug)]
#[must_use = "a dialog does nothing until it is shown"]
pub struct Dialog<'a> {
    id: Id,
    title: &'a str,
    theme: &'a Theme,
    host: DialogHost,
    width: f32,
    height: Option<f32>,
    resizable: bool,
    accept: Option<String>,
    accept_enabled: bool,
    alternate: Option<String>,
    cancel: Option<String>,
    extra: Option<String>,
    danger: bool,
    close_button: bool,
    modal: bool,
    scrim_cancels: bool,
    enter_accepts: bool,
}

/// What the parts of a dialog gave in a frame.
struct Parts<R> {
    inner: R,
    answer: Option<Answer>,
    buttons: Vec<(Answer, Rect)>,
    /// How tall the body's content was.
    body_height: f32,
    /// How far its header was dragged this frame (it moves the dialog).
    dragged: egui::Vec2,
    /// How tall the body's room was drawn.
    body_shown: f32,
}

impl<'a> Dialog<'a> {
    /// A dialog named by `salt` (which has to differ from every other
    /// dialog's on screen) with `title`. It has a close button and no
    /// footer buttons yet.
    pub fn new(salt: impl egui::AsIdSalt, title: &'a str, theme: &'a Theme) -> Self {
        Self {
            id: Id::unique("sue-dialog").with(salt),
            title,
            theme,
            host: DialogHost::Embedded,
            width: WIDTH,
            height: None,
            resizable: false,
            accept: None,
            accept_enabled: true,
            alternate: None,
            cancel: None,
            extra: None,
            danger: false,
            close_button: true,
            modal: true,
            scrim_cancels: false,
            enter_accepts: true,
        }
    }

    /// Where it is drawn.
    pub fn host(mut self, host: DialogHost) -> Self {
        self.host = host;
        self
    }

    /// How wide it is, in points. It is never wider than the window.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Gives the body exactly `height` points. Without it the dialog is
    /// as tall as its body, up to the window's height, and scrolls past
    /// that.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// Lets a dialog in a window of its own be resized; the body takes
    /// the room. [`height`](Self::height) is then its first height.
    pub fn resizable(mut self) -> Self {
        self.resizable = true;
        self
    }

    /// The button that accepts, labelled `label`.
    pub fn accept(mut self, label: impl Into<String>) -> Self {
        self.accept = Some(label.into());
        self
    }

    /// Whether the button that accepts can be used now (it can unless
    /// this says otherwise).
    pub fn accept_enabled(mut self, enabled: bool) -> Self {
        self.accept_enabled = enabled;
        self
    }

    /// The button that accepts, as OK.
    pub fn ok(self) -> Self {
        self.accept(tr!("ok"))
    }

    /// The Cancel button.
    pub fn cancel(self) -> Self {
        self.cancel_as(tr!("cancel"))
    }

    /// The button that cancels, labelled `label` (Close, Not Now).
    pub fn cancel_as(mut self, label: impl Into<String>) -> Self {
        self.cancel = Some(label.into());
        self
    }

    /// OK and Cancel.
    pub fn ok_cancel(self) -> Self {
        self.ok().cancel()
    }

    /// The other answer, labelled `label`.
    pub fn alternate(mut self, label: impl Into<String>) -> Self {
        self.alternate = Some(label.into());
        self
    }

    /// An action on its own at the leading edge, labelled `label`.
    pub fn extra(mut self, label: impl Into<String>) -> Self {
        self.extra = Some(label.into());
        self
    }

    /// Says that accepting destroys something: focus starts on Cancel,
    /// and Enter accepts only once the accepting button holds focus.
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    /// Leaves the close button out (the footer has to offer a way out).
    pub fn no_close_button(mut self) -> Self {
        self.close_button = false;
        self
    }

    /// Lets what is behind the dialog be used while it is open: no
    /// scrim, and focus is free to leave.
    pub fn modeless(mut self) -> Self {
        self.modal = false;
        self
    }

    /// Lets a click on the scrim cancel it. Right for a dialog that
    /// holds nothing a slip of the hand would lose.
    pub fn scrim_cancels(mut self) -> Self {
        self.scrim_cancels = true;
        self
    }

    /// Keeps Enter from accepting: for a body that needs Enter itself.
    pub fn enter_is_the_bodys(mut self) -> Self {
        self.enter_accepts = false;
        self
    }

    /// The height someone gave the body of this resizable dialog, drawn
    /// in the window, while it is open; `None` until they size it. A body
    /// that lays itself out in a height of its own reads it.
    #[must_use]
    pub fn sized_body_height(&self, ctx: &Context) -> Option<f32> {
        ctx.data(|data| data.get_temp::<egui::Vec2>(self.id.with("sue-dialog-sized")))
            .filter(|_| self.resizable)
            .map(|size| size.y)
    }

    /// The viewport of this dialog when it is a window of its own.
    #[must_use]
    pub fn viewport(&self) -> ViewportId {
        ViewportId::from_hash_of(self.id)
    }

    /// Draws the dialog for this frame.
    pub fn show<R>(self, ctx: &Context, body: impl FnOnce(&mut Ui) -> R) -> DialogResponse<R> {
        if self.host == DialogHost::Window && !ctx.embed_viewports() {
            self.show_window(ctx, body)
        } else {
            self.show_embedded(ctx, body)
        }
    }

    /// The fill of a dialog: bars and panels.
    fn fill(&self) -> Color32 {
        self.theme.surface(1)
    }

    /// `true` when it has any footer button.
    fn has_footer(&self) -> bool {
        self.accept.is_some()
            || self.alternate.is_some()
            || self.cancel.is_some()
            || self.extra.is_some()
    }

    /// The label of the button of `answer`.
    fn label(&self, answer: Answer) -> Option<&str> {
        match answer {
            Answer::Accept => self.accept.as_deref(),
            Answer::Alternate => self.alternate.as_deref(),
            Answer::Cancel => self.cancel.as_deref(),
            Answer::Extra => self.extra.as_deref(),
        }
    }

    /// The id of the button of `answer`.
    fn button_id(&self, answer: Answer) -> Id {
        self.id.with(("sue-dialog-button", answer))
    }

    /// The id of the close button.
    fn close_id(&self) -> Id {
        self.id.with("sue-dialog-close")
    }

    /// The height of everything around the body: the header (when it
    /// has one, else the top margin), the gap above the footer, the
    /// footer and the bottom margin.
    fn chrome(&self, density: Density, header: bool) -> f32 {
        let theme = self.theme;
        let top = if header {
            theme.space(Space::S4) + density.icon_button() + theme.space(Space::S4)
        } else {
            theme.dialog_margin()
        };
        let footer = if self.has_footer() {
            theme.space(Space::S6) + density.control_height()
        } else {
            0.0
        };
        top + footer + theme.dialog_margin()
    }

}

/// Shades the top (`above`) or the bottom `fade` points of `seen`, a
/// scrolled body's room, with `shade`, deepest at the edge: the body
/// goes on under it that way. (A shade of black only: a fade to the
/// dialog's own fill came out as a gray band where it was half clear.)
fn cut_fade(ui: &Ui, seen: Rect, fade: f32, above: bool, shade: Color32) {
    // In bands, each a little more of the fill toward the cut edge.
    const BANDS: usize = 12;
    let painter = ui.painter().with_clip_rect(seen);
    let band = fade / BANDS as f32;
    for index in 0..BANDS {
        let cover = (index + 1) as f32 / BANDS as f32;
        let from = fade - band * (index + 1) as f32;
        let rect = if above {
            Rect::from_min_max(
                pos2(seen.left(), seen.top() + from),
                pos2(seen.right(), seen.top() + from + band),
            )
        } else {
            Rect::from_min_max(
                pos2(seen.left(), seen.bottom() - from - band),
                pos2(seen.right(), seen.bottom() - from),
            )
        };
        painter.rect_filled(rect, 0.0, shade.gamma_multiply(cover * cover));
    }
}

/// Where a dialog of `size` put at `at` stands in `screen`: its header
/// (`header` tall) always on it, so it can be moved back.
fn keep_in(at: Pos2, size: egui::Vec2, screen: Rect, header: f32) -> Pos2 {
    let grip = size.x.min(screen.width() / 4.0);
    pos2(
        at.x.min(screen.right() - grip)
            .max(screen.left() - size.x + grip),
        at.y.min(screen.bottom() - header).max(screen.top()),
    )
}

/// The grip at the bottom right corner of a resizable dialog drawn in the
/// window: how far it was dragged this frame.
fn resize_corner(ui: &mut Ui, id: Id, rect: Rect, theme: &Theme) -> egui::Vec2 {
    let side = Density::of(ui).min_hit() / 2.0;
    let corner = Rect::from_min_max(rect.max - egui::Vec2::splat(side), rect.max);
    let grip = ui.interact(corner, id.with("sue-dialog-resize"), Sense::DRAG);
    if grip.hovered() || grip.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
    }
    // Two short diagonal lines, as a window's size grip.
    let inset = theme.space(Space::S2).max(1.0);
    let tip = rect.max - egui::Vec2::splat(inset + theme.corner(Radius::Xl).se as f32 / 3.0);
    let stroke = Stroke::new(theme.border_width.max(1.0), theme.text_muted());
    for reach in [side / 2.0, side / 4.0] {
        ui.painter()
            .line_segment([tip - vec2(reach, 0.0), tip - vec2(0.0, reach)], stroke);
    }
    if grip.dragged() {
        grip.drag_delta()
    } else {
        egui::Vec2::ZERO
    }
}

/// What is known of a dialog's own window while it is open.
#[derive(Clone, Copy, PartialEq)]
struct Placed {
    /// Where it is, on the screen.
    at: Pos2,
    /// How tall its body turned out.
    body_height: f32,
    /// The size last asked of the window.
    asked: egui::Vec2,
    /// The frame that size was asked in.
    asked_at: u32,
    /// Someone resized it: its size is theirs from then on.
    user_sized: bool,
    /// How many frames it has been shown.
    frames: u32,
    /// It was put around the parent's middle at its real size (or never
    /// needs to be).
    centered: bool,
    /// The pass of egui it was last shown in.
    pass: u64,
}

/// Where a dialog of `size` last put at `at` opens now: kept to the
/// screens around the window that shows it (`parent`), each `monitor`
/// big as far as Sue can tell, with at least a grip of its title bar on
/// one.
fn on_screen(at: Pos2, size: egui::Vec2, parent: Rect, monitor: Option<egui::Vec2>) -> Pos2 {
    let Some(monitor) = monitor else {
        return at;
    };
    let reach = parent.expand2(monitor);
    let grip = size.x.min(size.y).min(reach.width() / 4.0);
    pos2(
        at.x.min(reach.right() - grip)
            .max(reach.left() - size.x + grip),
        at.y.min(reach.bottom() - grip).max(reach.top()),
    )
}

/// The touch density on a touch layout, else `other`.
fn touch_or(ctx: &Context, other: Density) -> Density {
    if crate::widgets::is_touch(ctx) {
        Density::Touch
    } else {
        other
    }
}

/// `text` on one line of `role`, cut short with an ellipsis to fit
/// `room`.
fn one_line(
    ui: &Ui,
    text: &str,
    role: TextRole,
    color: Color32,
    room: f32,
    theme: &Theme,
) -> std::sync::Arc<egui::Galley> {
    let mut job =
        egui::text::LayoutJob::simple_singleline(text.to_owned(), theme.text_font(role), color);
    job.wrap.max_width = room.max(0.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    ui.painter().layout_job(job)
}

/// What [`entered`] remembers of something on screen.
#[derive(Clone, Copy)]
struct Shown {
    /// The frame it was last drawn in.
    frame: u64,
    /// When it appeared.
    since: f64,
}

/// Follows something that is drawn every frame while it is open. Returns
/// whether it appeared in this frame, and how far it has come in at
/// `pace`: 0 on the frame it appears, 1 once it is in place (at once
/// when transitions are instant). Asks for frames while it comes in.
fn entered(ctx: &Context, id: Id, pace: Pace) -> (bool, f32) {
    let id = id.with("sue-entered");
    let frame = ctx.cumulative_frame_nr();
    let now = ctx.input(|input| input.time);
    let known: Option<Shown> = ctx.data(|data| data.get_temp(id));
    let appeared = known.is_none_or(|known| frame > known.frame + 1);
    let since = match known {
        Some(known) if !appeared => known.since,
        _ => now,
    };
    ctx.data_mut(|data| data.insert_temp(id, Shown { frame, since }));
    let seconds = Motion::of(ctx).seconds(pace);
    let along = if seconds <= 0.0 {
        1.0
    } else {
        ((now - since) as f32 / seconds).clamp(0.0, 1.0)
    };
    if along < 1.0 {
        ctx.request_repaint();
    }
    (appeared, motion::ease(along))
}

/// A footer button at `rect`: the accepting one filled with the text
/// color, the others quiet with an outline.
fn action_button(
    ui: &Ui,
    id: Id,
    rect: Rect,
    label: &str,
    kind: Kind,
    enabled: bool,
    theme: &Theme,
) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, id, sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    let radius = theme.radius(Radius::Md);
    let surface = theme.surface(1);
    let lit = motion::hover_t(
        ui.ctx(),
        id.with("sue-hover"),
        enabled && response.hovered(),
    );
    let down = enabled && response.is_pointer_button_down_on();
    let (fill, edge, text) = match kind {
        _ if !enabled => (
            theme.surface(2),
            Stroke::NONE,
            theme.text_disabled(theme.surface(2)),
        ),
        Kind::Primary | Kind::Danger => {
            // The text color (or the danger color) as the fill, and as
            // the text whichever of the page and text colors reads best
            // on it: the strongest thing in a monochrome dialog. Hover
            // and press take it a step toward the panel.
            let base = if kind == Kind::Danger {
                theme.danger()
            } else {
                theme.text
            };
            let step = if down { 0.28 } else { 0.14 * lit };
            let fill = base.lerp_to_gamma(surface, step);
            let text = if contrast(theme.void, base) >= contrast(theme.text, base) {
                theme.void
            } else {
                theme.text
            };
            (fill, Stroke::NONE, text)
        }
        Kind::Secondary => {
            let fill = if down {
                theme.fill_pressed()
            } else {
                theme.surface(2).lerp_to_gamma(theme.fill_hover(), lit)
            };
            (
                fill,
                Stroke::new(theme.border_width, theme.border_strong_on(surface)),
                theme.text,
            )
        }
    };
    let painter = ui.painter();
    painter.rect(rect, radius, fill, edge, StrokeKind::Inside);
    let galley = one_line(
        ui,
        label,
        TextRole::Body,
        text,
        rect.width() - theme.space(Space::S4) * 2.0,
        theme,
    );
    painter.galley(rect.center() - galley.size() / 2.0, galley, text);
    focus_ring(ui, &response, radius, theme);
    response
}

/// Asks one question: `dialog` (its title and buttons; OK and Cancel
/// when it names none) around the glyph of `tone` and `message`. Returns
/// the answer in the frame it is given.
pub fn confirm(ctx: &Context, dialog: Dialog<'_>, tone: Tone, message: &str) -> Option<Answer> {
    let theme = dialog.theme;
    let dialog = if dialog.has_footer() {
        dialog
    } else {
        dialog.ok_cancel()
    };
    dialog
        .show(ctx, |ui| {
            ui.horizontal_top(|ui| {
                let side = theme.space(Space::S8);
                let (mark, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
                tone.paint(ui.painter(), mark, theme);
                ui.add_space(theme.space(Space::S4));
                ui.vertical(|ui| {
                    // The first line sits level with the middle of the
                    // glyph.
                    let line = theme.text_size(TextRole::Body);
                    ui.add_space(((side - line) / 2.0 - 2.0).max(0.0));
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(message)
                                .font(theme.text_font(TextRole::Body))
                                .color(theme.text),
                        )
                        .wrap(),
                    );
                });
            });
        })
        .answer
}

#[path = "remember_dialog_places.rs"]
pub mod places;

#[cfg(test)]
#[path = "test_dialogs.rs"]
pub(super) mod tests;

// The rest of this module, one job to a file.
#[path = "draw_dialog_windows.rs"]
mod draw_dialog_windows;
#[path = "show_sheets_and_forms.rs"]
mod show_sheets_and_forms;
pub use show_sheets_and_forms::*;
