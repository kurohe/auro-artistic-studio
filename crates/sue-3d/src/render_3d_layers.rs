//! 3D layers, as in Clip Studio Paint: a layer that shows a 3D model (one
//! of Sue Paint's shapes, or a model imported from a file) as the camera
//! sees it, drawn shaded, as line art, or both, and turned into lines and
//! tones to draw over.
//!
//! A 3D layer is a picture layer marked with [`CLASS`] and linked by its
//! `view3d.model` property to an imported model; the camera, light and look
//! are its properties, and its pixels are the model
//! drawn by a small software renderer (a depth buffer, flat shading, and
//! lines where the depth jumps or the surface folds).

use sue_core::txn::SetProperty;
use sue_core::{Document, EntityId, Layer, MeshBuffer3D, PixelFormat, RasterTile2D, Value};
use sue_model::{Geometry, PrimKind};

/// The class of a 3D layer.
pub const CLASS: &str = "sue.paint.layer3d";
/// Property linking a 3D layer to its model id.
pub const REF: &str = "view3d.model";
const LAYER_CLASS: &str = "sue.paint.class";
/// How far round the model the camera is, in degrees (`Float`).
pub const YAW: &str = "view3d.yaw";
/// How far above it, in degrees (`Float`).
pub const PITCH: &str = "view3d.pitch";
/// How far away, in model sizes (`Float`).
pub const DISTANCE: &str = "view3d.distance";
/// The camera's field of view, in degrees (`Float`).
pub const FOV: &str = "view3d.fov";
/// Where the light comes from, in degrees round the model (`Float`).
pub const LIGHT: &str = "view3d.light";
/// How it is drawn: 0 shaded, 1 lines, 2 shaded with lines (`Int`).
pub const STYLE: &str = "view3d.style";
/// The lines' width in pixels (`Float`).
pub const LINE_WIDTH: &str = "view3d.line_width";
/// How sharp a fold must be to draw a line, in degrees (`Float`).
pub const CREASE: &str = "view3d.crease";
/// How far the camera has moved across and down, in model sizes (`Float`).
pub const PAN_X: &str = "view3d.pan_x";
/// See [`PAN_X`].
pub const PAN_Y: &str = "view3d.pan_y";
/// How strong the light is, 0 to 2 (`Float`).
pub const INTENSITY: &str = "view3d.intensity";
/// How much light reaches the parts the light does not, 0 to 1 (`Float`).
pub const AMBIENT: &str = "view3d.ambient";
/// Whether the model casts shadows on itself (`Bool`).
pub const SHADOWS: &str = "view3d.shadows";
/// The lines' color, `0xRRGGBB` (`Int`).
pub const LINE_COLOR: &str = "view3d.line_color";
/// The lines' opacity, 0 to 1 (`Float`).
pub const LINE_OPACITY: &str = "view3d.line_opacity";
/// The light turns with the camera, as if carried on it (`Bool`, Clip
/// Studio Paint 5.0's Follow camera).
pub const FOLLOW_LIGHT: &str = "view3d.follow_light";
/// How thick the fog is at the model's foot, 0 (none) to 1 (`Float`,
/// Clip Studio Paint 5.1's height-based fog).
pub const FOG: &str = "view3d.fog";
/// How high the fog reaches, 0 (the model's foot) to 1 (its top)
/// (`Float`).
pub const FOG_HEIGHT: &str = "view3d.fog_height";
/// Manga Perspective: how much more the parts nearest the camera grow, as
/// in a drawn foreshortening, 0 (off) to 1 (`Float`). The model's middle
/// keeps its size; the lens widens and the camera comes nearer.
pub const MANGA: &str = "view3d.manga";
/// How high the light stands, in degrees above the ground (`Float`).
pub const LIGHT_HEIGHT: &str = "view3d.light_height";
/// The model casts a shadow on the floor (`Bool`).
pub const FLOOR: &str = "view3d.floor_shadow";

/// Where the object stands on its 3D layer: across, up and toward the
/// camera's front, in the units of its shape (`Float`, on the model).
pub const OBJECT_X: &str = "object.x";
/// See [`OBJECT_X`].
pub const OBJECT_Y: &str = "object.y";
/// See [`OBJECT_X`].
pub const OBJECT_Z: &str = "object.z";
/// How far the object is turned round its up axis, in degrees (`Float`).
pub const OBJECT_YAW: &str = "object.yaw";
/// How far it leans forward or back, in degrees (`Float`).
pub const OBJECT_PITCH: &str = "object.pitch";
/// How far it tilts to the side, in degrees (`Float`).
pub const OBJECT_ROLL: &str = "object.roll";
/// How large it is, 1 as made (`Float`).
pub const OBJECT_SCALE: &str = "object.scale";

