//! Rulers, as in Clip Studio Paint: special rulers
//! (parallel lines, radial lines, concentric circles), the symmetrical
//! ruler, and the omni ruler (a line that becomes a horizon with lines to
//! vanishing points).
//! Each is kept on the picture as text, so it undoes, saves and opens
//! again with it.
//!
//! A stroke follows them while snapping is on (Snap to Ruler for the
//! curve, figure, pen and omni rulers, Snap to Special Ruler for the
//! special ones): once the pen has moved a little, the guide through where
//! it began that runs most like the pen is chosen, and every point after is
//! put on it. A free omni ruler's lines are instanced copies, and a stroke
//! follows the one nearest where it begins.

use sue_core::txn::SetProperty;
use sue_core::{Arena, EntityId, Value};
use sue_draw::{Cubic, FittedLine, Vec2, fit_trace};

use crate::doc::Edit;

#[path = "turn_omni_ruler.rs"]
mod omni;
pub use omni::{CopyKind, Instance as OmniInstance, MAX_COPIES, Omni};

/// The symmetrical ruler: its center and angle (radians), `x,y,angle`.
pub const SYMMETRY: &str = "ruler.symmetry";
/// Curve, figure and pen rulers: paths joined by `|`, each `o:` (open) or
/// `c:` (closed) and its points `x,y x,y ...`.
pub const PATHS: &str = "ruler.paths";
/// The omni ruler: its lines, horizon and lock ([`Omni::to_text`]).
pub const OMNI: &str = "ruler.omni";
/// Every ruler a picture keeps.
pub const ALL: [&str; 3] = [SYMMETRY, PATHS, OMNI];
/// The rulers move with the layer they belong to (`Bool`; Link Ruler to
/// Layer).
pub const LINK_LAYER: &str = "ruler.link_layer";
/// Where the rulers' layer was when they were linked to it, `x,y`: they
/// show moved by how far it has moved since.
pub const ANCHOR: &str = "ruler.anchor";

/// A ruler along a path: a curve ruler, a figure ruler or one drawn with
/// the ruler pen (picture pixels).
#[derive(Clone, Debug, PartialEq)]
pub struct Path {
    /// Its points, close enough together to follow.
    pub points: Vec<[f32; 2]>,
    /// The last point joins the first.
    pub closed: bool,
}

/// How far a ruler's points may stray from its vector line (picture
/// pixels).
const TRACE_TOL: f32 = 0.05;

/// How closely the ruler pen's line is fitted (picture pixels).
const PEN_TOL: f32 = 1.0;

/// The handle length of a cubic quarter circle, as a share of the radius.
const QUARTER: f32 = 0.552_284_8;

fn vector([x, y]: [f32; 2]) -> Vec2 {
    Vec2::new(x, y)
}

/// The open path along `line`, a line of `sue-draw`.
fn along(line: &FittedLine) -> Path {
    let first = line.knots().first().map(|knot| knot.pos);
    let rest = line.polyline(TRACE_TOL).into_iter().map(|(_, _, b, _)| b);
    Path {
        points: first.into_iter().chain(rest).map(|p| [p.x, p.y]).collect(),
        closed: false,
    }
}

impl Path {
    /// A Bezier curve ruler: from the first of `points` to the last, the
    /// ones between pulling it (one for a quadratic curve, two for a
    /// cubic). Any other count is a curve through them.
    #[must_use]
    pub fn bezier(points: &[[f32; 2]]) -> Self {
        let p = match *points {
            [a, b, c] => {
                let (a, b, c) = (vector(a), vector(b), vector(c));
                [a, a + (b - a) * (2.0 / 3.0), c + (b - c) * (2.0 / 3.0), c]
            }
            [a, b, c, d] => [vector(a), vector(b), vector(c), vector(d)],
            _ => return Self::curve(points),
        };
        let cubic = Cubic { p, r: [0.5; 2] };
        Self {
            points: std::iter::once(p[0])
                .chain(cubic.trace(TRACE_TOL))
                .map(|p| [p.x, p.y])
                .collect(),
            closed: false,
        }
    }

    /// A curve ruler through `points`: the smooth vector line with a knot
    /// at each.
    #[must_use]
    pub fn curve(points: &[[f32; 2]]) -> Self {
        along(&FittedLine::through(points.iter().copied().map(vector)))
    }

