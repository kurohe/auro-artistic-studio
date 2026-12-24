//! The omni ruler, which turns as the pen lays more of it. The first
//! stroke is a line that runs on past both its ends, as the linear
//! ruler's does; its two ends are its handles. A second stroke that
//! crosses it lays a flat horizon across the picture. From then on every
//! line runs from its vanishing point, a handle on that horizon, to its
//! far end. Where two lines cross is an intersection: a dot that shows
//! but is not dragged. A vanishing point slides along the horizon, turning
//! its lines about their far ends. One dragged onto another merges with
//! it, and merged vanishing points move as one. The horizon itself is
//! dragged up or down: each vanishing point keeps its place across and
//! moves only up or down with it, the intersections stay where they are,
//! and each line turns to run from its vanishing point to its intersection.
//! 
//!
//! With Perspective off the ruler is free instead: every stroke is a line
//! with two ends, each a handle, and there is no horizon, vanishing point
//! or intersection. Each free line is laid as a number of instanced copies
//! (Line copies), as a parallel, radial or concentric set, one of the
//! Special Ruler's three kinds; a stroke that is drawn near them follows
//! the one nearest where it begins.

use super::{crossing, distance, numbers, unit};

/// How near two positions count as the same place (picture pixels).
const SAME_PLACE: f32 = 0.5;

/// The most instanced copies a free line is laid as.
pub const MAX_COPIES: u32 = 32;

/// How a free line's copies are laid: three kinds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CopyKind {
    /// Copies across the line, one line's length apart.
    #[default]
    Parallel,
    /// Lines through the line's first end, the stroke first, each a
    /// count-th of a half turn from the last: a fan of
    /// lines.
    Radial,
    /// Circles about the line's first end, the line's length apart, the
    /// stroke's own circle first.
    Concentric,
}

impl CopyKind {
    /// The kinds, in the order the tool property lists them.
    pub const NAMES: [&'static str; 3] = ["Parallel line", "Radial line", "Concentric circle"];

    /// The kind at `index` of [`Self::NAMES`] (anything past the last is
    /// the last).
    #[must_use]
    pub const fn from_index(index: u8) -> Self {
        match index {
            0 => Self::Parallel,
            1 => Self::Radial,
            _ => Self::Concentric,
        }
    }

    /// Its place in [`Self::NAMES`].
    #[must_use]
    pub const fn index(self) -> u8 {
        match self {
            Self::Parallel => 0,
            Self::Radial => 1,
            Self::Concentric => 2,
        }
    }
}

/// One line or circle a free ruler shows and a stroke can follow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Instance {
    /// A line through two points (picture pixels).
    Line([[f32; 2]; 2]),
    /// A circle about `center`, `radius` from it.
    Circle {
        /// Its middle.
        center: [f32; 2],
        /// Its radius.
        radius: f32,
    },
}

/// Where an omni ruler is in its making.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// One line, as a linear ruler.
    Line,
    /// A horizon and lines crossing each other.
    Perspective,
}

/// An omni ruler (picture pixels).
#[derive(Clone, Debug, PartialEq)]
pub struct Omni {
    /// One line while it is a linear ruler. Once there is a horizon, as
    /// many as were laid: each runs from its vanishing point on the horizon
    /// (its first end) to its far end (its second).
    pub lines: Vec<[[f32; 2]; 2]>,
    /// The horizon's height: a flat line across the picture through every
    /// vanishing point.
    pub horizon: Option<f32>,
    /// Free lines: each stroke is a line with two ends, with no horizon.
    pub free: bool,
    /// Quads in perspective: every four lines are one quad's top, right,
    /// bottom and left edges, each running from one corner to the next.
    pub quad: bool,
    /// Free lines: how many instanced copies each line is laid as, the
    /// line itself among them (1 is just the line).
    pub copies: u32,
    /// Free lines: how the copies are laid.
    pub kind: CopyKind,
}