/// The angles an object can be set to at once: a name and a turn round,
/// a lean and a tilt, in degrees.
pub const ANGLES: [(&str, [f32; 3]); 6] = [
    ("Facing front", [0.0, 0.0, 0.0]),
    ("Facing back", [180.0, 0.0, 0.0]),
    ("Facing left", [90.0, 0.0, 0.0]),
    ("Facing right", [-90.0, 0.0, 0.0]),
    ("Lying face up", [0.0, -90.0, 0.0]),
    ("Lying face down", [0.0, 90.0, 0.0]),
];

/// Where an object of a 3D layer stands, how it is turned and how large it
/// is (Clip Studio Paint's Object scale, Position and Angle). It lives on
/// the model entity, so every 3D layer showing the model shows it placed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// Across, up and forward.
    pub position: [f32; 3],
    /// Degrees round (about up), leaning (about across) and tilting (about
    /// forward), applied in that order.
    pub turn: [f32; 3],
    /// How large, 1 as made.
    pub scale: f32,
}

impl Default for Placement {
    fn default() -> Self {
        Self {
            position: [0.0; 3],
            turn: [0.0; 3],
            scale: 1.0,
        }
    }
}

impl Placement {
    /// The sizes people may choose.
    pub const SCALES: std::ops::RangeInclusive<f32> = 0.05..=20.0;

    /// The placement of model `entity`.
    #[must_use]
    pub fn of(entity: &Layer) -> Self {
        let number = |key: &str, or: f32| {
            entity.properties.get(key)
                .and_then(Value::as_f64)
                .map(|value| value as f32)
                .filter(|value| value.is_finite())
                .unwrap_or(or)
        };
        Self {
            position: [
                number(OBJECT_X, 0.0),
                number(OBJECT_Y, 0.0),
                number(OBJECT_Z, 0.0),
            ],
            turn: [
                number(OBJECT_YAW, 0.0),
                number(OBJECT_PITCH, 0.0),
                number(OBJECT_ROLL, 0.0),
            ],
            scale: number(OBJECT_SCALE, 1.0).clamp(*Self::SCALES.start(), *Self::SCALES.end()),
        }
    }

    /// `true` when it leaves the object as made.
    #[must_use]
    pub fn is_identity(&self) -> bool {
        *self == Self::default()
    }

    /// The turn as a matrix (columns are where x, y and z go).
    #[must_use]
    pub fn matrix(&self) -> [[f32; 3]; 3] {
        let [yaw, pitch, roll] = self.turn.map(f32::to_radians);
        let (sy, cy) = yaw.sin_cos();
        let (sx, cx) = pitch.sin_cos();
        let (sz, cz) = roll.sin_cos();
        let ry = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
        let rx = [[1.0, 0.0, 0.0], [0.0, cx, -sx], [0.0, sx, cx]];
        let rz = [[cz, -sz, 0.0], [sz, cz, 0.0], [0.0, 0.0, 1.0]];
        let mul = |a: &[[f32; 3]; 3], b: &[[f32; 3]; 3]| {
            [0, 1, 2]
                .map(|row| [0, 1, 2].map(|column| (0..3).map(|k| a[row][k] * b[k][column]).sum()))
        };
        mul(&mul(&ry, &rx), &rz)
    }

    /// Point `p` of the object as made, placed.
    #[must_use]
    pub fn apply(&self, p: [f32; 3]) -> [f32; 3] {
        let m = self.matrix();
        let s = p.map(|value| value * self.scale);
        [0, 1, 2]
            .map(|row| self.position[row] + m[row][0] * s[0] + m[row][1] * s[1] + m[row][2] * s[2])
    }

