//! What the pointer is in the middle of doing on the canvas.

use super::*;

/// What a press on the canvas started.
#[derive(Debug)]
pub(crate) enum Gesture {
    /// A stroke of the Pictor tool, on `sue-draw` (`canvas/draw.rs`).
    Draw(Box<crate::canvas::draw::DrawStroke>),
    /// Drawing a ruler with the Ruler Pen (picture pixels).
    RulerPen { points: Vec<[f32; 2]> },
    /// Dragging a ruler's handle: the ruler's text from before.
    RulerHandle {
        handle: crate::rulers::Handle,
        before: Option<String>,
    },
    /// Dragging puppet warp's pins: moving or turning the picked ones,
    /// or a box that picks them.
    Pin {
        drag: crate::canvas::puppet::PinDrag,
    },
    /// A Blend tool drag on `layer`: its pixels from before, where the
    /// last dab was (layer pixels), and how far the pen went since.
    Blend {
        layer: EntityId,
        before: Vec<u8>,
        last: [f32; 2],
        since: f32,
        offset: [i64; 2],
        label: String,
        /// On a gray mask (`layer` is the mask): its values as RGBA that
        /// the blend dabs work on, `before` being its gray bytes.
        work: Option<Vec<u8>>,
    },
    /// Dragging a transform handle: what it grabbed, where (picture
    /// pixels), the box as it was, the rotation centre or lattice point
    /// it grabbed, and the lattice's points then.
    Transform {
        handle: crate::transform_ui::Handle,
        start: [f32; 2],
        quad: crate::transform_ui::Quad,
        center: [f32; 2],
        scale: [f32; 2],
        angle: f32,
        grab: [f32; 2],
        points: Vec<[f32; 2]>,
    },
    /// Scrolling the view.
    Pan { last: Pos2 },
    /// Ctrl+Alt and drag: the brush size follows the pointer across.
    BrushSize { start: f32, size: f32 },
    /// Turning the view.
    Rotate { start: f32, rotation: f32 },
    /// A rectangle, ellipse, line or gradient from `from` to `to` (picture
    /// pixels).
    Shape {
        tool: crate::tools::Tool,
        sub: Box<crate::tools::SubTool>,
        from: Pos2,
        to: Pos2,
    },
    /// Lasso fill (Figure) or Close and fill (Fill): drawn round, then
    /// filled with the drawing color.
    LassoFill {
        sub: Box<crate::tools::SubTool>,
        close: bool,
        points: Vec<[f32; 2]>,
    },
    /// The Object tool moving a panel or effect lines.
    Comic(Box<crate::comic::ComicEdit>),
    /// The Light table tool moving, scaling or turning the light table's
    /// layers: each one's place as the drag began (and the value it was
    /// kept as, for an exact undo), where the drag began
    /// (picture pixels), the handle of the box it grabbed and the box.
    LightTable {
        layers: Vec<(EntityId, crate::light_table::Place, Option<Value>)>,
        start: Pos2,
        grip: crate::transform_ui::FrameGrip,
        quad: crate::transform_ui::Quad,
    },
    /// Picking colors while the button is down.
    Pick { mode: u8 },
    /// The Fill tool pressed and dragged: every area the drag crosses
    /// fills on release, as one undo step (`seeds` in picture pixels).
    Bucket {
        sub: Box<crate::tools::SubTool>,
        seeds: Vec<[f32; 2]>,
    },
    /// A drag that scrubs: the Zoom tool's zoom, or the Operation tool's
    /// Edit timeline through the frames; from `start` on screen, with the
    /// zoom or the frame it began at.
    Scrub {
        tool: crate::tools::Tool,
        sub: Box<crate::tools::SubTool>,
        start: Pos2,
        base: f32,
        moved: bool,
    },
    /// Move layer moving a pair of number properties of `entity` (a
    /// layer's tone dots, the picture's grid): `keys` as they were
    /// (`before`, read as `base`), from where the drag began (picture
    /// pixels). The undo step `label` is made when it is let go.
    Nudge {
        entity: EntityId,
        keys: [&'static str; 2],
        base: [f64; 2],
        before: [Option<Value>; 2],
        start: Pos2,
        label: String,
    },
    /// A handle of Change Canvas Size's box on the canvas dragged:
    /// `handle` 0 to 3 the corners from the top left clockwise, 4 to 7
    /// the edges from the top, 8 the inside; the box as it was when the
    /// drag began, from `start` (picture pixels).
    CanvasSize {
        handle: usize,
        start: Pos2,
        from: crate::dialogs::CanvasDialog,
    },
}
