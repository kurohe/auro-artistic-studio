//! Drawing figures, as in Clip Studio Paint: an armature that people pose
//! to draw from, on a 3D layer. Sue ships no body, hand or head of its
//! own: a figure's armature and surface come from an imported model
//! ([`crate::model3d`]), and every operation (posing, limits, inverse
//! kinematics) works on whatever joints that armature has.
//!
//! A figure is a model entity of class [`CLASS`] whose pose is its
//! [`POSE`] property: the turn of every joint, in degrees about the
//! joint's own x, y and z axes. A pose is kept as text by
//! [`Pose::to_text`] (`v1;x,y,z;x,y,z;...`) and read back by
//! [`Pose::from_text_for`]; joints a text lacks stay unturned and
//! joints it has too many of are dropped. [`Pose::of`] reads a figure
//! model's pose, and [`set_pose`] is the one undo step that poses it.
//!
//! Dragging a part pulls a limb through an invisible [`Handle`]: see
//! [`reached`].

use sue_core::txn::{ReplaceComponent, SetProperty};
use sue_core::{Arena, Entity, EntityId, MeshBuffer3D, Value};
use sue_model::{Geometry, PrimKind};

use crate::doc::Edit;

#[path = "drag_joints_into_poses.rs"]
mod posing;
#[path = "define_figure_rig.rs"]
pub(crate) mod rig;
#[path = "bend_figure_skin.rs"]
pub(crate) mod skin;
pub use posing::{
    Handle, Limits, aimed_at, hanging, held, limb_of, limited, limits, moved, reached, retargeted,
    rolled,
};

/// The class of a drawing figure's model entity.
pub const CLASS: &str = "sue.paint.figure";
/// The pose, as text (see [`Pose::to_text`]).
pub const POSE: &str = "figure.pose";
/// An imported figure keeps to joint angle limits (`Bool`; off unless
/// set on: its file says nothing of how far its bones may turn, so the
/// limits are the same wide ones for every bone).
pub const LIMITS: &str = "figure.limits";
/// The hands and feet pinned where they are while the rest of the body
/// is posed: their joint numbers, `,` between (`Text`).
pub const PINS: &str = "figure.pins";

/// One joint: its name, the joint it hangs from, where it sits on that
/// joint's bone at rest, its own bone, and the body part's half widths
/// across (x) and through (z) at each end of the bone.
#[derive(Clone, Copy, Debug)]
pub struct Joint {
    /// What people read.
    pub name: &'static str,
    /// The joint it hangs from (none for the hips).
    pub parent: Option<usize>,
    /// Where it sits in its parent's frame at rest.
    pub offset: [f32; 3],
    /// Its bone, in its own frame at rest.
    pub bone: [f32; 3],
    /// Half widths at the bone's start, across and through.
    pub start: [f32; 2],
    /// Half widths at the bone's end.
    pub end: [f32; 2],
    /// The joint on the other side (left for right and back), if any.
    pub mirror: Option<usize>,
}

/// What a figure is posed with: its imported skeleton, whether that
/// keeps to joint limits, and where it stands on its 3D layer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Body {
    /// An imported model's skeleton, by number (0 for none).
    pub rig: u64,
    /// The model keeps to joint angle limits ([`LIMITS`]).
    pub limits: bool,
    /// Where it stands, how it is turned and how large it is.
    pub place: crate::three::Placement,
}

impl Body {
    /// The body of figure model `entity`.
    #[must_use]
    pub fn of(entity: &Entity) -> Self {
        Self {
            rig: crate::model3d::rig_of(entity),
            limits: entity
                .property(LIMITS)
                .and_then(Value::as_bool)
                .unwrap_or(false),
            place: crate::three::Placement::of(entity),
        }
    }

    /// The middle and size the figure is framed by, so posing never
    /// changes how large it shows.
    #[must_use]
    pub fn frame(&self) -> ([f32; 3], f32) {
        rig::shaped(self).frame.unwrap_or(([0.0; 3], 2.0))
    }

    /// The pose as modeled: no joint turned.
    #[must_use]
    pub fn standing(&self) -> Pose {
        Pose(vec![[0.0; 3]; rig::shaped(self).joints.len()])
    }

