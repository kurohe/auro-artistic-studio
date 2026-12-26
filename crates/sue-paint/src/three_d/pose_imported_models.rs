//! Bone control on the canvas (drag a joint; right-drag rolls it) and the
//! camera of the model on the current layer.

use std::sync::Arc;

use egui::{Color32, Pos2, Rect, Shape, Stroke, Ui, pos2};
use sue_3d::pose::{Body, Handle, Pose, Rig, aimed_at, handle_at, limb_of, moved, reached, rolled};
use sue_core::txn::{SetPixels, SetProperty};
use sue_core::{EntityId, Value};
use sue_wm::AppletContext;

use crate::doc;
use crate::studio::SuePaint;
use crate::three::{DISTANCE, PITCH, View3D, YAW};

/// The layer property holding its model file.
pub(crate) const FILE: &str = "model3d.file";
const POSE: &str = "model3d.pose";
const STAND: &str = "model3d.position";
/// The joint sphere's radius on screen, in points.
const SPHERE: f32 = 11.0;
/// Degrees the sphere rolls for each point the pointer moves.
const ROLL_SPEED: f32 = 0.6;

#[derive(Clone)]
struct Drag {
    joint: usize,
    roll: bool,
    start: Pos2,
    grip: Pos2,
    base: Pose,
    stood: [f32; 3],
    like: [f32; 3],
}

#[derive(Clone)]
struct Posing {
    layer: EntityId,
    rig: Arc<Rig>,
    pose: Pose,
    stand: [f32; 3],
    view: View3D,
    picked: Option<usize>,
    drag: Option<Drag>,
    sliding: bool,
}

/// The layer lifted off the canvas for a drag, and the pixels it had.
#[derive(Clone)]
struct Lifted {
    layer: EntityId,
    pixels: Arc<Vec<u8>>,
}

fn lifted_key() -> egui::Id {
    egui::Id::unique("sue-paint-pose-lifted")
}

fn key() -> egui::Id {
    egui::Id::unique("sue-paint-pose")
}

impl SuePaint {
    /// The current layer's model, if it holds one.
    fn posing(&self, ctx: &egui::Context, cx: &AppletContext<'_>) -> Option<Posing> {
        let id = self.doc().and_then(|doc| doc.layer)?;
        let layer = cx.world.current().layer(id)?;
        let Some(Value::Bytes(bytes)) = layer.properties.get(FILE) else {
            return None;
        };
        let kept = ctx.data(|data| data.get_temp::<Posing>(key()));
        let mut posing = match kept.filter(|posing| posing.layer == id) {
            Some(posing) => posing,
            None => Posing {
                layer: id,
                rig: Rig::open(bytes)?,
                pose: Pose::default(),
                stand: [0.0; 3],
                view: View3D::default(),
                picked: None,
                drag: None,
                sliding: false,
            },
        };
        // Read the layer again while nothing is dragged, so undo shows.
        if posing.drag.is_none() && !posing.sliding {
            let text = layer.properties.str(POSE).unwrap_or_default();
            posing.pose = Pose::from_text_for(text, posing.rig.joints.len());
            posing.stand = match layer.properties.get(STAND) {
                Some(Value::Vec3(at)) => at.map(|value| value as f32),
                _ => [0.0; 3],
            };
            posing.view = View3D::of(layer);
        }
        Some(posing)
    }

    /// Writes `pixels` to `layer` outside undo and composites it again.
    fn show_pixels(&mut self, cx: &mut AppletContext<'_>, layer: EntityId, pixels: &[u8]) {
        let Some(bytes) = doc::raster_mut(cx.world.current_mut(), layer)
            .and_then(sue_core::RasterTile2D::bytes_mut)
            .filter(|bytes| bytes.len() == pixels.len())
        else {
            return;
        };
        bytes.copy_from_slice(pixels);
        if let Some(doc) = self.doc_mut() {
            doc.compositor
                .refresh(cx.world.current(), [0, 0, u32::MAX, u32::MAX]);
        }
    }

    /// Clears `layer` once, so only the dragged preview shows.
    fn lift_model(&mut self, ctx: &egui::Context, cx: &mut AppletContext<'_>, layer: EntityId) {
        if ctx.data(|data| data.get_temp::<Lifted>(lifted_key())).is_some() {
            return;
        }
        let Some(pixels) = doc::raster(cx.world.current(), layer)
            .and_then(|raster| raster.bytes().map(<[u8]>::to_vec))
        else {
            return;
        };
        self.show_pixels(cx, layer, &vec![0; pixels.len()]);
        let pixels = Arc::new(pixels);
        ctx.data_mut(|data| data.insert_temp(lifted_key(), Lifted { layer, pixels }));
    }

