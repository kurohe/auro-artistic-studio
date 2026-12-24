//! Clip Studio and Photoshop files. Delete this folder to remove it.

use super::*;

/// Where these handlers stand among the others: lower is asked first.
pub(crate) const ORDER: u8 = 50;

/// Adds these handlers to the registry.
pub(crate) fn register(formats: &mut FormatRegistry, _registry: &mut Option<ComponentRegistry>) {
    formats.register(crate::LayeredFormat::clip());
    formats.register(crate::LayeredFormat::psd());
}
