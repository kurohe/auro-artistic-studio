//! Dragging, finishing and drawing a transform.

use super::*;

impl SuePaint {
    /// A drag while transforming, to `p` in picture pixels.
    pub(crate) fn transform_drag(&mut self, p: [f32; 2], modifiers: Modifiers) {
        let Some(Gesture::Transform {
            handle,
            start,
            quad,
            center,
            scale,
            angle,
            grab,
            ref points,
        }) = self.gesture
        else {
            return;
        };
        let points = points.clone();
        let keep_aspect = self.transform_prefs.keep_aspect;
        let Some(session) = self.transform.as_mut() else {
            return;
        };
        let [w, h] = session.box_size();
        let delta = if self.move_lift && handle == Handle::Move {
            [(p[0] - start[0]).round(), (p[1] - start[1]).round()]
        } else {
            [p[0] - start[0], p[1] - start[1]]
        };
        // Where a point that was grabbed at press is now: a handle follows
        // the pointer's movement, not the pointer itself, so it does not
        // jump by however far from its centre it was grabbed.
        let moved = |at: [f32; 2]| [at[0] + delta[0], at[1] + delta[1]];
        let step = if modifiers.shift {
            15_f32.to_radians()
        } else {
            0.0
        };
        match handle {
            Handle::Pivot => {
                session.pivot = Pivot::Free;
                session.pivot_at = [grab[0] + delta[0], grab[1] + delta[1]];
                return;
            }
            Handle::Point(index) => {
                if let Some(mesh) = session.mesh.as_mut()
                    && let Some(point) = mesh.to.get_mut(index)
                {
                    *point = [grab[0] + delta[0], grab[1] + delta[1]];
                }
                return;
            }
            Handle::Move if session.mesh.is_some() => {
                if let Some(mesh) = session.mesh.as_mut() {
                    for (point, was) in mesh.to.iter_mut().zip(&points) {
                        *point = [was[0] + delta[0], was[1] + delta[1]];
                    }
                }
                return;
            }
            Handle::Rotate => {
                let by = drag_angle(grab, start, p, step);
                session.turn_about(grab, by, center, angle, quad);
                return;
            }
            _ => {}
        }
        // Ctrl on a corner distorts, whatever the mode.
        if let Handle::Corner(i) = handle
            && modifiers.command
            && !session.free
        {
            session.free = true;
            session.corners = quad;
            session.corners[i] = moved(quad[i]);
            return;
        }
        if session.free {
            let mut corners = quad;
            match handle {
                Handle::Corner(i) if modifiers.command => corners[i] = moved(quad[i]),
                Handle::Corner(i) => {
                    let pivot = middle(&quad);
                    corners = drag_corner(
                        &quad,
                        session.mode,
                        i,
                        moved(quad[i]),
                        pivot,
                        modifiers.shift,
                    );
                }
                Handle::Edge(i) => {
                    for corner in [i, (i + 1) % 4] {
                        corners[corner] = [quad[corner][0] + delta[0], quad[corner][1] + delta[1]];
                    }
                }
                _ => corners = quad.map(|[x, y]| [x + delta[0], y + delta[1]]),
            }
            session.corners = corners;
            // A dragged rotation centre goes along when the box moves
            // whole (after Ctrl on a corner freed it), as it does before.
            if session.pivot == Pivot::Free && handle == Handle::Move {
                session.pivot_at = [grab[0] + delta[0], grab[1] + delta[1]];
            }
            return;
        }
        match handle {
            Handle::Move => {
                session.center = [center[0] + delta[0], center[1] + delta[1]];
                if session.pivot == Pivot::Free {
                    session.pivot_at = [grab[0] + delta[0], grab[1] + delta[1]];
                }
            }
            Handle::Corner(_) if session.mode == Mode::Rotate => {
                let by = drag_angle(grab, start, p, step);
                session.turn_about(grab, by, center, angle, quad);
            }
            Handle::Corner(i) => {
                let fixed = quad[(i + 2) % 4];
                let held = moved(quad[i]);
                let local = turn([held[0] - fixed[0], held[1] - fixed[1]], -angle);
                let (mut sx, mut sy) = (local[0].abs() / w.max(1.0), local[1].abs() / h.max(1.0));
                // Keep aspect ratio, unless Shift says otherwise (or
                // Shift keeps it when the setting is off).
                if keep_aspect != modifiers.shift {
                    let both = sx.max(sy);
                    (sx, sy) = (both, both);
                }
                let half = [
                    local[0].signum() * w * sx / 2.0,
                    local[1].signum() * h * sy / 2.0,
                ];
                let shift = turn(half, angle);
                session.scale = [
                    sx.max(0.01) * scale[0].signum(),
                    sy.max(0.01) * scale[1].signum(),
                ];
                session.center = [fixed[0] + shift[0], fixed[1] + shift[1]];
            }
            Handle::Edge(i) => {
                let (a, b) = (quad[(i + 2) % 4], quad[(i + 3) % 4]);
                let fixed = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
                let (a, b) = (quad[i], quad[(i + 1) % 4]);
                let held = moved([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]);
                let local = turn([held[0] - fixed[0], held[1] - fixed[1]], -angle);
                let mut next = scale;
                let half = if i % 2 == 0 {
                    let size = (local[1].abs() / h.max(1.0)).max(0.01);
                    next[1] = size * scale[1].signum();
                    [0.0, local[1].signum() * h * size / 2.0]
                } else {
                    let size = (local[0].abs() / w.max(1.0)).max(0.01);
                    next[0] = size * scale[0].signum();
                    [local[0].signum() * w * size / 2.0, 0.0]
                };
                let shift = turn(half, angle);
                session.scale = next;
                session.center = [fixed[0] + shift[0], fixed[1] + shift[1]];
            }
            Handle::Rotate | Handle::Pivot | Handle::Point(_) => {}
        }
    }

