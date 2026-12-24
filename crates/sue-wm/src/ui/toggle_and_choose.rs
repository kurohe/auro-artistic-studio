//! Choices: the controls that hold a setting.
//!
//! - [`checkbox`]: one thing that is on or off, or partly on
//!   ([`Check::Mixed`]) when it stands for a set of which some are.
//! - [`radio`]: one of a few answers of which exactly one holds. A group
//!   of them is walked with the arrow keys through [`rove`].
//! - [`switch`]: something that takes effect at once when flipped.
//! - [`segmented`]: a few answers side by side, of which one holds, in
//!   one frame.
//! - [`chip`]: a small label that filters or tags, lit while on, with a
//!   cross to take it away where that makes sense.
//!
//! Like the buttons of [`super::button`](mod@super::button), each
//! reads its sizes from the [`Density`] of its `Ui`, its colors from the
//! [`Theme`], draws the focus ring, tells assistive technology what it is
//! and whether it is on, moves through [`motion`] and is named by a salt
//! of its caller.
//!
//! None of them changes anything: a click is an answer in the
//! [`Response`], and the caller sets the value. The control then follows
//! the value it is shown with, wherever that changed.
//!
//! On is told by shape as much as by shade, because the shipped themes
//! are monochrome: a box is solid and holds a mark, a switch is solid
//! with its knob at the far end, a chip and a segment carry the outline
//! of what is chosen.
//!
//! [`sheet`] draws all of them, in every state, for review.

use crate::ui::DotPaint;
use egui::{
    AsIdSalt, Color32, CornerRadius, EventFilter, IdSalt, Key, Modifiers, Painter, Pos2, Rect,
    Response, Role, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};

use super::button::{
    Sheet, Table, Visual, chosen_fill, control_id, density_columns, disabled_ink, edge, ink_on,
    interact, line, mix, paint_inner_ring, paint_line, place,
};
use super::{Density, Radius, Roving, Space, TextRole, focus, motion, nested_radius};
use crate::Theme;
use crate::icons::{self, Icon};

/// The width of the outline of an empty box, ring or track.
const OUTLINE: f32 = 1.5;

/// How far a solid mark moves toward its ink under the pointer, and
/// while pressed.
const SOLID_HOVER: f32 = 0.13;
const SOLID_PRESS: f32 = 0.26;

/// The state of a [`checkbox`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Check {
    /// Not chosen.
    #[default]
    Off,
    /// Chosen.
    On,
    /// It stands for a set of which some are chosen and some are not.
    Mixed,
}

impl From<bool> for Check {
    fn from(on: bool) -> Self {
        if on { Self::On } else { Self::Off }
    }
}

/// The colors a box, a ring or a track is drawn in.
struct MarkColors {
    /// The outline while empty.
    edge: Color32,
    /// The fill while empty.
    under: Color32,
    /// The fill while on.
    solid: Color32,
    /// What is drawn on the solid fill.
    inverse: Color32,
}

fn mark_colors(theme: &Theme, visual: Visual) -> MarkColors {
    if !visual.enabled {
        let ink = disabled_ink(theme);
        return MarkColors {
            edge: ink,
            under: Color32::TRANSPARENT,
            solid: ink,
            inverse: theme.surface(1),
        };
    }
    let solid = theme.text;
    let inverse = ink_on(solid, theme);
    MarkColors {
        edge: mix(theme.border_strong(), theme.text, visual.hover),
        under: if visual.pressed {
            theme.fill_pressed()
        } else {
            theme.fill_hover().gamma_multiply(visual.hover)
        },
        solid: mix(
            solid,
            inverse,
            if visual.pressed {
                SOLID_PRESS
            } else {
                SOLID_HOVER * visual.hover
            },
        ),
        inverse,
    }
}

/// The first `share` of the way along `points`.
fn trimmed(points: &[Pos2], share: f32) -> Vec<Pos2> {
    let whole: f32 = points
        .windows(2)
        .map(|pair| pair[0].distance(pair[1]))
        .sum();
    let mut left = whole * share.clamp(0.0, 1.0);
    let mut drawn = vec![points[0]];
    for pair in points.windows(2) {
        let length = pair[0].distance(pair[1]);
        if length <= left {
            drawn.push(pair[1]);
            left -= length;
        } else {
            if length > 0.0 {
                drawn.push(pair[0] + (pair[1] - pair[0]) * (left / length));
            }
            break;
        }
    }
    drawn
}

