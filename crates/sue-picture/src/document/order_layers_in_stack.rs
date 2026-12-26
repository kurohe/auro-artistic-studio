//! Where a layer sits in its picture's tree: where new layers go, and the
//! edits that move layers.

use sue_core::txn::{AddLayer, RemoveLayer};
use sue_core::{Document, EntityId, Layer, LayerContent};

use super::{Edit, folders_around, layers};

/// The layers beside each other in `parent` (`None`: the top level),
/// bottom first.
pub(super) fn siblings(document: &Document, parent: Option<EntityId>) -> &[Layer] {
    match parent {
        None => &document.layers,
        Some(folder) => match document.layer(folder).map(|layer| &layer.content) {
            Some(LayerContent::Folder(inside)) => inside,
            _ => &[],
        },
    }
}

/// The edit that moves `block` (bottom first) to sit together right above
/// `low`, in the folder `low` is in (`None`: at the bottom of the picture).
/// `None` when `low` is not in the picture or moves with the block.
#[must_use]
pub fn move_block(
    document: &Document,
    block: &[EntityId],
    low: Option<EntityId>,
) -> Option<Edit> {
    // A layer inside a moving folder moves with the folder.
    let moving: Vec<&Layer> = block
        .iter()
        .filter(|id| {
            !folders_around(document, **id)
                .iter()
                .any(|folder| block.contains(folder))
        })
        .filter_map(|id| document.layer(*id))
        .collect();
    if moving.is_empty() {
        return None;
    }
    let (parent, at) = match low {
        Some(low) => {
            let inside = folders_around(document, low);
            if block.contains(&low) || inside.iter().any(|folder| block.contains(folder)) {
                return None;
            }
            let (parent, _) = document.position(low)?;
            let index = siblings(document, parent)
                .iter()
                .filter(|layer| !block.contains(&layer.id))
                .position(|layer| layer.id == low)?;
            (parent, index + 1)
        }
        None => (None, 0),
    };
    let mut edit = Edit::new(tr!("move-layer"));
    for layer in &moving {
        edit = edit.then(RemoveLayer::new(layer.id));
    }
    for (offset, layer) in moving.into_iter().enumerate() {
        edit = edit.then(AddLayer::new(parent, at + offset, layer.clone()));
    }
    Some(edit)
}

/// Moves `layer` to position `index` of the rows [`layers`] lists (0 is
/// the bottom), into the folder of the row then below it.
#[must_use]
pub fn reorder(document: &Document, layer: EntityId, index: usize) -> Option<Edit> {
    let rows = layers(document);
    let from = rows.iter().position(|row| row.id == layer)?;
    let others: Vec<EntityId> = rows
        .iter()
        .map(|row| row.id)
        .filter(|id| *id != layer && !folders_around(document, *id).contains(&layer))
        .collect();
    let index = index.min(others.len());
    if index == from {
        return None;
    }
    let low = index.checked_sub(1).map(|at| others[at]);
    move_block(document, &[layer], low)
}

/// Where a new layer goes with `current` picked, as its folder and place
/// in it: on top inside a picked folder, right above a picked layer, or on
/// top of the picture with nothing picked.
#[must_use]
pub fn landing(document: &Document, current: Option<EntityId>) -> (Option<EntityId>, usize) {
    let top = (None, document.layers.len());
    let Some(current) = current else {
        return top;
    };
    match document.layer(current).map(|layer| &layer.content) {
        Some(LayerContent::Folder(inside)) => (Some(current), inside.len()),
        Some(_) => document
            .position(current)
            .map_or(top, |(parent, index)| (parent, index + 1)),
        None => top,
    }
}
