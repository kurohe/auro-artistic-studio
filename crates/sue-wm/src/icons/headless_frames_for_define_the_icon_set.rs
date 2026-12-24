use egui::epaint::{ClippedShape, ImageDelta};
use egui::{Context, Painter, Rect, TextureId, pos2, vec2};

/// What one frame gave.
pub struct Seen {
    /// What was drawn.
    pub shapes: Vec<ClippedShape>,
    /// The scale it was drawn at.
    pub pixels_per_point: f32,
    /// Every texture handed to the painter: its id and its pixels.
    pub sets: Vec<(TextureId, ImageDelta)>,
    /// How many textures the painter was told to free.
    pub freed: usize,
}

/// One frame `size` points large at `scale` pixels per point that
/// draws what `draw` asks for.
pub fn frame(ctx: &Context, size: [f32; 2], scale: f32, draw: impl Fn(&Painter, Rect)) -> Seen {
    let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(size[0], size[1]));
    let mut input = egui::RawInput {
        screen_rect: Some(rect),
        ..egui::RawInput::default()
    };
    input
        .viewports
        .entry(input.viewport_id)
        .or_default()
        .native_pixels_per_point = Some(scale);
    let mut output = ctx.run_ui(input, |ui| draw(ui.painter(), rect));
    let sets = output
        .textures_delta
        .set
        .drain()
        .flat_map(|(id, deltas)| deltas.into_iter().map(move |delta| (id, delta)))
        .collect();
    let freed = output.textures_delta.free.len();
    output.textures_delta.clear();
    Seen {
        shapes: output.shapes,
        pixels_per_point: output.pixels_per_point,
        sets,
        freed,
    }
}