    /// The ruler pen's ruler: `points` fitted as the Pictor fits a stroke.
    #[must_use]
    pub fn pen(points: &[[f32; 2]]) -> Self {
        let traced: Vec<Vec2> = points.iter().copied().map(vector).collect();
        Self {
            points: fit_trace(&traced, PEN_TOL).into_iter().map(|p| [p.x, p.y]).collect(),
            closed: false,
        }
    }

    /// A figure ruler: the rectangle or (with `ellipse`) the ellipse in the
    /// box from `a` to `b`.
    #[must_use]
    pub fn figure(a: [f32; 2], b: [f32; 2], ellipse: bool) -> Self {
        let (min, max) = (
            [a[0].min(b[0]), a[1].min(b[1])],
            [a[0].max(b[0]), a[1].max(b[1])],
        );
        let points = if ellipse {
            let c = Vec2::new((min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0);
            let (rx, ry) = ((max[0] - min[0]) / 2.0, (max[1] - min[1]) / 2.0);
            // Four quarters, from the right, each a cubic of the engine.
            let ends = [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]];
            let place = |[x, y]: [f32; 2]| Vec2::new(c.x + rx * x, c.y + ry * y);
            let mut points = vec![place(ends[0])];
            for k in 0..4 {
                let (from, to) = (ends[k], ends[(k + 1) % 4]);
                let cubic = Cubic {
                    p: [
                        place(from),
                        place([from[0] + to[0] * QUARTER, from[1] + to[1] * QUARTER]),
                        place([to[0] + from[0] * QUARTER, to[1] + from[1] * QUARTER]),
                        place(to),
                    ],
                    r: [0.5; 2],
                };
                points.extend(cubic.trace(TRACE_TOL));
            }
            // `closed` joins the last point to the first.
            points.pop();
            points.into_iter().map(|p| [p.x, p.y]).collect()
        } else {
            vec![min, [max[0], min[1]], max, [min[0], max[1]]]
        };
        Self {
            points,
            closed: true,
        }
    }

    fn text(&self) -> String {
        let points: Vec<String> = self
            .points
            .iter()
            .map(|[x, y]| format!("{x},{y}"))
            .collect();
        format!(
            "{}:{}",
            if self.closed { "c" } else { "o" },
            points.join(" ")
        )
    }

    fn from_text(text: &str) -> Option<Self> {
        let (kind, points) = text.split_once(':')?;
        let points: Vec<[f32; 2]> = points
            .split_whitespace()
            .map(|point| match numbers(point).as_slice() {
                &[x, y] => Some([x, y]),
                _ => None,
            })
            .collect::<Option<_>>()?;
        (points.len() >= 2).then_some(Self {
            points,
            closed: kind == "c",
        })
    }