    /// The joints at the figure's size.
    #[must_use]
    pub fn joints(&self) -> Vec<Joint> {
        let scale = self.place.scale;
        rig::shaped(self)
            .joints
            .iter()
            .map(|joint| Joint {
                offset: joint.offset.map(|value| value * scale),
                bone: joint.bone.map(|value| value * scale),
                start: joint.start.map(|value| value * scale),
                end: joint.end.map(|value| value * scale),
                ..*joint
            })
            .collect()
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

    /// The pose of figure model `entity`.
    #[must_use]
    pub fn of(entity: &Entity) -> Self {
        let body = Body::of(entity);
        let count = body.joints().len();
        entity
            .property(POSE)
            .and_then(Value::as_str)
            .map_or_else(|| body.standing(), |text| Self::from_text_for(text, count))
    }
}

type Mat3 = [[f32; 3]; 3];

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
pub fn solve(pose: &Pose, body: &Body) -> Vec<([f32; 3], Mat3)> {
    let shaped = rig::shaped(body);
    let stand = body.place.matrix();
    rig::posed(pose, &shaped, body)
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

/// Each joint's bone, start and end, for `pose`.
#[must_use]
pub fn bones(pose: &Pose, body: &Body) -> Vec<([f32; 3], [f32; 3])> {
    solve(pose, body)
        .iter()
        .zip(body.joints().iter())
        .map(|((start, frame), joint)| (*start, add(*start, apply(frame, joint.bone))))
        .collect()
}

/// The posed body as a surface to draw: its skin bent to the pose, with
/// its guide lines and the relief of its hands.
#[must_use]
pub fn surface(pose: &Pose, body: &Body) -> crate::three::Surface {
    rig::surface(pose, body)
}

/// The posed body as `view` sees it on a `size` canvas.
#[must_use]
pub fn render(
    pose: &Pose,
    body: &Body,
    view: &crate::three::View3D,
    size: [u32; 2],
) -> crate::three::Buffers {
    crate::three::render_surface(&surface(pose, body), view, size, body.frame())
}

/// The posed body as one shape of triangles.
#[must_use]
pub fn geometry(pose: &Pose, body: &Body) -> Geometry {
    let surface = surface(pose, body);
    let mut geometry = Geometry::new();
    let ids: Vec<u32> = surface
        .positions
        .iter()
        .map(|p| geometry.add_point(p.map(f64::from)))
        .collect();
    for t in surface.indices.as_chunks::<3>().0 {
        let _ = geometry.add_prim(PrimKind::Polygon, &t.map(|i| ids[i as usize]));
    }
    geometry
}

/// The posed body as triangles.
#[must_use]
pub fn mesh(pose: &Pose, body: &Body) -> MeshBuffer3D {
    let surface = surface(pose, body);
    MeshBuffer3D::new(surface.positions, surface.indices).unwrap_or_default()
}

/// The drag sphere's radius on screen, in points.
pub const SPHERE_RADIUS: f32 = 11.0;

/// Where the drag sphere of joint `joint` sits: on the joint when a limb
/// reaches for it (or it is the root), else on the far end of its bone.
#[must_use]
pub fn handle_at(pose: &Pose, body: &Body, joint: usize) -> Option<[f32; 3]> {
    let (start, end) = *bones(pose, body).get(joint)?;
    let root = body.joints().get(joint)?.parent.is_none();
    Some(if root || limb_of(body, joint).is_some() { start } else { end })
}

/// The hands and feet pinned on figure model `entity`, by joint.
#[must_use]
pub fn pins_of(entity: &Entity) -> Vec<usize> {
    entity
        .property(PINS)
        .and_then(Value::as_str)
        .map(|text| {
            text.split(',')
                .filter_map(|joint| joint.trim().parse().ok())
                .collect()
        })
        .unwrap_or_default()
}

/// `pins` as [`PINS`] keeps them.
#[must_use]
pub fn pins_text(pins: &[usize]) -> String {
    pins.iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

/// `true` if `entity` is a drawing figure.
#[must_use]
pub fn is_figure(entity: &Entity) -> bool {
    entity.class() == CLASS
}

/// The figure model shown by 3D layer `layer`, if it shows one.
#[must_use]
pub fn of_layer(arena: &Arena, layer: EntityId) -> Option<EntityId> {
    let model = crate::three::model_of(arena, layer)?;
    arena
        .get_by_id(model)
        .ok()
        .filter(|entity| is_figure(entity))
        .map(Entity::id)
}

/// The edit that poses the figure of 3D layer `layer` as `pose` and draws
/// the layer again, as one step named `label`.
#[must_use]
pub fn set_pose(arena: &Arena, layer: EntityId, pose: &Pose, label: &str) -> Option<Edit> {
    let model = of_layer(arena, layer)?;
    let raster = crate::doc::raster(arena, layer)?;
    let size = [raster.width(), raster.height()];
    let view = crate::three::View3D::of(arena.get_by_id(layer).ok()?);
    let body = Body::of(arena.get_by_id(model).ok()?);
    let buffers = render(pose, &body, &view, size);
    let drawn = crate::three::draw(&buffers, &view)?;
    Some(
        Edit::new(label)
            .then(SetProperty::new(model, POSE, pose.to_text()))
            .then(ReplaceComponent::new(layer, drawn, label)),
    )
}

/// [`set_pose`], also standing the figure at `position`, as one step:
/// what moving the whole body records.
#[must_use]
pub fn set_pose_placed(
    arena: &Arena,
    layer: EntityId,
    pose: &Pose,
    position: [f32; 3],
    label: &str,
) -> Option<Edit> {
    let model = of_layer(arena, layer)?;
    let raster = crate::doc::raster(arena, layer)?;
    let size = [raster.width(), raster.height()];
    let view = crate::three::View3D::of(arena.get_by_id(layer).ok()?);
    let mut body = Body::of(arena.get_by_id(model).ok()?);
    body.place.position = position;
    let buffers = render(pose, &body, &view, size);
    let drawn = crate::three::draw(&buffers, &view)?;
    let mut edit = Edit::new(label).then(SetProperty::new(model, POSE, pose.to_text()));
    for (key, value) in [
        (crate::three::OBJECT_X, position[0]),
        (crate::three::OBJECT_Y, position[1]),
        (crate::three::OBJECT_Z, position[2]),
    ] {
        edit = edit.then(SetProperty::new(model, key, f64::from(value)));
    }
    Some(edit.then(ReplaceComponent::new(layer, drawn, label)))
}
