//! Commands that toggle, select and group layers.

use crate::find_layers::{FindLayer as _, LayerFacts as _};
use super::*;

/// Set as Mask Layer: the current layer's pixels mask the layers below
/// it in its folder, as the Mask mode of the layer list does; a mask
/// layer is not a draft or a reference too.
pub(super) fn toggle_mask_layer(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let Some(layer) = paint.layer() else {
        return;
    };
    let on = doc::is_masking(cx.world.current(), layer);
    let mut edit = doc::set(layer, doc::MASKING, !on);
    if !on {
        for key in [picture::DRAFT, doc::REFERENCE] {
            let now = cx.world.current()
                .find_layer(layer)
                .ok()
                .and_then(|entity| entity.property(key))
                .and_then(sue_core::Value::as_bool)
                .unwrap_or(false);
            if now {
                edit = edit.then(SetProperty::new(layer, key, false));
            }
        }
    }
    SuePaint::apply(cx, edit);
}

pub(super) fn toggle_draft(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.toggle_layer(cx, picture::DRAFT, false);
}

pub(super) fn toggle_lock(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.toggle_layer(cx, picture::LOCKED, false);
}

pub(super) fn toggle_lock_alpha(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.toggle_layer(cx, picture::ALPHA_LOCKED, false);
}

/// Switch Using Layer Color: the current layer drawn in its layer color
/// (blue unless Layer Property says otherwise), or in its own colors
/// again, as the Layer color button of Layer Property does.
pub(super) fn toggle_layer_color(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.toggle_layer(cx, crate::effects::COLOR, false);
}

/// Layer Property: the palette comes forward.
pub(super) fn properties(paint: &mut SuePaint, _: &mut AppletContext<'_>, _: Call<'_>) {
    paint.panels.layer = true;
    // A phone's sheet shows it as the Layer palette's tab; the dock has
    // Layer Property as a palette of its own, which comes forward.
    paint.layer_tab = 1;
    paint.show_palette(crate::dock::Palette::LayerProperty);
}

/// Clip Studio Paint's Select all layers: every layer picked with the
/// current one (for merging or correcting them all); or none.
pub(super) fn pick_layers(paint: &mut SuePaint, cx: &mut AppletContext<'_>, all: bool) {
    let Some(picture) = paint.picture() else {
        return;
    };
    let current = paint.layer();
    let stack = if all {
        doc::layers(cx.world.current())
    } else {
        Vec::new()
    };
    let picked: Vec<EntityId> = stack
        .into_iter()
        .map(|info| info.id)
        .filter(|id| Some(*id) != current)
        .collect();
    if let Some(doc) = paint.doc_mut() {
        doc.picked = picked;
    }
}

pub(super) fn select_all(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    pick_layers(paint, cx, true);
}

pub(super) fn select_none(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    pick_layers(paint, cx, false);
}

/// The layer above (or below) the current one becomes current; with no
/// current layer, the top one.
pub(super) fn select_next(paint: &mut SuePaint, cx: &mut AppletContext<'_>, above: bool) {
    let Some(picture) = paint.picture() else {
        return;
    };
    let stack = doc::layers(cx.world.current());
    let at = paint
        .layer()
        .and_then(|layer| stack.iter().position(|info| info.id == layer));
    let next = match (at, above) {
        (Some(at), true) => stack.get(at + 1),
        (Some(at), false) => at.checked_sub(1).and_then(|at| stack.get(at)),
        (None, _) => stack.last(),
    };
    if let (Some(next), Some(doc)) = (next.map(|info| info.id), paint.doc_mut()) {
        doc.layer = Some(next);
    }
}

pub(super) fn select_above(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    select_next(paint, cx, true);
}

pub(super) fn select_below(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    select_next(paint, cx, false);
}

/// A new folder over the current layer; `insert` puts the layer in it.
pub(super) fn folder(paint: &mut SuePaint, cx: &mut AppletContext<'_>, insert: bool) {
    if paint.picture().is_none() {
        return;
    }
    let layer = paint
        .layer()
        .filter(|layer| !doc::is_folder(cx.world.current(), *layer));
    let (edit, folder) =
        doc::new_folder(cx.world.current(), layer.or(paint.layer()), insert);
    apply_and_pick(paint, cx, edit, folder);
}

