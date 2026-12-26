//! Edits of every picked layer at once, as Clip Studio Paint makes them:
//! a folder goes with what it holds. Duplicate, delete, show, hide, lock,
//! move, merge, rasterize and Create Folder and Insert Layer.

use std::collections::HashMap;

use sue_core::txn::{AddLayer, RemoveLayer, SetPixels, SetProperty};
use sue_core::{Document, EntityId, Layer, LayerContent, PixelFormat, RasterTile2D, Value};
use sue_model::BlendMode;
use sue_model::picture::{self, LayerKind, LayerStyle};

use super::folders::fresh_folder;
use super::order::siblings;
use super::{Edit, folder_of, folders_around, is_folder, label, layers, live_kind, size_of};
use crate::composite::{RenderOptions, render};

/// `ids` without the ones inside a folder that is picked too (the folder
/// speaks for them), in stacking order, bottom first.
#[must_use]
pub fn outermost(document: &Document, ids: &[EntityId]) -> Vec<EntityId> {
    layers(document)
        .into_iter()
        .map(|info| info.id)
        .filter(|id| ids.contains(id))
        .filter(|id| {
            !folders_around(document, *id)
                .iter()
                .any(|folder| ids.contains(folder))
        })
        .collect()
}

/// `ids` with everything in the picked folders, in stacking order.
#[must_use]
pub fn with_members(document: &Document, ids: &[EntityId]) -> Vec<EntityId> {
    layers(document)
        .into_iter()
        .map(|info| info.id)
        .filter(|id| {
            ids.contains(id)
                || folders_around(document, *id)
                    .iter()
                    .any(|folder| ids.contains(folder))
        })
        .collect()
}

/// The edit that sets `key` to `value` on every picked layer (show, hide,
/// lock, palette color...), named as for one; `None` when it changes
/// nothing.
#[must_use]
pub fn set_layers(
    document: &Document,
    ids: &[EntityId],
    key: &str,
    value: impl Into<Value>,
) -> Option<Edit> {
    let value = value.into();
    let mut edit = Edit::new(label(key, &value));
    let mut changed = false;
    for id in ids {
        let Some(layer) = document.layer(*id) else {
            continue;
        };
        if layer.properties.get(key) != Some(&value) {
            edit = edit.then(SetProperty::new(*id, key, value.clone()));
            changed = true;
        }
    }
    changed.then_some(edit)
}

/// The edit that removes every picked layer, a folder with what it holds
/// and a layer with its mask (undo brings them all back in place).
///
/// # Errors
/// If nothing would be left of the picture.
pub fn delete_layers(document: &Document, ids: &[EntityId]) -> Result<Edit, String> {
    let gone = with_members(document, ids);
    if gone.is_empty() {
        return Err(tr!("layer-not-picture"));
    }
    let left = layers(document)
        .iter()
        .filter(|info| !gone.contains(&info.id) && !is_folder(document, info.id))
        .count();
    if left == 0 {
        return Err(tr!("picture-keeps-least-one-layer"));
    }
    let mut edit = Edit::new(if gone.len() == 1 {
        tr!("delete-layer")
    } else {
        tr!("delete-layers")
    });
    // Selection layers give back what they took first.
    for id in gone.iter().rev() {
        if let Some(release) = super::release(document, *id) {
            edit = edit.then(release);
        }
    }
    // The top first, so undo puts them back from the bottom.
    for id in outermost(document, ids).into_iter().rev() {
        edit = edit.then(RemoveLayer::new(id));
    }
    Ok(edit)
}

/// `layer` and everything in it, under new ids; `map` takes each old id to
/// its new one.
fn copy_of(layer: &Layer, map: &mut HashMap<EntityId, EntityId>) -> Layer {
    let mut copy = layer.clone();
    copy.id = EntityId::new();
    map.insert(layer.id, copy.id);
    if let LayerContent::Folder(inside) = &mut copy.content {
        *inside = inside.iter().map(|layer| copy_of(layer, map)).collect();
    }
    copy
}

