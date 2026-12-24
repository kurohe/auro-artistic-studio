//! The Operation tool on 3D layers: a drag turns the camera (Shift moves
//! it, Ctrl comes nearer or goes further), and on a drawing figure the
//! picked joint's sphere is dragged to pose it (right-drag rolls it).

use egui::Pos2;
use sue_wm::AppletContext;

use super::Press;
use crate::doc;
use crate::studio::{Gesture, SuePaint};
use crate::figure::SPHERE_RADIUS;
use crate::tools::Tool;

/// Degrees the sphere rolls for each point the pointer moves.
const ROLL_SPEED: f32 = 0.6;
/// What a `Gesture::Pose` does (its `how`).
const MOVE: u8 = 0;
const ROLL: u8 = 1;
const MOVE_ROOT: u8 = 2;

/// How a drawing figure is seen on its 3D layer.
pub(crate) struct FigureSight {
    /// Its model.
    pub(crate) model: sue_core::EntityId,
    /// Its pose.
    pub(crate) pose: crate::figure::Pose,
    /// Its body.
    pub(crate) body: crate::figure::Body,
    /// The layer's camera.
    pub(crate) lens: crate::three::Camera,
    /// Where the layer sits on the picture.
    pub(crate) offset: [f32; 2],
}

impl SuePaint {
    /// The Operation tool pressed on a 3D layer.
    pub(super) fn three_press(&mut self, press: &Press, cx: &mut AppletContext<'_>) {
        let Press {
            pos,
            p,
            modifiers,
            size,
            ..
        } = *press;
        // A 3D layer: drag to turn the camera, Shift to move it,
        // Ctrl to come nearer or go further.
        let Some(layer) = self.layer() else {
            return;
        };
        // A drawing figure: the picked joint's sphere, or a body part, goes
        // where it is dragged (a limb following it).
        if let Some(sight) = self.figure_sight(&cx.world.arena, layer) {
            let local = [p.x - sight.offset[0], p.y - sight.offset[1]];
            let part = self
                .sphere_at(&sight, local)
                .or_else(|| self.figure_part_at(&cx.world.arena, layer, p, size));
            let before = doc::raster(&cx.world.arena, layer)
                .and_then(|raster| raster.bytes())
                .map(<[u8]>::to_vec);
            let stood = cx
                .world
                .arena
                .get_by_id(sight.model)
                .map_or([None; 3], |model| {
                    [
                        crate::three::OBJECT_X,
                        crate::three::OBJECT_Y,
                        crate::three::OBJECT_Z,
                    ]
                    .map(|key| {
                        model
                            .property(key)
                            .and_then(sue_core::Value::as_f64)
                            .map(|value| value as f32)
                    })
                });
            if let (Some(joint), Some(before)) = (part, before)
                && let Some(like) = crate::figure::handle_at(&sight.pose, &sight.body, joint)
            {
                let root = sight
                    .body
                    .joints()
                    .get(joint)
                    .is_some_and(|joint| joint.parent.is_none());
                self.figure_joint = Some(joint);
                self.gesture = Some(Gesture::Pose {
                    layer,
                    joint,
                    start: pos,
                    base: sight.pose,
                    before,
                    // The root carries the whole figure.
                    how: if root { MOVE_ROOT } else { MOVE },
                    stood,
                    grip: local,
                    like,
                });
                return;
            }
        }
        let (Some(base), Some(before)) = (
            cx.world
                .arena
                .get_by_id(layer)
                .ok()
                .map(crate::three::View3D::of),
            doc::raster(&cx.world.arena, layer)
                .and_then(|raster| raster.bytes())
                .map(<[u8]>::to_vec),
        ) else {
            return;
        };
        let mode = if modifiers.shift {
            1
        } else if modifiers.command {
            2
        } else {
            0
        };
        self.gesture = Some(Gesture::Orbit {
            layer,
            start: pos,
            base,
            before,
            mode,
        });
    }

    /// The picked joint, when `local` (on the layer) is on its sphere.
    fn sphere_at(&self, sight: &FigureSight, local: [f32; 2]) -> Option<usize> {
        let joint = self.figure_joint?;
        let at = crate::figure::handle_at(&sight.pose, &sight.body, joint)?;
        let center = sight.lens.project(at)?;
        let zoom = self.doc().map_or(1.0, |doc| doc.view.zoom).max(0.01);
        ((local[0] - center[0]).hypot(local[1] - center[1]) <= SPHERE_RADIUS / zoom)
            .then_some(joint)
    }