    /// Its properties and values, in a fixed order.
    #[must_use]
    pub fn values(&self) -> [(&'static str, f64); 7] {
        [
            (OBJECT_X, f64::from(self.position[0])),
            (OBJECT_Y, f64::from(self.position[1])),
            (OBJECT_Z, f64::from(self.position[2])),
            (OBJECT_YAW, f64::from(self.turn[0])),
            (OBJECT_PITCH, f64::from(self.turn[1])),
            (OBJECT_ROLL, f64::from(self.turn[2])),
            (OBJECT_SCALE, f64::from(self.scale)),
        ]
    }

    /// The placement as property edits on `model`.
    #[must_use]
    pub fn edits(&self, model: EntityId) -> Vec<SetProperty> {
        self.values()
            .into_iter()
            .map(|(key, value)| SetProperty::new(model, key, value))
            .collect()
    }

    /// `mesh` placed.
    #[must_use]
    pub fn mesh(&self, mesh: &MeshBuffer3D) -> MeshBuffer3D {
        if self.is_identity() {
            return mesh.clone();
        }
        let positions = mesh.positions().iter().map(|p| self.apply(*p)).collect();
        MeshBuffer3D::new(positions, mesh.indices().to_vec()).unwrap_or_else(|_| mesh.clone())
    }
}

/// What people read for the styles, in order.
pub const STYLES: [&str; 3] = ["Shaded", "Line art", "Shaded with lines"];

/// Sue Paint's own shapes.
pub const SHAPES: [&str; 7] = [
    "Cube", "Sphere", "Cylinder", "Cone", "Plane", "Prism", "Pyramid",
];

/// Clip Studio Paint's camera presets, in its order: where the camera
/// looks from, as a turn round and a height in degrees.
pub const CAMERAS: [(&str, f32, f32); 6] = [
    ("Front", 0.0, 0.0),
    ("Back", 180.0, 0.0),
    ("Left", -90.0, 0.0),
    ("Right", 90.0, 0.0),
    ("Top", 0.0, 89.0),
    ("Bottom", 0.0, -89.0),
];

/// How a 3D layer looks at its model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View3D {
    /// Degrees round.
    pub yaw: f32,
    /// Degrees above.
    pub pitch: f32,
    /// How far away, in model sizes.
    pub distance: f32,
    /// Field of view, degrees.
    pub fov: f32,
    /// Light, degrees round.
    pub light: f32,
    /// 0 shaded, 1 lines, 2 both.
    pub style: u8,
    /// Line width, pixels.
    pub line_width: f32,
    /// Crease angle, degrees.
    pub crease: f32,
    /// The camera moved across and down.
    pub pan: [f32; 2],
    /// How strong the light is.
    pub intensity: f32,
    /// How much light the unlit parts get.
    pub ambient: f32,
    /// The model casts shadows on itself.
    pub shadows: bool,
    /// The lines' color.
    pub line_color: [u8; 3],
    /// The lines' opacity.
    pub line_opacity: f32,
    /// The light turns with the camera.
    pub follow_light: bool,
    /// The fog's thickness at the foot, 0 to 1.
    pub fog: f32,
    /// How high the fog reaches, 0 to 1 of the model's height.
    pub fog_height: f32,
    /// Manga Perspective, 0 (off) to 1.
    pub manga: f32,
    /// How high the light stands, in degrees above the ground.
    pub light_height: f32,
    /// The model casts a shadow on the floor.
    pub floor: bool,
    /// Draw quickly rather than finely (while something is dragged);
    /// never kept with the layer.
    pub fast: bool,
}

impl Default for View3D {
    fn default() -> Self {
        Self {
            yaw: 35.0,
            pitch: 25.0,
            distance: 5.0,
            fov: 40.0,
            light: 45.0,
            style: 2,
            line_width: 2.0,
            crease: 40.0,
            pan: [0.0; 2],
            intensity: 1.0,
            ambient: 0.25,
            shadows: false,
            line_color: [0; 3],
            line_opacity: 1.0,
            follow_light: false,
            fog: 0.0,
            fog_height: 0.5,
            manga: 0.0,
            light_height: Self::LIGHT_HEIGHT,
            floor: false,
            fast: false,
        }
    }
}

impl View3D {
    /// The view of the 3D layer `entity`.
    #[must_use]
    pub fn of(entity: &Layer) -> Self {
        let number = |key: &str, or: f32| {
            entity.properties.get(key)
                .and_then(Value::as_f64)
                .map_or(or, |value| value as f32)
        };
        let still = Self::default();
        Self {
            yaw: number(YAW, still.yaw),
            pitch: number(PITCH, still.pitch).clamp(-89.0, 89.0),
            distance: number(DISTANCE, still.distance).max(0.5),
            fov: number(FOV, still.fov).clamp(5.0, 150.0),
            light: number(LIGHT, still.light),
            style: entity.properties.get(STYLE)
                .and_then(Value::as_i64)
                .map_or(still.style, |value| value.clamp(0, 2) as u8),
            line_width: number(LINE_WIDTH, still.line_width).max(0.0),
            crease: number(CREASE, still.crease).clamp(1.0, 179.0),
            pan: [number(PAN_X, 0.0), number(PAN_Y, 0.0)],
            intensity: number(INTENSITY, still.intensity).clamp(0.0, 2.0),
            ambient: number(AMBIENT, still.ambient).clamp(0.0, 1.0),
            shadows: entity.properties.get(SHADOWS)
                .and_then(Value::as_bool)
                .unwrap_or(still.shadows),
            line_color: entity.properties.get(LINE_COLOR)
                .and_then(Value::as_i64)
                .map_or(still.line_color, |rgb| {
                    [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8]
                }),
            line_opacity: number(LINE_OPACITY, still.line_opacity).clamp(0.0, 1.0),
            follow_light: entity.properties.get(FOLLOW_LIGHT)
                .and_then(Value::as_bool)
                .unwrap_or(still.follow_light),
            fog: number(FOG, still.fog).clamp(0.0, 1.0),
            fog_height: number(FOG_HEIGHT, still.fog_height).clamp(0.0, 1.0),
            manga: number(MANGA, still.manga).clamp(0.0, 1.0),
            light_height: number(LIGHT_HEIGHT, still.light_height).clamp(-89.0, 89.0),
            floor: entity.properties.get(FLOOR)
                .and_then(Value::as_bool)
                .unwrap_or(still.floor),
            fast: false,
        }
    }

