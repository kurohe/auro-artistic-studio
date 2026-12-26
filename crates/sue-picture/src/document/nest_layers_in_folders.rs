//! Layer folders, folders inside folders, and the edits that make, fill and
//! remove them.

use sue_core::txn::{AddLayer, RemoveLayer};
use sue_core::{Document, EntityId, Layer, LayerContent, Value};
use sue_model::{BlendMode, picture};

use super::{Edit, landing, layers};

/// A folder shows its layers in the palette (`Bool`).
pub const OPEN: &str = "layer.open";

/// A folder Sue made by itself (Confirm selection) that the Layer palette
/// does not list: its layers show in its place (`Bool`).
pub const HIDDEN_GROUP: &str = "layer.hidden_group";

fn flag(document: &Document, id: EntityId, key: &str) -> Option<bool> {
    document
        .layer(id)?
        .properties
        .get(key)
        .and_then(Value::as_bool)
}

/// `true` for a folder the Layer palette does not list.
#[must_use]
pub fn is_hidden_group(document: &Document, id: EntityId) -> bool {
    flag(document, id, HIDDEN_GROUP).unwrap_or(false)
}

/// `true` for a layer folder.
#[must_use]
pub fn is_folder(document: &Document, id: EntityId) -> bool {
    document
        .layer(id)
        .is_some_and(|layer| matches!(layer.content, LayerContent::Folder(_)))
}

/// The folder `layer` is in.
#[must_use]
pub fn folder_of(document: &Document, layer: EntityId) -> Option<EntityId> {
    document.position(layer)?.0
}

/// The folders around `layer`, innermost first.
#[must_use]
pub fn folders_around(document: &Document, layer: EntityId) -> Vec<EntityId> {
    let mut out = Vec::new();
    let mut at = folder_of(document, layer);
    while let Some(folder) = at {
        out.push(folder);
        at = folder_of(document, folder);
    }
    out
}

/// The layers in `folder` (and in the folders in it), in stacking order.
#[must_use]
pub fn members(document: &Document, folder: EntityId) -> Vec<EntityId> {
    layers(document)
        .into_iter()
        .map(|info| info.id)
        .filter(|id| folders_around(document, *id).contains(&folder))
        .collect()
}

/// The mode stored on a folder, or [`BlendMode::Through`] when none is.
pub(super) fn blend_of(layer: &Layer) -> BlendMode {
    layer
        .properties
        .get(picture::BLEND)
        .and_then(Value::as_str)
        .map_or(BlendMode::Through, BlendMode::from_name_or_normal)
}

/// How `folder` lays its layers on.
#[must_use]
pub fn folder_blend(document: &Document, folder: EntityId) -> BlendMode {
    document
        .layer(folder)
        .map_or(BlendMode::Through, blend_of)
}

/// `true` if the folder shows its layers in the palette.
#[must_use]
pub fn is_open(document: &Document, folder: EntityId) -> bool {
    flag(document, folder, OPEN).unwrap_or(true)
}

/// A new open, empty folder with the next free number in its name.
pub(super) fn fresh_folder(document: &Document) -> Layer {
    let count = layers(document)
        .iter()
        .filter(|info| is_folder(document, info.id))
        .count();
    let mut folder = Layer::new(
        tr!("folder", value = count + 1),
        LayerContent::Folder(Vec::new()),
    );
    folder.properties.set(OPEN, true);
    folder
}

/// The edit that makes a folder where a new layer goes with `layer` picked,
/// with `layer` in it when `insert` is set, and the folder's id.
#[must_use]
pub fn new_folder(document: &Document, layer: Option<EntityId>, insert: bool) -> (Edit, EntityId) {
    let mut folder = fresh_folder(document);
    let id = folder.id;
    let inserted = layer
        .filter(|_| insert)
        .and_then(|layer| Some((document.layer(layer)?, document.position(layer)?)));
    let Some((inside, (parent, index))) = inserted else {
        let (parent, index) = landing(document, layer);
        let edit =
            Edit::new(tr!("new-layer-folder")).then(AddLayer::new(parent, index, folder));
        return (edit, id);
    };
    // The new folder takes the layer's place.
    folder.content = LayerContent::Folder(vec![inside.clone()]);
    let edit = Edit::new(tr!("create-folder-and-insert-layer"))
        .then(RemoveLayer::new(inside.id))
        .then(AddLayer::new(parent, index, folder));
    (edit, id)
}

/// The edit that puts `layer` on top inside `folder`, or with `None` takes
/// it out, right above the folder it was in.
#[must_use]
pub fn set_folder(document: &Document, layer: EntityId, folder: Option<EntityId>) -> Option<Edit> {
    let now = folder_of(document, layer);
    if now == folder || folder == Some(layer) {
        return None;
    }
    let moved = document.layer(layer)?.clone();
    let (parent, index, label) = match folder {
        Some(folder) => {
            if folders_around(document, folder).contains(&layer) {
                return None;
            }
            let (parent, index) = landing(document, Some(folder));
            if parent != Some(folder) {
                return None;
            }
            (parent, index, tr!("into-folder"))
        }
        None => {
            let (parent, index) = document.position(now?)?;
            (parent, index + 1, tr!("out-of-folder"))
        }
    };
    Some(
        Edit::new(label)
            .then(RemoveLayer::new(layer))
            .then(AddLayer::new(parent, index, moved)),
    )
}

/// The edit that removes `folder` and every layer in it.
#[must_use]
pub fn delete_folder(folder: EntityId) -> Edit {
    Edit::new(tr!("delete-folder")).then(RemoveLayer::new(folder))
}
