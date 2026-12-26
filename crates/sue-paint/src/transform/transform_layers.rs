//! Transforming a layer or the selected part of it, as Clip Studio Paint's
//! Scale/Rotate and Free Transform do. The piece is lifted off the layer
//! and drawn onto a quadrilateral: a rotated, scaled rectangle for
//! Scale/Rotate, any four corners for Free Transform. Both are one
//! projective mapping (a homography) from the piece's rectangle to the
//! quad, worked backwards so every pixel of the result samples the piece
//! with premultiplied bilinear filtering.
//!
//! Sue Paint's transforms, as in Clip Studio Paint: Scale/Rotate (Ctrl+T),
//! Free Transform (Ctrl+Shift+T), Scale, Rotate, Skew, Distort,
//! Perspective and Mesh Transformation. The selected part of the current
//! layer (or all of it, or every layer of the current folder and of the
//! layers picked with it) goes in a box with handles:
//!
//! - a corner scales (keeping the shape unless Shift, or unless Keep
//!   aspect ratio is off), or in the modes that free the corners goes
//!   its own way; Ctrl on a corner distorts in any mode;
//! - an edge stretches, inside moves, outside turns around the rotation
//!   centre (Shift turns in steps of 15 degrees);
//! - the rotation centre is a handle of its own, and Tool Property puts it on
//!   any of the box's corners, edges or its middle;
//! - Mesh Transformation lays a lattice of a chosen number of points each
//!   way, each dragged on its own.
//!
//! Tool Property holds what Clip Studio Paint keeps in the Transform's
//! settings (the mode, the rotation centre, Keep aspect ratio, Keep
//! original image, the scale, angle and position as numbers, the lattice's
//! points) with Reset, Cancel and OK. Enter keeps it as one undo step for
//! every layer it changed, Esc puts everything back.
//!
//! While the box is dragged, the pieces are not re-rendered: each is
//! uploaded once as a texture and drawn through the box as a mesh, so a
//! drag costs a few vertices a frame. The pixel work (`place_with`) is
//! done once, when the transform is kept. The ghost is always drawn over
//! the canvas, so a visible layer stacked above the transformed ones is
//! covered while the box is dragged (re-rendering for that case was
//! never built).
//!
//! The file, top to bottom: the shared types; the maths and the pixel work
//! (quads, modes, lattice, sampling, pixels), which know nothing of the
//! screen; a transform in progress and how it begins; the ghost preview,
//! pointer input, OK and Cancel, the frame grips other tools share, what
//! is drawn each frame; and the tests. The Tool Property rows are in
//! `panels::tool_property`.

use egui::{Key, Modifiers, Pos2, Rect, Ui, pos2};
use sue_core::{EntityId, RasterTile2D};
use sue_wm::icons::Icon;
use sue_wm::{AppletContext, DocumentEdit, Theme};

use crate::doc;
use crate::launchers::{Button, Slot};
use crate::studio::{Gesture, SuePaint};
use crate::view::View;

// The projective mapping lives in `sue-picture`; these keep the paths
// `crate::transform_ui::middle` and friends working.
pub use sue_picture::transform::{middle, drag_angle};
use sue_picture::transform::{square_to_quad, invert, apply, on_quad, rotated, turned, sub, dot, unit, bicubic, lift};

#[path = "shape_the_transform.rs"]
mod shape_the_transform;
#[path = "drag_the_transform.rs"]
mod drag_the_transform;
pub use shape_the_transform::place_with;
#[cfg(test)]
use shape_the_transform::over;
use shape_the_transform::turn;
use shape_the_transform::piece_mesh;
pub(crate) use drag_the_transform::stalk_of;
pub(crate) use drag_the_transform::frame_grip;
pub(crate) use drag_the_transform::grip_points;
pub(crate) use drag_the_transform::scale_ratio;
pub(crate) use drag_the_transform::constrained;
pub(crate) use drag_the_transform::caption;

// ----- Shared types ----------------------------------------------------------