    /// The segments to follow, the closing one too.
    fn segments(&self) -> impl Iterator<Item = ([f32; 2], [f32; 2])> + '_ {
        let closing = self
            .closed
            .then(|| (self.points[self.points.len() - 1], self.points[0]));
        self.points
            .windows(2)
            .map(|pair| (pair[0], pair[1]))
            .chain(closing)
    }

    /// The point of the path nearest `p`, and the direction there.
    fn nearest(&self, p: [f32; 2]) -> ([f32; 2], [f32; 2]) {
        let mut best = (self.points[0], [1.0, 0.0], f32::INFINITY);
        for (a, b) in self.segments() {
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let length = dx * dx + dy * dy;
            let t = if length > 0.0 {
                (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let at = [a[0] + dx * t, a[1] + dy * t];
            let away = distance(at, p);
            if away < best.2 {
                best = (at, unit([dx, dy]).unwrap_or([1.0, 0.0]), away);
            }
        }
        (best.0, best.1)
    }
}

fn numbers(text: &str) -> Vec<f32> {
    text.split(',')
        .filter_map(|value| value.trim().parse().ok())
        .collect()
}

/// `v` at length 1, or `None` when it has none.
fn unit([x, y]: [f32; 2]) -> Option<[f32; 2]> {
    let length = x.hypot(y);
    (length > 1e-4).then(|| [x / length, y / length])
}

fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// How many times a symmetrical ruler of `lines` turns around its middle;
/// Clip Studio Paint counts the mirrored lines among them.
#[must_use]
pub const fn turns(lines: u32, mirror: bool) -> u32 {
    let lines = if lines == 0 { 1 } else { lines };
    if mirror { lines.div_ceil(2) } else { lines }
}

/// Where two lines, each through two points, cross; `None` when they run
/// parallel (Add vanishing point).
#[must_use]
pub fn crossing([a, b]: [[f32; 2]; 2], [c, d]: [[f32; 2]; 2]) -> Option<[f32; 2]> {
    let (r, s) = ([b[0] - a[0], b[1] - a[1]], [d[0] - c[0], d[1] - c[1]]);
    let cross = r[0] * s[1] - r[1] * s[0];
    let scale = r[0].hypot(r[1]) * s[0].hypot(s[1]);
    if scale <= 0.0 || cross.abs() < scale * 1e-3 {
        return None;
    }
    let t = ((c[0] - a[0]) * s[1] - (c[1] - a[1]) * s[0]) / cross;
    Some([a[0] + r[0] * t, a[1] + r[1] * t])
}

/// A line, circle or path a stroke follows.
#[derive(Clone, Debug, PartialEq)]
pub enum Guide {
    /// The line through `origin` along `direction` (length 1).
    Line {
        /// A point on it.
        origin: [f32; 2],
        /// Its direction.
        direction: [f32; 2],
    },
    /// The circle around `center`, `radius` from it.
    Circle {
        /// Its middle.
        center: [f32; 2],
        /// Its radius.
        radius: f32,
    },
    /// A curve, figure or pen ruler.
    Path(Path),
}

impl Guide {
    /// The point of the guide nearest `p`.
    #[must_use]
    pub fn project(&self, p: [f32; 2]) -> [f32; 2] {
        match *self {
            Self::Line { origin, direction } => {
                let t = (p[0] - origin[0]) * direction[0] + (p[1] - origin[1]) * direction[1];
                [origin[0] + direction[0] * t, origin[1] + direction[1] * t]
            }
            Self::Circle { center, radius } => {
                let out = unit([p[0] - center[0], p[1] - center[1]]).unwrap_or([1.0, 0.0]);
                [center[0] + out[0] * radius, center[1] + out[1] * radius]
            }
            Self::Path(ref path) => path.nearest(p).0,
        }
    }

    /// How closely the guide at `at` runs along `toward` (length 1), 0 to 1.
    fn along(&self, at: [f32; 2], toward: [f32; 2]) -> f32 {
        let tangent = match *self {
            Self::Line { direction, .. } => Some(direction),
            Self::Circle { center, .. } => {
                unit([at[0] - center[0], at[1] - center[1]]).map(|out| [-out[1], out[0]])
            }
            Self::Path(ref path) => Some(path.nearest(at).1),
        };
        tangent.map_or(0.0, |[x, y]| (x * toward[0] + y * toward[1]).abs())
    }
}

/// A picture's rulers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rulers {
    /// The symmetrical ruler's center and angle.
    pub symmetry: Option<([f32; 2], f32)>,
    /// Curve, figure and pen rulers.
    pub paths: Vec<Path>,
    /// The omni ruler.
    pub omni: Option<Omni>,
}

impl Rulers {
    /// The rulers on `picture` where they show: moved with their layer
    /// since they were linked to it ([`link_shift`]).
    #[must_use]
    pub fn of(arena: &Arena, picture: EntityId) -> Self {
        let stored = Self::stored(arena, picture);
        let shift = link_shift(arena, picture);
        if shift == [0.0, 0.0] {
            stored
        } else {
            stored.shifted(shift)
        }
    }

    /// The rulers as `picture` keeps them, not moved with their layer.
    #[must_use]
    pub fn stored(arena: &Arena, picture: EntityId) -> Self {
        let Ok(entity) = arena.get_by_id(picture) else {
            return Self::default();
        };
        Self::read(|key| entity.property(key).and_then(Value::as_str))
    }

    /// The rulers `seen` while `editing` is the layer edited: none where
    /// their showing area leaves it out.
    #[must_use]
    pub fn seen(arena: &Arena, picture: EntityId, editing: Option<EntityId>) -> Self {
        if shown(arena, picture, editing) {
            Self::of(arena, picture)
        } else {
            Self::default()
        }
    }

