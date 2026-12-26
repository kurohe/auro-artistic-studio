//! Standalone 3D model import and software rendering for Sue.
//!
//! This crate owns static custom-model importing, model placement, camera
//! properties, mesh surfaces and the software renderer for static custom models.

#[path = "render_3d_layers.rs"]
pub mod render;

#[path = "load_3d_model_files.rs"]
pub mod model;

#[path = "pose_skinned_models.rs"]
pub mod pose;

#[path = "parse_gltf.rs"]
mod parse_gltf;

pub use model::{COLORS, EXTENSIONS, MORPHS, SURFACE, Model, Look, file_of, has_colors, import, is_imported, surface_of};
pub use render::{
    AMBIENT, ANGLES, CAMERAS, CLASS, CREASE, DISTANCE, FLOOR, FOG, FOG_HEIGHT, FOLLOW_LIGHT, FOV,
    INTENSITY, LIGHT, LIGHT_HEIGHT, LINE_COLOR, LINE_OPACITY, LINE_WIDTH, MANGA, OBJECT_PITCH,
    OBJECT_ROLL, OBJECT_SCALE, OBJECT_X, OBJECT_Y, OBJECT_YAW, OBJECT_Z, PAN_X, PAN_Y, PITCH,
    SHADOWS, SHAPES, STYLES, STYLE, View3D, YAW, Placement, Buffers, Camera, Face, Surface,
    Texture, draw, faces, frame_of, frame_of_points, light_of, render_buffers, render_surface,
};