    /// The right button pressed: on the picked joint's sphere it starts
    /// rolling the sphere. `false` leaves the press to other tools.
    pub(crate) fn roll_press(
        &mut self,
        pos: Pos2,
        viewport: egui::Rect,
        size: [u32; 2],
        cx: &mut AppletContext<'_>,
    ) -> bool {
        if self.toolbox.tool() != Tool::Operation {
            return false;
        }
        let Some(layer) = self.layer() else {
            return false;
        };
        let Some(sight) = self.figure_sight(&cx.world.arena, layer) else {
            return false;
        };
        let Some(p) = self
            .doc()
            .map(|doc| doc.view.to_picture(viewport, size, pos))
        else {
            return false;
        };
        let local = [p.x - sight.offset[0], p.y - sight.offset[1]];
        let Some(joint) = self.sphere_at(&sight, local) else {
            return false;
        };
        let (Some(before), Some(like)) = (
            doc::raster(&cx.world.arena, layer)
                .and_then(|raster| raster.bytes())
                .map(<[u8]>::to_vec),
            crate::figure::handle_at(&sight.pose, &sight.body, joint),
        ) else {
            return false;
        };
        let place = sight.body.place.position;
        self.gesture = Some(Gesture::Pose {
            layer,
            joint,
            start: pos,
            base: sight.pose,
            before,
            how: ROLL,
            stood: place.map(Some),
            grip: local,
            like,
        });
        true
    }

    /// A drawing figure posed by a drag to `pos`: its picked part taken
    /// where the pointer goes (its limb following, pinned hands and feet
    /// staying put), or rolled like a ball.
    pub(super) fn pose_drag(
        &mut self,
        pos: Pos2,
        viewport: egui::Rect,
        size: [u32; 2],
        cx: &mut AppletContext<'_>,
    ) {
        let Some(Gesture::Pose {
            layer,
            joint,
            start,
            base,
            how,
            stood,
            grip,
            like,
            ..
        }) = &self.gesture
        else {
            return;
        };
        let (layer, joint, how, grip, like) = (*layer, *joint, *how, *grip, *like);
        let stood = *stood;
        let (dx, dy) = (pos.x - start.x, pos.y - start.y);
        let base = base.clone();
        let mut pose = base.clone();
        if pose.0.len() <= joint {
            return;
        }
        let Some(sight) = self.figure_sight(&cx.world.arena, layer) else {
            return;
        };
        // The body as it stood when the drag began: the previews since
        // have moved it.
        let mut body = sight.body;
        body.place.position = stood.map(|value| value.unwrap_or(0.0));
        let keep = self.figure_limits;
        let pinned: Vec<usize> = cx
            .world
            .arena
            .get_by_id(sight.model)
            .map(crate::figure::pins_of)
            .unwrap_or_default();
        let mut stands = None;
        let here = self
            .doc()
            .map(|doc| doc.view.to_picture(viewport, size, pos));
        let local = here.map(|p| [p.x - sight.offset[0], p.y - sight.offset[1]]);
        // A press that has not moved yet moves nothing.
        if how == MOVE_ROOT && local.is_some_and(|local| local == grip) {
            return;
        }
        match (how, local) {
            (ROLL, _) => {
                // Against the pointer: right and down spin the near side
                // left and up.
                let [right, up] = sight.lens.axes();
                let axis = [0, 1, 2].map(|k| up[k] * dx + right[k] * dy);
                let by = -dx.hypot(dy) * ROLL_SPEED;
                pose = crate::figure::rolled(&base, &body, joint, axis, by, keep);
            }
            (MOVE, Some(local)) => {
                // Where the carried point is taken: as far across the
                // layer as the pointer went, as far from the camera as
                // it was.
                let Some(from) = sight.lens.project(like) else {
                    return;
                };
                let to = [from[0] + local[0] - grip[0], from[1] + local[1] - grip[1]];
                let target = sight.lens.unproject(to, like);
                pose = match crate::figure::limb_of(&body, joint) {
                    // An invisible node set on the end of the limb as it
                    // stood when the drag began: the drag moves the node,
                    // the limb reaches for it and its end bone copies the
                    // node's turn. The picked bone is not the handle.
                    Some(limb) => match crate::figure::Handle::on(&base, &body, &limb) {
                        Some(node) => crate::figure::reached(
                            &base,
                            &body,
                            &limb,
                            &node.moved_to(target),
                            keep,
                        ),
                        None => base.clone(),
                    },
                    None => crate::figure::aimed_at(&base, &body, joint, target, keep),
                };
            }
            (MOVE_ROOT, Some(local)) => {
                // The whole body, as far from the camera as it was.
                let lens = crate::three::Camera::new(
                    &cx.world
                        .arena
                        .get_by_id(layer)
                        .ok()
                        .map(crate::three::View3D::of)
                        .unwrap_or_default(),
                    self.figure_canvas(&cx.world.arena, layer),
                    body.frame(),
                );
                let Some(from) = lens.project(like) else {
                    return;
                };
                let to = lens.unproject(
                    [from[0] + local[0] - grip[0], from[1] + local[1] - grip[1]],
                    like,
                );
                let shift = [0, 1, 2].map(|axis| to[axis] - like[axis]);
                let (moved, position) = crate::figure::moved(&base, &body, shift, &pinned, keep);
                pose = moved;
                stands = Some(position);
            }
            _ => return,
        }
        // Pinned hands and feet stay where they were (but not the one
        // being dragged).
        let dragged = crate::figure::limb_of(&body, joint).and_then(|limb| limb.last().copied());
        let pins: Vec<usize> = pinned
            .into_iter()
            .filter(|pin| Some(*pin) != dragged)
            .collect();
        // (Moving the whole body has held them already.)
        if !pins.is_empty() && stands.is_none() {
            pose = crate::figure::held(&pose, &base, &body, &pins, keep);
        }
        self.preview_pose(cx, layer, &pose, stands);
    }

