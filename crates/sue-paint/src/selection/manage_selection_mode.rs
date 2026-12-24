//! The Selection tool as a shortcut to a selection layer.
//!
//! Picking the Selection tool makes a layer and hands the canvas, Sub Tool
//! and Tool Property over to the Pictor and the brush tools, which draw
//! what is to be selected on it. A popover over the canvas holds Confirm
//! selection: it puts the layer in Selection mode, groups the selected
//! layers with it in a folder the Layer palette does not list
//! ([`crate::doc::confirm_selection`]) and opens a Free Transform box on
//! what was taken. When the box is kept, the pixels are merged back into
//! the layer they came from; when it is cancelled, or nothing was moved,
//! the confirmation is taken back and drawing goes on. The selection layer
//! is never listed in the Layer palette.

use egui::{Align2, Id, Rect, Ui, Vec2};
use sue_core::{EntityId, NodeId, RasterTile2D};
use sue_wm::ui::{Elevation, Layer, Radius, Space};
use sue_wm::{AppletContext, Theme};

use super::SuePaint;
use crate::tools::Tool;

/// A confirmed selection in the transform box, until it is let go.
#[derive(Debug)]
pub(crate) struct SelectionLift {
    /// The picture it is in; `mark` is a node of that canvas's history.
    picture: EntityId,
    /// The selection layer in the box.
    layer: EntityId,
    /// Where the undo history stood before Confirm selection.
    mark: NodeId,
    /// The layer's pixels and place as they were lifted.
    pixels: Option<Vec<u8>>,
    offset: [i64; 2],
}

/// The layer's pixels and place now.
fn pixels_and_place(cx: &AppletContext<'_>, layer: EntityId) -> (Option<Vec<u8>>, [i64; 2]) {
    let arena = &cx.world.arena;
    let pixels = crate::doc::raster(arena, layer)
        .and_then(RasterTile2D::bytes)
        .map(<[u8]>::to_vec);
    let offset = arena.get_by_id(layer).map_or([0, 0], |entity| {
        sue_model::picture::LayerStyle::of(entity).offset
    });
    (pixels, offset)
}

/// The tools a selection is drawn with.
const DRAWING: [Tool; 6] = [
    Tool::Pictor,
    Tool::Pen,
    Tool::Pencil,
    Tool::Brush,
    Tool::Airbrush,
    Tool::Decoration,
];

impl SuePaint {
    /// Once a frame: starts a selection when the Selection tool is picked,
    /// ends it when a tool that does not draw is, and confirms it when
    /// asked.
    pub(crate) fn selection_tick(&mut self, cx: &mut AppletContext<'_>) {
        if let Some(layer) = self.selection_session
            && cx.world.arena.get_by_id(layer).is_err()
        {
            self.selection_session = None;
            self.selection_confirm = false;
        }
        // The box is the selection's until it is let go.
        if self.selection_lift.is_some() {
            return;
        }
        if std::mem::take(&mut self.selection_confirm) {
            self.confirm_selection(cx);
            return;
        }
        let tool = self.toolbox.tool();
        let session = self.selection_session;
        match session {
            None if tool == Tool::Select => self.begin_selection(cx),
            Some(_) if tool == Tool::Select => self.toolbox.pick(Tool::Pictor),
            Some(_) if !DRAWING.contains(&tool) => self.selection_session = None,
            _ => {}
        }
    }

    /// A new layer over the current one to draw the selection on, with the
    /// Pictor in hand.
    pub(crate) fn begin_selection(&mut self, cx: &mut AppletContext<'_>) {
        self.toolbox.pick(Tool::Pictor);
        let selected = self.picked_layers(&cx.world.arena);
        let Some(picture) = self.picture() else {
            return;
        };
        let (spawn, layer) = match crate::doc::add_raster_layer(
            &cx.world.arena,
            picture,
            self.layer(),
            tr!("selection-layer-name"),
            None,
        ) {
            Ok(made) => made,
            Err(error) => {
                cx.fail(error);
                return;
            }
        };
        if !Self::apply(cx, spawn) {
            return;
        }
        self.sync_docs(&cx.world.arena);
        if let Some(doc) = self.doc_mut() {
            doc.layer = Some(layer);
            // The new layer is current now; the selection stays.
            doc.picked = selected;
        }
        self.selection_session = Some(layer);
    }

    /// The selection layer the Layer palette leaves out: the one being
    /// drawn, or the one in the transform box.
    pub(crate) fn unlisted_layer(&self) -> Option<EntityId> {
        self.selection_session
            .or_else(|| self.selection_lift.as_ref().map(|lift| lift.layer))
    }

    /// While a selection is being drawn, Confirm selection in a popover at
    /// the foot of the canvas. It stays open while strokes are drawn, so it
    /// is not `sue_wm::ui::popover`, which a click outside closes.
    pub(crate) fn selection_popover(
        &mut self,
        ui: &mut Ui,
        viewport: Rect,
        _size: [u32; 2],
        _cx: &mut AppletContext<'_>,
        theme: &Theme,
    ) {
        if self.selection_session.is_none() || self.transform.is_some() {
            return;
        }
        let gap = theme.space(Space::S3);
        let frame = egui::Frame::new()
            .fill(theme.surface(3))
            .stroke(theme.hairline())
            .corner_radius(theme.corner(Radius::Xl))
            .shadow(theme.elevation(Elevation::Floating))
            .inner_margin(egui::Margin::same(theme.space(Space::S4).round() as i8));
        egui::Area::new(Id::unique("sue-paint-selection-popover"))
            .fade_in(false)
            .order(Layer::Popover.order())
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(viewport.center_bottom() - Vec2::Y * gap)
            .constrain_to(viewport)
            .show(ui.ctx(), |ui| {
                frame.show(ui, |ui| {
                    if sue_wm::ui::button("sue-paint-confirm-selection", &tr!("confirm-selection"))
                        .primary()
                        .show(ui, theme)
                        .clicked()
                    {
                        self.selection_confirm = true;
                    }
                });
            });
    }