    /// The rulers that `text` gives for each key.
    fn read<'t>(text: impl Fn(&str) -> Option<&'t str>) -> Self {
        Self {
            symmetry: text(SYMMETRY).and_then(|text| match numbers(text).as_slice() {
                &[x, y, angle] => Some(([x, y], angle)),
                _ => None,
            }),
            paths: text(PATHS)
                .map(|text| text.split('|').filter_map(Path::from_text).collect())
                .unwrap_or_default(),
            omni: text(OMNI).and_then(Omni::from_text),
        }
    }

    /// The rulers that hold only `text` under `key` (a ruler's text as it
    /// was before a drag).
    #[must_use]
    pub fn from_key_text(key: &str, text: Option<&str>) -> Self {
        Self::read(|wanted| if wanted == key { text } else { None })
    }

    /// `true` when there is no ruler.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The same rulers moved by `by` (into a layer's own pixels).
    #[must_use]
    pub fn shifted(&self, by: [f32; 2]) -> Self {
        let move_point = |[x, y]: [f32; 2]| [x + by[0], y + by[1]];
        Self {
            symmetry: self
                .symmetry
                .map(|(center, angle)| (move_point(center), angle)),
            paths: self
                .paths
                .iter()
                .map(|path| Path {
                    points: path.points.iter().copied().map(move_point).collect(),
                    closed: path.closed,
                })
                .collect(),
            omni: self.omni.as_ref().map(|omni| omni.shifted(by)),
        }
    }

    /// The handle of a ruler within `reach` of `p`, nearest first.
    #[must_use]
    pub fn handle_at(&self, p: [f32; 2], reach: f32) -> Option<Handle> {
        let mut handles: Vec<(Handle, [f32; 2])> = Vec::new();
        if let Some(omni) = &self.omni {
            for (i, j, at) in omni.intersections() {
                handles.push((Handle::OmniDot(i, j), at));
            }
            if omni.horizon.is_some() {
                for (index, line) in omni.lines.iter().enumerate() {
                    handles.push((Handle::OmniHorizon(index), line[0]));
                }
            } else {
                for (line, ends) in omni.lines.iter().enumerate() {
                    handles.push((Handle::OmniEnd(line, 0), ends[0]));
                    handles.push((Handle::OmniEnd(line, 1), ends[1]));
                }
            }
        }
        handles
            .into_iter()
            .map(|(handle, at)| (handle, distance(at, p)))
            .filter(|(_, away)| *away <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(handle, _)| handle)
    }

    /// The omni ruler's horizon when `p` is within `reach` of it: the
    /// handle a double-click takes up, to be dragged up or down.
    #[must_use]
    pub fn horizon_at(&self, p: [f32; 2], reach: f32) -> Option<Handle> {
        let height = self.omni.as_ref()?.horizon?;
        ((p[1] - height).abs() <= reach).then_some(Handle::Horizon)
    }

    /// The rulers with `handle` dragged to `to`. An omni ruler's vanishing
    /// point snaps onto another within `snap` (picture pixels).
    #[must_use]
    pub fn moved(&self, handle: Handle, to: [f32; 2], snap: f32) -> Self {
        let mut out = self.clone();
        match handle {
            Handle::OmniDot(i, j) => {
                out.omni = out.omni.as_ref().map(|omni| omni.dot_moved(i, j, to));
            }
            Handle::OmniEnd(line, end) => {
                out.omni = out.omni.as_ref().map(|omni| omni.end_moved(line, end, to));
            }
            Handle::OmniHorizon(index) => {
                out.omni = out.omni.as_ref().map(|omni| omni.vanishing_moved(index, to[0], snap));
            }
            Handle::Horizon => {
                out.omni = out.omni.as_ref().map(|omni| omni.horizon_dragged(to[1]));
            }
        }
        out
    }

    /// These rulers with a free omni ruler instanced as `copies` of `kind`.
    #[must_use]
    pub fn instanced(mut self, copies: u32, kind: CopyKind) -> Self {
        self.omni = self.omni.map(|omni| omni.with_copies(copies, kind));
        self
    }

    /// The text `key` holds for these rulers (`None` when there is none).
    #[must_use]
    pub fn text(&self, key: &str) -> Option<String> {
        match key {
            SYMMETRY => self
                .symmetry
                .map(|([x, y], angle)| format!("{x},{y},{angle}")),
            PATHS => (!self.paths.is_empty()).then(|| {
                self.paths
                    .iter()
                    .map(Path::text)
                    .collect::<Vec<_>>()
                    .join("|")
            }),
            OMNI => self.omni.as_ref().map(Omni::to_text),
            _ => None,
        }
    }
}

