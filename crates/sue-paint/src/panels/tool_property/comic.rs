//! Tool Property for the comic tools: Frame Border.

use egui::Ui;

use super::{Category, Rows};
use crate::tools::{POLYLINE_FRAME, SubTool};

/// The Frame Border tool: how a panel is drawn or divided.
pub(super) fn frame_properties(ui: &mut Ui, rows: &mut Rows<'_>, sub: &mut SubTool) {
    if sub.mode == 1 {
        // Frame Border Division: the gutters between the panels it cuts.
        rows.slider(
            ui,
            "frame-gutter-across",
            Category::Operation,
            &tr!("vertical-gutter"),
            &mut sub.gutter[0],
            0.0..=200.0,
            &tr!("px"),
            false,
        );
        rows.slider(
            ui,
            "frame-gutter-down",
            Category::Operation,
            &tr!("horizontal-gutter"),
            &mut sub.gutter[1],
            0.0..=200.0,
            &tr!("px"),
            false,
        );
        rows.hint(ui, &tr!("drag-line-across-panel-divide"));
        return;
    }
    let mut add = u8::from(sub.new_layer);
    if rows.choice_u8(
        ui,
        "frame-add",
        Category::Operation,
        &tr!("how-to-add"),
        &mut add,
        &[tr!("add-to-frame-folder"), tr!("create-new-frame-folder")],
    ) {
        sub.new_layer = add == 1;
    }
    rows.check(
        ui,
        "frame-draw-border",
        Category::Operation,
        &tr!("draw-border"),
        Some(&tr!("draw-border-hint")),
        &mut sub.edge,
    );
    if sub.edge {
        rows.slider(
            ui,
            "frame-border-width",
            Category::BrushSize,
            &tr!("brush-size"),
            &mut sub.tip.size,
            1.0..=50.0,
            &tr!("px"),
            false,
        );
    }
    if sub.mode == 0 {
        super::select::aspect_rows(ui, rows, &mut sub.aspect);
    }
    rows.hint(
        ui,
        &match sub.mode {
            POLYLINE_FRAME => tr!("click-corners-frame"),
            _ => tr!("drag-draw-rectangle-panel"),
        },
    );
}