/// Paints the box of a checkbox in `mark`. `on` runs from 0 (empty) to 1
/// (solid, with its mark drawn).
fn paint_box(painter: &Painter, mark: Rect, state: Check, theme: &Theme, visual: Visual, on: f32) {
    let side = mark.width();
    let radius = theme.radius(Radius::Sm).min(side * 0.3);
    let colors = mark_colors(theme, visual);
    if on < 1.0 {
        painter.rect(
            mark,
            radius,
            colors.under,
            Stroke::new(OUTLINE, colors.edge),
            StrokeKind::Inside,
        );
    }
    if on > 0.0 {
        painter.rect_filled(mark, radius, colors.solid.gamma_multiply(on));
        let at = |x: f32, y: f32| mark.min + vec2(x, y) * side;
        let stroke = Stroke::new((side * 0.11).max(OUTLINE), colors.inverse);
        let stroke_points = match state {
            Check::Mixed => vec![at(0.27, 0.5), at(0.73, 0.5)],
            _ => vec![at(0.24, 0.53), at(0.43, 0.71), at(0.77, 0.31)],
        };
        let drawn = trimmed(&stroke_points, on);
        if drawn.len() > 1 {
            painter.line(drawn, stroke);
        }
    }
    focus::paint_focus_ring(painter, mark, radius, visual.focus, theme);
}

/// Paints the ring of a radio button in `mark`.
fn paint_ring(painter: &Painter, mark: Rect, theme: &Theme, visual: Visual, on: f32) {
    let radius = mark.width() / 2.0;
    let center = mark.center();
    let colors = mark_colors(theme, visual);
    if on < 1.0 {
        painter.dot_filled(center, radius - OUTLINE / 2.0, colors.under);
        painter.dot_stroke(center, radius - OUTLINE / 2.0, Stroke::new(OUTLINE, colors.edge));
    }
    if on > 0.0 {
        painter.dot_filled(center, radius, colors.solid.gamma_multiply(on));
        painter.dot_filled(center, mark.width() * 0.2 * on, colors.inverse);
    }
    focus::paint_focus_ring(painter, mark, radius, visual.focus, theme);
}

/// Paints the track and the knob of a switch in `mark`.
fn paint_track(painter: &Painter, mark: Rect, theme: &Theme, visual: Visual, on: f32) {
    let radius = mark.height() / 2.0;
    let colors = mark_colors(theme, visual);
    if on < 1.0 {
        painter.rect(
            mark,
            radius,
            colors.under,
            Stroke::new(OUTLINE, colors.edge),
            StrokeKind::Inside,
        );
    }
    if on > 0.0 {
        painter.rect_filled(mark, radius, colors.solid.gamma_multiply(on));
    }
    let knob = radius - (mark.height() * 0.16).max(2.5);
    // Held down, the knob reaches for the other end.
    let reach = if visual.pressed && visual.enabled {
        knob * 0.6
    } else {
        0.0
    };
    let center = egui::lerp((mark.left() + radius)..=(mark.right() - radius), on);
    let (left, right) = if on < 0.5 {
        (center - knob, center + knob + reach)
    } else {
        (center - knob - reach, center + knob)
    };
    let resting = if visual.enabled {
        mix(theme.text_muted(), theme.text, visual.hover)
    } else {
        colors.edge
    };
    painter.rect_filled(
        Rect::from_min_max(
            pos2(left, mark.center().y - knob),
            pos2(right, mark.center().y + knob),
        ),
        knob,
        mix(resting, colors.inverse, on),
    );
    focus::paint_focus_ring(painter, mark, radius, visual.focus, theme);
}

/// The size of the box of a checkbox and of the ring of a radio button.
fn box_size(density: Density) -> Vec2 {
    Vec2::splat(density.icon())
}

/// The size of the track of a switch.
fn track_size(density: Density) -> Vec2 {
    let height: f32 = match density {
        Density::Compact => 16.0,
        Density::Regular => 20.0,
        Density::Touch => 28.0,
    };
    vec2((height * 1.8).round(), height)
}

/// Which mark a [`Marked`] control draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Box(Check),
    Ring(bool),
    Track(bool),
}

impl Mark {
    fn is_on(self) -> bool {
        !matches!(
            self,
            Self::Box(Check::Off) | Self::Ring(false) | Self::Track(false)
        )
    }

    fn size(self, density: Density) -> Vec2 {
        match self {
            Self::Box(_) | Self::Ring(_) => box_size(density),
            Self::Track(_) => track_size(density),
        }
    }