/// Points what `layer` and its contents say about copied layers at the
/// copies.
fn retarget(layer: &mut Layer, map: &HashMap<EntityId, EntityId>) {
    let moved: Vec<(String, EntityId)> = layer
        .properties
        .iter()
        .filter_map(|(key, value)| Some((key.to_owned(), *map.get(&value.as_entity()?)?)))
        .collect();
    for (key, id) in moved {
        layer.properties.set(key, Value::Entity(id));
    }
    for piece in &mut layer.absorbed {
        piece.from = map.get(&piece.from).copied().unwrap_or(piece.from);
    }
    if let LayerContent::Folder(inside) = &mut layer.content {
        for layer in inside {
            retarget(layer, map);
        }
    }
}

/// The edit that copies every picked layer right above itself, a folder
/// with all it holds, each copy in the folder its original is in. Answers
/// the copies of the picked layers, bottom first.
///
/// # Errors
/// If a picked layer is not in the picture.
pub fn duplicate_layers(
    document: &Document,
    ids: &[EntityId],
) -> Result<(Edit, Vec<EntityId>), String> {
    let picked = outermost(document, ids);
    if picked.is_empty() {
        return Err(tr!("layer-not-picture"));
    }
    let mut edit = Edit::new(tr!("duplicate-layer"));
    let mut copies = Vec::new();
    // Copies already added to each folder, which move the later places up.
    let mut added: HashMap<Option<EntityId>, usize> = HashMap::new();
    for top in picked {
        let missing = || tr!("layer-not-picture");
        let source = document.layer(top).ok_or_else(missing)?;
        let (parent, index) = document.position(top).ok_or_else(missing)?;
        let mut map = HashMap::new();
        let mut copy = copy_of(source, &mut map);
        retarget(&mut copy, &map);
        copy.name = tr!("copy", source = source.name.as_str());
        copies.push(copy.id);
        let before = added.entry(parent).or_default();
        edit = edit.then(AddLayer::new(parent, index + 1 + *before, copy));
        *before += 1;
    }
    Ok((edit, copies))
}

/// The edit that moves every picked layer by `by` picture pixels (Move
/// Layer), the layers in a picked folder too; a mask unlinked from its
/// layer stays. `None` when nothing moves.
#[must_use]
pub fn move_layers(
    document: &Document,
    ids: &[EntityId],
    by: [i64; 2],
) -> Option<Edit> {
    if by == [0, 0] {
        return None;
    }
    let mut edit = Edit::new(tr!("move-layer"));
    let mut any = false;
    for id in with_members(document, ids) {
        let Some(layer) = document.layer(id) else {
            continue;
        };
        if is_folder(document, id) || LayerKind::of(layer) != LayerKind::Raster {
            continue;
        }
        let at = LayerStyle::of(layer).offset;
        edit = edit
            .then(SetProperty::new(id, picture::X, at[0] + by[0]))
            .then(SetProperty::new(id, picture::Y, at[1] + by[1]));
        any = true;
    }
    any.then_some(edit)
}

/// The edit that makes a folder right above the topmost picked layer, in
/// the folder that one is in, and moves every picked layer into it in
/// their order (Create Folder and Insert Layer); a picked folder goes in
/// with what it holds. Answers the new folder.
#[must_use]
pub fn folder_insert(document: &Document, ids: &[EntityId]) -> Option<(Edit, EntityId)> {
    let picked = outermost(document, ids);
    let top = *picked.last()?;
    let (parent, at) = document.position(top)?;
    // Where the folder goes once the picked layers are out.
    let index = siblings(document, parent)[..at]
        .iter()
        .filter(|layer| !picked.contains(&layer.id))
        .count();
    let mut folder = fresh_folder(document);
    folder.content = LayerContent::Folder(
        picked
            .iter()
            .filter_map(|id| document.layer(*id).cloned())
            .collect(),
    );
    let id = folder.id;
    let mut edit = Edit::new(tr!("create-folder-and-insert-layer"));
    for layer in &picked {
        edit = edit.then(RemoveLayer::new(*layer));
    }
    Some((edit.then(AddLayer::new(parent, index, folder)), id))
}