/// What a press in the transform box grabbed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Handle {
    /// A corner, 0 top left, then clockwise.
    Corner(usize),
    /// An edge: 0 top, 1 right, 2 bottom, 3 left.
    Edge(usize),
    /// The inside: moves it.
    Move,
    /// Outside the box: turns it around the rotation centre.
    Rotate,
    /// The rotation centre itself.
    Pivot,
    /// A point of Mesh Transformation's lattice, by its place in it.
    Point(usize),
}

/// Where the rotation centre sits: one of the box's nine points, or
/// wherever it was dragged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Pivot {
    #[default]
    Middle,
    /// A point of the box: `(u, v)` in halves, 0 to 2 each way.
    Point(u8, u8),
    /// Dragged, in picture pixels.
    Free,
}

impl Pivot {
    /// The choices the bar lists, in reading order, then Free.
    pub(crate) const LIST: [Self; 10] = [
        Self::Point(0, 0),
        Self::Point(1, 0),
        Self::Point(2, 0),
        Self::Point(0, 1),
        Self::Middle,
        Self::Point(2, 1),
        Self::Point(0, 2),
        Self::Point(1, 2),
        Self::Point(2, 2),
        Self::Free,
    ];

    pub(crate) fn label(self) -> String {
        match self {
            Self::Middle | Self::Point(1, 1) => tr!("pivot-middle"),
            Self::Point(0, 0) => tr!("pivot-top-left"),
            Self::Point(1, 0) => tr!("pivot-top"),
            Self::Point(2, 0) => tr!("pivot-top-right"),
            Self::Point(0, 1) => tr!("pivot-left"),
            Self::Point(2, 1) => tr!("pivot-right"),
            Self::Point(0, 2) => tr!("pivot-bottom-left"),
            Self::Point(1, 2) => tr!("pivot-bottom"),
            Self::Point(..) => tr!("pivot-bottom-right"),
            Self::Free => tr!("pivot-free"),
        }
    }

    /// Where it is on `quad`, or `None` for a dragged one.
    fn on(self, quad: &Quad) -> Option<[f32; 2]> {
        match self {
            Self::Middle => Some(middle(quad)),
            Self::Point(u, v) => Some(on_quad(quad, [f32::from(u) / 2.0, f32::from(v) / 2.0])),
            Self::Free => None,
        }
    }
}

/// What transforms keep from one use to the next (the Transform's Tool
/// Property in Clip Studio Paint), and Puppet warp's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TransformPrefs {
    /// A corner keeps the box's shape (Shift does the other).
    pub keep_aspect: bool,
    /// What is transformed stays where it was too (Keep original image).
    pub keep_original: bool,
    /// Mesh Transformation's points across and down.
    pub mesh: [usize; 2],
    /// Where a new transform puts its rotation centre.
    pub pivot: Pivot,
    /// How the moved pixels are sampled (Interpolation method).
    pub interpolation: Interpolation,
    /// Puppet warp's settings.
    pub puppet: crate::warp::PuppetSettings,
}

impl Default for TransformPrefs {
    fn default() -> Self {
        Self {
            keep_aspect: true,
            keep_original: false,
            mesh: [4, 4],
            pivot: Pivot::Middle,
            interpolation: Interpolation::Smooth,
            // A mesh square of 16 pixels: as fine as a bend needs, and
            // coarse enough to see the drawing through its lines.
            puppet: crate::warp::PuppetSettings {
                spacing: 16,
                ..crate::warp::PuppetSettings::default()
            },
        }
    }
}

/// One layer being transformed.
#[derive(Clone, Debug)]
pub(crate) struct Part {
    pub layer: EntityId,
    pub size: [u32; 2],
    pub before: Vec<u8>,
    pub rest: Vec<u8>,
    pub piece: Vec<u8>,
    /// The piece's rectangle in the layer's pixels.
    pub rect: [u32; 4],
    pub offset: [i64; 2],
}

impl Part {
    /// The piece's rectangle in picture pixels.
    fn picture_rect(&self) -> [f32; 4] {
        let [ox, oy] = self.offset.map(|value| value as f32);
        let [x0, y0, x1, y1] = self.rect.map(|value| value as f32);
        [x0 + ox, y0 + oy, x1 + ox, y1 + oy]
    }