    /// Ends the transform: keeps it as one undo step for every layer it
    /// changed (the selection moves with it), or puts the layers back.
    pub(crate) fn finish_transform(&mut self, cx: &mut AppletContext<'_>, keep: bool) {
        let Some(session) = self.transform.take() else {
            return;
        };
        self.gesture = None;
        let keep_original = self.transform_prefs.keep_original;
        let interpolation = self.transform_prefs.interpolation;
        let label = if session.mesh.is_some() {
            tr!("mesh-transformation")
        } else {
            self.transform_label(session.free)
        };
        let quad = session.quad();
        if !keep {
            for part in &session.parts {
                crate::studio::lift::put_down(cx.world.current_mut(), part.layer, &part.before);
            }
            if let Some(doc) = self.docs.get_mut(self.active) {
                doc.compositor
                    .refresh(cx.world.current(), [0, 0, u32::MAX, u32::MAX]);
            }
            self.release_selection(cx);
            return;
        }
        crate::launchers::one_step(cx, label.clone(), |cx| {
            for index in 0..session.parts.len() {
                // Past the layer's edges (the canvas's, for most layers):
                // the layer grows to keep all of it, as Clip Studio Paint
                // keeps what is moved off the canvas, so moving it back
                // brings it back.
                if session.mesh.is_none()
                    && Self::grow_for_transform(
                        cx,
                        &session,
                        index,
                        &quad,
                        (keep_original, interpolation),
                        &label,
                    )
                {
                    continue;
                }
                let part = &session.parts[index];
                let after = session.render(index, keep_original, interpolation);
                if let Some(bytes) = doc::raster_mut(cx.world.current_mut(), part.layer)
                    .and_then(RasterTile2D::bytes_mut)
                    .filter(|bytes| bytes.len() == after.len())
                {
                    bytes.copy_from_slice(&after);
                }
                if let Some(patch) =
                    doc::diff_patch(&part.before, &after, part.size[0], part.size[1])
                {
                    cx.record(DocumentEdit { document: cx.world.current.unwrap_or_default(), edit: sue_core::txn::RasterEdit::new(
                        part.layer,
                        label.clone(),
                        vec![patch],
                    ) });
                }
            }
        });
        if let Some(doc) = self.docs.get_mut(self.active) {
            doc.compositor
                .refresh(cx.world.current(), [0, 0, u32::MAX, u32::MAX]);
        }
        if session.selected
            && session.mesh.is_none()
            && let Some(doc) = self.doc_mut()
            && let Some(old) = doc.selection.as_ref()
        {
            let [width, height] = old.size();
            let mut moved = crate::select::Selection::new(width, height);
            moved.polygon(&quad, crate::select::Op::Replace);
            doc.set_selection(Some(moved));
        }
        self.release_selection(cx);
    }

