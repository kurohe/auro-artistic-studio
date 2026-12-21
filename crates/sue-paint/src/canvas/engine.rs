//! The painting hooks of the canvas, inert until painting is rebuilt on
//! `sue-draw`: a press paints nothing and no stroke is ever in progress.

use egui::{Modifiers, Pos2, Rect};
use sue_wm::AppletContext;

use crate::studio::SuePaint;
use crate::tools::SubTool;

/// Sue Canvas's setting: whether holding still makes a smart shape.
pub(crate) const SMART_HOLD: &str = "sue_paint.smart_shape_hold";
/// How long to hold still for it.
pub(crate) const SMART_HOLD_SECONDS: &str = "sue_paint.smart_shape_hold_seconds";

/// A stroke being painted: none can be, for now.
#[derive(Debug)]
pub(crate) enum EngineStroke {}

/// No blender can run without a painting engine.
pub(crate) fn is_blender(_sub: &SubTool) -> bool {
    false
}

impl SuePaint {
    pub(super) fn engine_take_samples(&mut self) -> bool {
        false
    }

    pub(super) fn engine_press(
        &mut self,
        _pos: Pos2,
        _sub: &SubTool,
        _modifiers: Modifiers,
        _viewport: Rect,
        _size: [u32; 2],
        _cx: &mut AppletContext<'_>,
    ) -> bool {
        false
    }

    pub(super) fn engine_drag(&mut self, _pos: Pos2, _viewport: Rect, _size: [u32; 2]) {}

    pub(super) fn engine_frame(
        &mut self,
        _viewport: Rect,
        _size: [u32; 2],
        _cx: &mut AppletContext<'_>,
    ) {
    }

    pub(crate) fn engine_ending(&self) -> bool {
        false
    }

    pub(super) fn engine_release(
        &mut self,
        _pos: Pos2,
        _viewport: Rect,
        _size: [u32; 2],
        _cx: &mut AppletContext<'_>,
    ) {
    }

    pub(crate) fn engine_replay(&mut self, _points: &[[f32; 3]], _cx: &mut AppletContext<'_>) {}

    pub(super) fn engine_abandon(&mut self, _cx: &mut AppletContext<'_>) {}

    pub(crate) fn engine_settle(&mut self, _cx: &mut AppletContext<'_>) {}

    pub(crate) fn engine_smart(&mut self, _ctx: &egui::Context, _cx: &mut AppletContext<'_>) {}
}
