//! The Hub's places as full pages stacked top to bottom: Home, Files and
//! the places the applets add. One turn of the wheel (or the rail, the tab
//! bar, or Alt and the arrows) jumps a whole page at once, and
//! the wallpaper stays put behind them, dimming past Home. A list inside a
//! page scrolls first; a fresh turn at its end moves on.

use egui::{Align, Id, Key, Layout, Modifiers, Rect, Sense, Ui, UiBuilder, vec2};
use sue_platform::time::Instant;

use super::{HUB_HOME, HubAct, Place};
use crate::Theme;

use super::super::{Shell, ShellIo, split};

/// How far the wheel has to be turned, in points, to move a page.
const WHEEL_STEP: f32 = 8.0;

impl Shell {
    /// Where page `page` is in `pane` (0 is Home): the pane's size, one
    /// under another.
    pub(super) fn hub_tile(&self, pane: Rect, page: usize) -> Rect {
        let top = (page as f32 - self.hub_strip.position()) * pane.height();
        pane.translate(vec2(0.0, top))
    }

    /// Moves the strip to place `to` and asks for it as the Hub's place.
    fn hub_focus(&mut self, to: usize, places: &[Place], acts: &mut Vec<HubAct>) {
        if to > places.len() {
            return;
        }
        self.hub.strip_focus = to;
        self.hub_strip.snap_to(to as f32);
        // The empty page has no place of its own to ask for.
        if let Some(place) = places.get(to) {
            acts.push(HubAct::Place(place.id.clone()));
        }
        self.touch();
    }

    /// The places as pages in `pane`, `current` being the place the Hub
    /// shows. What a page on its way out would have reported (controls,
    /// cards, requests) is dropped, so only the place in focus can be used.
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
        acts: &mut Vec<HubAct>,
    ) {
        let ctx = ui.ctx().clone();
        // One past the places: a single empty page below the last.
        let last = places.len();
        // The strip follows the place chosen (the rail, a request, the
        // tab bar); the first frame starts on it.
        if self.hub.strip_ready {
            // (The empty page counts as being at the last place.)
            if self.hub.strip_focus.min(places.len().saturating_sub(1)) != current {
                self.hub.strip_focus = current;
                self.hub_strip.snap_to(current as f32);
                self.touch();
            }
        } else {
            self.hub_strip.snap_to(current as f32);
            self.hub.strip_focus = current;
            self.hub.strip_ready = true;
        }

        // Alt and the arrows move a page.
        let mut step: i32 = 0;
        if ui.is_enabled() {
            let (down, up) = ctx.input_mut(|input| {
                let down = input.consume_key(Modifiers::ALT, Key::ArrowDown)
                    | input.consume_key(Modifiers::ALT, Key::ArrowRight);
                let up = input.consume_key(Modifiers::ALT, Key::ArrowUp)
                    | input.consume_key(Modifiers::ALT, Key::ArrowLeft);
                (down, up)
            });
            step += i32::from(down) - i32::from(up);
        }
        // The wheel as it was before the pages had their turn at it.
        let wheel_before = ctx.input(|input| input.smooth_scroll_delta.y);
        let mut focus = self.hub.strip_focus.min(last);
        if step != 0 {
            let to = (focus as i32 + step).clamp(0, last as i32) as usize;
            if to != focus {
                self.hub_focus(to, places, acts);
                focus = to;
            }
        }

        // The wallpaper stays; it darkens on the way down from Home.
        let dim = self.hub_strip.position().clamp(0.0, 1.0);
        ui.painter()
            .with_clip_rect(pane)
            .rect_filled(pane, 0.0, theme.surface(0).gamma_multiply(0.75 * dim));
        for (index, place) in places.iter().enumerate() {
            let body = self.hub_tile(pane, index);
            if !body.intersect(pane).is_positive() {
                continue;
            }
            let in_focus = index == focus;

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
                // Not usable until it has arrived: what it reported is
                // dropped, and it takes no clicks.
                self.hub.walk.truncate(walk);
                self.hub.buttons.truncate(buttons);
                self.hub_rows.truncate(rows);
                self.hub_boxes.truncate(boxes);
                acts.truncate(asked);
                ui.interact(
                    body.intersect(pane),
                    Id::unique(("sue-hub-cover", place.id.as_str())),
                    Sense::click(),
                );
            }
        }
        // What the page in focus left of the wheel moves to the next one.
        if ui.is_enabled() && ui.rect_contains_pointer(pane) {
            let turned = ctx.input_mut(|input| std::mem::take(&mut input.smooth_scroll_delta.y));
            if wheel_before == 0.0 {
                // A wheel that rests lets the next turn count again.
                self.hub.wheel = 0.0;
                self.hub.wheel_spent = false;
            } else if turned == 0.0 {
                // A list in the page used this turn: it stays the list's.
                self.hub.wheel = 0.0;
                self.hub.wheel_spent = true;
            } else if !self.hub.wheel_spent {
                self.hub.wheel += turned;
                if self.hub.wheel.abs() > WHEEL_STEP {
                    let next = if self.hub.wheel < 0.0 {
                        (focus + 1).min(last)
                    } else {
                        focus.saturating_sub(1)
                    };
                    if next != focus {
                        self.hub_focus(next, places, acts);
                    }
                    self.hub.wheel = 0.0;
                    // The wheel's smoothing goes on for a few frames:
                    // one turn is one page.
                    self.hub.wheel_spent = true;
                }
            }
        }

        // Floating dots, one a page, gone while a stroke is being made.
        let drawing = ctx.input(|input| input.pointer.primary_down())
            && io.applets.iter().any(|(_, applet)| applet.is_drawing());
        if ui.is_enabled() && !drawing {
            self.page_dots(&ctx, pane, places, theme, acts);
        }
    }

    /// Numbered dots down the right of `pane`: Home's screens, then the
    /// other places. The empty page has none. A click goes there.
    fn page_dots(
        &mut self,
        ctx: &egui::Context,
        pane: Rect,
        places: &[Place],
        theme: &Theme,
        acts: &mut Vec<HubAct>,
    ) {
        const SIDE: f32 = 24.0;
        let stops = self.hub.home_stops.max(1);
        let count = stops + places.len().saturating_sub(1);
        let screen = pane.height().max(1.0);
        let shown = match self.hub.strip_focus {
            0 => (self.hub.board_scroll / screen).round() as usize,
            place if place < places.len() => stops + place - 1,
            _ => count,
        };
        let top = pane.center().y - count as f32 * SIDE / 2.0;
        egui::Area::new(Id::unique("sue-hub-dots"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(pane.right() - SIDE - 8.0, top))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for page in 0..count {
                    let (rect, response) =
                        ui.allocate_exact_size(vec2(SIDE, SIDE), Sense::click());
                    let (fill, ink) = if page == shown {
                        (theme.text, theme.surface(0))
                    } else {
                        (theme.panel, theme.text)
                    };
                    ui.painter().circle_filled(rect.center(), SIDE / 2.0 - 2.0, fill);
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        page + 1,
                        theme.text_font(crate::ui::TextRole::Caption),
                        ink,
                    );
                    if response.clicked() {
                        if page < stops {
                            self.hub.board_scroll = page as f32 * screen;
                            self.hub_focus(0, places, acts);
                        } else {
                            self.hub_focus(page - stops + 1, places, acts);
                        }
                    }
                }
            });

    }
}