/// `true` if `layer` is clipped to a layer below it that is not among
/// `merged`: the nearest unclipped layer under it in its folder.
fn clipped_outside(document: &Document, layer: EntityId, merged: &[EntityId]) -> bool {
    let stack = layers(document);
    let Some(at) = stack.iter().position(|info| info.id == layer) else {
        return false;
    };
    if !stack[at].style.clip {
        return false;
    }
    let folder = folder_of(document, layer);
    stack[..at]
        .iter()
        .rev()
        .filter(|info| folder_of(document, info.id) == folder)
        .find(|info| !info.style.clip)
        .is_some_and(|base| !merged.contains(&base.id))
}

/// What the picked layers show together, as the picture shows them
/// without the folders around them: a full-size raster, every effect,
/// mask, mode and folder in it baked.
fn composite_of(document: &Document, ids: &[EntityId]) -> Option<RasterTile2D> {
    let [width, height] = size_of(document).ok()?;
    let shown = with_members(document, ids);
    let picked = outermost(document, ids);
    // A picture of only the picked layers, out of their folders; copying
    // costs no pixels (they are shared).
    let mut alone = Document {
        properties: document.properties.clone(),
        layers: Vec::new(),
    };
    for id in &picked {
        let mut layer = document.layer(*id)?.clone();
        // Clipped to a layer that is not merged: its own pixels go in
        // whole, and the merged layer keeps the clip (`merge_picked`).
        if clipped_outside(document, *id, &shown) {
            layer.properties.set(picture::CLIP, false);
        }
        alone.layers.push(layer);
    }
    let pixels = render(&alone, [0, 0, width, height], RenderOptions::default());
    RasterTile2D::from_bytes(width, height, PixelFormat::Rgba8, pixels).ok()
}

/// The properties a raster layer made from others keeps of the one it
/// stands for: its name, flags and color, not how it was laid on (the
/// pixels have that baked in) nor its effects.
fn kept_properties(source: &Layer) -> Vec<(String, Value)> {
    source
        .properties
        .iter()
        .filter(|(key, _)| {
            !key.starts_with("effect.")
                && ![
                    picture::OPACITY,
                    picture::BLEND,
                    picture::X,
                    picture::Y,
                    picture::VISIBLE,
                    picture::CLIP,
                    super::OPEN,
                ]
                .contains(key)
        })
        .map(|(key, value)| (key.to_owned(), value.clone()))
        .collect()
}

/// The edit that replaces the picked layers with one raster layer of what
/// they show together (Merge Selected Layers, and Merge on a folder):
/// effects, masks, modes and folders baked. With a folder picked, the
/// result takes the topmost picked one's name and place; else it is the
/// lowest picked layer, as before. Answers the merged layer.
///
/// # Errors
/// If fewer than two layers are picked and none is a folder, or one is
/// locked.
pub fn merge_picked(
    document: &Document,
    ids: &[EntityId],
) -> Result<(Edit, EntityId), String> {
    let picked = outermost(document, ids);
    let folders = picked.iter().any(|id| is_folder(document, *id));
    if picked.len() < 2 && !folders {
        return Err(tr!("pick-two-more-raster-layers-merge"));
    }
    let all = with_members(document, &picked);
    if let Some(locked) = all
        .iter()
        .filter_map(|id| document.layer(*id))
        .find(|layer| picture::is_locked(layer))
    {
        return Err(tr!("is-locked", name = locked.name.as_str()));
    }
    let tile = composite_of(document, &picked).ok_or(tr!("the-picture-has-no-size"))?;
    // The lowest picked layer clipped to one that is not merged: the
    // merged layer stays clipped to it, as the lowest one was.
    let keep_clip = picked
        .first()
        .is_some_and(|lowest| clipped_outside(document, *lowest, &all));
    let label = tr!("merge-selected-layers");
    // A plain raster layer at the bottom takes the pixels in; else a new
    // layer does, in the topmost picked one's place.
    let lowest = picked
        .first()
        .copied()
        .filter(|id| !folders && super::raster(document, *id).is_some());
    let (mut edit, into) = match lowest {
        Some(into) => {
            let edit = Edit::new(&label)
                .then(SetPixels::new(into, tile, label.as_str()))
                .then(SetProperty::new(into, picture::X, 0_i64))
                .then(SetProperty::new(into, picture::Y, 0_i64))
                .then(SetProperty::new(into, picture::OPACITY, 1.0))
                .then(SetProperty::new(
                    into,
                    picture::BLEND,
                    BlendMode::Normal.name(),
                ))
                .then(SetProperty::new(into, picture::VISIBLE, true))
                .then(SetProperty::new(into, picture::CLIP, keep_clip));
            // Its effects are in the pixels now.
            (without_effects(document, into, edit), into)
        }
        None => {
            let top = *picked.last().ok_or(tr!("layer-not-picture"))?;
            let mut fresh = raster_from(document, top, tile)?;
            if keep_clip {
                fresh.properties.set(picture::CLIP, true);
            }
            let id = fresh.id;
            (put_above(document, top, fresh, &label)?, id)
        }
    };
    for id in picked.iter().rev() {
        if *id != into {
            edit = edit.then(RemoveLayer::new(*id));
        }
    }
    Ok((edit, into))
}

