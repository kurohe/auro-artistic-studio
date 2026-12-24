use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Ui, pos2, vec2};
use sue_rice::RiceSchema;

use crate::Theme;

/// A context, its clock and the theme the components are drawn in.
pub struct Run {
    pub ctx: Context,
    pub theme: Theme,
    time: f64,
}

impl Run {
    /// A context of 800 by 600 points with the shipped motion.
    pub fn new() -> Self {
        let theme = Theme::from_rice(&RiceSchema::default());
        let ctx = Context::default();
        theme.motion.store(&ctx);
        Self {
            ctx,
            theme,
            time: 0.0,
        }
    }

    /// One frame, a tenth of a second after the last, with `events`.
    /// Returns what `draw` returned, the last time it ran, and
    /// whether the frame asked for another at once.
    pub fn frame<R>(
        &mut self,
        events: Vec<Event>,
        mut draw: impl FnMut(&mut Ui, &Theme) -> R,
    ) -> (R, bool) {
        self.time += 0.1;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
            time: Some(self.time),
            predicted_dt: 0.1,
            events,
            ..Default::default()
        };
        let mut result = None;
        let theme = self.theme.clone();
        let mut output = self.ctx.run_ui(input, |ui| result = Some(draw(ui, &theme)));
        output.textures_delta.clear();
        let again = output
            .viewport_output
            .values()
            .any(|viewport| viewport.repaint_delay.is_zero());
        (result.expect("the frame ran"), again)
    }

    /// Frames with nothing happening, until nothing moves (at most
    /// twenty); returns what the last one drew.
    pub fn settle<R>(&mut self, mut draw: impl FnMut(&mut Ui, &Theme) -> R) -> R {
        let mut last = None;
        for _ in 0..20 {
            let (result, again) = self.frame(Vec::new(), &mut draw);
            last = Some(result);
            if !again {
                break;
            }
        }
        last.expect("a frame ran")
    }

    /// The three frames of a click of `button` at `at`: the pointer
    /// comes, goes down, comes up. Returns what each drew.
    pub fn click_with<R>(
        &mut self,
        at: Pos2,
        button: PointerButton,
        mut draw: impl FnMut(&mut Ui, &Theme) -> R,
    ) -> Vec<R> {
        let press = |pressed| Event::PointerButton {
            pos: at,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        };
        [
            vec![Event::PointerMoved(at)],
            vec![press(true)],
            vec![press(false)],
        ]
        .into_iter()
        .map(|events| self.frame(events, &mut draw).0)
        .collect()
    }

    /// A click of the primary button at `at`.
    pub fn click<R>(&mut self, at: Pos2, draw: impl FnMut(&mut Ui, &Theme) -> R) -> Vec<R> {
        self.click_with(at, PointerButton::Primary, draw)
    }

    /// A drag of the primary button from `from` to `to` in `steps`
    /// moves, without letting go. Returns what each frame drew.
    pub fn drag<R>(
        &mut self,
        from: Pos2,
        to: Pos2,
        steps: usize,
        mut draw: impl FnMut(&mut Ui, &Theme) -> R,
    ) -> Vec<R> {
        let mut seen = vec![self.frame(vec![Event::PointerMoved(from)], &mut draw).0];
        seen.push(
            self.frame(
                vec![Event::PointerButton {
                    pos: from,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                }],
                &mut draw,
            )
            .0,
        );
        for step in 1..=steps {
            let at = from + (to - from) * (step as f32 / steps as f32);
            seen.push(self.frame(vec![Event::PointerMoved(at)], &mut draw).0);
        }
        seen
    }

    /// Lets go of the primary button at `at`.
    pub fn release<R>(&mut self, at: Pos2, draw: impl FnMut(&mut Ui, &Theme) -> R) -> R {
        let event = Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![event], draw).0
    }

    /// A frame with `key` pressed (with `modifiers`).
    pub fn key<R>(
        &mut self,
        key: egui::Key,
        modifiers: Modifiers,
        draw: impl FnMut(&mut Ui, &Theme) -> R,
    ) -> R {
        let events = vec![
            Event::ModifiersChanged(modifiers),
            Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            },
        ];
        self.frame(events, draw).0
    }

    /// Gives keyboard focus to `id`.
    pub fn focus(&self, id: egui::Id) {
        self.ctx.memory_mut(|memory| memory.request_focus(id));
    }

    /// The widget that holds keyboard focus.
    pub fn focused(&self) -> Option<egui::Id> {
        self.ctx.memory(egui::Memory::focused)
    }
}

/// The point `x` and `y` of the way across `rect`.
pub fn at(rect: Rect, x: f32, y: f32) -> Pos2 {
    pos2(
        rect.left() + rect.width() * x,
        rect.top() + rect.height() * y,
    )
}