    /// Keeps the transform of part `index` when it reaches past the
    /// layer's edges: the layer grows to hold all of it and moves by as
    /// much. `false` (nothing done) when the result fits the layer.
    pub(super) fn grow_for_transform(
        cx: &mut AppletContext<'_>,
        session: &TransformSession,
        index: usize,
        quad: &Quad,
        (keep_original, interpolation): (bool, Interpolation),
        label: &str,
    ) -> bool {
        let part = &session.parts[index];
        let [width, height] = part.size;
        let [ox, oy] = part.offset.map(|value| value as f32);
        // Where this part's corners land, in the layer's pixels.
        let [bx0, by0, _, _] = session.rect;
        let [bw, bh] = session.box_size().map(|value| value.max(1.0));
        let [px0, py0, px1, py1] = part.picture_rect();
        let uv = |x: f32, y: f32| [(x - bx0) / bw, (y - by0) / bh];
        let local: Quad = [uv(px0, py0), uv(px1, py0), uv(px1, py1), uv(px0, py1)].map(|at| {
            let [x, y] = on_quad(quad, at);
            [x - ox, y - oy]
        });
        let (mut low, mut high) = ([0.0_f32, 0.0], [width as f32, height as f32]);
        for [x, y] in local {
            low = [low[0].min(x), low[1].min(y)];
            high = [high[0].max(x), high[1].max(y)];
        }
        let low = low.map(|value| value.floor() as i64);
        let high = high.map(|value| value.ceil() as i64);
        if low == [0, 0] && high == [i64::from(width), i64::from(height)] {
            return false;
        }
        let (grown_width, grown_height) = ((high[0] - low[0]) as u32, (high[1] - low[1]) as u32);
        if grown_width > 16_384 || grown_height > 16_384 {
            return false;
        }
        // What stays of the layer, placed in the grown one.
        let mut base = vec![0_u8; grown_width as usize * grown_height as usize * 4];
        let (dx, dy) = ((-low[0]) as usize, (-low[1]) as usize);
        let row = width as usize * 4;
        let source = part.base(keep_original);
        for y in 0..height as usize {
            let at = ((y + dy) * grown_width as usize + dx) * 4;
            base[at..at + row].copy_from_slice(&source[y * row..(y + 1) * row]);
        }
        let moved: Quad = local.map(|[x, y]| [x - low[0] as f32, y - low[1] as f32]);
        let after = place_with(
            &base,
            grown_width,
            grown_height,
            &part.piece,
            part.piece_size(),
            &moved,
            interpolation,
        );
        let Ok(grown) = RasterTile2D::from_bytes(
            grown_width,
            grown_height,
            sue_core::PixelFormat::Rgba8,
            after,
        ) else {
            return false;
        };
        // The layer as it was, so the step's undo has it.
        crate::studio::lift::put_down(cx.world.current_mut(), part.layer, &part.before);
        let offset = [part.offset[0] + low[0], part.offset[1] + low[1]];
        let edit = sue_core::txn::Batch::new(label.to_owned())
            .then(sue_core::txn::SetPixels::new(
                part.layer, grown, label,
            ))
            .then(sue_core::txn::SetProperty::new(
                part.layer,
                sue_model::picture::X,
                offset[0],
            ))
            .then(sue_core::txn::SetProperty::new(
                part.layer,
                sue_model::picture::Y,
                offset[1],
            ));
        Self::apply(cx, edit)
    }

}