/// `edit` followed by taking every effect off `layer`.
fn without_effects(document: &Document, layer: EntityId, edit: Edit) -> Edit {
    let Some(entry) = document.layer(layer) else {
        return edit;
    };
    entry
        .properties
        .iter()
        .filter(|(key, _)| key.starts_with("effect."))
        .fold(edit, |edit, (key, _)| {
            edit.then(SetProperty::remove(layer, key))
        })
}

/// A new raster layer holding `tile`, with the properties `layer` keeps
/// (see [`kept_properties`]).
fn raster_from(document: &Document, layer: EntityId, tile: RasterTile2D) -> Result<Layer, String> {
    let source = document.layer(layer).ok_or(tr!("layer-not-picture"))?;
    let mut fresh = Layer::new(source.name.clone(), LayerContent::Raster(tile));
    for (key, value) in kept_properties(source) {
        fresh.properties.set(key, value);
    }
    Ok(fresh)
}

/// The edit that adds `fresh` right above `layer`, in its folder; the
/// caller removes `layer`.
fn put_above(
    document: &Document,
    layer: EntityId,
    fresh: Layer,
    label: &str,
) -> Result<Edit, String> {
    let (parent, index) = document.position(layer).ok_or(tr!("layer-not-picture"))?;
    Ok(Edit::new(label).then(AddLayer::new(parent, index + 1, fresh)))
}

/// `true` if Rasterize makes a difference to `layer`: anything but a
/// plain raster layer with no effect on (a folder, a vector, text, frame,
/// 3D or paper layer, or a raster layer whose effects it bakes).
#[must_use]
pub fn rasterizes(document: &Document, layer: EntityId) -> bool {
    let Some(entry) = document.layer(layer) else {
        return false;
    };
    if live_kind(entry) == Some(super::CORRECTION) {
        return false;
    }
    super::raster(document, layer).is_none()
        || !crate::effects::Effects::of(entry, 72.0).is_plain()
}