/// How far `picture`'s rulers show from where they are kept: how far the
/// layer they belong to has moved since Link Ruler to Layer linked them
/// (nothing while they are not linked).
#[must_use]
pub fn link_shift(arena: &Arena, picture: EntityId) -> [f32; 2] {
    let Ok(entity) = arena.get_by_id(picture) else {
        return [0.0, 0.0];
    };
    let linked = entity
        .property(LINK_LAYER)
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let owner = entity.property(LAYER).and_then(Value::as_entity);
    let (true, Some(owner)) = (linked, owner) else {
        return [0.0, 0.0];
    };
    let Ok(layer) = arena.get_by_id(owner) else {
        return [0.0, 0.0];
    };
    let now = sue_model::picture::LayerStyle::of(layer).offset;
    let anchor = entity
        .property(ANCHOR)
        .and_then(Value::as_str)
        .map(numbers)
        .and_then(|values| match values.as_slice() {
            &[x, y] => Some([x, y]),
            _ => None,
        })
        .unwrap_or([0.0, 0.0]);
    [now[0] as f32 - anchor[0], now[1] as f32 - anchor[1]]
}

/// `true` while `picture`'s rulers move with their layer (Link Ruler to
/// Layer).
#[must_use]
pub fn layer_linked(arena: &Arena, picture: EntityId) -> bool {
    flag(arena, picture, LINK_LAYER)
}

fn flag(arena: &Arena, picture: EntityId, key: &str) -> bool {
    arena
        .get_by_id(picture)
        .ok()
        .and_then(|entity| entity.property(key))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// The edit that sets `key` of `picture` to `text`, a ruler where it
/// shows ([`Rulers::of`]): kept where that is before the rulers moved
/// with their layer, so it shows where it was laid. Named `label`.
#[must_use]
pub fn edit_shown(
    arena: &Arena,
    picture: EntityId,
    key: &str,
    text: Option<String>,
    label: &str,
) -> Edit {
    edit(picture, key, kept_text(arena, picture, key, text), label)
}

/// `text`, ruler `key` where it shows, as `picture` keeps it: moved back
/// by how far the rulers' layer moved since they were linked to it.
#[must_use]
pub fn kept_text(
    arena: &Arena,
    picture: EntityId,
    key: &str,
    text: Option<String>,
) -> Option<String> {
    let shift = link_shift(arena, picture);
    match text {
        Some(text) if shift != [0.0, 0.0] => {
            Rulers::read(|wanted| (wanted == key).then_some(text.as_str()))
                .shifted([-shift[0], -shift[1]])
                .text(key)
                .or(Some(text))
        }
        other => other,
    }
}

/// The edit that links `picture`'s rulers to their layer (`on`) or
/// unlinks them, named `label`; the rulers stay where they show. Linked
/// with no layer of their own, they take `current`. `None` when there is
/// no such layer.
#[must_use]
pub fn link_layer_edit(
    arena: &Arena,
    picture: EntityId,
    on: bool,
    current: Option<EntityId>,
    label: &str,
) -> Option<Edit> {
    let entity = arena.get_by_id(picture).ok()?;
    if on {
        let owner = entity
            .property(LAYER)
            .and_then(Value::as_entity)
            .filter(|owner| arena.get_by_id(*owner).is_ok())
            .or(current)?;
        let at = sue_model::picture::LayerStyle::of(arena.get_by_id(owner).ok()?).offset;
        let mut out = Edit::new(label)
            .then(SetProperty::new(picture, LINK_LAYER, true))
            .then(SetProperty::new(
                picture,
                ANCHOR,
                format!("{},{}", at[0], at[1]),
            ));
        if entity.property(LAYER).and_then(Value::as_entity) != Some(owner) {
            out = out.then(SetProperty::new(picture, LAYER, Value::Entity(owner)));
        }
        return Some(out);
    }
    // The rulers kept where they show now, then no link.
    let shown = Rulers::of(arena, picture);
    let mut out = Edit::new(label);
    if link_shift(arena, picture) != [0.0, 0.0] {
        for key in ALL {
            if let Some(text) = shown.text(key) {
                out = out.then(SetProperty::new(picture, key, text));
            }
        }
    }
    Some(
        out.then(SetProperty::remove(picture, LINK_LAYER))
            .then(SetProperty::remove(picture, ANCHOR)),
    )
}

/// A part of a ruler that can be dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    /// Where two of an omni ruler's lines cross, by the two lines.
    OmniDot(usize, usize),
    /// One end of an omni ruler's line: the line, then the end.
    OmniEnd(usize, usize),
    /// A vanishing point: one of an omni ruler's lines' handles on its horizon.
    OmniHorizon(usize),
    /// The omni ruler's horizon itself, dragged up or down.
    Horizon,
}

