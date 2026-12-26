//! The Text tool on the canvas: a click types (or goes on typing).

use sue_wm::AppletContext;

use super::Press;
use crate::studio::SuePaint;

impl SuePaint {
    /// The Text tool pressed.
    pub(super) fn text_press(&mut self, press: &Press, cx: &mut AppletContext<'_>) {
        self.text_at(press.p, cx);
    }
}