impl Omni {
    fn empty() -> Self {
        Self {
            lines: Vec::new(),
            horizon: None,
            free: false,
            quad: false,
            copies: 1,
            kind: CopyKind::Parallel,
        }
    }

    /// The stage the ruler is at.
    #[must_use]
    pub fn stage(&self) -> Stage {
        match self.horizon {
            Some(_) => Stage::Perspective,
            None => Stage::Line,
        }
    }

    /// Every intersection: where two lines cross, by the two lines' places
    /// in [`Self::lines`] (the lower first), and where.
    #[must_use]
    pub fn intersections(&self) -> Vec<(usize, usize, [f32; 2])> {
        let mut out = Vec::new();
        // A quad's corners are its handles, and its vanishing points follow.
        if self.free || self.quad {
            return out;
        }
        for i in 0..self.lines.len() {
            for j in i + 1..self.lines.len() {
                if let Some(at) = crossing(self.lines[i], self.lines[j]) {
                    // Lines merged at one vanishing point cross on the horizon,
                    // at that point: an intersection there is not one.
                    if self
                        .horizon
                        .is_some_and(|height| (at[1] - height).abs() <= SAME_PLACE)
                    {
                        continue;
                    }
                    out.push((i, j, at));
                }
            }
        }
        out
    }

    /// `this` with one more quad, filling the box dragged from `a` to `b`,
    /// its corners ready to be dragged into perspective. A ruler that is
    /// not made of quads is not carried on.
    #[must_use]
    pub fn with_quad(this: Option<&Self>, a: [f32; 2], b: [f32; 2]) -> Self {
        let (left, right) = (a[0].min(b[0]), a[0].max(b[0]));
        let (top, bottom) = (a[1].min(b[1]), a[1].max(b[1]));
        let corners = [[left, top], [right, top], [right, bottom], [left, bottom]];
        let mut out = this
            .filter(|omni| omni.quad)
            .cloned()
            .unwrap_or_else(Self::empty);
        out.quad = true;
        out.lines
            .extend((0..4).map(|i| [corners[i], corners[(i + 1) % 4]]));
        out
    }

    /// Each quad as a ruler of its own, in the order they were laid.
    #[must_use]
    pub fn quads(&self) -> Vec<Self> {
        if !self.quad {
            return Vec::new();
        }
        self.lines
            .as_chunks::<4>()
            .0
            .iter()
            .map(|edges| Self {
                lines: edges.to_vec(),
                ..self.clone()
            })
            .collect()
    }

    /// The quad a stroke from `p` goes by: the newest one around it, or else
    /// the one with the nearest corner.
    fn quad_at(&self, p: [f32; 2]) -> Option<Self> {
        let around = |quad: &Self| {
            // A ray to the right of `p` crosses the outline an odd number of times.
            let crossed = quad.lines.iter().filter(|[a, b]| {
                (a[1] > p[1]) != (b[1] > p[1])
                    && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
            });
            crossed.count() % 2 == 1
        };
        let away = |quad: &Self| {
            quad.lines
                .iter()
                .map(|[a, _]| distance(*a, p))
                .fold(f32::INFINITY, f32::min)
        };
        let quads = self.quads();
        quads
            .iter()
            .rev()
            .find(|quad| around(quad))
            .or_else(|| quads.iter().min_by(|a, b| away(a).total_cmp(&away(b))))
            .cloned()
    }

    /// Where a quad's opposite edges converge: top with bottom, then right
    /// with left. `None` for a pair that runs parallel.
    #[must_use]
    pub fn vanishing_points(&self) -> [Option<[f32; 2]>; 2] {
        match self.lines.as_slice() {
            &[top, right, bottom, left] if self.quad => {
                [crossing(top, bottom), crossing(right, left)]
            }
            _ => [None, None],
        }
    }

