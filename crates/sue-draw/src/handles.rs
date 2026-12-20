//! Knobs: showing, picking and moving them, with snapping.

use crate::geom::{IRect, Vec2};
use crate::line::{unit, FittedLine, Mode};
use crate::snap::Snap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandleKind {
    /// The knot itself.
    Knot,
    /// The tangent knob on the incoming side.
    TanIn,
    /// The tangent knob on the outgoing side.
    TanOut,
    /// The radius knob.
    Radius,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HandleId {
    pub knot: usize,
    pub kind: HandleKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Handle {
    pub id: HandleId,
    pub pos: Vec2,
}

impl FittedLine {
    fn handle_pos(&self, id: HandleId) -> Option<Vec2> {
        let n = self.knots.len();
        let k = self.knots.get(id.knot)?;
        let (o_in, o_out) = self.offsets(id.knot);
        match id.kind {
            HandleKind::Knot => Some(k.pos),
            HandleKind::TanIn => (id.knot > 0).then(|| k.pos + o_in),
            HandleKind::TanOut => (id.knot + 1 < n).then(|| k.pos + o_out),
            HandleKind::Radius => {
                let t = if o_out.len2() > 0.0 { o_out } else { -o_in };
                let (u, _) = unit(t);
                let normal = if u == Vec2::ZERO { Vec2::new(0.0, -1.0) } else { Vec2::new(u.y, -u.x) };
                Some(k.pos + normal * k.radius)
            }
        }
    }

    /// Every knot is a knob; the selected knot also shows its two tangent
    /// knobs and a radius knob.
    pub fn handles(&self, selected: Option<usize>) -> Vec<Handle> {
        let mut out = Vec::new();
        for i in 0..self.knots.len() {
            let mut kinds = vec![HandleKind::Knot];
            if selected == Some(i) {
                kinds.extend([HandleKind::TanIn, HandleKind::TanOut, HandleKind::Radius]);
            }
            for kind in kinds {
                let id = HandleId { knot: i, kind };
                if let Some(pos) = self.handle_pos(id) {
                    out.push(Handle { id, pos });
                }
            }
        }
        out
    }

    /// The knob under `p`, if any. The pick radius is `pick_px` screen
    /// pixels, so on canvas it is `pick_px / zoom`. The selected knot's own
    /// knobs win over other knots.
    pub fn pick(&self, p: Vec2, selected: Option<usize>, pick_px: f32, zoom: f32) -> Option<HandleId> {
        let reach2 = (pick_px / zoom.max(1e-6)).powi(2);
        let all = self.handles(selected);
        // The selected knot's own knobs first, then the knots.
        let nearest = |own: bool| {
            all.iter()
                .filter(|h| (h.id.kind != HandleKind::Knot) == own)
                .map(|h| ((h.pos - p).len2(), h.id))
                .filter(|(d, _)| *d <= reach2)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, id)| id)
        };
        nearest(true).or_else(|| nearest(false))
    }

    fn dirty(&self, first: usize, last: usize, before: IRect) -> IRect {
        before.union(self.range_bounds(first, last))
    }

    /// Moves a knob to the pointer position `to`. In pixel mode everything
    /// snaps to pixel centers (the radius to half pixels) whatever `snap`
    /// says; in smooth mode `snap` decides. Stored numbers are the snapped
    /// ones, never the raw pointer. Returns the dirty rectangle: only the
    /// segments that depend on the knob, before and after.
    pub fn move_handle(&mut self, id: HandleId, to: Vec2, snap: &Snap) -> IRect {
        let snap = if self.mode == Mode::Pixel { &Snap::Pixel } else { snap };
        let i = id.knot;
        if i >= self.knots.len() {
            return IRect::EMPTY;
        }
        let (first, last) = (i.saturating_sub(2), i + 1);
        let before = self.range_bounds(first, last);
        match id.kind {
            HandleKind::Knot => {
                let np = snap.point(to);
                let k = &mut self.knots[i];
                k.pos = np;
                // The tangent knobs keep their offset and are snapped again.
                for o in [&mut k.tan_in, &mut k.tan_out].into_iter().flatten() {
                    *o = snap.point(np + *o) - np;
                }
            }
            HandleKind::TanOut | HandleKind::TanIn => {
                let (a_in, a_out) = self.offsets(i);
                let k = &mut self.knots[i];
                let off = snap.point(to) - k.pos;
                let outward = id.kind == HandleKind::TanOut;
                if outward {
                    k.tan_out = Some(off);
                } else {
                    k.tan_in = Some(off);
                }
                // The knobs never make an angle: the other one swings to
                // the opposite side of the knot and keeps its own length.
                // A knob dragged onto the knot (length 0) is kept there, so
                // a sharp turn is still possible: the other knob then
                // stays as it was.
                let other = if outward { k.tan_in.unwrap_or(a_in) } else { k.tan_out.unwrap_or(a_out) };
                let dir = unit(off).0;
                let m = if dir != Vec2::ZERO {
                    snap.point(k.pos - dir * other.len()) - k.pos
                } else {
                    other
                };
                if outward {
                    k.tan_in = Some(m);
                } else {
                    k.tan_out = Some(m);
                }
            }
            HandleKind::Radius => {
                let k = &mut self.knots[i];
                k.radius = snap.radius((to - k.pos).len());
            }
        }
        self.dirty(first, last, before)
    }

    /// Corners are not allowed: the knob handles of a knot always lie on
    /// one line. Asking for a corner makes the knot smooth (the in knob is
    /// put opposite the out knob), and asking for smooth does the same.
    pub fn set_corner(&mut self, i: usize, _corner: bool) -> IRect {
        if i >= self.knots.len() {
            return IRect::EMPTY;
        }
        let (first, last) = (i.saturating_sub(1), i);
        let before = self.range_bounds(first, last);
        let (_, o_out) = self.offsets(i);
        let k = &mut self.knots[i];
        k.corner = false;
        if k.tan_in.is_some() || k.tan_out.is_some() {
            let o = k.tan_out.unwrap_or(o_out);
            k.tan_out = Some(o);
            k.tan_in = Some(-unit(o).0 * k.tan_in.map_or(o.len(), |v| v.len()));
        }
        self.dirty(first, last, before)
    }
}