    fn info(self, enabled: bool, label: &str) -> WidgetInfo {
        match self {
            // A box that is neither on nor off says so by saying neither.
            Self::Box(Check::Mixed) => WidgetInfo::labeled(Role::CheckBox, enabled, label),
            Self::Box(state) => {
                WidgetInfo::selected(Role::CheckBox, enabled, state == Check::On, label)
            }
            Self::Ring(on) => WidgetInfo::selected(Role::RadioButton, enabled, on, label),
            Self::Track(on) => WidgetInfo::selected(Role::Switch, enabled, on, label),
        }
    }
}

/// A mark with its label after it: a checkbox, a radio button or a
/// switch. Made by [`checkbox`], [`radio`] and [`switch`].
#[derive(Clone, Debug)]
#[must_use = "a control is drawn by `show`"]
pub struct Marked<'a> {
    salt: IdSalt,
    label: &'a str,
    mark: Mark,
    enabled: bool,
    bare: bool,
}

/// A checkbox that says `label`. `state` is a `bool` or a [`Check`]. A
/// click asks to flip it; the caller does the flipping.
pub fn checkbox(salt: impl AsIdSalt, label: &str, state: impl Into<Check>) -> Marked<'_> {
    marked(salt, label, Mark::Box(state.into()))
}

/// A radio button that says `label`, chosen while `on`. A click asks to
/// choose it. The buttons of one question are a group: hand their
/// responses to [`rove`] so the arrow keys walk them.
pub fn radio(salt: impl AsIdSalt, label: &str, on: bool) -> Marked<'_> {
    marked(salt, label, Mark::Ring(on))
}

/// A switch that says `label`. A click asks to flip it; what it stands
/// for takes effect at once, with no button to confirm.
pub fn switch(salt: impl AsIdSalt, label: &str, on: bool) -> Marked<'_> {
    marked(salt, label, Mark::Track(on))
}

fn marked(salt: impl AsIdSalt, label: &str, mark: Mark) -> Marked<'_> {
    Marked {
        salt: IdSalt::new(salt),
        label,
        mark,
        enabled: true,
        bare: false,
    }
}

impl Marked<'_> {
    /// Whether it can be changed.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Draws the mark alone, where a row names it already. The label is
    /// still what assistive technology reads.
    pub fn bare(mut self) -> Self {
        self.bare = true;
        self
    }

    /// The size it takes.
    #[must_use]
    pub fn size(&self, painter: &Painter, theme: &Theme, density: Density) -> Vec2 {
        let mark = self.mark.size(density);
        if self.bare || self.label.is_empty() {
            return mark;
        }
        let text = line(
            painter,
            self.label,
            theme.text_font(TextRole::Body),
            f32::INFINITY,
        );
        vec2(
            (mark.x + theme.space(Space::S4) + text.size().x).ceil(),
            density.row().max(mark.y),
        )
    }

    /// Shows it in the layout of `ui`.
    pub fn show(self, ui: &mut Ui, theme: &Theme) -> Response {
        let rect = place(ui, self.size(ui.painter(), theme, Density::of(ui)));
        self.show_at(ui, rect, theme)
    }

    /// Shows it at `rect`, where the caller lays things out by hand.
    pub fn show_at(self, ui: &Ui, rect: Rect, theme: &Theme) -> Response {
        let enabled = self.enabled && ui.is_enabled();
        let response = interact(ui, rect, control_id(ui, self.salt), enabled);
        // A box fills at the fast pace; a knob travels at the base pace.
        let pace = match self.mark {
            Mark::Track(_) => motion::Pace::Base,
            _ => motion::Pace::Fast,
        };
        let on = motion::timed(
            ui.ctx(),
            response.id.with("sue-on"),
            self.mark.is_on(),
            pace,
        );
        if ui.is_rect_visible(rect) {
            let visual = Visual::of(ui, &response, enabled);
            self.paint(ui.painter(), rect, theme, Density::of(ui), visual, on);
        }
        let (mark, label) = (self.mark, self.label);
        response.widget_info(|| mark.info(enabled, label));
        response
    }

    fn paint(
        &self,
        painter: &Painter,
        rect: Rect,
        theme: &Theme,
        density: Density,
        visual: Visual,
        on: f32,
    ) {
        let size = self.mark.size(density);
        let mark = Rect::from_min_size(pos2(rect.left(), rect.center().y - size.y / 2.0), size);
        match self.mark {
            Mark::Box(state) => paint_box(painter, mark, state, theme, visual, on),
            Mark::Ring(_) => paint_ring(painter, mark, theme, visual, on),
            Mark::Track(_) => paint_track(painter, mark, theme, visual, on),
        }
        if self.bare || self.label.is_empty() {
            return;
        }
        let left = mark.right() + theme.space(Space::S4);
        let text = line(
            painter,
            self.label,
            theme.text_font(TextRole::Body),
            rect.right() - left,
        );
        let ink = if visual.enabled {
            theme.text
        } else {
            disabled_ink(theme)
        };
        paint_line(painter, left, rect.center().y, text, ink);
    }
}

