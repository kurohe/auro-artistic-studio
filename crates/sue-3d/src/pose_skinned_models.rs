//! An imported model's skeleton, posed by dragging its joints (ported from
//! the old drawing figures), and drawn from a camera.

use std::sync::Arc;

use sue_core::RasterTile2D;

use crate::model::parse_obj;
use crate::parse_gltf::{Gltf, Parsed, parse};
use crate::render::{
    Camera, Face, Placement, Surface, View3D, draw, faces, frame_of_points, render_surface,
};

#[path = "drag_joints_into_poses.rs"]
mod posing;
pub use posing::{Handle, aimed_at, limb_of, moved, reached, rolled};

/// One joint of a skeleton.
pub struct Joint {
    /// The joint it hangs from.
    pub parent: Option<usize>,
    /// Where it is from its parent.
    pub offset: [f32; 3],
    /// Where its bone ends, from the joint.
    pub bone: [f32; 3],
}

/// A model and its skeleton, read once.
pub struct Rig {
    parsed: Parsed,
    /// The joints.
    pub joints: Vec<Joint>,
    /// The joints, parents first.
    order: Vec<usize>,
}

/// A skeleton where it stands.
#[derive(Clone, Copy)]
pub struct Body<'a> {
    /// The model.
    pub rig: &'a Rig,
    /// Keep joints within angle limits.
    pub limits: bool,
    /// Where it stands.
    pub place: Placement,
}

impl<'a> Body<'a> {
    /// `rig` standing at `position`.
    #[must_use]
    pub fn at(rig: &'a Rig, position: [f32; 3]) -> Self {
        Self {
            rig,
            limits: false,
            place: Placement {
                position,
                ..Placement::default()
            },
        }
    }
}

mod rig {
    use super::{Body, IDENTITY, Mat3, Pose, Rig, add, apply, euler, mul};

    pub(super) fn shaped<'a>(body: &Body<'a>) -> &'a Rig {
        body.rig
    }

    pub(super) fn posed(pose: &Pose, shaped: &Rig, _body: &Body<'_>) -> Vec<([f32; 3], Mat3)> {
        let mut placed = vec![([0.0_f32; 3], IDENTITY); shaped.joints.len()];
        for &index in &shaped.order {
            let joint = &shaped.joints[index];
            let turn = euler(pose.0.get(index).copied().unwrap_or([0.0; 3]));
            placed[index] = match joint.parent {
                Some(parent) => {
                    let (from, frame) = placed[parent];
                    (add(from, apply(&frame, joint.offset)), mul(&frame, &turn))
                }
                None => (joint.offset, turn),
            };
        }
        placed
    }
}

impl Rig {
    /// Reads a self-contained GLB or an OBJ. `None` if it cannot be read.
    #[must_use]
    pub fn open(bytes: &[u8]) -> Option<Arc<Self>> {
        let parsed = if bytes.starts_with(b"glTF") {
            Gltf::read(bytes, &|_| None).and_then(|gltf| parse(&gltf))
        } else {
            parse_obj(bytes)
        }
        .ok()?;
        let bones = &parsed.bones;
        let sub = |a: [f32; 3], b: [f32; 3]| [0, 1, 2].map(|i| a[i] - b[i]);
        let joints: Vec<Joint> = bones
            .iter()
            .enumerate()
            .map(|(index, (_, parent, at))| {
                let children: Vec<[f32; 3]> = bones
                    .iter()
                    .filter(|child| child.1 == Some(index))
                    .map(|child| child.2)
                    .collect();
                let offset = parent.map_or(*at, |parent| sub(*at, bones[parent].2));
                // Toward its children; a leaf carries on from its parent.
                let bone = if children.is_empty() {
                    parent.map_or([0.0; 3], |_| offset.map(|value| value * 0.5))
                } else {
                    let count = children.len() as f32;
                    sub(
                        [0, 1, 2].map(|i| children.iter().map(|c| c[i]).sum::<f32>() / count),
                        *at,
                    )
                };
                Joint {
                    parent: *parent,
                    offset,
                    bone,
                }
            })
            .collect();
        let mut order = Vec::with_capacity(joints.len());
        let mut done = vec![false; joints.len()];
        loop {
            let before = order.len();
            for (index, joint) in joints.iter().enumerate() {
                if !done[index] && joint.parent.is_none_or(|parent| done[parent]) {
                    done[index] = true;
                    order.push(index);
                }
            }
            if order.len() == before {
                break;
            }
        }
        Some(Arc::new(Self {
            parsed,
            joints,
            order,
        }))
    }

