//! # sue-core: the substrate
//!
//! The universal data kernel of Sue, and the backbone
//! every feature builds on. All engine data lives in one
//! [`Arena`] of [`Entity`]s, addressed at runtime by [`AssetHandle`]s
//! and for good by [`EntityId`]s. An entity has a class, an optional base
//! buffer (one of the seven [`ComponentData`] kinds), projection buffers,
//! extension [`Component`]s registered in a [`ComponentRegistry`],
//! [`Properties`] and metadata. Entities link through typed, ordered
//! [`Relation`]s. Every change is a [`ReversibleTransaction`] recorded in the
//! delta-tree [`UndoStack`].
//!
//! Shared vocabularies keep features compatible: [`Value`] for any setting,
//! [`Quantity`] for measurements, [`Color`] for managed color and [`Time`]
//! for the one clock. Shared machinery keeps them cooperating: one
//! [`FormatRegistry`] for every file format, one [`OperatorRegistry`] for
//! every action, [`Preset`]s for any of them, a [`JobPool`] for background
//! work and the [`SueFile`] container that saves it all.
//!
//! The full specification is in `HUMANZ.md` §1.

#[path = "entities/store_entities_in_arena.rs"]
mod arena;
#[path = "storage/read_and_write_bytes.rs"]
pub mod codec;
#[path = "values/manage_colors.rs"]
mod color;
#[path = "components/define_data_buffers.rs"]
mod component;
#[path = "errors/list_core_errors.rs"]
mod error;
#[path = "storage/save_and_load_sue_files.rs"]
pub mod file;
#[path = "storage/register_file_formats.rs"]
mod format;
#[path = "entities/name_entities_for_good.rs"]
mod id;
#[path = "jobs/run_background_jobs.rs"]
mod jobs;
#[path = "storage/append_saves_to_journal.rs"]
pub mod journal;
#[path = "editing/register_actions_and_presets.rs"]
mod operator;
#[path = "storage/store_pixel_tiles.rs"]
pub mod pixels;
#[path = "entities/list_entity_projections.rs"]
mod projection;
#[path = "components/register_extension_components.rs"]
mod registry;
#[path = "entities/link_entities_together.rs"]
mod relation;
#[path = "components/share_buffers_until_written.rs"]
mod shared;
#[path = "values/keep_one_clock.rs"]
mod time;
#[path = "editing/define_reversible_edits.rs"]
pub mod txn;
#[path = "editing/keep_undo_tree.rs"]
mod undo;
#[path = "values/convert_measurement_units.rs"]
mod units;
#[path = "values/define_setting_values.rs"]
mod value;

pub use arena::{Arena, AssetHandle, Entity};
pub use color::{Color, ColorSpace, Transfer};
pub use component::{
    ASTNode, ComponentData, ComponentKind, FLICKS_PER_SECOND, MeshBuffer3D, PCMFloat1D,
    PixelFormat, PixelStorage, RasterTile2D, StringBuffer, TimeSpan, VectorSpline2D,
};
pub use error::CoreError;
pub use file::{Chunk, SueFile};
pub use format::{Bundle, FormatError, FormatHandler, FormatInfo, FormatRegistry, InsertBundle};
pub use id::{EntityId, seed_entity_ids};
pub use jobs::{JobContext, JobError, JobHandle, JobPool};
pub use operator::{FnOperator, Operator, OperatorRegistry, Plan, Preset, PresetLibrary};
pub use projection::{Projection, ProjectionMask};
pub use registry::{
    Component, ComponentRegistry, ComponentType, OpaqueComponent, components_equal,
};
pub use relation::{CHILD, OrderKey, REF, Relation, RelationError, RelationStore};
pub use shared::Shared;
pub use shared::copies as shared_copies;
pub use time::{Rate, Time, Timecode};
pub use undo::{NodeId, ReversibleTransaction, TxnError, UndoStack};
pub use units::{Dimension, DimensionMismatch, Quantity, UNITS, Unit};
pub use value::{Properties, PropertyDef, PropertySchema, Value, ValueType};

/// Engine version: the release's when the build sets `SUE_VERSION` (the
/// Release workflow does, from the version typed or the tag pushed), else
/// the workspace manifest's.
pub const SUE_VERSION: &str = match option_env!("SUE_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};

/// Release codename.
pub const SUE_CODENAME: &str = "Faustian Enigma";

/// The engine motto.
pub const SUE_MOTTO: &str =
    "A jack of all trades is a master of none, but oftentimes better than a master of one.";