    /// The size of 3D layer `layer`'s picture.
    fn figure_canvas(&self, arena: &sue_core::Arena, layer: sue_core::EntityId) -> [u32; 2] {
        doc::raster(arena, layer).map_or([1, 1], |raster| [raster.width(), raster.height()])
    }

    /// How the drawing figure of 3D layer `layer` is seen: its camera,
    /// where the layer sits on the picture, and its model, pose and body.
    pub(crate) fn figure_sight(
        &self,
        arena: &sue_core::Arena,
        layer: sue_core::EntityId,
    ) -> Option<FigureSight> {
        let model = crate::figure::of_layer(arena, layer)?;
        let entity = arena.get_by_id(model).ok()?;
        let (pose, body) = (
            crate::figure::Pose::of(entity),
            crate::figure::Body::of(entity),
        );
        let view = crate::three::View3D::of(arena.get_by_id(layer).ok()?);
        let raster = doc::raster(arena, layer)?;
        let lens =
            crate::three::Camera::new(&view, [raster.width(), raster.height()], body.frame());
        let offset = self
            .doc()
            .and_then(|doc| {
                doc::layers(arena, doc.picture)
                    .into_iter()
                    .find(|info| info.id == layer)
            })
            .map_or([0.0; 2], |info| {
                [info.style.offset[0] as f32, info.style.offset[1] as f32]
            });
        Some(FigureSight {
            model,
            pose,
            body,
            lens,
            offset,
        })
    }

    /// The 3D camera turned, moved or brought nearer by a drag to `pos`.
    pub(super) fn orbit_drag(&mut self, pos: Pos2, cx: &mut AppletContext<'_>) {
        let Some(Gesture::Orbit {
            layer,
            start,
            base,
            mode,
            ..
        }) = &self.gesture
        else {
            return;
        };
        let (layer, start, base, mode) = (*layer, *start, *base, *mode);
        let (dx, dy) = (pos.x - start.x, pos.y - start.y);
        let mut view = base;
        match mode {
            1 => {
                let scale = base.distance / 600.0;
                view.pan = [base.pan[0] - dx * scale, base.pan[1] + dy * scale];
            }
            2 => view.distance = (base.distance * (dy / 200.0).exp()).clamp(0.6, 100.0),
            _ => {
                view.yaw = base.yaw - dx * 0.4;
                view.pitch = (base.pitch + dy * 0.4).clamp(-89.0, 89.0);
            }
        }
        self.preview_view3d(cx, layer, &view);
    }
}