    /// The camera `view` makes on a `size` canvas.
    #[must_use]
    pub fn camera(&self, view: &View3D, size: [u32; 2]) -> Camera {
        Camera::new(view, size, frame_of_points(&self.parsed.points))
    }

    /// The posed model as flat triangles on a `size` canvas, far ones
    /// first: what is shown while it is dragged.
    #[must_use]
    pub fn preview(
        &self,
        pose: &Pose,
        position: [f32; 3],
        view: &View3D,
        size: [u32; 2],
    ) -> Vec<Face> {
        let surface = self.surface(pose, position);
        let frame = frame_of_points(&self.parsed.points);
        let (mut shown, _, _) = faces(&surface, view, size, frame);
        let far = |face: &Face| face.p.iter().map(|p| p[2]).sum::<f32>();
        shown.sort_by(|a, b| far(b).total_cmp(&far(a)));
        shown
    }

    /// The model posed, standing at `position`, on a `size` canvas.
    #[must_use]
    pub fn draw(
        &self,
        pose: &Pose,
        position: [f32; 3],
        view: &View3D,
        size: [u32; 2],
    ) -> Option<RasterTile2D> {
        // Shaded only: no outline.
        let view = View3D { style: 0, ..*view };
        let surface = self.surface(pose, position);
        let frame = frame_of_points(&self.parsed.points);
        draw(&render_surface(&surface, &view, size, frame), &view)
    }

    /// The model's skin bent to `pose`, standing at `position`.
    fn surface(&self, pose: &Pose, position: [f32; 3]) -> Surface {
        let model = &self.parsed;
        let placed = rig::posed(pose, self, &Body::at(self, position));
        let mut points = model.points.clone();
        for morph in &model.morphs {
            for (point, by) in points.iter_mut().zip(&morph.moves) {
                *point = [0, 1, 2].map(|i| point[i] + by[i] * morph.rest);
            }
        }
        for (index, point) in points.iter_mut().enumerate() {
            let (mut sum, mut total) = ([0.0_f32; 3], 0.0);
            for &(bone, weight) in model.skin.get(index).into_iter().flatten() {
                let bone = usize::from(bone);
                if weight > 0.0 && bone < placed.len() {
                    let rest = model.bones[bone].2;
                    let (at, frame) = placed[bone];
                    let moved = add(at, apply(&frame, [0, 1, 2].map(|i| point[i] - rest[i])));
                    sum = [0, 1, 2].map(|i| sum[i] + moved[i] * weight);
                    total += weight;
                }
            }
            if total > 0.0 {
                *point = sum.map(|value| value / total);
            }
            *point = add(*point, position);
        }
        Surface {
            positions: points,
            indices: model.tris.clone(),
            colors: model.colors.clone(),
            uvs: model.uvs.clone(),
            skins: model.skins.clone(),
            textures: model.textures.clone(),
        }
    }
}

/// How every joint is turned, in degrees about its x, y and z.
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Pose(pub Vec<[f32; 3]>);

impl Pose {
    /// The pose as text: `v1;` then every joint's `x,y,z`, `;` between.
    #[must_use]
    pub fn to_text(&self) -> String {
        let joints: Vec<String> = self
            .0
            .iter()
            .map(|[x, y, z]| format!("{x},{y},{z}"))
            .collect();
        format!("v1;{}", joints.join(";"))
    }

    /// A pose of `count` joints from [`Self::to_text`].
    #[must_use]
    pub fn from_text_for(text: &str, count: usize) -> Self {
        let mut pose = Self(vec![[0.0; 3]; count]);
        let Some(body) = text.strip_prefix("v1;") else {
            return pose;
        };
        for (at, joint) in body.split(';').enumerate().take(count) {
            let values: Vec<f32> = joint
                .split(',')
                .filter_map(|value| value.parse().ok())
                .collect();
            if let [x, y, z] = values.as_slice() {
                pose.0[at] = [*x, *y, *z];
            }
        }
        pose
    }

}