    /// Puts a lifted layer's pixels back.
    fn put_model_back(&mut self, ctx: &egui::Context, cx: &mut AppletContext<'_>) {
        if let Some(lifted) = ctx.data(|data| data.get_temp::<Lifted>(lifted_key())) {
            self.show_pixels(cx, lifted.layer, &lifted.pixels);
            ctx.data_mut(|data| data.remove::<Lifted>(lifted_key()));
        }
    }

    /// Draws the model again and records it as one undo step.
    fn keep_pose(&mut self, ctx: &egui::Context, cx: &mut AppletContext<'_>, posing: &Posing) {
        // Undo must return to the picture, not to the cleared layer.
        self.put_model_back(ctx, cx);
        let Some(raster) = doc::raster(cx.world.current(), posing.layer) else {
            return;
        };
        let size = [raster.width(), raster.height()];
        let Some(drawn) = posing
            .rig
            .draw(&posing.pose, posing.stand, &posing.view, size)
        else {
            return;
        };
        let (id, view) = (posing.layer, posing.view);
        let edit = doc::Edit::new("Pose")
            .then(SetProperty::new(id, POSE, Value::Text(posing.pose.to_text())))
            .then(SetProperty::new(id, STAND, Value::Vec3(posing.stand.map(f64::from))))
            .then(SetProperty::new(id, YAW, f64::from(view.yaw)))
            .then(SetProperty::new(id, PITCH, f64::from(view.pitch)))
            .then(SetProperty::new(id, DISTANCE, f64::from(view.distance)))
            .then(SetPixels::new(id, drawn, "Pose"));
        Self::apply(cx, edit);
    }