    /// The horizon a quad predicts, as two points on it: through both
    /// vanishing points. With only one, through it along the other pair of
    /// edges (which are parallel). `None` while neither pair converges.
    #[must_use]
    pub fn predicted_horizon(&self) -> Option<[[f32; 2]; 2]> {
        let along = |at: [f32; 2], [a, b]: [[f32; 2]; 2]| {
            [at, [at[0] + b[0] - a[0], at[1] + b[1] - a[1]]]
        };
        match self.vanishing_points() {
            [Some(a), Some(b)] => Some([a, b]),
            [Some(at), None] => Some(along(at, self.lines[1])),
            [None, Some(at)] => Some(along(at, self.lines[0])),
            [None, None] => None,
        }
    }

    /// The directions (length 1) a stroke from `p` can take on a quad:
    /// toward each vanishing point, or along a pair of parallel edges.
    #[must_use]
    pub fn quad_directions(&self, p: [f32; 2]) -> Vec<[f32; 2]> {
        let Some(quad) = self.quad_at(p) else {
            return Vec::new();
        };
        quad.vanishing_points()
            .into_iter()
            .zip([quad.lines[0], quad.lines[1]])
            .filter_map(|(point, [a, b])| {
                unit(point.map_or([b[0] - a[0], b[1] - a[1]], |at| {
                    [at[0] - p[0], at[1] - p[1]]
                }))
            })
            .collect()
    }

    /// The ruler `stroke` lays on `this` (a stroke is a line through its
    /// two ends): the first line; then a second that crosses it, which
    /// lays the horizon; then, from there on, one more line for each
    /// stroke. Otherwise why not, as text.
    pub fn with_stroke(this: Option<&Self>, stroke: [[f32; 2]; 2]) -> Result<Self, String> {
        let mut out = this
            .filter(|omni| !omni.free && !omni.quad)
            .cloned()
            .unwrap_or_else(Self::empty);
        match out.stage() {
            Stage::Line => match out.lines.first().copied() {
                None => out.lines.push(stroke),
                Some(first) => out = out.with_pair(first, stroke)?,
            },
            Stage::Perspective => out = out.with_line(stroke)?,
        }
        Ok(out)
    }

    /// The ruler `stroke` adds to `this` with Perspective off: one more free
    /// line with its two ends, laid as `copies` instanced lines of `kind`
    /// (Line copies). A perspective ruler is not carried on: the free one
    /// starts over.
    #[must_use]
    pub fn with_free_stroke(
        this: Option<&Self>,
        stroke: [[f32; 2]; 2],
        copies: u32,
        kind: CopyKind,
    ) -> Self {
        let mut out = this
            .filter(|omni| omni.free)
            .cloned()
            .unwrap_or_else(Self::empty);
        out.free = true;
        out.copies = copies.clamp(1, MAX_COPIES);
        out.kind = kind;
        out.lines.push(stroke);
        out
    }

    /// The ruler with its free lines instanced as `copies` of `kind`, however
    /// they were laid: the Ruler tool's current settings apply to every free
    /// ruler on the canvas. Perspective rulers are left as they are.
    #[must_use]
    pub fn with_copies(&self, copies: u32, kind: CopyKind) -> Self {
        let mut out = self.clone();
        if out.free {
            out.copies = copies.clamp(1, MAX_COPIES);
            out.kind = kind;
        }
        out
    }

