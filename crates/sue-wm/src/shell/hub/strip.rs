//! The Hub's places as tiles of a strip, as in a scrolling window manager:
//! Home, Files and the places the applets add lie side by side, the one in
//! focus in the middle of the page, the ones before and after it peeking in
//! at its sides. The strip springs from one to the next (the rail or the tab
//! bar, Alt and the left and right arrows, the sideways wheel or Shift and
//! the wheel, or a click on a tile out of focus or on a tile's title strip).
//!
//! It is the strip of [`crate::shell`]'s views turned on its side: the same
//! padding, gap, frame, dimming of what is out of focus and spring, only
//! the Hub's own, and along the page instead of down it. Nothing of the
//! Hub's keyboard or the tests changes: what a tile out of focus draws is
//! dropped before it is reported, so the arrow keys walk the controls of the
//! place in focus alone.

use egui::{Align, Id, Key, Layout, Modifiers, Rect, Sense, Ui, UiBuilder, pos2, vec2};
use sue_platform::time::Instant;

use super::{HUB_HOME, HubAct, Place};
use crate::Theme;
use crate::ui::{Density, Radius, Space, TextRole};

use super::super::{Shell, ShellIo, split};

/// How far the sideways wheel has to be turned, in points, to move the
/// strip a place.
const WHEEL_STEP: f32 = 48.0;

impl Shell {
    /// Where tile `tile` of the Hub's strip is in `pane` (0 is Home): the
    /// pane's size less the padding all around, one beside another with a
    /// gap between, the strip's spring moving them all. A narrow pane has
    /// no padding.
    pub(super) fn hub_tile(&self, pane: Rect, theme: &Theme, narrow: bool, tile: usize) -> Rect {
        let pad = if narrow { 0.0 } else { theme.space(Space::S4) };
        let gap = theme.space(if narrow { Space::S3 } else { Space::S5 });
        let size = vec2(
            (pane.width() - 2.0 * pad).max(1.0),
            (pane.height() - 2.0 * pad).max(1.0),
        );
        let left = pane.left() + pad + (tile as f32 - self.hub_strip.position()) * (size.x + gap);
        Rect::from_min_size(pos2(left, pane.top() + pad), size)
    }

    /// Moves the strip to place `to` and asks for it as the Hub's place.
    fn hub_focus(&mut self, to: usize, places: &[Place], acts: &mut Vec<HubAct>) {
        let Some(place) = places.get(to) else {
            return;
        };
        self.hub.strip_focus = to;
        self.hub_strip.set_target(to as f32);
        acts.push(HubAct::Place(place.id.clone()));
        self.touch();
    }