impl Handle {
    /// The picture property it changes.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::OmniDot(..) | Self::OmniEnd(..) | Self::OmniHorizon(_) | Self::Horizon => OMNI,
        }
    }
}

/// The layer the rulers belong to (`Entity`); none: the whole picture.
pub const LAYER: &str = "ruler.layer";
/// Where the rulers show ([`ShowRange::id`], `Text`); none: everywhere.
pub const RANGE: &str = "ruler.range";

/// Where a picture's rulers show and guide strokes, as Clip Studio
/// Paint's ruler show range: by the layer they belong to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ShowRange {
    /// While any layer is edited.
    #[default]
    AllLayers,
    /// While a layer in the same folder as the ruler's layer is edited.
    SameFolder,
    /// Only while the ruler's own layer is edited.
    EditingLayer,
}

impl ShowRange {
    /// Every choice, in the menu's order.
    pub const ALL: [Self; 3] = [Self::AllLayers, Self::SameFolder, Self::EditingLayer];

    /// Its stable name in saved pictures.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::AllLayers => "all_layers",
            Self::SameFolder => "same_folder",
            Self::EditingLayer => "editing_layer",
        }
    }

    /// The choice named `id`.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|range| range.id() == id)
    }

    /// What people read.
    #[must_use]
    pub fn label(self) -> String {
        match self {
            Self::AllLayers => tr!("ruler-show-in-all-layers"),
            Self::SameFolder => tr!("ruler-show-in-same-folder"),
            Self::EditingLayer => tr!("ruler-show-when-editing-target"),
        }
    }

    /// Where `picture`'s rulers show (everywhere when it says nothing, as
    /// every picture made before the show range).
    #[must_use]
    pub fn of(arena: &Arena, picture: EntityId) -> Self {
        arena
            .get_by_id(picture)
            .ok()
            .and_then(|entity| entity.property(RANGE))
            .and_then(Value::as_str)
            .and_then(Self::from_id)
            .unwrap_or_default()
    }

    /// The edit that sets `picture`'s rulers to belong to `layer` and show
    /// as `self` says, named `label`; one undo step.
    #[must_use]
    pub fn edit(self, picture: EntityId, layer: Option<EntityId>, label: &str) -> Edit {
        let range = match self {
            Self::AllLayers => SetProperty::remove(picture, RANGE),
            other => SetProperty::new(picture, RANGE, other.id()),
        };
        Edit::new(label).then(range).then(match layer {
            Some(layer) => SetProperty::new(picture, LAYER, Value::Entity(layer)),
            None => SetProperty::remove(picture, LAYER),
        })
    }
}

/// `true` if `picture`'s rulers show (and guide strokes) while `editing`
/// is the layer being edited.
#[must_use]
pub fn shown(arena: &Arena, picture: EntityId, editing: Option<EntityId>) -> bool {
    let owner = arena
        .get_by_id(picture)
        .ok()
        .and_then(|entity| entity.property(LAYER))
        .and_then(Value::as_entity);
    let Some(owner) = owner else {
        return true;
    };
    match ShowRange::of(arena, picture) {
        ShowRange::AllLayers => true,
        ShowRange::EditingLayer => editing == Some(owner),
        ShowRange::SameFolder => editing.is_some_and(|editing| {
            crate::doc::folder_of(arena, editing) == crate::doc::folder_of(arena, owner)
        }),
    }
}

/// The edit that sets `key` of `picture` to `value`, or takes it away for
/// `None`, named `label`.
#[must_use]
pub fn edit(picture: EntityId, key: &str, value: Option<String>, label: &str) -> Edit {
    Edit::new(label).then(match value {
        Some(value) => SetProperty::new(picture, key, value),
        None => SetProperty::remove(picture, key),
    })
}

/// A stroke following rulers: still choosing its guide, then on it.
#[derive(Clone, Debug, PartialEq)]
pub enum Snap {
    /// Waiting for the pen to move from `start` to choose among `guides`.
    Choosing {
        /// Where the stroke began.
        start: [f32; 2],
        /// The guides through it.
        guides: Vec<Guide>,
    },
    /// Following its guide.
    On(Guide),
}