    /// The joints over the canvas. Answers whether the pointer is theirs,
    /// and what to paint over the picture.
    pub(crate) fn bones_ui(
        &mut self,
        ui: &Ui,
        viewport: Rect,
        size: [u32; 2],
        cx: &mut AppletContext<'_>,
    ) -> (bool, Vec<Shape>) {
        let ctx = ui.ctx().clone();
        let mut marks = Vec::new();
        if self.dialog.is_some() {
            return (false, marks);
        }
        let Some(mut posing) = self.posing(&ctx, cx) else {
            self.put_model_back(&ctx, cx);
            return (false, marks);
        };
        let Some(view) = self.doc().map(|doc| doc.view.clone()) else {
            return (false, marks);
        };
        let (pointer, primary, secondary, down) = ctx.input(|input| {
            (
                input.pointer.latest_pos(),
                input.pointer.primary_pressed(),
                input.pointer.secondary_pressed(),
                input.pointer.any_down(),
            )
        });
        let rig = posing.rig.clone();
        let lens = rig.camera(&posing.view, size);
        let screen = |at: [f32; 3]| {
            lens.project(at)
                .map(|p| view.to_screen(viewport, size, pos2(p[0], p[1])))
        };
        let body = Body::at(&rig, posing.stand);
        let dots: Vec<(usize, Pos2)> = (0..rig.joints.len())
            .filter_map(|joint| Some((joint, screen(handle_at(&posing.pose, &body, joint)?)?)))
            .collect();
        let mut busy = posing.drag.is_some();
        if posing.drag.is_none()
            && (primary || secondary)
            && let Some(pos) = pointer
            && viewport.contains(pos)
            && ctx.layer_id_at(pos) == Some(ui.layer_id())
            && let Some(&(joint, _)) = dots
                .iter()
                .filter(|(_, at)| at.distance(pos) <= SPHERE)
                .min_by(|a, b| a.1.distance(pos).total_cmp(&b.1.distance(pos)))
            && let Some(like) = handle_at(&posing.pose, &body, joint)
        {
            posing.picked = Some(joint);
            posing.drag = Some(Drag {
                joint,
                roll: secondary,
                start: pos,
                grip: view.to_picture(viewport, size, pos),
                base: posing.pose.clone(),
                stood: posing.stand,
                like,
            });
            busy = true;
        }
        let mut finished = false;
        if let Some(drag) = &posing.drag {
            if let Some(pos) = pointer.filter(|pos| *pos != drag.start) {
                let body = Body::at(&rig, drag.stood);
                if drag.roll {
                    let [right, up] = lens.axes();
                    let by = pos - drag.start;
                    let axis = [0, 1, 2].map(|k| up[k] * by.x + right[k] * by.y);
                    let turn = -by.length() * ROLL_SPEED;
                    posing.pose = rolled(&drag.base, &body, drag.joint, axis, turn, false);
                } else if let Some(from) = lens.project(drag.like) {
                    let here = view.to_picture(viewport, size, pos);
                    let to = [
                        from[0] + here.x - drag.grip.x,
                        from[1] + here.y - drag.grip.y,
                    ];
                    let target = lens.unproject(to, drag.like);
                    if rig.joints[drag.joint].parent.is_none() {
                        // The root carries the whole figure.
                        let shift = [0, 1, 2].map(|k| target[k] - drag.like[k]);
                        (posing.pose, posing.stand) =
                            moved(&drag.base, &body, shift, &[], false);
                    } else {
                        posing.pose = match limb_of(&body, drag.joint) {
                            Some(limb) => Handle::on(&drag.base, &body, &limb).map_or_else(
                                || drag.base.clone(),
                                |node| {
                                    let node = node.moved_to(target);
                                    reached(&drag.base, &body, &limb, &node, false)
                                },
                            ),
                            None => aimed_at(&drag.base, &body, drag.joint, target, false),
                        };
                    }
                }
            }
            finished = !down;
        }
        // While dragged, the model is lifted off the picture and drawn
        // by the GPU as flat triangles; nothing is composited again
        // until it is let go.
        let lifted = ctx.data(|data| data.get_temp::<Lifted>(lifted_key()));
        if lifted.is_some_and(|lifted| lifted.layer != posing.layer) {
            self.put_model_back(&ctx, cx);
        }
        let moving = posing.sliding
            || posing
                .drag
                .as_ref()
                .is_some_and(|drag| drag.base != posing.pose || drag.stood != posing.stand);
        if moving && !finished {
            self.lift_model(&ctx, cx, posing.layer);
            let mut mesh = egui::Mesh::default();
            for face in rig.preview(&posing.pose, posing.stand, &posing.view, size) {
                let [r, g, b] = face.color.map(|c| {
                    let lit = c * face.light;
                    ((lit + (1.0 - lit) * face.fog) * 255.0).round() as u8
                });
                for p in face.p {
                    let at = view.to_screen(viewport, size, pos2(p[0], p[1]));
                    mesh.indices.push(mesh.vertices.len() as u32);
                    mesh.colored_vertex(at, Color32::from_rgb(r, g, b));
                }
            }
            marks.push(Shape::mesh(mesh));
            ctx.request_repaint();
        } else if !moving {
            self.put_model_back(&ctx, cx);
        }
        // The skeleton, as it is now.
        let body = Body::at(&rig, posing.stand);
        let placed: Vec<Option<Pos2>> = (0..rig.joints.len())
            .map(|joint| screen(handle_at(&posing.pose, &body, joint)?))
            .collect();
        for (joint, at) in placed.iter().enumerate() {
            let Some(at) = *at else {
                continue;
            };
            if let Some(Some(from)) = rig.joints[joint].parent.map(|parent| placed[parent]) {
                marks.push(Shape::line_segment(
                    [from, at],
                    Stroke::new(1.5, Color32::from_rgb(90, 160, 255)),
                ));
            }
            let color = if posing.picked == Some(joint) {
                Color32::from_rgb(255, 160, 40)
            } else {
                Color32::from_rgb(90, 160, 255)
            };
            marks.push(Shape::circle_filled(at, 4.0, color));
            if posing.picked == Some(joint) {
                marks.push(Shape::circle_stroke(at, SPHERE, Stroke::new(1.5, color)));
            }
        }
        if finished {
            let changed = posing
                .drag
                .take()
                .is_some_and(|drag| drag.base != posing.pose || drag.stood != posing.stand);
            if changed {
                self.keep_pose(&ctx, cx, &posing);
            } else {
                self.put_model_back(&ctx, cx);
            }
        }
        ctx.data_mut(|data| data.insert_temp(key(), posing));
        (busy, marks)
    }

    /// The camera window of the model on the current layer.
    pub(crate) fn pose_ui(&mut self, ctx: &egui::Context, cx: &mut AppletContext<'_>) {
        let Some(mut posing) = self.posing(ctx, cx) else {
            return;
        };
        let mut finished = false;
        egui::Window::new("3D model")
            .order(egui::Order::Foreground)
            .default_pos([80.0, 120.0])
            .resizable(false)
            .show(ctx, |ui| {
                posing.sliding = false;
                let view = &mut posing.view;
                for (value, min, max, label) in [
                    (&mut view.yaw, -180.0, 180.0, "Orbit"),
                    (&mut view.pitch, -89.0, 89.0, "Height"),
                    (&mut view.distance, 1.0, 20.0, "Distance"),
                ] {
                    let slider = ui.add(egui::Slider::new(value, min..=max).text(label));
                    posing.sliding |= slider.dragged();
                    finished |= slider.drag_stopped() || (slider.changed() && !slider.dragged());
                }
                if posing.rig.joints.is_empty() {
                    ui.label("This model has no bones, so it cannot be posed.");
                } else if ui.button("Reset pose").clicked() {
                    posing.pose = Pose::from_text_for("", posing.rig.joints.len());
                    posing.stand = [0.0; 3];
                    finished = true;
                }
            });
        if finished {
            posing.sliding = false;
            self.keep_pose(ctx, cx, &posing);
        }
        ctx.data_mut(|data| data.insert_temp(key(), posing));
    }
}