    fn piece_size(&self) -> [u32; 2] {
        [self.rect[2] - self.rect[0], self.rect[3] - self.rect[1]]
    }

    /// The layer without the piece, or with it when the original stays.
    fn base(&self, keep_original: bool) -> &[u8] {
        if keep_original {
            &self.before
        } else {
            &self.rest
        }
    }
}

/// What a transform's preview shows: the box, the lattice's points,
/// whether the original stays under it and how the pixels are sampled.
pub(crate) type Shown = (Quad, Option<Vec<[f32; 2]>>, bool, Interpolation);

/// The ghost's textures, one per part, each with its size in pixels
/// (without the clear border). `egui::TextureHandle` has no `Debug`, so
/// this says only how many there are.
#[derive(Clone, Default)]
pub(crate) struct Textures(Vec<(egui::TextureHandle, [usize; 2])>);

impl std::fmt::Debug for Textures {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Textures({})", self.0.len())
    }
}

/// The frame time the ghost aims for, in milliseconds. While dragging
/// runs slower than this, the ghost's resolution is halved, again and
/// again, until it does not.
const TARGET_MS: f32 = 22.0;

/// The most times the ghost's resolution is halved for speed.
const MOST_QUALITY_LOSS: u32 = 2;

/// How solid the ghost is (1 is not see-through at all).
const GHOST_ALPHA: f32 = 1.0;

/// A transform in progress.
#[derive(Clone, Debug)]
pub(crate) struct TransformSession {
    /// Every layer it changes; the first is the current one.
    pub parts: Vec<Part>,
    /// The box as it began, in picture pixels: around every piece.
    pub rect: [f32; 4],
    pub mode: Mode,
    /// Every corner its own (a mode that frees them, or Ctrl on one).
    pub free: bool,
    /// Scale/Rotate: the middle, the scale each way and the turn.
    pub center: [f32; 2],
    pub scale: [f32; 2],
    pub angle: f32,
    /// The corners when they are free, in picture pixels.
    pub corners: Quad,
    /// The rotation centre and where it is when dragged.
    pub pivot: Pivot,
    pub pivot_at: [f32; 2],
    /// Mesh Transformation's lattice, in picture pixels.
    pub mesh: Option<Lattice>,
    /// What the preview last showed.
    #[allow(
        dead_code,
        reason = "the ghost is drawn over the canvas, not shown in the layers"
    )]
    pub shown: Option<Shown>,
    /// The selection was transformed, so it moves along.
    pub selected: bool,
    /// Tool Property's OK (`true`) or Cancel (`false`) was pressed: the
    /// canvas ends the transform on its next frame.
    pub asked: Option<bool>,
    /// What the layers and the ghost's textures were last set up for
    /// (Keep original image, sampling); `None` before the first frame.
    prepared: Option<(bool, Interpolation)>,
    /// The ghost's textures by how many times they are halved.
    cache: Vec<(u32, Textures)>,
    /// How many times the ghost is halved now.
    lod: u32,
    /// How many extra times it is halved to keep up (0 to
    /// `MOST_QUALITY_LOSS`), the frame time it is judged by and the
    /// frames since it last changed.
    quality: u32,
    cost: f32,
    calm: u32,
    /// The layers with only their piece, for the lattice to bend.
    alone: Vec<Vec<u8>>,
}

/// What the transform bar or launcher asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BarAction {
    Reset,
    Cancel,
    Ok,
}

/// The mode a transform command starts in, by its name.
#[must_use]
pub(crate) fn mode_of(command: &str) -> Mode {
    match command {
        "edit.transform.scale_only" => Mode::Scale,
        "edit.transform.rotate" => Mode::Rotate,
        "edit.transform.free" => Mode::Free,
        "edit.transform.distort" => Mode::Distort,
        "edit.transform.skew" => Mode::Skew,
        "edit.transform.perspective" => Mode::Perspective,
        _ => Mode::ScaleRotate,
    }
}

