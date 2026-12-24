//! Tool Property for the tools that paint: the pens, pencils and
//! brushes, the airbrush, decoration and the figure tools, the Pictor and
//! Eraser,
//! and the Blend tool beside them.

use egui::Ui;

use super::option_rows;
use super::{Category, Rows};
use crate::brush::Tip;
use crate::tools::{SubTool, Tool};

/// A painting tool's settings: its size, opacity and edge blur, its
/// smoothing, then its tip.
/// Returns a command a row asks for (Register of the brush shapes).
pub(super) fn paint_properties(
    ui: &mut Ui,
    rows: &mut Rows<'_>,
    _tool: Tool,
    sub: &mut SubTool,
) -> Option<&'static str> {
    option_rows::draw(ui, rows, sue_draw::BrushOption::Size, sub);
    option_rows::draw(ui, rows, sue_draw::BrushOption::Opacity, sub);
    option_rows::draw(ui, rows, sue_draw::BrushOption::BlurEdge, sub);
    rows.slider_u32(
        ui,
        "stabilization",
        Category::Correction,
        &tr!("stabilization"),
        &mut sub.stabilization,
        0..=100,
    );
    rows.check(
        ui,
        "adjust-by-speed",
        Category::Correction,
        &tr!("adjust-by-speed"),
        Some(&tr!("less-smoothing-as-pen-moves-faster")),
        &mut sub.adjust_by_speed,
    );
    rows.slider_u32(
        ui,
        "post-correction",
        Category::Correction,
        &tr!("correction"),
        &mut sub.correction,
        0..=10,
    );
    rows.check(
        ui,
        "flick",
        Category::Correction,
        &tr!("flick-into-a-point"),
        Some(&tr!("quick-stroke-carries-along-pens-momentum")),
        &mut sub.flick,
    );
    // Clip Studio Paint 5.0's Smart Shape.
    rows.check(
        ui,
        "smart-shape",
        Category::Correction,
        &tr!("smart-shape"),
        Some(&tr!("smart-shape-hint")),
        &mut sub.smart_shape,
    );
    tip_properties(ui, rows, &mut sub.tip);
    None
}

/// The Pictor's, Eraser's and Blur's settings: a checklist, then Stabilization.
pub(super) fn pictor_properties(
    ui: &mut Ui,
    rows: &mut Rows<'_>,
    sub: &mut SubTool,
    texture: &mut crate::studio::TextureBox,
) {
    let sections = match sub.tool {
        Tool::Eraser => sue_draw::ERASER,
        Tool::Figure => sue_draw::LASSO,
        Tool::Blend => sue_draw::BLEND,
        _ => sue_draw::PICTOR,
    };
    option_rows::sections(ui, rows, sections, sub, texture);
    rows.slider_u32(
        ui,
        "stabilization",
        Category::Correction,
        &tr!("stabilization"),
        &mut sub.stabilization,
        0..=100,
    );
}

/// Brush size, whether pen pressure changes it, and whether it is measured
/// on the screen.
pub(super) fn brush_size_row(ui: &mut Ui, rows: &mut Rows<'_>, tip: &mut Tip) {
    rows.slider(
        ui,
        "brush-size",
        Category::BrushSize,
        &tr!("brush-size"),
        &mut tip.size,
        0.5..=1000.0,
        &tr!("px"),
        true,
    );
    rows.check(
        ui,
        "size-by-pressure",
        Category::BrushSize,
        &tr!("pen-pressure"),
        None,
        &mut tip.size_by.pressure,
    );
    rows.check(
        ui,
        "screen-size",
        Category::BrushSize,
        &tr!("specify-by-size-on-screen"),
        Some(&tr!("brush-looks-same-size-any-zoom")),
        &mut tip.screen_size,
    );
}

