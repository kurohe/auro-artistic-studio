//! Clip Studio Paint files: switched off until the converter is moved to
//! [`Document`] and [`Layer`](sue_core::Layer). Opening and exporting a
//! `.clip` report an error. The converter's files (`convert_clip_*.rs`)
//! stay on disk and are not compiled.

#[path = "convert_clip_report.rs"]
mod report;

use sue_core::{Document, EntityId};
use sue_io::clip::ClipDocument;
use sue_model::BlendMode;
use sue_wm::AppletContext;

pub use report::{Line, Outcome, Report};

use crate::doc::Edit;

/// What every `.clip` conversion says while it is switched off.
const OFF: &str = "Clip Studio files are not supported yet";

/// The format name the `clip.foreign` components of this converter carry.
pub const FORMAT: &str = "clip";

/// The Settings key that picks how Sue Paint saves a new picture: `sue`
/// (a Sue project, the default) or `clip`.
pub const SAVE_FORMAT_KEY: &str = "sue_paint.save_format";

/// `true` when Sue Paint is set to save new pictures as `.clip`.
#[must_use]
pub fn saves_clip(cx: &AppletContext<'_>) -> bool {
    cx.rice().get_str(SAVE_FORMAT_KEY) == Some("clip")
}

/// Clip Studio's blend numbers and Sue's modes. Every mode of Sue's has
/// one, Glow Dodge and Add (Glow) included; Through is folders' only.
const BLENDS: [(i64, BlendMode); 29] = [
    (0, BlendMode::Normal),
    (1, BlendMode::Darken),
    (2, BlendMode::Multiply),
    (3, BlendMode::ColorBurn),
    (4, BlendMode::LinearBurn),
    (5, BlendMode::Subtract),
    (6, BlendMode::DarkerColor),
    (7, BlendMode::Lighten),
    (8, BlendMode::Screen),
    (9, BlendMode::ColorDodge),
    (10, BlendMode::GlowDodge),
    (11, BlendMode::Add),
    (12, BlendMode::AddGlow),
    (13, BlendMode::LighterColor),
    (14, BlendMode::Overlay),
    (15, BlendMode::SoftLight),
    (16, BlendMode::HardLight),
    (17, BlendMode::VividLight),
    (18, BlendMode::LinearLight),
    (19, BlendMode::PinLight),
    (20, BlendMode::HardMix),
    (21, BlendMode::Difference),
    (22, BlendMode::Exclusion),
    (23, BlendMode::Hue),
    (24, BlendMode::Saturation),
    (25, BlendMode::Color),
    (26, BlendMode::Luminosity),
    (30, BlendMode::Through),
    (36, BlendMode::Divide),
];

/// Sue's mode for Clip Studio's blend number `composite`, if Sue has it.
#[must_use]
pub fn blend_of(composite: i64) -> Option<BlendMode> {
    BLENDS
        .iter()
        .find(|(number, _)| *number == composite)
        .map(|(_, mode)| *mode)
}

/// Clip Studio's blend number for `mode`.
#[must_use]
pub fn composite_of(mode: BlendMode) -> i64 {
    BLENDS
        .iter()
        .find(|(_, of)| *of == mode)
        .map_or(0, |(number, _)| *number)
}

/// `picture` as a `.clip`, and what became of each layer.
///
/// # Errors
/// Always, while the converter is switched off.
pub fn encode_with_report(_: &Document, _: EntityId) -> Result<(Vec<u8>, Report), String> {
    Err(OFF.to_owned())
}

/// `picture` as a `.clip`.
///
/// # Errors
/// Always, while the converter is switched off.
pub fn encode(_: &Document, _: EntityId) -> Result<Vec<u8>, String> {
    Err(OFF.to_owned())
}

/// Opens `.clip` bytes as a picture.
///
/// # Errors
/// Always, while the converter is switched off.
pub fn open(_: &[u8], _: &str, _: &str) -> Result<(Edit, EntityId, Report), String> {
    Err(OFF.to_owned())
}

/// Brings the layers of a `.clip` into a picture.
///
/// # Errors
/// Always, while the converter is switched off.
pub fn into_picture(
    _: &Document,
    _: EntityId,
    _: Option<EntityId>,
    _: &ClipDocument,
    _: &str,
) -> Result<(Edit, Report), String> {
    Err(OFF.to_owned())
}

/// The picture in `.clip` bytes, for thumbnails: none while the converter
/// is switched off.
#[must_use]
pub fn picture_document(_: &[u8]) -> Option<(Document, EntityId)> {
    None
}
