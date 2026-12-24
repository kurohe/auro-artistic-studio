//! The canvas tools: what each tool does when the pointer or pen goes
//! down on the canvas (press), moves across it (drag) and lifts
//! (release). This file only hands each event to the tool or gesture it
//! belongs to; each tool's own code is in its file, so the tools can
//! change one at a time:
//!
//! - `keys`: the modifier keys, before any tool sees a press
//! - `view`: Hand and Zoom, and the scroll and turn drags
//! - `eyedropper`: the Eyedropper
//! - `brush`: the strokes of the Pictor, the Eraser and Lasso fill
//! - `blend`: the Blend tool and Copy stamp
//! - `fill`: Fill and Close and fill (Gradient is a stub)
//! - `figure`: Figure (lines, shapes, polylines, curves, lasso fill and
//!   effect lines)
//! - `comic`: the comic parts the Object tool drags (Frame Border and
//!   Balloon are stubs)
//! - `ruler`: the Ruler tool and ruler handles
//! - `text`: the Text tool
//! - `move` and `object`: Move layer and the Operation tool
//! - `three`: the Operation tool on 3D layers
//! - `handles`: the light table, puppet warp pins, the camera frame and
//!   the transform box

use egui::{Modifiers, Pos2, Rect};
use sue_wm::AppletContext;

use crate::studio::{Gesture, SuePaint};
use crate::tools::{SubTool, Tool};

#[path = "use_blend_tool.rs"]
mod blend;
#[path = "use_brush_tool.rs"]
mod brush;
#[path = "../comic/use_comic_tool.rs"]
mod comic;
#[path = "use_eyedropper_tool.rs"]
mod eyedropper;
#[path = "use_fill_tool.rs"]
mod fill;
#[path = "use_handles_tool.rs"]
mod handles;
#[path = "../automation/handle_tool_keys.rs"]
mod keys;
#[path = "../transform/use_move_tool.rs"]
mod r#move;
#[path = "use_object_tool.rs"]
mod object;
#[path = "../rulers/use_ruler_tool.rs"]
mod ruler;
#[path = "../comic/use_text_tool.rs"]
mod text;
#[path = "../three_d/use_three_tool.rs"]
mod three;
#[path = "use_view_tool.rs"]
mod view;

/// Where a press landed and what came with it, as the tool it goes to
/// sees it.
#[derive(Clone, Copy)]
struct Press {
    /// On screen.
    pos: Pos2,
    /// In picture pixels.
    p: Pos2,
    modifiers: Modifiers,
    /// Space is held for the view (as the Space key setting says).
    space: bool,
    viewport: Rect,
    size: [u32; 2],
}

impl SuePaint {
    /// The pointer or pen went down at `pos` (on screen): the held keys
    /// have their say, then the tool.
    pub(in crate::canvas) fn press(
        &mut self,
        pos: Pos2,
        modifiers: Modifiers,
        space: bool,
        viewport: Rect,
        size: [u32; 2],
        cx: &mut AppletContext<'_>,
    ) {
        let Some((tool, sub, press)) = self.press_keys(pos, modifiers, space, viewport, size, cx)
        else {
            return;
        };
        self.press_as(tool, sub, &press, cx);
    }

    /// A press handed to `tool` with its sub tool `sub`: the tool the
    /// keys left, or one a key or a mouse button borrows.
    fn press_as(&mut self, tool: Tool, sub: SubTool, press: &Press, cx: &mut AppletContext<'_>) {
        let press = *press;
        match tool {
            Tool::Hand => self.hand_press(&press, &sub),
            Tool::Zoom => self.zoom_press(&press, &sub),
            Tool::Eyedropper => self.eyedropper_press(&press, &sub, cx),
            // The removed brush engine's tools.
            Tool::Pen
            | Tool::Pencil
            | Tool::Brush
            | Tool::Airbrush
            | Tool::Decoration => {}
            Tool::Text => self.text_press(&press, cx),
            Tool::Blend => self.blend_press(&press, &sub, cx),
            Tool::Ruler => self.ruler_press(&press, sub, cx),
            // A stub.
            Tool::Balloon | Tool::Frame | Tool::Gradient | Tool::CorrectLine => {}
            Tool::Fill | Tool::AutoSelect => self.fill_press(&press, sub, cx),
            // Selection starts a selection layer (`studio/selection_mode.rs`).
            Tool::Select => {}
            Tool::MoveLayer => self.move_press(&press, &sub, cx),
            Tool::Operation => self.operation_press(&press, &sub, cx),
            Tool::Pictor | Tool::Eraser | Tool::Figure => self.pictor_press(&press, sub, cx),
        }
    }