/// Where the turning handle of `quad` (screen points) is: from the middle
/// of its top edge, `length` further out from its middle.
#[must_use]
pub(crate) fn stalk_of(quad: &[Pos2; 4], length: f32) -> (Pos2, Pos2) {
    let top = pos2((quad[0].x + quad[1].x) / 2.0, (quad[0].y + quad[1].y) / 2.0);
    let middle = pos2(
        quad.iter().map(|at| at.x).sum::<f32>() / 4.0,
        quad.iter().map(|at| at.y).sum::<f32>() / 4.0,
    );
    let out = (top - middle).normalized();
    let out = if out.x.is_finite() && out.length() > 0.5 {
        out
    } else {
        egui::Vec2::new(0.0, -1.0)
    };
    (top, top + out * length)
}

/// What a press at `pos` grabs of `quad` (screen points), whose turning
/// handle is at `stalk`; a press outside the frame turns it when
/// `outside_turns`, else moves it.
#[must_use]
pub(crate) fn frame_grip(
    quad: &[Pos2; 4],
    stalk: Pos2,
    pos: Pos2,
    outside_turns: bool,
) -> FrameGrip {
    let reach = crate::canvas::marks::GRAB_REACH;
    if stalk.distance(pos) <= reach {
        return FrameGrip::Turn;
    }
    if let Some(corner) = (0..4).find(|&corner| quad[corner].distance(pos) <= reach) {
        return FrameGrip::Corner(corner);
    }
    if let Some(edge) = (0..4).find(|&edge| {
        let (a, b) = (quad[edge], quad[(edge + 1) % 4]);
        pos2((a.x + b.x) / 2.0, (a.y + b.y) / 2.0).distance(pos) <= reach
    }) {
        return FrameGrip::Edge(edge);
    }
    let points = quad.map(|at| [at.x, at.y]);
    if outside_turns && !inside(&points, [pos.x, pos.y]) {
        FrameGrip::Turn
    } else {
        FrameGrip::Inside
    }
}