/// What people read for an interpolation method.
pub(crate) fn interpolation_label(choice: Interpolation) -> String {
    match choice {
        Interpolation::Nearest => tr!("tp-interpolation-nearest"),
        Interpolation::Smooth => tr!("tp-interpolation-smooth"),
        Interpolation::Bicubic => tr!("tp-interpolation-bicubic"),
    }
}

// ----- Quads and the projective mapping ------------------------------------
//
// Quads (four corners) and the projective mapping, a homography, between
// the unit square and one: where a point of the piece lands in the box.

/// A quad's corners: top left, top right, bottom right, bottom left.
pub type Quad = [[f32; 2]; 4];

// ----- Modes ---------------------------------------------------------------
//
// The transform modes (Scale/Rotate, Free, Scale, Rotate, Skew, Distort,
// Perspective) and how a drag of a corner or of the turn moves the box
// in each.

/// What dragging a corner of the transform box does (Clip Studio Paint's
/// transform modes, in Tool Property's order).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Mode {
    /// A corner scales, keeping the shape; outside turns.
    #[default]
    ScaleRotate,
    /// A corner scales; nothing turns.
    Scale,
    /// Every drag turns it.
    Rotate,
    /// Each corner goes where it is dragged.
    Free,
    /// A corner slides its edge along itself.
    Skew,
    /// Each corner goes where it is dragged (as Free, kept apart for the
    /// menu).
    Distort,
    /// A corner and the one across its edge move apart or together.
    Perspective,
}

impl Mode {
    /// Every mode, in Tool Property's order.
    pub const ALL: [Self; 7] = [
        Self::ScaleRotate,
        Self::Scale,
        Self::Rotate,
        Self::Free,
        Self::Skew,
        Self::Distort,
        Self::Perspective,
    ];

    #[cfg(test)]
    /// Its stable name in saved settings.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::ScaleRotate => "scale_rotate",
            Self::Scale => "scale",
            Self::Rotate => "rotate",
            Self::Free => "free",
            Self::Skew => "skew",
            Self::Distort => "distort",
            Self::Perspective => "perspective",
        }
    }

    #[cfg(test)]
    /// The mode named `id`.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.id() == id)
    }

    /// What people read.
    #[must_use]
    pub fn label(self) -> String {
        match self {
            Self::ScaleRotate => tr!("scale-rotate"),
            Self::Scale => tr!("scale"),
            Self::Rotate => tr!("rotate"),
            Self::Free => tr!("free-transform"),
            Self::Skew => tr!("skew"),
            Self::Distort => tr!("distort"),
            Self::Perspective => tr!("perspective"),
        }
    }

    /// `true` if its corners move one by one (the box stops being a
    /// rotated rectangle).
    #[must_use]
    pub const fn frees_corners(self) -> bool {
        matches!(
            self,
            Self::Free | Self::Skew | Self::Distort | Self::Perspective
        )
    }
}

