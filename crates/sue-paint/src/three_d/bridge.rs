//! Sue Paint's boundary to the standalone 3D engine.
//!
//! Studio code uses this module instead of depending on the engine's
//! internal module layout.

// Re-export the engine's public model and renderer APIs through one stable
// Sue Paint boundary. Keep this as module-level re-exports so new public
// bridge operations do not need a second hand-maintained export list.
pub use sue_3d::model::*;
pub use sue_3d::render::*;