    /// Everything the free ruler shows: each line, and its copies when there
    /// are more than one, laid as [`Self::kind`] says. With Perspective on
    /// there are no copies: the lines as they are.
    #[must_use]
    pub fn instances(&self) -> Vec<Instance> {
        if !self.free || self.copies <= 1 {
            return self.lines.iter().map(|&line| Instance::Line(line)).collect();
        }
        let copies = self.copies as usize;
        let middle = (self.copies - 1) as f32 / 2.0;
        let mut out = Vec::with_capacity(self.lines.len() * copies);
        for &[a, b] in &self.lines {
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let length = dx.hypot(dy);
            if length <= 0.0 {
                out.push(Instance::Line([a, b]));
                continue;
            }
            for copy in 0..self.copies {
                let step = copy as f32 - middle;
                match self.kind {
                    CopyKind::Parallel => {
                        // Across the line, one length apart.
                        let away = step * length;
                        let by = [-dy / length * away, dx / length * away];
                        out.push(Instance::Line([
                            [a[0] + by[0], a[1] + by[1]],
                            [b[0] + by[0], b[1] + by[1]],
                        ]));
                    }
                    CopyKind::Radial => {
                        // The stroke first, then each one turned a count-th
                        // of a half turn more about the first end.
                        let theta = copy as f32 * std::f32::consts::PI / self.copies as f32;
                        let (sin, cos) = theta.sin_cos();
                        let turned = [
                            a[0] + dx * cos - dy * sin,
                            a[1] + dx * sin + dy * cos,
                        ];
                        out.push(Instance::Line([a, turned]));
                    }
                    CopyKind::Concentric => {
                        // Circles about the first end, the stroke's first.
                        out.push(Instance::Circle {
                            center: a,
                            radius: length * (copy as f32 + 1.0),
                        });
                    }
                }
            }
        }
        out
    }

    /// The center and angle (radians) of the radial lines a stroke that
    /// begins at `p` is copied through:
    /// the free line whose first end is nearest `p`. `None` unless the ruler
    /// is free and radial.
    #[must_use]
    pub fn symmetry_axis(&self, p: [f32; 2]) -> Option<([f32; 2], f32)> {
        if !self.free || self.kind != CopyKind::Radial {
            return None;
        }
        self.lines
            .iter()
            .filter(|line| line[0] != line[1])
            .min_by(|x, y| {
                let away = |line: &&[[f32; 2]; 2]| distance(line[0], p);
                away(x).total_cmp(&away(y))
            })
            .map(|line| (line[0], (line[1][1] - line[0][1]).atan2(line[1][0] - line[0][0])))
    }

    /// The instance nearest `p`, as [`Self::instances`] lays them: the one a
    /// stroke that begins at `p` follows. `None` with no free lines.
    #[must_use]
    pub fn nearest_instance(&self, p: [f32; 2]) -> Option<Instance> {
        if !self.free {
            return None;
        }
        self.instances()
            .into_iter()
            .filter_map(|instance| {
                let away = match instance {
                    Instance::Line([a, b]) => {
                        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                        let length = dx.hypot(dy);
                        if length <= 0.0 {
                            return None;
                        }
                        // Distance from `p` to the line through `a` and `b`.
                        ((p[0] - a[0]) * -dy + (p[1] - a[1]) * dx).abs() / length
                    }
                    Instance::Circle { center, radius } => {
                        (distance(p, center) - radius).abs()
                    }
                };
                Some((instance, away))
            })
            .min_by(|x, y| x.1.total_cmp(&y.1))
            .map(|(instance, _)| instance)
    }

    /// The horizon and the first two lines. The horizon lies flat through
    /// the highest of the four ends, and each line starts from where it
    /// meets it.
    fn with_pair(mut self, first: [[f32; 2]; 2], second: [[f32; 2]; 2]) -> Result<Self, String> {
        if crossing(first, second).is_none() {
            return Err(tr!("omni-ruler-lines-side-by-side"));
        }
        let height = first
            .iter()
            .chain(second.iter())
            .map(|point| point[1])
            .fold(f32::INFINITY, f32::min);
        let (Some(from_first), Some(from_second)) = (meet(first, height), meet(second, height))
        else {
            return Err(tr!("omni-ruler-level-line"));
        };
        self.horizon = Some(height);
        self.lines = vec![
            [from_first, far_end(from_first, first)],
            [from_second, far_end(from_second, second)],
        ];
        Ok(self)
    }

    /// The ruler with one more line: `stroke` from where it meets the
    /// horizon to its far end.
    fn with_line(mut self, stroke: [[f32; 2]; 2]) -> Result<Self, String> {
        let Some(height) = self.horizon else {
            return Err(tr!("omni-ruler-level-line"));
        };
        let Some(from) = meet(stroke, height) else {
            return Err(tr!("omni-ruler-level-line"));
        };
        self.lines.push([from, far_end(from, stroke)]);
        Ok(self)
    }