pub type Mat3 = [[f32; 3]; 3];

fn mul(a: &Mat3, b: &Mat3) -> Mat3 {
    let mut out = [[0.0; 3]; 3];
    for (row, out_row) in out.iter_mut().enumerate() {
        for (column, value) in out_row.iter_mut().enumerate() {
            *value = (0..3).map(|k| a[row][k] * b[k][column]).sum();
        }
    }
    out
}

fn apply(m: &Mat3, v: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|row| m[row][0] * v[0] + m[row][1] * v[1] + m[row][2] * v[2])
}

/// The turn by `[x, y, z]` degrees: about z, then y, then x.
fn euler([x, y, z]: [f32; 3]) -> Mat3 {
    let (sx, cx) = x.to_radians().sin_cos();
    let (sy, cy) = y.to_radians().sin_cos();
    let (sz, cz) = z.to_radians().sin_cos();
    let rx = [[1.0, 0.0, 0.0], [0.0, cx, -sx], [0.0, sx, cx]];
    let ry = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
    let rz = [[cz, -sz, 0.0], [sz, cz, 0.0], [0.0, 0.0, 1.0]];
    mul(&mul(&rz, &ry), &rx)
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// Where every joint is and how it is turned, for `pose`.
#[must_use]
pub fn solve(pose: &Pose, body: &Body<'_>) -> Vec<([f32; 3], Mat3)> {
    let shaped = rig::shaped(body);
    let stand = body.place.matrix();
    rig::posed(pose, shaped, body)
        .into_iter()
        .map(|(at, frame)| {
            (
                add(body.place.position, apply(&stand, at)),
                mul(&stand, &frame),
            )
        })
        .collect()
}

fn transpose(m: &Mat3) -> Mat3 {
    [0, 1, 2].map(|row| [0, 1, 2].map(|column| m[column][row]))
}

fn unit(v: [f32; 3]) -> Option<[f32; 3]> {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    (length > 1e-6).then(|| v.map(|value| value / length))
}

/// The shortest turn that takes unit `from` onto unit `to`.
fn between(from: [f32; 3], to: [f32; 3]) -> Mat3 {
    let dot = (from[0] * to[0] + from[1] * to[1] + from[2] * to[2]).clamp(-1.0, 1.0);
    let cross = [
        from[1] * to[2] - from[2] * to[1],
        from[2] * to[0] - from[0] * to[2],
        from[0] * to[1] - from[1] * to[0],
    ];
    let axis = unit(cross).unwrap_or_else(|| {
        // Opposite: any axis across `from`.
        let other = if from[0].abs() < 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        unit([
            from[1] * other[2] - from[2] * other[1],
            from[2] * other[0] - from[0] * other[2],
            from[0] * other[1] - from[1] * other[0],
        ])
        .unwrap_or([0.0, 0.0, 1.0])
    });
    let angle = dot.acos();
    let (sin, cos) = angle.sin_cos();
    let [x, y, z] = axis;
    let t = 1.0 - cos;
    [
        [t * x * x + cos, t * x * y - sin * z, t * x * z + sin * y],
        [t * x * y + sin * z, t * y * y + cos, t * y * z - sin * x],
        [t * x * z - sin * y, t * y * z + sin * x, t * z * z + cos],
    ]
}

/// The degrees about x, y and z of turn `m`, as [`euler`] composes them.
fn degrees(m: &Mat3) -> [f32; 3] {
    let y = (-m[2][0]).clamp(-1.0, 1.0).asin();
    let x = m[2][1].atan2(m[2][2]);
    let z = m[1][0].atan2(m[0][0]);
    [x.to_degrees(), y.to_degrees(), z.to_degrees()]
}

pub(crate) const IDENTITY: Mat3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// Where the drag sphere of joint `joint` sits: on the joint when a limb
/// reaches for it (or it is the root), else on the far end of its bone.
#[must_use]
pub fn handle_at(pose: &Pose, body: &Body<'_>, joint: usize) -> Option<[f32; 3]> {
    let (start, frame) = *solve(pose, body).get(joint)?;
    let table = rig::shaped(body).joints.get(joint)?;
    let end = add(start, apply(&frame, table.bone));
    let root = table.parent.is_none();
    Some(if root || limb_of(body, joint).is_some() { start } else { end })
}