/// Create Folder and Insert Layer: every picked layer goes into one new
/// folder, in their order (one layer alone as before).
pub(super) fn folder_insert(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let picked = paint.picked_layers(cx.world.current());
    if picked.len() > 1
        && let Some(picture) = paint.picture()
        && let Some((edit, folder)) = doc::folder_insert(cx.world.current(), &picked)
    {
        apply_and_pick(paint, cx, edit, folder);
        if let Some(doc) = paint.doc_mut() {
            doc.picked.clear();
        }
        return;
    }
    folder(paint, cx, true);
}

pub(super) fn new_folder(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    folder(paint, cx, false);
}

pub(super) fn reorder(paint: &mut SuePaint, cx: &mut AppletContext<'_>, order: Order) {
    let Some(picture) = paint.picture() else {
        return;
    };
    let stack = doc::layers(cx.world.current());
    let Some(at) = paint
        .layer()
        .and_then(|layer| stack.iter().position(|info| info.id == layer))
    else {
        return;
    };
    let last = stack.len().saturating_sub(1);
    let to = match order {
        Order::Front => last,
        Order::Up => (at + 1).min(last),
        Order::Down => at.saturating_sub(1),
        Order::Back => 0,
    };
    paint.move_layer_to(cx, to);
}

pub(super) fn order_front(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    reorder(paint, cx, Order::Front);
}

/// One up; into or out of a folder first where there is one.
pub(super) fn order_up(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if !paint.move_in_folders(cx, true) {
        reorder(paint, cx, Order::Up);
    }
}

/// One down; into or out of a folder first where there is one.
pub(super) fn order_down(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if !paint.move_in_folders(cx, false) {
        reorder(paint, cx, Order::Down);
    }
}

pub(super) fn order_back(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    reorder(paint, cx, Order::Back);
}

pub(super) fn merge_down(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if let (Some(picture), Some(layer)) = (paint.picture(), paint.layer()) {
        match doc::merge_down(cx.world.current(), layer) {
            Ok((edit, into)) => apply_and_pick(paint, cx, edit, into),
            Err(error) => cx.fail(error),
        }
    }
}

/// Ungroup Layer Folder: its layers go where it was; then it goes, and
/// an animation folder's track with it.
pub(super) fn ungroup(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let (Some(picture), Some(folder)) = (paint.picture(), paint.layer()) else {
        return;
    };
    let arena = cx.world.current();
    if !doc::is_folder(arena, folder) {
        cx.fail(tr!("pick-a-layer-folder-first"));
        return;
    }
    let outer = doc::folder_of(arena, folder);
    let mut edit = doc::Edit::new(tr!("ungroup-layer-folder"));
    for layer in doc::layers(arena) {
        if doc::folder_of(arena, layer.id) == Some(folder)
            && let Some(moved) = doc::set_folder(arena, layer.id, outer)
        {
            edit = edit.then(moved);
        }
    }
    edit = edit.then(sue_core::txn::RemoveLayer::new(folder));
    if SuePaint::apply(cx, edit)
        && let Some(doc) = paint.doc_mut()
    {
        doc.layer = None;
    }
}

/// Deletes the raster layers that are empty, or (`hidden`) the hidden
/// ones; one layer always stays.
pub(super) fn delete_some(paint: &mut SuePaint, cx: &mut AppletContext<'_>, hidden: bool) {
    let Some(picture) = paint.picture() else {
        return;
    };
    let arena = cx.world.current();
    let stack = doc::layers(arena);
    let gone: Vec<EntityId> = stack
        .iter()
        .filter(|info| info.kind == LayerKind::Raster && !doc::is_folder(arena, info.id))
        .filter(|info| {
            if hidden {
                !info.style.visible
            } else {
                doc::raster(arena, info.id).is_some_and(|raster| {
                    raster
                        .bytes()
                        .is_some_and(|bytes| bytes.iter().skip(3).step_by(4).all(|a| *a == 0))
                })
            }
        })
        .map(|info| info.id)
        .collect();
    if gone.is_empty() {
        cx.notify(tr!("no-such-layers"));
        return;
    }
    if gone.len() >= stack.len() {
        cx.fail(tr!("picture-keeps-least-one-layer"));
        return;
    }
    let mut edit = doc::Edit::new(if hidden {
        tr!("hidden-layers")
    } else {
        tr!("empty-layers")
    });
    for id in gone {
        edit = edit.then(sue_core::txn::RemoveLayer::new(id));
    }
    if SuePaint::apply(cx, edit)
        && let Some(doc) = paint.doc_mut()
    {
        doc.layer = None;
    }
}