    /// Confirm selection: the drawn layer takes what it covers, grouped out
    /// of sight, and goes into a Free Transform box.
    pub(crate) fn confirm_selection(&mut self, cx: &mut AppletContext<'_>) {
        let Some(layer) = self.selection_session else {
            return;
        };
        let Some(picture) = self.picture() else {
            return;
        };
        if self.transform.is_some() || self.warp.is_some() {
            return;
        }
        let picked = self.picked_layers(&cx.world.arena);
        cx.typing.flush(cx.history);
        let mark = cx.history.cursor();
        match crate::doc::confirm_selection(&cx.world.arena, layer, &picked) {
            Ok(edit) => {
                if !Self::apply(cx, edit) {
                    return;
                }
            }
            Err(error) => {
                cx.fail(error);
                return;
            }
        }
        self.sync_docs(&cx.world.arena);
        if crate::doc::taken_from(&cx.world.arena, layer).is_empty() {
            self.take_back(cx, mark);
            cx.notify(tr!("nothing-to-transform-here"));
            return;
        }
        self.toolbox.pick(Tool::MoveLayer);
        // Only the selection layer goes in the box: the picked layers and
        // the marquee are set aside while it is lifted.
        let (kept_picked, kept_marquee) = match self.doc_mut() {
            Some(doc) => {
                doc.layer = Some(layer);
                (std::mem::take(&mut doc.picked), doc.selection.take())
            }
            None => (Vec::new(), None),
        };
        self.start_transform_in(cx, crate::transform_ui::Mode::Free, false);
        if let Some(doc) = self.doc_mut() {
            doc.picked = kept_picked;
            doc.selection = kept_marquee;
        }
        if self.transform.is_none() {
            self.take_back(cx, mark);
            self.toolbox.pick(Tool::Pictor);
            return;
        }
        let (pixels, offset) = pixels_and_place(cx, layer);
        self.selection_lift = Some(SelectionLift {
            picture,
            layer,
            mark,
            pixels,
            offset,
        });
        self.selection_session = None;
    }

    /// The transform box was let go. A moved selection is merged back into
    /// the nearest layer it was taken from, all of it one undo step from
    /// Confirm selection on. One left as it was (or cancelled) is taken
    /// back.
    pub(crate) fn release_selection(&mut self, cx: &mut AppletContext<'_>) {
        let Some(lift) = self.selection_lift.take() else {
            return;
        };
        // On another canvas the history is another one: `mark` means
        // nothing there, so the steps stay as they are.
        if self.picture() != Some(lift.picture) {
            return;
        }
        if pixels_and_place(cx, lift.layer) == (lift.pixels, lift.offset) {
            self.take_back(cx, lift.mark);
            self.selection_session = Some(lift.layer);
            if let Some(doc) = self.doc_mut() {
                doc.layer = Some(lift.layer);
            }
            self.toolbox.pick(Tool::Pictor);
            return;
        }
        let arena = &cx.world.arena;
        let taken = crate::doc::taken_from(arena, lift.layer);
        // The stack runs bottom to top, so the last is the nearest.
        let Some(target) = crate::doc::layers(arena, lift.picture)
            .into_iter()
            .rev()
            .map(|info| info.id)
            .find(|id| taken.contains(id))
        else {
            return;
        };
        match crate::doc::merge_into(arena, lift.layer, target) {
            Ok(edit) => {
                if !Self::apply(cx, edit) {
                    return;
                }
            }
            Err(error) => {
                cx.fail(error);
                return;
            }
        }
        cx.typing.flush(cx.history);
        let steps = cx.history.take_since(lift.mark);
        if !steps.is_empty() {
            let mut batch = sue_core::txn::Batch::new(tr!("confirm-selection"));
            for step in steps {
                batch.push(step);
            }
            cx.history.record(batch);
        }
        self.sync_docs(&cx.world.arena);
        if let Some(doc) = self.doc_mut() {
            doc.layer = Some(target);
            doc.compositor
                .refresh(&cx.world.arena, [0, 0, u32::MAX, u32::MAX]);
        }
    }

    /// Reverts every step since `mark` and drops them from the history, so
    /// there is nothing to redo.
    fn take_back(&mut self, cx: &mut AppletContext<'_>, mark: NodeId) {
        cx.typing.flush(cx.history);
        let mut steps = cx.history.take_since(mark);
        for step in steps.iter_mut().rev() {
            if let Err(error) = step.revert(cx.world) {
                cx.fail(tr!("sue-paint", error = error));
                break;
            }
        }
        self.sync_docs(&cx.world.arena);
        if let Some(doc) = self.doc_mut() {
            doc.compositor
                .refresh(&cx.world.arena, [0, 0, u32::MAX, u32::MAX]);
        }
    }
}