    /// How high the light stands unless set, in degrees: the height Sue
    /// Paint's light has always had.
    pub const LIGHT_HEIGHT: f32 = 38.659_81;

    /// The widest lens Manga Perspective opens to, in degrees.
    pub const MANGA_FOV: f32 = 90.0;

    /// The field of view and distance the camera really has: as set, or,
    /// with Manga Perspective, a lens opened toward [`Self::MANGA_FOV`]
    /// from as much nearer as keeps the model's middle the same size.
    #[must_use]
    pub fn lens(&self) -> (f32, f32) {
        let manga = self.manga.clamp(0.0, 1.0);
        if manga <= 0.0 || self.fov >= Self::MANGA_FOV {
            return (self.fov, self.distance);
        }
        let fov = self.fov + (Self::MANGA_FOV - self.fov) * manga;
        let half = |degrees: f32| (degrees.to_radians() / 2.0).tan();
        (fov, self.distance * half(self.fov) / half(fov))
    }

    /// The view from Clip Studio Paint's camera preset `index` in
    /// [`CAMERAS`], centered again, the rest kept.
    #[must_use]
    pub fn preset(self, index: usize) -> Self {
        let (_, yaw, pitch) = CAMERAS[index.min(CAMERAS.len() - 1)];
        Self {
            yaw,
            pitch,
            pan: [0.0; 2],
            ..self
        }
    }

    /// The view as property edits on `layer`.
    #[must_use]
    pub fn edits(&self, layer: EntityId) -> Vec<SetProperty> {
        self.values()
            .into_iter()
            .map(|(key, value)| SetProperty::new(layer, key, value))
            .collect()
    }

    /// The view as the properties and values of its 3D layer.
    #[must_use]
    pub fn values(&self) -> Vec<(&'static str, Value)> {
        vec![
            (YAW, Value::from(f64::from(self.yaw))),
            (PITCH, Value::from(f64::from(self.pitch))),
            (DISTANCE, Value::from(f64::from(self.distance))),
            (FOV, Value::from(f64::from(self.fov))),
            (LIGHT, Value::from(f64::from(self.light))),
            (STYLE, Value::from(i64::from(self.style))),
            (LINE_WIDTH, Value::from(f64::from(self.line_width))),
            (CREASE, Value::from(f64::from(self.crease))),
            (PAN_X, Value::from(f64::from(self.pan[0]))),
            (PAN_Y, Value::from(f64::from(self.pan[1]))),
            (INTENSITY, Value::from(f64::from(self.intensity))),
            (AMBIENT, Value::from(f64::from(self.ambient))),
            (SHADOWS, Value::from(self.shadows)),
            (
                LINE_COLOR,
                Value::from(
                    i64::from(self.line_color[0]) << 16
                        | i64::from(self.line_color[1]) << 8
                        | i64::from(self.line_color[2]),
                ),
            ),
            (LINE_OPACITY, Value::from(f64::from(self.line_opacity))),
            (FOLLOW_LIGHT, Value::from(self.follow_light)),
            (FOG, Value::from(f64::from(self.fog))),
            (FOG_HEIGHT, Value::from(f64::from(self.fog_height))),
            (MANGA, Value::from(f64::from(self.manga))),
            (LIGHT_HEIGHT, Value::from(f64::from(self.light_height))),
            (FLOOR, Value::from(self.floor)),
        ]
    }
}

/// `true` if `layer` is a 3D layer.
#[must_use]
pub fn is_3d(document: &Document, layer: EntityId) -> bool {
    document
        .layer(layer)
        .and_then(|layer| layer.properties.str(LAYER_CLASS))
        == Some(CLASS)
}