    /// The pointer or pen moved to `pos` (on screen): the gesture under
    /// way goes on.
    pub(in crate::canvas) fn drag(
        &mut self,
        pos: Pos2,
        viewport: Rect,
        size: [u32; 2],
        cx: &mut AppletContext<'_>,
    ) {
        match self.gesture {
            None => {}
            Some(Gesture::Pick { mode }) => self.pick(pos, mode, viewport, size, cx),
            Some(Gesture::Draw(_)) => self.draw_drag(pos, viewport, size),
            Some(Gesture::Blend { .. }) => self.blend_drag(pos, viewport, size, cx),
            Some(Gesture::Pose { .. }) => self.pose_drag(pos, viewport, size, cx),
            Some(Gesture::Orbit { .. }) => self.orbit_drag(pos, cx),
            Some(Gesture::Camera { .. }) => self.camera_drag(pos, viewport, size),
            Some(Gesture::Transform { .. }) => self.transform_box_drag(pos, viewport, size, cx),
            Some(Gesture::RulerHandle { .. }) => self.ruler_handle_drag(pos, viewport, size, cx),
            Some(Gesture::Pin { .. }) => self.pin_drag(pos, viewport, size, cx),
            Some(Gesture::Pan { .. }) => self.pan_drag(pos),
            Some(Gesture::BrushSize { .. }) => self.brush_size_drag(pos),
            Some(Gesture::Rotate { .. }) => self.rotate_drag(pos, viewport, size),
            Some(Gesture::Shape { .. }) => self.shape_drag(pos, viewport, size),
            Some(Gesture::RulerPen { .. }) => self.ruler_pen_drag(pos, viewport, size),
            Some(Gesture::Comic(_)) => self.comic_drag(pos, viewport, size),
            Some(Gesture::LightTable { .. }) => self.light_table_drag(pos, viewport, size, cx),
            Some(Gesture::LassoFill { .. }) => {
                self.trace_drag(pos, viewport, size);
            }
            Some(Gesture::Bucket { .. }) => self.bucket_drag(pos, viewport, size),
            Some(Gesture::Scrub { .. }) => self.scrub_drag(pos, viewport, size, cx),
            Some(Gesture::Keyed { .. }) => self.keyed_drag(pos, viewport, size, cx),
            Some(Gesture::Nudge { .. }) => self.nudge_drag(pos, viewport, size, cx),
            Some(Gesture::CanvasSize { .. }) => self.canvas_size_drag(pos, viewport, size),
        }
    }

    /// The box or line most tools drag out (a selection, a figure, a
    /// gradient, a ruler) carried on to `pos`.
    fn shape_drag(&mut self, pos: Pos2, viewport: Rect, size: [u32; 2]) {
        let (
            Some(Gesture::Shape {
                to,
                ..
            }),
            Some(doc),
        ) = (self.gesture.as_mut(), self.docs.get_mut(self.active))
        else {
            return;
        };
        let p = doc.view.to_picture(viewport, size, pos);
        *to = p;
    }

    /// A lasso fill's outline, traced freehand, carried on to `pos`.
    fn trace_drag(&mut self, pos: Pos2, viewport: Rect, size: [u32; 2]) {
        let (
            Some(Gesture::LassoFill { points, .. }),
            Some(doc),
        ) = (self.gesture.as_mut(), self.docs.get_mut(self.active))
        else {
            return;
        };
        let p = doc.view.to_picture(viewport, size, pos);
        if points
            .last()
            .is_none_or(|last| (last[0] - p.x).hypot(last[1] - p.y) > 1.5 / doc.view.zoom.max(0.01))
        {
            points.push([p.x, p.y]);
        }
    }

    /// The pointer or pen lifted: the gesture under way ends, most of
    /// them as one undo step.
    pub(in crate::canvas) fn release(
        &mut self,
        viewport: Rect,
        size: [u32; 2],
        cx: &mut AppletContext<'_>,
    ) {
        let Some(gesture) = self.gesture.take() else {
            return;
        };
        match gesture {
            Gesture::Shape {
                tool,
                sub,
                from,
                to,
            } => match tool {
                Tool::Ruler => self.ruler_drag(from, to, &sub, cx),
                Tool::Operation => self.select_layers_in(from, to, &sub, cx),
                Tool::Zoom => self.zoom_area(from, to, &sub, viewport, size),
                _ => {}
            },
            Gesture::Draw(stroke) => self.draw_release(*stroke, cx),
            gesture @ Gesture::RulerPen { .. } => self.ruler_pen_release(gesture, cx),
            Gesture::Camera { .. } => self.camera_release(cx),
            Gesture::Orbit {
                layer,
                base,
                before,
                ..
            } => self.finish_view3d(cx, layer, base, &before),
            Gesture::Pose {
                layer,
                base,
                before,
                stood,
                ..
            } => self.finish_pose(cx, layer, &base, &before, Some(stood)),
            gesture @ Gesture::RulerHandle { .. } => self.ruler_handle_release(gesture, cx),
            Gesture::Comic(edit) => self.finish_comic_edit(*edit, cx),
            gesture @ Gesture::LightTable { .. } => self.light_table_let_go(gesture, cx),
            Gesture::LassoFill { sub, close, points } => {
                self.lasso_fill(&sub, close, &points, size, cx);
            }
            gesture @ Gesture::Scrub { .. } => self.scrub_release(gesture, viewport, size, cx),
            // Move layer's drag of the selected pixels ends with it.
            Gesture::Transform { .. } if self.move_lift => self.move_lift_release(cx),
            gesture @ Gesture::Keyed { .. } => self.keyed_release(gesture, cx),
            Gesture::Pan { .. }
            | Gesture::Rotate { .. }
            | Gesture::Pick { .. }
            | Gesture::Pin { .. }
            | Gesture::Transform { .. }
            | Gesture::BrushSize { .. } => {}
            gesture @ Gesture::Blend { .. } => self.blend_release(gesture, cx),
            gesture @ Gesture::Bucket { .. } => self.bucket_release(gesture, size, cx),
            gesture @ Gesture::Nudge { .. } => self.nudge_release(gesture, cx),
            Gesture::CanvasSize { .. } => {}
        }
    }
}