impl Snap {
    /// A stroke beginning at `start` (layer pixels, the layer at
    /// `offset`) within `reach` of a line of the grid every `step`
    /// picture pixels follows that line (View, Snap to Grid); near a
    /// crossing it goes along whichever line the pen heads down.
    #[must_use]
    pub fn grid(start: [f32; 2], offset: [f32; 2], step: f32, reach: f32) -> Option<Self> {
        if step <= 0.0 {
            return None;
        }
        let picture = [start[0] + offset[0], start[1] + offset[1]];
        let near = |value: f32| (value / step).round() * step;
        let (x, y) = (near(picture[0]), near(picture[1]));
        let mut guides = Vec::new();
        if (picture[0] - x).abs() <= reach {
            guides.push(Guide::Line {
                origin: [x - offset[0], start[1]],
                direction: [0.0, 1.0],
            });
        }
        if (picture[1] - y).abs() <= reach {
            guides.push(Guide::Line {
                origin: [start[0], y - offset[1]],
                direction: [1.0, 0.0],
            });
        }
        match guides.len() {
            0 => None,
            1 => guides.pop().map(Self::On),
            _ => Some(Self::Choosing { start, guides }),
        }
    }

    /// A stroke beginning at `start` following `rulers`: the curve, figure
    /// and pen rulers with `ruler` on when it starts within `reach` of one,
    /// then a free omni ruler's nearest instanced line, also with `ruler`
    /// on; the special ones with `special` on. `None` when there is nothing
    /// to follow.
    #[must_use]
    pub fn begin(
        rulers: &Rulers,
        start: [f32; 2],
        ruler: bool,
        reach: f32,
    ) -> Option<Self> {
        if ruler {
            // The nearest curve, figure or pen ruler the stroke starts on.
            let near = rulers
                .paths
                .iter()
                .map(|path| (path, distance(path.nearest(start).0, start)))
                .filter(|(_, away)| *away <= reach)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((path, _)) = near {
                return Some(Self::On(Guide::Path(path.clone())));
            }
            // A quad: toward whichever vanishing point the pen heads for.
            if let Some(omni) = &rulers.omni {
                let mut guides: Vec<Guide> = omni
                    .quad_directions(start)
                    .into_iter()
                    .map(|direction| Guide::Line {
                        origin: start,
                        direction,
                    })
                    .collect();
                match guides.len() {
                    0 => {}
                    1 => return guides.pop().map(Self::On),
                    _ => return Some(Self::Choosing { start, guides }),
                }
            }
            // A free omni ruler's nearest line or circle, of its copies.
            if let Some(omni) = &rulers.omni
                && let Some(instance) = omni.nearest_instance(start)
            {
                let guide = match instance {
                    OmniInstance::Line([a, b]) => unit([b[0] - a[0], b[1] - a[1]]).map(|direction| {
                        Guide::Line {
                            origin: a,
                            direction,
                        }
                    }),
                    OmniInstance::Circle { center, radius } => Some(Guide::Circle { center, radius }),
                };
                if let Some(guide) = guide {
                    return Some(Self::On(guide));
                }
            }
        }
        None
    }

    /// `p` on the guide, choosing the guide once the pen is `reach` from
    /// where it began; `None` while it is still choosing.
    pub fn follow(&mut self, p: [f32; 2], reach: f32) -> Option<[f32; 2]> {
        match self {
            Self::On(guide) => Some(guide.project(p)),
            Self::Choosing { start, guides } => {
                let toward = unit([p[0] - start[0], p[1] - start[1]])
                    .filter(|_| distance(p, *start) >= reach)?;
                let at = *start;
                let guide = guides
                    .iter()
                    .max_by(|a, b| a.along(at, toward).total_cmp(&b.along(at, toward)))?
                    .clone();
                let on = guide.project(p);
                *self = Self::On(guide);
                Some(on)
            }
        }
    }

    /// `p` on the guide once there is one.
    #[must_use]
    pub fn project(&self, p: [f32; 2]) -> [f32; 2] {
        match self {
            Self::On(guide) => guide.project(p),
            Self::Choosing { .. } => p,
        }
    }

    /// `true` once the guide is chosen.
    #[must_use]
    pub const fn chosen(&self) -> bool {
        matches!(self, Self::On(_))
    }
}

#[cfg(test)]
#[path = "guide_strokes_with_rulers_check_behavior.rs"]
mod tests;
