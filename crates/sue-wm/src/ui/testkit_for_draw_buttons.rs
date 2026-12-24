use egui::accesskit::{Node, Role as NodeRole, Toggled};
use egui::{
    Context, Event, FullOutput, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Ui, pos2,
    vec2,
};
use sue_rice::RiceSchema;

use crate::Theme;
use crate::ui::{Density, Motion};

/// What assistive technology is told about one control: its role, its
/// name, whether it is on and whether it is disabled.
pub type Told = (NodeRole, String, Option<Toggled>, bool);

/// Sue's theme with the shipped defaults (Void).
pub fn default_theme() -> Theme {
    let mut rice = RiceSchema::new();
    crate::register_rice(&mut rice).unwrap();
    Theme::from_rice(&rice)
}

/// A key going down.
pub fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

/// A context that runs frames of controls, a sixtieth of a second
/// apart, with assistive technology listening.
pub struct Bench {
    pub ctx: Context,
    pub theme: Theme,
    time: f64,
}

impl Bench {
    /// A bench in Sue's default theme. With `instant`, every
    /// transition lands at once, so one frame shows a state whole.
    pub fn new(instant: bool) -> Self {
        let ctx = Context::default();
        let theme = default_theme();
        theme.apply(&ctx, None, None);
        Motion {
            instant,
            ..Motion::default()
        }
        .store(&ctx);
        ctx.enable_accesskit();
        Self {
            ctx,
            theme,
            time: 0.0,
        }
    }

    /// One frame after `events`, with `add` showing controls in a
    /// `Ui` of `density`. Returns what `add` returned and the frame.
    pub fn frame<R>(
        &mut self,
        density: Density,
        events: Vec<Event>,
        add: impl FnOnce(&mut Ui, &Theme) -> R,
    ) -> (R, FullOutput) {
        self.time += 1.0 / 60.0;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
            time: Some(self.time),
            predicted_dt: 1.0 / 60.0,
            events,
            ..Default::default()
        };
        let theme = self.theme.clone();
        let mut add = Some(add);
        let mut result = None;
        let mut output = self.ctx.run_ui(input, |ui| {
            if let Some(add) = add.take() {
                result = Some(density.scope(ui, |ui| add(ui, &theme)));
            }
        });
        output.textures_delta.clear();
        (result.expect("the frame ran"), output)
    }

    /// The pointer moved to `at`, pressed and let go over two frames,
    /// with `add` showing the same controls in both. Returns what the
    /// second frame's `add` returned.
    pub fn click<R>(
        &mut self,
        at: Pos2,
        density: Density,
        mut add: impl FnMut(&mut Ui, &Theme) -> R,
    ) -> R {
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let _ = self.frame(
            density,
            vec![Event::PointerMoved(at), button(true)],
            &mut add,
        );
        self.frame(density, vec![button(false)], &mut add).0
    }

    /// The pointer moved far away from every control.
    pub fn away(&mut self) {
        let _ = self.frame(
            Density::Regular,
            vec![Event::PointerMoved(pos2(790.0, 590.0))],
            |_, _| (),
        );
    }
}

/// The controls a frame told assistive technology about, with a name.
pub fn nodes(output: &FullOutput) -> Vec<Told> {
    output
        .platform_output
        .accesskit_update
        .iter()
        .flat_map(|update| update.nodes.iter())
        .filter_map(|(_, node): &(_, Node)| {
            node.label().map(|label| {
                (
                    node.role(),
                    label.to_owned(),
                    node.toggled(),
                    node.is_disabled(),
                )
            })
        })
        .collect()
}

/// What was told about the control named `label`.
pub fn node(output: &FullOutput, label: &str) -> Told {
    nodes(output)
        .into_iter()
        .find(|node| node.1 == label)
        .unwrap_or_else(|| panic!("nothing is named {label:?}"))
}

/// The color `fill` makes over `surface`.
pub fn over(surface: egui::Color32, fill: egui::Color32) -> egui::Color32 {
    surface.blend(fill)
}

/// Every rectangle a frame drew, with its fill and its outline.
pub fn rects(output: &FullOutput) -> Vec<(Rect, egui::Color32, egui::Stroke)> {
    fn walk(shape: &egui::Shape, out: &mut Vec<(Rect, egui::Color32, egui::Stroke)>) {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
            egui::Shape::Rect(rect) => out.push((rect.rect, rect.fill, rect.stroke)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

/// Whether a frame asks for another one soon: something is moving.
pub fn moving(output: &FullOutput) -> bool {
    output
        .viewport_output
        .values()
        .any(|viewport| viewport.repaint_delay < std::time::Duration::from_secs(1))
}