/// Lets the arrow keys of `axis` walk a group of controls, as the
/// buttons of one radio question or the cells of a strip want: from the
/// member that holds focus, an arrow moves focus to the next or the
/// previous one that can be used, wrapping, and Home and End to the
/// first and the last. Call it after every member was shown, with their
/// responses in reading order.
///
/// Returns the member focus moved to. In a radio group that member is
/// also the new answer: choosing follows focus.
pub fn rove(ui: &Ui, members: &[Response], axis: Roving) -> Option<usize> {
    let index = members.iter().position(Response::has_focus)?;
    let (across, along) = (
        matches!(axis, Roving::Horizontal | Roving::Both),
        matches!(axis, Roving::Vertical | Roving::Both),
    );
    // The arrows are the group's: egui does not also move focus to
    // whatever lies in that direction.
    ui.memory_mut(|memory| {
        memory.set_focus_lock_filter(
            members[index].id,
            EventFilter {
                horizontal_arrows: across,
                vertical_arrows: along,
                ..Default::default()
            },
        );
    });
    let pressed = |key: Key| ui.input_mut(|input| input.consume_key(Modifiers::NONE, key));
    let count = members.len();
    // A member that cannot be used was shown sensing no clicks (see
    // `interact`), and takes no focus.
    let usable = |at: usize| members[at].enabled() && members[at].sense.is_focusable();
    let step = |from: usize, forward: bool| {
        (1..=count)
            .map(|by| {
                if forward {
                    (from + by) % count
                } else {
                    (from + count - by) % count
                }
            })
            .find(|at| usable(*at))
            .unwrap_or(from)
    };
    let mut target = index;
    if (across && pressed(Key::ArrowRight)) || (along && pressed(Key::ArrowDown)) {
        target = step(target, true);
    }
    if (across && pressed(Key::ArrowLeft)) || (along && pressed(Key::ArrowUp)) {
        target = step(target, false);
    }
    if pressed(Key::Home) {
        target = (0..count).find(|at| usable(*at)).unwrap_or(index);
    }
    if pressed(Key::End) {
        target = (0..count).rev().find(|at| usable(*at)).unwrap_or(index);
    }
    if target == index {
        return None;
    }
    members[target].request_focus();
    Some(target)
}

/// Draws the review sheet `page` of the choices over `rect`: what a
/// reviewer looks at to judge every one of them in every state. It is
/// drawn in `theme`, at the scale of the painter.
pub fn sheet(painter: &Painter, rect: Rect, theme: &Theme, page: Sheet) {
    match page {
        Sheet::States => states_sheet(painter, rect, theme),
        Sheet::Densities => {
            density_columns(painter, rect, theme, "Choices", |ui, _| {
                live_column(ui, theme);
            });
        }
    }
}

/// The names of the views a sample strip switches between.
const VIEWS: [&str; 3] = ["Pages", "Corkboard", "Outline"];

/// The icons of a sample strip of icons, and their names.
const MARKS: [Icon; 3] = [Icon::Star, Icon::Heart, Icon::Eye];
const MARK_NAMES: [&str; 3] = ["Favorites", "Liked", "Shown"];