/// `quad` with corner `corner` (0 top left, then clockwise) dragged to
/// `to` in `mode`, scaling about `pivot` where the mode scales. `keep`
/// keeps the shape where the mode would let it change (Shift in Scale).
#[must_use]
pub fn drag_corner(
    quad: &Quad,
    mode: Mode,
    corner: usize,
    to: [f32; 2],
    pivot: [f32; 2],
    keep: bool,
) -> Quad {
    let corner = corner % 4;
    let mut out = *quad;
    let from = quad[corner];
    match mode {
        Mode::Free | Mode::Distort => out[corner] = to,
        Mode::Rotate => {
            let angle = drag_angle(pivot, from, to, 0.0);
            out = turned(quad, pivot, angle);
        }
        Mode::ScaleRotate | Mode::Scale => {
            // Scale along the box's own sides, about the pivot.
            let across = sub(quad[1], quad[0]);
            let down = sub(quad[3], quad[0]);
            let (ua, ud) = (unit(across), unit(down));
            let (before, after) = (sub(from, pivot), sub(to, pivot));
            let ratio = |axis: [f32; 2]| {
                let was = dot(before, axis);
                if was.abs() < 1e-4 {
                    1.0
                } else {
                    dot(after, axis) / was
                }
            };
            let (mut sx, mut sy) = (ratio(ua), ratio(ud));
            if keep {
                let both = if sx.abs() > sy.abs() { sx } else { sy };
                (sx, sy) = (both, both);
            }
            out = quad.map(|point| {
                let d = sub(point, pivot);
                let (along, downward) = (dot(d, ua) * sx, dot(d, ud) * sy);
                [
                    pivot[0] + ua[0] * along + ud[0] * downward,
                    pivot[1] + ua[1] * along + ud[1] * downward,
                ]
            });
        }
        Mode::Skew => {
            // The corner and its neighbour along the top or bottom edge
            // slide together along that edge.
            let partner = [1, 0, 3, 2][corner];
            let edge = unit(sub(quad[partner], quad[corner]));
            let along = dot(sub(to, from), edge);
            for at in [corner, partner] {
                out[at] = [quad[at][0] + edge[0] * along, quad[at][1] + edge[1] * along];
            }
        }
        Mode::Perspective => {
            // The corner goes along its edge; the one across the edge goes
            // the other way, as far.
            let partner = [1, 0, 3, 2][corner];
            let edge = unit(sub(quad[partner], quad[corner]));
            let along = dot(sub(to, from), edge);
            out[corner] = [from[0] + edge[0] * along, from[1] + edge[1] * along];
            out[partner] = [
                quad[partner][0] - edge[0] * along,
                quad[partner][1] - edge[1] * along,
            ];
        }
    }
    out
}

// ----- Mesh lattice --------------------------------------------------------
//
// Mesh Transformation's lattice: a grid of points, each dragged on its own.

/// Mesh Transformation's lattice: a grid of points over the piece, a
/// chosen number across and down, each dragged on its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Lattice {
    /// Points across, at least 2.
    pub columns: usize,
    /// Points down, at least 2.
    pub rows: usize,
    /// Where each point started, row by row.
    pub from: Vec<[f32; 2]>,
    /// Where each point is now.
    pub to: Vec<[f32; 2]>,
}

impl Lattice {
    /// The most points either way.
    pub const MOST: usize = 33;

    /// A `columns` by `rows` lattice of points (clamped to 2 to
    /// [`Self::MOST`]) spread evenly over `[x0, y0, x1, y1]`.
    #[must_use]
    pub fn over([x0, y0, x1, y1]: [f32; 4], columns: usize, rows: usize) -> Self {
        let (columns, rows) = (columns.clamp(2, Self::MOST), rows.clamp(2, Self::MOST));
        let from: Vec<[f32; 2]> = (0..rows)
            .flat_map(|row| (0..columns).map(move |column| (column, row)))
            .map(|(column, row)| {
                [
                    x0 + (x1 - x0) * column as f32 / (columns - 1) as f32,
                    y0 + (y1 - y0) * row as f32 / (rows - 1) as f32,
                ]
            })
            .collect();
        Self {
            columns,
            rows,
            to: from.clone(),
            from,
        }
    }

    #[cfg(test)]
    /// Moves point `(column, row)` to `to`.
    pub fn drag(&mut self, column: usize, row: usize, to: [f32; 2]) -> bool {
        if column >= self.columns || row >= self.rows {
            return false;
        }
        self.to[row * self.columns + column] = to;
        true
    }

    /// `source` (RGBA8, `width` by `height`) bent by the lattice.
    #[must_use]
    pub fn apply(&self, source: &[u8], width: u32, height: u32) -> Vec<u8> {
        if self.from == self.to {
            return source.to_vec();
        }
        crate::warp::lattice(
            source,
            width,
            height,
            [self.columns, self.rows],
            &self.from,
            &self.to,
            crate::warp::Interpolation::Smooth,
        )
    }
}

// ----- Sampling ------------------------------------------------------------
//
// How a transform samples the piece it moves: nearest, smooth (bilinear)
// or bicubic.

/// How a transform samples the piece it moves (Interpolation method):
/// each pixel of the result reads the piece between its pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Interpolation {
    /// The nearest pixel: hard edges, every pixel whole, for pixel art
    /// and line art that must stay crisp.
    Nearest,
    /// Between the four nearest pixels (bilinear): smooth.
    #[default]
    Smooth,
    /// Between the sixteen nearest pixels (bicubic): smooth and sharper
    /// where a picture is scaled up.
    Bicubic,
}