    /// The ruler with vanishing point `index` (its line's handle on the
    /// horizon) slid along the horizon to `x`. Every line that starts at
    /// the same place moves with it, so a merged vanishing point moves as
    /// one. Within `snap` (picture pixels) of another vanishing point it
    /// snaps onto that one, so letting go there merges the two. With no horizon, it stays as it was.
    #[must_use]
    pub fn vanishing_moved(&self, index: usize, x: f32, snap: f32) -> Self {
        let mut out = self.clone();
        let Some(height) = self.horizon else {
            return out;
        };
        let Some(from) = self.lines.get(index).map(|line| line[0][0]) else {
            return out;
        };
        let at = self.snapped_x(x, snap, from);
        for line in out.lines.iter_mut() {
            if (line[0][0] - from).abs() <= SAME_PLACE {
                line[0] = [at, height];
            }
        }
        out
    }

    /// Where a vanishing point dragged to `x` lands: the nearest other
    /// vanishing point within `snap` of it (other than the one at `from`),
    /// or `x` itself.
    fn snapped_x(&self, x: f32, snap: f32, from: f32) -> f32 {
        let mut nearest: Option<(f32, f32)> = None;
        for line in &self.lines {
            let other = line[0][0];
            if (other - from).abs() <= SAME_PLACE {
                continue;
            }
            let away = (other - x).abs();
            if away <= snap && nearest.is_none_or(|(_, best)| away < best) {
                nearest = Some((other, away));
            }
        }
        nearest.map_or(x, |(at, _)| at)
    }

    /// The ruler with the intersection where lines `i` and `j` cross dragged
    /// to `to`: both lines turn about their vanishing points to meet there.
    /// Where `to` would sit level with the horizon, it stays as it
    /// was.
    #[must_use]
    pub fn dot_moved(&self, i: usize, j: usize, to: [f32; 2]) -> Self {
        let mut out = self.clone();
        let Some(height) = self.horizon else {
            return out;
        };
        if (to[1] - height).abs() < 1e-3 {
            return out;
        }
        for k in [i, j] {
            if let Some(line) = out.lines.get_mut(k) {
                line[1] = to;
            }
        }
        out
    }

    /// The ruler with its horizon dragged to height `y`. Each vanishing point
    /// keeps its place across and moves only up or down to the new horizon;
    /// the intersections stay where they are, and each line turns to run from
    /// its vanishing point to its first intersection (a line that crosses no
    /// other keeps its far end). Where that point would sit on the
    /// new horizon, it stays as it was.
    #[must_use]
    pub fn horizon_dragged(&self, y: f32) -> Self {
        let mut out = self.clone();
        if self.horizon.is_none() {
            return out;
        }
        let dots = self.intersections();
        let mut lines = Vec::with_capacity(self.lines.len());
        for (index, line) in self.lines.iter().enumerate() {
            let pivot = dots
                .iter()
                .find(|(i, j, _)| *i == index || *j == index)
                .map_or(line[1], |(_, _, at)| *at);
            if (pivot[1] - y).abs() < 1e-3 {
                return out;
            }
            lines.push([[line[0][0], y], pivot]);
        }
        out.horizon = Some(y);
        out.lines = lines;
        out
    }

    /// The ruler with end `end` (0 or 1) of line `line` dragged to `to`,
    /// while it is still a linear ruler.
    #[must_use]
    pub fn end_moved(&self, line: usize, end: usize, to: [f32; 2]) -> Self {
        let mut out = self.clone();
        if self.quad && line < out.lines.len() {
            // A corner is shared: the edge from it and the edge to it.
            let first = line - line % 4;
            let corner = (line % 4 + end.min(1)) % 4;
            out.lines[first + corner][0] = to;
            out.lines[first + (corner + 3) % 4][1] = to;
        } else if let Some(ends) = out.lines.get_mut(line) {
            ends[end.min(1)] = to;
        }
        out
    }