/// What one row of the states sheet shows.
enum Sample {
    Marked(Marked<'static>),
    Chip(Chip<'static>),
    Views,
    Marks,
}

fn states_sheet(painter: &Painter, rect: Rect, theme: &Theme) {
    let density = Density::Regular;
    let rows: [(&str, Sample); 14] = [
        (
            "Checkbox, off",
            Sample::Marked(checkbox(0, "Show the grid", false)),
        ),
        (
            "Checkbox, on",
            Sample::Marked(checkbox(0, "Show the grid", true)),
        ),
        (
            "Checkbox, mixed",
            Sample::Marked(checkbox(0, "All layers", Check::Mixed)),
        ),
        ("Radio, off", Sample::Marked(radio(0, "Portrait", false))),
        ("Radio, on", Sample::Marked(radio(0, "Landscape", true))),
        ("Switch, off", Sample::Marked(switch(0, "Autosave", false))),
        ("Switch, on", Sample::Marked(switch(0, "Autosave", true))),
        (
            "Switch, bare",
            Sample::Marked(switch(0, "Autosave", true).bare()),
        ),
        ("Chip, off", Sample::Chip(chip(0, "Sketches", false))),
        ("Chip, on", Sample::Chip(chip(0, "Sketches", true))),
        (
            "Chip with icon",
            Sample::Chip(chip(0, "Pictures", true).icon(Icon::Picture)),
        ),
        (
            "Chip, removable",
            Sample::Chip(chip(0, "ink", false).removable("Remove the tag").squared()),
        ),
        ("Segmented", Sample::Views),
        ("Segmented, icons", Sample::Marks),
    ];
    let heads = Visual::STATES.map(|(name, _)| name);
    let table = Table::new(painter, rect, theme, "Choices", &heads, rows.len());
    for (row, (name, sample)) in rows.iter().enumerate() {
        table.name(painter, theme, row, name);
        for (column, (_, visual)) in Visual::STATES.into_iter().enumerate() {
            // The other cells of a strip, and a chip's cross, stay at
            // rest: the state of the column is that of one part.
            let rest = Visual {
                enabled: visual.enabled,
                ..Visual::REST
            };
            match sample {
                Sample::Marked(control) => {
                    let place = table.place(row, column, control.size(painter, theme, density));
                    let on = if control.mark.is_on() { 1.0 } else { 0.0 };
                    control.paint(painter, place, theme, density, visual, on);
                }
                Sample::Chip(chip) => {
                    let place = table.place(row, column, chip.size(painter, theme, density));
                    let cross = chip.remove.map(|_| rest);
                    chip.paint(painter, place, theme, density, visual, cross);
                }
                Sample::Views | Sample::Marks => {
                    let strip = if matches!(sample, Sample::Views) {
                        segmented(0, &VIEWS, Some(0))
                    } else {
                        segmented(0, &MARK_NAMES, Some(0))
                            .icons(&MARKS)
                            .icons_only()
                    };
                    let place = table.place(row, column, strip.size(painter, theme, density));
                    let cells = strip.cells(place, painter, theme, density);
                    strip.paint(
                        painter,
                        place,
                        theme,
                        density,
                        &[rest, visual, rest],
                        cells.first().copied(),
                    );
                }
            }
        }
    }
}

/// Every choice, live and at rest, at the density of `ui`.
fn live_column(ui: &mut Ui, theme: &Theme) {
    let _ = checkbox("grid", "Show the grid", true).show(ui, theme);
    let _ = checkbox("rulers", "Show the rulers", false).show(ui, theme);
    let _ = checkbox("layers", "All layers", Check::Mixed).show(ui, theme);
    let _ = checkbox("locked", "Locked by the file", true)
        .enabled(false)
        .show(ui, theme);
    let answers = [
        radio("portrait", "Portrait", false).show(ui, theme),
        radio("landscape", "Landscape", true).show(ui, theme),
    ];
    let _ = rove(ui, &answers, Roving::Vertical);
    let _ = switch("autosave", "Autosave", true).show(ui, theme);
    let _ = switch("sounds", "Sounds", false).show(ui, theme);
    let _ = switch("sync", "Sync", true).enabled(false).show(ui, theme);
    let _ = segmented("views", &VIEWS, Some(1)).show(ui, theme);
    let _ = segmented("marks", &MARK_NAMES, Some(0))
        .icons(&MARKS)
        .icons_only()
        .show(ui, theme);
    let _ = segmented("wide", &VIEWS, Some(2))
        .icons(&[Icon::Document, Icon::Picture, Icon::Folder])
        .full_width()
        .show(ui, theme);
    ui.horizontal_wrapped(|ui| {
        let _ = chip("sketches", "Sketches", true).show(ui, theme);
        let _ = chip("pictures", "Pictures", false)
            .icon(Icon::Picture)
            .show(ui, theme);
        let _ = chip("ink", "ink", false)
            .removable("Remove the tag")
            .squared()
            .show(ui, theme);
        let _ = chip("old", "Archived", false)
            .enabled(false)
            .show(ui, theme);
    });
}

#[cfg(test)]
#[path = "test_toggle_and_choose.rs"]
mod tests;

// The rest of this module, one job to a file.
#[path = "choose_segments.rs"]
mod choose_segments;
pub use choose_segments::*;
#[path = "show_chips.rs"]
mod show_chips;
pub use show_chips::*;