/// The brush tip: its shape and how it turns and scatters, spacing, build
/// up, color mixing and paper grain.
fn tip_properties(ui: &mut Ui, rows: &mut Rows<'_>, tip: &mut Tip) {
    if tip.shape != 0 {
        // Clip Studio Paint's Direction and Spray: how each shape turns
        // and how far it falls from the line.
        rows.check(
            ui,
            "ribbon",
            Category::BrushTip,
            &tr!("lay-as-a-ribbon"),
            Some(&tr!("the-shape-bends-along-the-whole-stroke")),
            &mut tip.ribbon,
        );
        rows.check(
            ui,
            "follow-line",
            Category::BrushTip,
            &tr!("turn-along-the-line"),
            None,
            &mut tip.follow,
        );
        rows.check(
            ui,
            "follow-tilt",
            Category::BrushTip,
            &tr!("turn-with-pen-tilt"),
            Some(&tr!("a-flat-tip-turns-the-way-the-pen-leans")),
            &mut tip.follow_tilt,
        );
        rows.slider(
            ui,
            "tip-angle",
            Category::BrushTip,
            &tr!("angle-2"),
            &mut tip.angle,
            -180.0..=180.0,
            "\u{b0}",
            false,
        );
        rows.percent(
            ui,
            "scatter",
            Category::BrushTip,
            &tr!("scatter"),
            &mut tip.scatter,
            0.0,
            300.0,
        );
        rows.percent(
            ui,
            "size-jitter",
            Category::BrushTip,
            &tr!("size-jitter"),
            &mut tip.size_jitter,
            0.0,
            100.0,
        );
        rows.percent(
            ui,
            "turn-jitter",
            Category::BrushTip,
            &tr!("turn-jitter"),
            &mut tip.turn_jitter,
            0.0,
            100.0,
        );
    }
    if tip.dabbed() {
        rows.percent(
            ui,
            "spacing",
            Category::Stroke,
            &tr!("spacing"),
            &mut tip.spacing,
            1.0,
            200.0,
        );
    }
    rows.check(
        ui,
        "build-up",
        Category::Stroke,
        &tr!("build-up-airbrush"),
        None,
        &mut tip.build_up,
    );
    if tip.build_up {
        rows.percent(
            ui,
            "flow",
            Category::Stroke,
            &tr!("flow"),
            &mut tip.flow,
            1.0,
            100.0,
        );
    }
    if !tip.eraser {
        rows.percent(
            ui,
            "color-mixing",
            Category::Ink,
            &tr!("color-mixing"),
            &mut tip.mix,
            0.0,
            100.0,
        );
    }
    rows.percent(
        ui,
        "paper-grain",
        Category::Texture,
        &tr!("paper-grain"),
        &mut tip.grain,
        0.0,
        100.0,
    );
}

/// The Blend tool: its size and strength, and what the sub tool does.
pub(super) fn blend_properties(ui: &mut Ui, rows: &mut Rows<'_>, sub: &mut SubTool) {
    // Liquify is a Pictor stroke: the Pictor's size and pressure.
    if crate::blend::is_liquify(sub.mode) {
        brush_size_row(ui, rows, &mut sub.tip);
        rows.slider_u32(
            ui,
            "stabilization",
            Category::Correction,
            &tr!("stabilization"),
            &mut sub.stabilization,
            0..=100,
        );
    } else {
        rows.slider(
            ui,
            "blend-size",
            Category::BrushSize,
            &tr!("brush-size"),
            &mut sub.tip.size,
            2.0..=600.0,
            &tr!("px"),
            true,
        );
    }
    rows.percent(
        ui,
        "strength",
        Category::Ink,
        &tr!("strength"),
        &mut sub.tip.opacity,
        1.0,
        100.0,
    );
    // How far out from the middle Liquify works in full before it falls
    // off (crash course CC-4 and CC-5).
    if crate::blend::is_liquify(sub.mode) {
        option_rows::draw(ui, rows, sue_draw::BrushOption::BlurEdge, sub);
    }
    // Liquify's mode, one of its five (`blend::LiquifyMode`).
    if let Some(mode) = crate::blend::LiquifyMode::of_mode(sub.mode) {
        let modes = crate::blend::LiquifyMode::ALL;
        let names: Vec<String> = modes.iter().map(|found| found.label()).collect();
        let mut chosen = modes.iter().position(|found| *found == mode).unwrap_or(0);
        if rows.choice(
            ui,
            "liquify-mode",
            Category::Operation,
            &tr!("mode"),
            &mut chosen,
            &names,
        ) {
            sub.mode = modes[chosen].mode();
        }
    }
    rows.hint(
        ui,
        &match sub.mode {
            1 => tr!("drags-color-along-the-stroke"),
            2 => tr!("moves-picture-along-stroke"),
            3 => tr!("swells-picture-brushs-middle"),
            4 => tr!("draws-picture-into-brushs-middle"),
            crate::blend::COPY_STAMP => tr!("copies-picture-from-source"),
            _ => tr!("turns-picture-around-brushs-middle"),
        },
    );
}
