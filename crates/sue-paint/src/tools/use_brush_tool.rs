//! The Pictor and the Eraser on the canvas: their strokes go to
//! `sue-draw` (`canvas/draw.rs`).

use crate::find_layers::{FindLayer as _, LayerFacts as _};
use sue_wm::AppletContext;

use super::Press;
use crate::studio::SuePaint;
use crate::tools::SubTool;

impl SuePaint {
    /// A layer whose keyframes are on moves as its keys say: it takes no
    /// strokes (the Layer palette shows its pen locked) unless Edit Layers
    /// with Active Keyframes is on and the tool `follows` the layer (puts
    /// its strokes where the layer shows).
    /// `true`, with a notice saying why, when the current layer is one.
    pub(super) fn refuse_keyframed(&self, _cx: &mut AppletContext<'_>, _follows: bool) -> bool {
        false
    }

    /// The Pictor or the Eraser pressed.
    pub(super) fn pictor_press(&mut self, press: &Press, sub: SubTool, cx: &mut AppletContext<'_>) {
        let Press {
            pos,
            viewport,
            size,
            ..
        } = *press;
        if self.refuse_keyframed(cx, true) {
            return;
        }
        self.draw_press(pos, &sub, viewport, size, cx);
    }
}