    /// The places as tiles of the strip in `pane`, `current` being the
    /// place the Hub shows. A tile out of focus is dimmed and a click on it
    /// takes the focus; what it would have reported (controls, cards,
    /// requests) is dropped, so only the place in focus can be used.
    #[allow(clippy::too_many_arguments, reason = "one frame of the Hub's strip")]
    pub(super) fn hub_strip_ui(
        &mut self,
        ui: &mut Ui,
        pane: Rect,
        places: &[Place],
        current: usize,
        io: &mut ShellIo<'_>,
        theme: &Theme,
        now: Instant,
        dt: f32,
        narrow: bool,
        touch: bool,
        density: Density,
        acts: &mut Vec<HubAct>,
    ) {
        let ctx = ui.ctx().clone();
        let last = places.len().saturating_sub(1);
        // The strip follows the place chosen (the rail, a request, the
        // tab bar); the first frame starts on it.
        if self.hub.strip_ready {
            if self.hub.strip_focus != current {
                self.hub.strip_focus = current;
                self.hub_strip.set_target(current as f32);
                self.touch();
            }
        } else {
            self.hub_strip.snap_to(current as f32);
            self.hub.strip_focus = current;
            self.hub.strip_ready = true;
        }

        // Alt and the arrows, and the sideways wheel, move a place.
        let mut step: i32 = 0;
        if ui.is_enabled() {
            let (right, left) = ctx.input_mut(|input| {
                (
                    input.consume_key(Modifiers::ALT, Key::ArrowRight),
                    input.consume_key(Modifiers::ALT, Key::ArrowLeft),
                )
            });
            step += i32::from(right) - i32::from(left);
            if ctx.pointer_hover_pos().is_some_and(|at| pane.contains(at)) {
                let sideways =
                    ctx.input_mut(|input| std::mem::take(&mut input.smooth_scroll_delta.x));
                if sideways == 0.0 {
                    // A wheel that rests lets the next turn count again.
                    self.hub.wheel = 0.0;
                    self.hub.wheel_spent = false;
                } else if !self.hub.wheel_spent {
                    self.hub.wheel += sideways;
                    if self.hub.wheel.abs() > WHEEL_STEP {
                        step += if self.hub.wheel < 0.0 { 1 } else { -1 };
                        self.hub.wheel = 0.0;
                        // The wheel's smoothing goes on for a few frames:
                        // one turn is one place.
                        self.hub.wheel_spent = true;
                    }
                }
            }
        }
        let mut focus = self.hub.strip_focus.min(last);
        if step != 0 {
            let to = (focus as i32 + step).clamp(0, last as i32) as usize;
            if to != focus {
                self.hub_focus(to, places, acts);
                focus = to;
            }
        }

        let strip_height = density.tab_strip();
        let radius = theme.radius(Radius::Md);
        let caption = if touch {
            TextRole::Body
        } else {
            TextRole::Caption
        };
        let mut focus_on = None;
        for (index, place) in places.iter().enumerate() {
            let frame = self.hub_tile(pane, theme, narrow, index);
            if !frame.intersects(pane) {
                continue;
            }
            let in_focus = index == focus;
            let painter = ui.painter().with_clip_rect(pane);
            // Flat tiles: a fill, a title strip and an outline, no shadow.
            painter.rect_filled(frame, radius, theme.surface(0));
            let header = Rect::from_min_size(frame.min, vec2(frame.width(), strip_height));
            painter.rect_filled(header, egui::CornerRadius::ZERO, theme.panel);
            painter.hline(header.x_range(), header.bottom(), theme.hairline());
            let edge = if in_focus {
                theme.selected_stroke()
            } else {
                theme.hairline()
            };
            painter.rect_stroke(frame, radius, edge, egui::StrokeKind::Outside);
            let inset = theme.space(Space::S4);
            let galley = painter.layout(
                place.label.clone(),
                theme.text_font(caption),
                if in_focus {
                    theme.text
                } else {
                    theme.text_muted()
                },
                (header.width() - 2.0 * inset).max(0.0),
            );
            painter.with_clip_rect(header.intersect(pane)).galley(
                pos2(
                    header.left() + inset,
                    header.center().y - galley.size().y / 2.0,
                ),
                galley,
                theme.text_muted(),
            );
            let mut take_focus = ui
                .interact(
                    header.intersect(pane),
                    Id::unique(("sue-hub-grip", place.id.as_str())),
                    Sense::click(),
                )
                .clicked();

            // The place, in the room under its title strip.
            let body = Rect::from_min_max(pos2(frame.left(), header.bottom()), frame.max);
            let (walk, buttons, rows, boxes, asked) = (
                self.hub.walk.len(),
                self.hub.buttons.len(),
                self.hub_rows.len(),
                self.hub_boxes.len(),
                acts.len(),
            );
            let mut body_ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(body)
                    .id_salt(("sue-hub-place", place.id.as_str()))
                    .layout(Layout::top_down(Align::Min)),
            );
            body_ui.set_clip_rect(body.intersect(pane));
            let view = self.view(now, dt);
            if place.id == HUB_HOME {
                self.home_ui(
                    &mut body_ui,
                    body,
                    io,
                    theme,
                    view,
                    narrow,
                    narrow || touch,
                    acts,
                );
            } else if let Some(id) = place.applet.clone() {
                let _language = sue_lang::scope(&crate::applet_language(&io.world.rice, &id));
                let (applets, mut cx) = split(io, theme, view);
                if let Some(applet) = applets.get_mut(&id) {
                    applet.hub_ui(&place.id, &mut body_ui, &mut cx);
                }
            }
            if !in_focus {
                // Not usable until it has the focus: what it reported is
                // dropped, and a click on it takes the focus.
                self.hub.walk.truncate(walk);
                self.hub.buttons.truncate(buttons);
                self.hub_rows.truncate(rows);
                self.hub_boxes.truncate(boxes);
                acts.truncate(asked);
                let shown = frame.intersect(pane);
                ui.painter()
                    .with_clip_rect(pane)
                    .rect_filled(shown, radius, egui::Color32::from_black_alpha(96));
                take_focus |= ui
                    .interact(
                        body.intersect(pane),
                        Id::unique(("sue-hub-cover", place.id.as_str())),
                        Sense::click(),
                    )
                    .clicked();
            }
            if take_focus && !in_focus {
                focus_on = Some(index);
            }
        }
        if let Some(index) = focus_on {
            self.hub_focus(index, places, acts);
        }
    }
}