/// `true` if `at` is inside the four corners `quad`.
fn inside(quad: &[[f32; 2]; 4], at: [f32; 2]) -> bool {
    let mut within = false;
    for i in 0..4 {
        let (a, b) = (quad[i], quad[(i + 1) % 4]);
        if (a[1] > at[1]) != (b[1] > at[1])
            && at[0] < a[0] + (at[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
        {
            within = !within;
        }
    }
    within
}

/// The point `grip` holds on `quad` (picture pixels) and the point it
/// scales about: the opposite corner or edge, or the middle with Alt.
#[must_use]
pub(crate) fn grip_points(
    quad: &Quad,
    grip: FrameGrip,
    from_middle: bool,
) -> Option<([f32; 2], [f32; 2])> {
    let middle = middle(quad);
    let mid = |a: [f32; 2], b: [f32; 2]| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    let (held, across) = match grip {
        FrameGrip::Corner(i) => (quad[i % 4], quad[(i + 2) % 4]),
        FrameGrip::Edge(i) => (
            mid(quad[i % 4], quad[(i + 1) % 4]),
            mid(quad[(i + 2) % 4], quad[(i + 3) % 4]),
        ),
        FrameGrip::Inside | FrameGrip::Turn | FrameGrip::Centre => return None,
    };
    Some((held, if from_middle { middle } else { across }))
}

/// How much a frame scales when the point `held` (picture pixels) is
/// dragged to `to` while `anchor` stays: along the line between them.
#[must_use]
pub(crate) fn scale_ratio(anchor: [f32; 2], held: [f32; 2], to: [f32; 2]) -> f32 {
    let along = [held[0] - anchor[0], held[1] - anchor[1]];
    let length = along[0] * along[0] + along[1] * along[1];
    if length < 1e-6 {
        return 1.0;
    }
    (((to[0] - anchor[0]) * along[0] + (to[1] - anchor[1]) * along[1]) / length).max(0.01)
}

/// A move of `by` kept to the axis it goes along most (Shift).
#[must_use]
pub(crate) fn constrained(by: [f32; 2], shift: bool) -> [f32; 2] {
    if !shift {
        by
    } else if by[0].abs() >= by[1].abs() {
        [by[0], 0.0]
    } else {
        [0.0, by[1]]
    }
}

impl SuePaint {
    /// The ghost, the box, its handles, the rotation centre or the lattice,
    /// and the Transform launcher under the box; Enter keeps, Esc puts the
    /// layers back. The settings are Tool Property's (`transform_properties`).
    pub(crate) fn transform_ui(
        &mut self,
        ui: &mut Ui,
        viewport: Rect,
        size: [u32; 2],
        cx: &mut AppletContext<'_>,
        theme: &Theme,
    ) {
        let Some(view) = self.docs.get(self.active).map(|doc| doc.view) else {
            return;
        };
        // The GPU preview's textures and hidden pieces, once.
        let zoom = view
            .to_screen(viewport, size, pos2(1.0, 0.0))
            .distance(view.to_screen(viewport, size, pos2(0.0, 0.0)));
        let dragging = self.gesture.is_some();
        let frame_ms = ui.input(|input| input.unstable_dt) * 1000.0;
        if let Some(session) = self.transform.as_mut() {
            session.tune(frame_ms, dragging);
        }
        if dragging {
            // Keep frames coming, so the frame time means something.
            ui.ctx().request_repaint();
        }
        self.prepare_gpu(ui.ctx(), cx, zoom);
        let Some(session) = self.transform.as_ref() else {
            return;
        };
        let screen = |p: [f32; 2]| view.to_screen(viewport, size, pos2(p[0], p[1]));
        let quad = session.quad();
        let corners: Vec<Pos2> = quad.iter().map(|p| screen(*p)).collect();
        let painter = ui.painter().with_clip_rect(viewport);
        // The pieces as a ghost, drawn through the box or the lattice: no
        // pixel work while dragging.
        for index in 0..session.parts.len() {
            if let Some(mesh) = piece_mesh(session, index, &quad, &screen) {
                painter.add(mesh);
            }
        }
        let held = match &self.gesture {
            Some(Gesture::Transform { handle, .. }) => Some(*handle),
            _ => None,
        };
        if let Some(mesh) = &session.mesh {
            let at = |column: usize, row: usize| screen(mesh.to[row * mesh.columns + column]);
            for row in 0..mesh.rows {
                let line: Vec<Pos2> = (0..mesh.columns).map(|column| at(column, row)).collect();
                crate::canvas::marks::guide(&painter, line, false, theme);
            }
            for column in 0..mesh.columns {
                let line: Vec<Pos2> = (0..mesh.rows).map(|row| at(column, row)).collect();
                crate::canvas::marks::guide(&painter, line, false, theme);
            }
            for (index, point) in mesh.to.iter().enumerate() {
                crate::launchers::note_mark(
                    ui.ctx(),
                    &format!("transform.point.{index}"),
                    screen(*point),
                );
                crate::canvas::marks::dot(
                    &painter,
                    screen(*point),
                    held == Some(Handle::Point(index)),
                    theme,
                );
            }
        } else {
            crate::canvas::marks::guide(&painter, corners.clone(), true, theme);
            let rotate_only = session.mode == Mode::Rotate;
            for (index, at) in corners.iter().enumerate() {
                if !rotate_only {
                    crate::canvas::marks::handle(
                        &painter,
                        *at,
                        held == Some(Handle::Corner(index)),
                        theme,
                    );
                }
            }
            if !rotate_only {
                for edge in 0..4 {
                    let (a, b) = (corners[edge], corners[(edge + 1) % 4]);
                    crate::canvas::marks::handle(
                        &painter,
                        pos2((a.x + b.x) / 2.0, (a.y + b.y) / 2.0),
                        held == Some(Handle::Edge(edge)),
                        theme,
                    );
                }
            }
            if !session.mode.frees_corners() {
                crate::canvas::marks::pivot(
                    &painter,
                    screen(session.pivot_point()),
                    held == Some(Handle::Pivot),
                    theme,
                );
            }
        }
        for (corner, at) in corners.iter().enumerate() {
            crate::launchers::note_mark(ui.ctx(), &format!("transform.corner.{corner}"), *at);
        }
        if let Some(session) = self.transform.as_ref() {
            crate::launchers::note_mark(ui.ctx(), "transform.pivot", screen(session.pivot_point()));
        }
        // The Transform launcher, under the box.
        let mut action: Option<BarAction> = None;
        if self.transform_launcher && self.gesture.is_none() {
            let slots = [
                Button::own("transform.reset", Icon::Reset, tr!("reset")),
                Button::own(
                    "transform.flip_h",
                    Icon::FlipHorizontal,
                    tr!("flip-horizontal"),
                ),
                Button::own("transform.flip_v", Icon::FlipVertical, tr!("flip-vertical")),
                Button::own(
                    "transform.left",
                    Icon::RotateLeft,
                    tr!("rotate-90-degrees-left"),
                ),
                Button::own(
                    "transform.right",
                    Icon::RotateRight,
                    tr!("rotate-90-degrees-right"),
                ),
                Button::own("transform.cancel", Icon::Cancel, tr!("cancel")),
                Button::own("transform.ok", Icon::Confirm, tr!("ok")),
            ]
            .map(Slot::Button);
            // A lattice is not flipped or turned whole: Reset, Cancel, OK.
            let slots: Vec<Slot> = if self
                .transform
                .as_ref()
                .is_some_and(|session| session.mesh.is_some())
            {
                [&slots[0], &slots[5], &slots[6]]
                    .into_iter()
                    .cloned()
                    .collect()
            } else {
                slots.to_vec()
            };
            let (clicked, _) = crate::launchers::bar(ui, viewport, &corners, &slots, theme);
            if let Some(session) = self.transform.as_mut() {
                match clicked.as_deref() {
                    Some("launcher.transform.reset") => action = Some(BarAction::Reset),
                    Some("launcher.transform.flip_h") => session.flip(true),
                    Some("launcher.transform.flip_v") => session.flip(false),
                    Some("launcher.transform.left") => session.quarter_turn(false),
                    Some("launcher.transform.right") => session.quarter_turn(true),
                    Some("launcher.transform.cancel") => action = Some(BarAction::Cancel),
                    Some(_) => action = Some(BarAction::Ok),
                    None => {}
                }
            }
        }
        let (enter, escape) = ui.input(|input| {
            (
                input.key_pressed(Key::Enter),
                input.key_pressed(Key::Escape),
            )
        });
        let typing = ui.ctx().text_edit_focused();
        if enter && !typing {
            action = Some(BarAction::Ok);
        } else if escape && !typing {
            action = Some(BarAction::Cancel);
        }
        // OK or Cancel pressed in Tool Property.
        match self
            .transform
            .as_mut()
            .and_then(|session| session.asked.take())
        {
            Some(true) => action = Some(BarAction::Ok),
            Some(false) => action = Some(BarAction::Cancel),
            None => {}
        }
        match action {
            Some(BarAction::Reset) => {
                if let Some(session) = self.transform.as_mut() {
                    session.reset();
                }
                self.transform_preview(cx);
            }
            Some(BarAction::Cancel) => self.finish_transform(cx, false),
            Some(BarAction::Ok) => self.finish_transform(cx, true),
            None => self.transform_preview(cx),
        }
    }

}

/// A small muted name before the control it names, on a bar.
pub(crate) fn caption(ui: &mut Ui, text: &str, theme: &Theme) {
    ui.label(
        egui::RichText::new(text)
            .font(theme.text_font(sue_wm::ui::TextRole::Caption))
            .color(theme.text_muted()),
    );
}
