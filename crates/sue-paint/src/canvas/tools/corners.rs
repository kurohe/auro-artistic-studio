//! The sub tools that lay corners one click at a time (a polyline
//! selection, a polyline frame): each click a corner; the first
//! or last one again (a double-click), or Enter, closes them.

use egui::pos2;
use sue_wm::AppletContext;

use super::Press;
use crate::studio::SuePaint;
use crate::tools::{POLYLINE_FRAME, SubTool, Tool};

/// Whether `tool` in `mode` lays corners one click at a time (closed by
/// clicking the first or last corner again, or Enter).
pub(super) fn clicks_corners(tool: Tool, mode: u8) -> bool {
    match tool {
        Tool::Frame => mode == POLYLINE_FRAME,
        _ => false,
    }
}

impl SuePaint {
    /// A corner-laying sub tool pressed: a corner goes in, or the corners
    /// close.
    pub(super) fn corners_press(
        &mut self,
        tool: Tool,
        sub: &SubTool,
        press: &Press,
        cx: &mut AppletContext<'_>,
    ) {
        let Press {
            pos,
            p,
            viewport,
            size,
            ..
        } = *press;
        let Some(doc) = self.docs.get(self.active) else {
            return;
        };
        // Polyline frames: each click a corner; the first or last one
        // again (a double-click), or Enter, closes it.
        let near = |q: Option<&[f32; 2]>| {
            q.is_some_and(|q| {
                doc.view
                    .to_screen(viewport, size, pos2(q[0], q[1]))
                    .distance(pos)
                    <= 8.0
            })
        };
        let first = near(self.polyline.first());
        let close = first || near(self.polyline.last());
        if self.polyline_for != Some((tool, sub.mode)) {
            self.polyline.clear();
            self.polyline_for = Some((tool, sub.mode));
        }
        if close && self.polyline.len() >= 3 {
            self.finish_corners(cx);
        } else {
            self.polyline.push([p.x, p.y]);
        }
    }

    /// Closes the corners clicked out with a corner-laying sub tool: a
    /// polyline frame.
    pub(crate) fn finish_corners(&mut self, cx: &mut AppletContext<'_>) {
        let points = std::mem::take(&mut self.polyline);
        let owner = self.polyline_for.take();
        let sub = self.toolbox.current().clone();
        if points.len() < 3 {
            return;
        }
        if matches!(owner, Some((Tool::Frame, _))) {
            self.frame_corners(points, &sub, cx);
        }
    }
}