/// The edit that turns `layer` into a plain raster layer in its place
/// (Rasterize): any kind of layer, its effects baked into its pixels; a
/// folder becomes one layer of what it shows. Its name, flags, opacity,
/// mode, folder and mask stay. Returns the new layer.
///
/// # Errors
/// If there is nothing to rasterize (see [`rasterizes`]) or the layer is
/// locked.
pub fn rasterize_any(document: &Document, layer: EntityId) -> Result<(Edit, EntityId), String> {
    if !rasterizes(document, layer) {
        return Err(tr!("only-vector-layers-rasterize"));
    }
    let entry = document.layer(layer).ok_or(tr!("layer-not-picture"))?;
    if picture::is_locked(entry) {
        return Err(tr!("is-locked", name = entry.name.as_str()));
    }
    let folder = is_folder(document, layer);
    // What the layer itself shows, laid on plainly: its opacity and mode
    // stay properties, its mask stays a mask. A folder's own mode is how
    // its composite is laid on, unless that is Through.
    let through = folder && super::folder_blend(document, layer) == BlendMode::Through;
    let mut alone = document.clone();
    let plain = alone.layer_mut(layer).ok_or(tr!("layer-not-picture"))?;
    plain.mask = None;
    plain.properties.set(picture::OPACITY, 1.0);
    plain.properties.set(picture::VISIBLE, true);
    plain.properties.set(picture::CLIP, false);
    if !through {
        plain
            .properties
            .set(picture::BLEND, BlendMode::Normal.name());
    }
    let tile = composite_of(&alone, &[layer]).ok_or(tr!("the-picture-has-no-size"))?;
    let mut fresh = raster_from(document, layer, tile)?;
    fresh.mask.clone_from(&entry.mask);
    // How it was laid on, kept.
    let style = LayerStyle::of(entry);
    let blend = if folder {
        super::folder_blend(document, layer)
    } else {
        style.blend
    };
    let blend = if blend == BlendMode::Through {
        BlendMode::Normal
    } else {
        blend
    };
    fresh
        .properties
        .set(picture::OPACITY, f64::from(style.opacity));
    fresh.properties.set(picture::BLEND, blend.name());
    fresh.properties.set(picture::VISIBLE, style.visible);
    fresh.properties.set(picture::CLIP, style.clip);
    let id = fresh.id;
    let edit = put_above(document, layer, fresh, &tr!("rasterize"))?;
    Ok((edit.then(RemoveLayer::new(layer)), id))
}

/// `true` when Merge Down can lay `layer` on the layer below as plain
/// pixels: a raster layer of 8-bit color with no mask and no effect.
pub(super) fn merges_plainly(document: &Document, layer: EntityId) -> bool {
    document.layer(layer).is_some_and(|entry| {
        entry.mask.is_none()
            && crate::effects::Effects::of(entry, 72.0).is_plain()
            && super::raster(document, layer)
                .is_some_and(|tile| tile.format() == PixelFormat::Rgba8)
    })
}

/// The edit that merges `layer` (a folder with what it holds, or a layer
/// with a mask or effects) into the raster layer `below` it (Merge Down):
/// what `layer` shows, its mask, effects, mode and folders baked, laid
/// over `below`'s own pixels and effects. `below` keeps its id, opacity,
/// mode and mask.
///
/// # Errors
/// If `below` is locked or the picture has no size.
pub(super) fn merge_down_baked(
    document: &Document,
    layer: EntityId,
    below: EntityId,
) -> Result<Edit, String> {
    let entry = document.layer(below).ok_or(tr!("layer-not-picture"))?;
    if picture::is_locked(entry) {
        return Err(tr!("is-locked", name = entry.name.as_str()));
    }
    let mut alone = document.clone();
    let plain = alone.layer_mut(below).ok_or(tr!("layer-not-picture"))?;
    plain.mask = None;
    plain.properties.set(picture::OPACITY, 1.0);
    plain
        .properties
        .set(picture::BLEND, BlendMode::Normal.name());
    plain.properties.set(picture::VISIBLE, true);
    plain.properties.set(picture::CLIP, false);
    let tile = composite_of(&alone, &[below, layer]).ok_or(tr!("the-picture-has-no-size"))?;
    let name = document
        .layer(layer)
        .map(|layer| layer.name.clone())
        .unwrap_or_default();
    let edit = Edit::new(tr!("merge", name = name))
        .then(SetPixels::new(below, tile, tr!("merge-2")))
        .then(SetProperty::new(below, picture::X, 0_i64))
        .then(SetProperty::new(below, picture::Y, 0_i64));
    Ok(without_effects(document, below, edit).then(RemoveLayer::new(layer)))
}