impl Interpolation {
    /// Every choice, in Tool Property's order.
    pub const ALL: [Self; 3] = [Self::Nearest, Self::Smooth, Self::Bicubic];

    #[cfg(test)]
    /// Its stable name in saved settings.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Nearest => "nearest",
            Self::Smooth => "smooth",
            Self::Bicubic => "bicubic",
        }
    }

    #[cfg(test)]
    /// The choice saved as `id`, if it is one.
    #[must_use]
    pub fn of_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|choice| choice.id() == id)
    }

    /// The pixel of `source` (`width` by `height`, straight RGBA8) at
    /// `x`, `y` (pixel centres at halves), transparent outside it.
    #[must_use]
    pub fn sample(self, source: &[u8], width: u32, height: u32, x: f32, y: f32) -> [u8; 4] {
        match self {
            Self::Smooth => crate::warp::sample(source, width, height, x, y),
            Self::Nearest => {
                let (nx, ny) = (x.floor(), y.floor());
                if nx < 0.0 || ny < 0.0 || nx >= width as f32 || ny >= height as f32 {
                    return [0; 4];
                }
                let at = ((ny as u32 * width + nx as u32) * 4) as usize;
                [source[at], source[at + 1], source[at + 2], source[at + 3]]
            }
            Self::Bicubic => bicubic(source, width, height, x, y),
        }
    }
}

// ----- Pixel work ----------------------------------------------------------
//
// The pixel work: lifting a piece off a layer, and placing it on a quad.
// The only code that writes transformed pixels.

#[cfg(test)]
/// `rest` (the layer without the piece, `width` by `height`) with `piece`
/// (`size` pixels) laid over it on `quad`, straight RGBA8, sampled
/// smoothly.
#[must_use]
pub fn place(
    rest: &[u8],
    width: u32,
    height: u32,
    piece: &[u8],
    size: [u32; 2],
    quad: &Quad,
) -> Vec<u8> {
    place_with(
        rest,
        width,
        height,
        piece,
        size,
        quad,
        Interpolation::Smooth,
    )
}

// ----- A transform in progress ---------------------------------------------
//
// A transform in progress: the box (`quad`), flips and turns, reset, how
// the ghost keeps up (`tune`), and the pixels the box puts (`render`).

// ----- Beginning -----------------------------------------------------------
//
// Beginning a transform: which layers it takes, and their pixels lifted
// off (the one place the layers' pixels are read).

// ----- Pointer input -------------------------------------------------------
//
// Pointer input on the box: which handle a press grabbed
// (`transform_press`), a drag of a given handle starting (`begin_drag`),
// and the drag itself (`transform_drag`).

// ----- OK and Cancel -------------------------------------------------------
//
// Ending a transform: OK writes the pixels once as one undo step (the
// layer grows when the result leaves it), Cancel puts the layers back.

// ----- Frame grips ---------------------------------------------------------
//
// How a frame with handles is grabbed and dragged. The transform's box
// works this way, and the camera's and the light table's frames reuse it.

/// What a press on a frame with handles grabbed (the camera's, the light
/// table's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FrameGrip {
    /// Inside, or anywhere that is not a handle: moves it.
    Inside,
    /// A corner, 0 top left, then clockwise: scales it.
    Corner(usize),
    /// The middle of an edge, 0 top, then clockwise: scales it.
    Edge(usize),
    /// The handle on its stalk, or outside it: turns it.
    Turn,
    /// Its centre of rotation (the light table's): moves that centre.
    Centre,
}

// ----- Drawing each frame --------------------------------------------------
//
// What the transform shows over the canvas each frame: the ghost, the
// box and its handles or the lattice, the launcher under the box, and
// Enter and Esc. The settings are in `settings`.

// ----- Tests -----------------------------------------------------------------

#[cfg(test)]
#[path = "test_transform_ui.rs"]
mod tests;