pub(super) fn delete_empty(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    delete_some(paint, cx, false);
}

pub(super) fn delete_hidden(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    delete_some(paint, cx, true);
}

pub(super) fn hide_drafts(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let Some(picture) = paint.picture() else {
        return;
    };
    let mut edit = doc::Edit::new(tr!("hide-all-visible-draft-layers"));
    for info in doc::layers(cx.world.current()) {
        if info.style.draft && info.style.visible {
            edit = edit.then(SetProperty::new(info.id, picture::VISIBLE, false));
        }
    }
    if !edit.is_empty() {
        SuePaint::apply(cx, edit);
    }
}

/// The current layer's name, ready to be typed over in the Layer
/// palette.
pub(super) fn rename(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if let Some(info) = paint.layer_info(cx.world.current()) {
        paint.panels.layer = true;
        paint.layer_tab = 0;
        paint.renaming = Some((info.id, info.name));
    }
}

/// Merge Visible Layers: the visible layers become one, the hidden ones
/// stay.
pub(super) fn merge_visible_here(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let Some(picture) = paint.picture() else {
        return;
    };
    let arena = cx.world.current();
    match doc::merge_visible(arena, false) {
        Ok((merged, id)) => {
            let mut edit = doc::Edit::new(tr!("merge-visible-layers")).then(merged);
            for info in doc::layers(arena) {
                if info.style.visible && !doc::is_folder(arena, info.id) {
                    edit = edit.then(sue_core::txn::RemoveLayer::new(info.id));
                }
            }
            apply_and_pick(paint, cx, edit, id);
        }
        Err(error) => cx.fail(error),
    }
}

pub(super) fn transfer_down(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if let (Some(picture), Some(layer)) = (paint.picture(), paint.layer()) {
        match doc::transfer_down(cx.world.current(), layer) {
            Ok((edit, _)) => {
                SuePaint::apply(cx, edit);
            }
            Err(error) => cx.fail(error),
        }
    }
}

/// The visible layers merged onto a new layer, or (`flatten`) every
/// layer merged into one.
pub(super) fn merge_all(paint: &mut SuePaint, cx: &mut AppletContext<'_>, flatten: bool) {
    if let Some(picture) = paint.picture() {
        match doc::merge_visible(cx.world.current(), flatten) {
            Ok((edit, id)) => apply_and_pick(paint, cx, edit, id),
            Err(error) => cx.fail(error),
        }
    }
}

pub(super) fn merge_visible(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    merge_all(paint, cx, false);
}

pub(super) fn flatten(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    merge_all(paint, cx, true);
}

/// The picked layers and the current one merged into one.
pub(super) fn merge_selected(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let Some(doc) = paint.doc() else {
        return;
    };
    let mut ids = doc.picked.clone();
    ids.extend(folder_cel_around(paint, cx.world.current()).or(doc.layer));
    match doc::merge_layers(cx.world.current(), &ids) {
        Ok((edit, into)) => {
            if SuePaint::apply(cx, edit)
                && let Some(doc) = paint.doc_mut()
            {
                doc.layer = Some(into);
                doc.picked.clear();
            }
        }
        Err(error) => cx.fail(error),
    }
}

/// Change Palette Color: the color popup, for the current and every
/// picked layer.
pub(super) fn choose_palette_color(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.open_palette_color_settings(cx.world.current());
}

/// No Palette Color, on the current and every picked layer.
pub(super) fn no_palette_color(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.clear_palette_color(cx);
}

/// Convert Layer: its dialog, set to the kind the layer is not.
pub(super) fn convert(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if let Some(info) = paint.layer_info(cx.world.current()) {
        paint.dialog = Some(Dialog::Convert(ConvertDialog::new(
            info.id,
            0,
            info.name,
        )));
    }
}

/// A command of this group, which works while a canvas is open unless
/// its `state` says more.
///
/// Every Layer command changes the picture or the view of it, so Auto
/// Actions may record each one (`RECORDABLE`); none of them leaves the
/// canvas (no `LEAVES_CANVAS`), so the test that runs every command
/// runs them all.
pub(super) const fn c(
    name: &'static str,
    label: &'static str,
    run: fn(&mut SuePaint, &mut AppletContext<'_>, Call<'_>),
) -> Command<SuePaint> {
    Command::new(name, label, "layer", run)
        .state(doc_open)
        .with(Flags::RECORDABLE)
}