    /// The same ruler moved by `by` (into a layer's own pixels).
    #[must_use]
    pub fn shifted(&self, by: [f32; 2]) -> Self {
        let move_point = |[x, y]: [f32; 2]| [x + by[0], y + by[1]];
        Self {
            lines: self.lines.iter().map(|line| line.map(move_point)).collect(),
            horizon: self.horizon.map(|height| height + by[1]),
            free: self.free,
            quad: self.quad,
            copies: self.copies,
            kind: self.kind,
        }
    }

    /// The ruler as text, for the picture: `l:` for each line's two ends,
    /// `h:` for the horizon, joined by `|`.
    #[must_use]
    pub fn to_text(&self) -> String {
        let mut parts: Vec<String> = self
            .lines
            .iter()
            .map(|[[x0, y0], [x1, y1]]| format!("l:{x0},{y0},{x1},{y1}"))
            .collect();
        if let Some(height) = self.horizon {
            parts.push(format!("h:{height}"));
        }
        if self.free {
            parts.push("free".to_owned());
            if self.copies > 1 || self.kind != CopyKind::Parallel {
                parts.push(format!("n:{},{}", self.copies, self.kind.index()));
            }
        }
        if self.quad {
            parts.push("quad".to_owned());
        }
        parts.join("|")
    }

    /// An omni ruler read back from [`Self::to_text`]. Plane corners kept
    /// by an older version are skipped.
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        let mut out = Self::empty();
        for part in text.split('|') {
            if part == "quad" {
                out.quad = true;
            } else if part == "free" {
                out.free = true;
            } else if let Some(values) = part.strip_prefix("n:") {
                // The copies, then the kind (parallel when it says nothing).
                let (count, kind) = values.split_once(',').unwrap_or((values, "0"));
                let copies: u32 = count.parse().ok()?;
                let kind: u8 = kind.parse().ok()?;
                if !(1..=MAX_COPIES).contains(&copies) || kind > 2 {
                    return None;
                }
                out.copies = copies;
                out.kind = CopyKind::from_index(kind);
            } else if let Some(line) = part.strip_prefix("l:") {
                match numbers(line).as_slice() {
                    &[x0, y0, x1, y1] => out.lines.push([[x0, y0], [x1, y1]]),
                    _ => return None,
                }
            } else if let Some(height) = part.strip_prefix("h:") {
                match numbers(height).as_slice() {
                    &[y] => out.horizon = Some(y),
                    _ => return None,
                }
            } else if part == "lock" || part.starts_with("p:") {
                // Kept by an older version.
                continue;
            } else {
                return None;
            }
        }
        let shape_ok = match out.horizon {
            _ if out.quad => out.horizon.is_none() && !out.free && !out.lines.is_empty() && out.lines.len().is_multiple_of(4),
            Some(_) => out.lines.len() >= 2 && !out.free,
            None if out.free => !out.lines.is_empty(),
            None => out.lines.len() == 1,
        };
        shape_ok.then_some(out)
    }
}

/// Where `line` meets the flat line at height `y`, or `None` when it runs
/// level and never does.
fn meet([a, b]: [[f32; 2]; 2], y: f32) -> Option<[f32; 2]> {
    let rise = b[1] - a[1];
    if rise.abs() < 1e-6 {
        return None;
    }
    let t = (y - a[1]) / rise;
    Some([a[0] + (b[0] - a[0]) * t, y])
}

/// The end of `stroke` farther from `handle`: the one the line runs to.
fn far_end(handle: [f32; 2], stroke: [[f32; 2]; 2]) -> [f32; 2] {
    let away = |p: [f32; 2]| distance(p, handle);
    if away(stroke[0]) >= away(stroke[1]) {
        stroke[0]
    } else {
        stroke[1]
    }
}

#[cfg(test)]
#[path = "turn_omni_ruler_check_behavior.rs"]
mod tests;