/// The model a 3D layer shows.
#[must_use]
pub fn model_of(document: &Document, layer: EntityId) -> Option<EntityId> {
    document.layer(layer)?.properties.get(REF)?.as_entity()
}

/// One of Sue Paint's shapes, by its number in [`SHAPES`].
#[must_use]
pub fn shape(kind: usize) -> Geometry {
    let mut geometry = Geometry::new();
    let face = |geometry: &mut Geometry, points: &[[f64; 3]]| {
        let ids: Vec<u32> = points
            .iter()
            .map(|point| geometry.add_point(*point))
            .collect();
        let _ = geometry.add_prim(PrimKind::Polygon, &ids);
    };
    let round = |steps: usize, at: usize| {
        let theta = at as f64 / steps as f64 * std::f64::consts::TAU;
        (theta.cos(), theta.sin())
    };
    match kind {
        1 => {
            // A sphere of 24 by 16 faces.
            let (around, up) = (24, 16);
            let at = |i: usize, j: usize| {
                let phi = j as f64 / up as f64 * std::f64::consts::PI;
                let (c, s) = round(around, i);
                [phi.sin() * c, phi.cos(), phi.sin() * s]
            };
            for j in 0..up {
                for i in 0..around {
                    face(
                        &mut geometry,
                        &[at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)],
                    );
                }
            }
        }
        2 | 3 | 5 | 6 => {
            // A cylinder (or a cone) of 32 sides with its caps; a prism of
            // 3 sides, a pyramid of 4.
            let sides = match kind {
                5 => 3,
                6 => 4,
                _ => 32,
            };
            let top = if kind == 3 || kind == 6 { 0.0 } else { 1.0 };
            for i in 0..sides {
                let (c0, s0) = round(sides, i);
                let (c1, s1) = round(sides, i + 1);
                face(
                    &mut geometry,
                    &[
                        [c0, -1.0, s0],
                        [c1, -1.0, s1],
                        [c1 * top, 1.0, s1 * top],
                        [c0 * top, 1.0, s0 * top],
                    ],
                );
            }
            let bottom: Vec<[f64; 3]> = (0..sides)
                .rev()
                .map(|i| {
                    let (c, s) = round(sides, i);
                    [c, -1.0, s]
                })
                .collect();
            face(&mut geometry, &bottom);
            if top > 0.0 {
                let cap: Vec<[f64; 3]> = (0..sides)
                    .map(|i| {
                        let (c, s) = round(sides, i);
                        [c, 1.0, s]
                    })
                    .collect();
                face(&mut geometry, &cap);
            }
        }
        4 => face(
            &mut geometry,
            &[
                [-1.0, 0.0, -1.0],
                [-1.0, 0.0, 1.0],
                [1.0, 0.0, 1.0],
                [1.0, 0.0, -1.0],
            ],
        ),
        _ => {
            // A cube, its faces wound outwards.
            let c = |x: f64, y: f64, z: f64| [x, y, z];
            for quad in [
                [
                    c(-1., -1., 1.),
                    c(1., -1., 1.),
                    c(1., 1., 1.),
                    c(-1., 1., 1.),
                ],
                [
                    c(1., -1., -1.),
                    c(-1., -1., -1.),
                    c(-1., 1., -1.),
                    c(1., 1., -1.),
                ],
                [
                    c(1., -1., 1.),
                    c(1., -1., -1.),
                    c(1., 1., -1.),
                    c(1., 1., 1.),
                ],
                [
                    c(-1., -1., -1.),
                    c(-1., -1., 1.),
                    c(-1., 1., 1.),
                    c(-1., 1., -1.),
                ],
                [
                    c(-1., 1., 1.),
                    c(1., 1., 1.),
                    c(1., 1., -1.),
                    c(-1., 1., -1.),
                ],
                [
                    c(-1., -1., -1.),
                    c(1., -1., -1.),
                    c(1., -1., 1.),
                    c(-1., -1., 1.),
                ],
            ] {
                face(&mut geometry, &quad);
            }
        }
    }
    geometry
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn normalized(a: [f32; 3]) -> [f32; 3] {
    let length = dot(a, a).sqrt();
    if length > 0.0 {
        [a[0] / length, a[1] / length, a[2] / length]
    } else {
        [0.0, 0.0, 1.0]
    }
}

/// The software rasterizer used by the layer renderer.
#[path = "render_3d_raster.rs"]
mod raster;
pub use raster::{Buffers, Camera, Face, Surface, Texture, draw, faces, frame_of, frame_of_points, light_of, render_buffers, render_surface};
