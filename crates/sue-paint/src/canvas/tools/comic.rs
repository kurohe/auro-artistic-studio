//! The comic tools on the canvas: the Object tool's drags of frame
//! border panels and effect line ends.

use egui::{Pos2, Rect};
use sue_wm::AppletContext;

use crate::studio::{Gesture, SuePaint};

impl SuePaint {
    /// A frame border panel or corner, or an effect line end, dragged to
    /// `pos`.
    pub(super) fn comic_drag(&mut self, pos: Pos2, viewport: Rect, size: [u32; 2]) {
        let (Some(Gesture::Comic(edit)), Some(doc)) =
            (self.gesture.as_mut(), self.docs.get_mut(self.active))
        else {
            return;
        };
        let p = doc.view.to_picture(viewport, size, pos);
        edit.to(p);
    }
}
