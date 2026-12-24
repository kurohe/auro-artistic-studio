//! The Layer menu's commands: one entry each, with what it does and how
//! its item looks.

use sue_core::txn::SetProperty;
use sue_core::{Arena, EntityId, ReversibleTransaction};
use sue_model::picture::{self, LayerKind};
use sue_wm::{AppletContext, Call, Command, Facts, Flags, ItemState};

use super::{doc_open, flag, when};
use crate::dialogs::{ConvertDialog, Dialog};
use crate::doc;
use crate::filters::Filter;
use crate::studio::SuePaint;

#[path = "toggle_and_select_layers.rs"]
mod toggle_and_select_layers;
use toggle_and_select_layers::toggle_mask_layer;
use toggle_and_select_layers::toggle_draft;
use toggle_and_select_layers::toggle_lock;
use toggle_and_select_layers::toggle_lock_alpha;
use toggle_and_select_layers::toggle_layer_color;
use toggle_and_select_layers::properties;
use toggle_and_select_layers::select_all;
use toggle_and_select_layers::select_none;
use toggle_and_select_layers::select_above;
use toggle_and_select_layers::select_below;
use toggle_and_select_layers::folder_insert;
use toggle_and_select_layers::new_folder;
use toggle_and_select_layers::order_front;
use toggle_and_select_layers::order_up;
use toggle_and_select_layers::order_down;
use toggle_and_select_layers::order_back;
use toggle_and_select_layers::merge_down;
use toggle_and_select_layers::ungroup;
use toggle_and_select_layers::delete_empty;
use toggle_and_select_layers::delete_hidden;
use toggle_and_select_layers::hide_drafts;
use toggle_and_select_layers::rename;
use toggle_and_select_layers::merge_visible_here;
use toggle_and_select_layers::transfer_down;
use toggle_and_select_layers::merge_visible;
use toggle_and_select_layers::flatten;
use toggle_and_select_layers::merge_selected;
use toggle_and_select_layers::choose_palette_color;
use toggle_and_select_layers::no_palette_color;
use toggle_and_select_layers::convert;
use toggle_and_select_layers::c;

// How the items look.

/// The current layer is a raster layer.
fn raster(paint: &SuePaint, facts: &Facts<'_>) -> bool {
    paint
        .layer_info(facts.arena)
        .is_some_and(|info| info.kind == LayerKind::Raster)
}

/// The canvas has a selection.
fn selection(paint: &SuePaint) -> bool {
    paint.doc().is_some_and(|doc| doc.selection.is_some())
}

/// Works on a raster layer.
fn on_raster(paint: &SuePaint, facts: &Facts<'_>, _: Call<'_>) -> ItemState {
    when(raster(paint, facts))
}

/// Merge Selected Layers: two or more picked layers of any kind, or a
/// folder alone (it is baked into one layer), or a layer alone in a
/// folder cel (the cel is merged).
fn merge_selected_state(paint: &SuePaint, facts: &Facts<'_>, _: Call<'_>) -> ItemState {
    let folder = paint
        .layer()
        .is_some_and(|layer| doc::is_folder(facts.arena, layer));
    when(
        paint.doc().is_some_and(|doc| !doc.picked.is_empty())
            || folder
            || folder_cel_around(paint, facts.arena).is_some(),
    )
}

/// The folder cel the current layer lies in, when it is the only layer
/// picked: going to a frame that shows a folder cel picks a layer in it
/// (TR-1), and Merge Selected Layers then merges that cel, as an auto
/// action that merges each cel and steps on expects (the 2025 tutorial,
/// V26).
fn folder_cel_around(paint: &SuePaint, arena: &Arena) -> Option<EntityId> {
    let doc = paint.doc()?;
    if !doc.picked.is_empty() {
        return None;
    }
    let layer = doc.layer?;
    if doc::is_folder(arena, layer) {
        return None;
    }
    let cel = doc::folder_of(arena, layer)?;
    crate::anim::cel_folder(arena, cel).map(|_| cel)
}

fn from_selection_state(paint: &SuePaint, facts: &Facts<'_>, _: Call<'_>) -> ItemState {
    when(selection(paint) && raster(paint, facts))
}

/// Merge with Layer Below: any layer but the paper, a folder with what
/// it holds, onto a raster layer right under it (under all a folder
/// holds).
fn merge_down_state(paint: &SuePaint, facts: &Facts<'_>, _: Call<'_>) -> ItemState {
    let arena = facts.arena;
    let picture = paint.picture().unwrap_or_default();
    let below_raster = paint.layer_info(arena).is_some_and(|info| {
        if info.kind == LayerKind::Paper {
            return false;
        }
        let stack = doc::layers(arena, picture);
        let block = doc::with_members(arena, picture, &[info.id]);
        stack
            .iter()
            .position(|layer| block.contains(&layer.id))
            .and_then(|at| at.checked_sub(1))
            .is_some_and(|below| {
                stack[below].kind == LayerKind::Raster && !doc::is_folder(arena, stack[below].id)
            })
    });
    when(below_raster)
}

fn new_paper_state(paint: &SuePaint, facts: &Facts<'_>, _: Call<'_>) -> ItemState {
    when(
        paint.doc().is_some()
            && !doc::layers(facts.arena, paint.picture().unwrap_or_default())
                .iter()
                .any(|layer| layer.kind == LayerKind::Paper),
    )
}

fn visible_state(paint: &SuePaint, facts: &Facts<'_>, _: Call<'_>) -> ItemState {
    paint
        .layer_info(facts.arena)
        .map_or(ItemState::off(), |info| flag(info.style.visible))
}

fn clip_state(paint: &SuePaint, facts: &Facts<'_>, _: Call<'_>) -> ItemState {
    paint
        .layer_info(facts.arena)
        .map_or(ItemState::off(), |info| flag(info.style.clip))
}

fn draft_state(paint: &SuePaint, facts: &Facts<'_>, _: Call<'_>) -> ItemState {
    paint
        .layer_info(facts.arena)
        .map_or(ItemState::off(), |info| flag(info.style.draft))
}

fn lock_state(paint: &SuePaint, facts: &Facts<'_>, _: Call<'_>) -> ItemState {
    paint
        .layer_info(facts.arena)
        .map_or(ItemState::off(), |info| flag(info.locked))
}

/// Checked while the current layer is shown in its layer color.
fn layer_color_state(paint: &SuePaint, facts: &Facts<'_>, _: Call<'_>) -> ItemState {
    paint.layer().map_or(ItemState::off(), |layer| {
        flag(
            facts
                .arena
                .get_by_id(layer)
                .ok()
                .and_then(|entity| entity.property(crate::effects::COLOR))
                .and_then(sue_core::Value::as_bool)
                .unwrap_or(false),
        )
    })
}

fn reference_state(paint: &SuePaint, facts: &Facts<'_>, _: Call<'_>) -> ItemState {
    paint
        .layer_info(facts.arena)
        .map_or(ItemState::off(), |info| {
            flag(doc::is_reference(facts.arena, info.id))
        })
}

/// Rasterize: anything Rasterize changes (a folder, a vector, text, 3D
/// or frame layer, a raster layer with effects on).
fn rasterize_state(paint: &SuePaint, facts: &Facts<'_>, _: Call<'_>) -> ItemState {
    when(paint.layer().is_some_and(|layer| {
        doc::rasterizes(facts.arena, layer)
            || SuePaint::is_file_object(facts.arena, layer)
    }))
}

fn show_rulers_state(paint: &SuePaint, _: &Facts<'_>, _: Call<'_>) -> ItemState {
    paint
        .doc()
        .map_or(ItemState::off(), |doc| flag(doc.show_rulers))
}

fn delete_ruler_state(paint: &SuePaint, facts: &Facts<'_>, _: Call<'_>) -> ItemState {
    when(
        paint
            .doc()
            .is_some_and(|doc| !crate::rulers::Rulers::of(facts.arena, doc.picture).is_empty()),
    )
}

fn link_ruler_state(paint: &SuePaint, facts: &Facts<'_>, _: Call<'_>) -> ItemState {
    paint.doc().map_or(ItemState::off(), |doc| {
        flag(crate::rulers::layer_linked(facts.arena, doc.picture))
    })
}

// What they do.

/// Link Ruler to Layer: the rulers move with the layer they belong to
/// (the current layer when they belong to none), or no longer do. One
/// undo step.
fn link_ruler(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let Some(picture) = paint.picture() else {
        return;
    };
    let on = !crate::rulers::layer_linked(&cx.world.arena, picture);
    let label = tr!("link-ruler-to-layer");
    match crate::rulers::link_layer_edit(&cx.world.arena, picture, on, paint.layer(), &label) {
        Some(edit) => {
            SuePaint::apply(cx, edit);
        }
        None => cx.notify(tr!("pick-a-layer-for-the-ruler")),
    }
}

/// Makes `id` the current layer once `edit` went in.
fn apply_and_pick(
    paint: &mut SuePaint,
    cx: &mut AppletContext<'_>,
    edit: impl ReversibleTransaction<Arena> + 'static,
    id: EntityId,
) {
    if SuePaint::apply(cx, edit)
        && let Some(doc) = paint.doc_mut()
    {
        doc.layer = Some(id);
    }
}

/// New Layer from Selection: what is selected, copied onto a layer of
/// its own; the clipboard keeps what it held.
fn from_selection(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let kept = paint.clipboard.take();
    if paint.copy(cx) {
        paint.paste(cx, &tr!("from-selection"));
    }
    paint.clipboard = kept;
}

fn new_raster_top(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.run("layer.new", cx);
}

/// New Layer, Tone: Simple Tone Settings, then a new layer of tone in
/// the selection if there is one.
fn new_tone(paint: &mut SuePaint, _: &mut AppletContext<'_>, _: Call<'_>) {
    if paint.picture().is_some() {
        paint.dialog = Some(Dialog::SimpleTone(crate::panels::SimpleTone::default()));
    }
}

fn new_frame(paint: &mut SuePaint, _: &mut AppletContext<'_>, _: Call<'_>) {
    paint.dialog = Some(Dialog::Frame(crate::comic::FrameSpec::default()));
}

/// Divide Frame Border Equally: asks how to cut the panel picked.
fn divide_frame(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.ask_divide_frame(cx);
}

/// Combine Frames: the panels picked become one.
fn combine_frames(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.combine_frames(cx);
}

/// Divide Frame Border Equally works with one panel picked on a frame
/// border layer, Combine Frames with two or more.
fn frame_picked_state(paint: &SuePaint, facts: &Facts<'_>, call: Call<'_>) -> ItemState {
    let picked = paint
        .picked_panels(facts.arena)
        .map_or(0, |(_, picked)| picked.len());
    when(if call.name == "layer.frame.combine" {
        picked >= 2
    } else {
        picked == 1
    })
}

fn new_balloon(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.add_balloon_layer(cx);
}

/// A correction layer of `filter` over the current layer, then its
/// settings (Reverse Gradient has none).
fn correction(paint: &mut SuePaint, cx: &mut AppletContext<'_>, filter: Filter) {
    let Some(picture) = paint.picture() else {
        return;
    };
    let text = filter.to_text().unwrap_or_default();
    let (edit, layer) = doc::new_correction(
        &cx.world.arena,
        picture,
        paint.layer(),
        &filter.label(),
        &text,
    );
    if SuePaint::apply(cx, edit) {
        if let Some(doc) = paint.doc_mut() {
            doc.layer = Some(layer);
        }
        if filter != Filter::Invert {
            paint.dialog = Some(Dialog::Correction(layer, filter, text, true));
        }
    }
}

fn correction_brightness(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let filter = Filter::BrightnessContrast {
        brightness: 0.0,
        contrast: 0.0,
    };
    correction(paint, cx, filter);
}

fn correction_levels(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let filter = Filter::Levels {
        black: 0.0,
        white: 1.0,
        gamma: 1.0,
        out_black: 0.0,
        out_white: 1.0,
    };
    correction(paint, cx, filter);
}

fn correction_curve(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let filter = Filter::ToneCurve {
        rgb: sue_model::Response::LINEAR,
        red: sue_model::Response::LINEAR,
        green: sue_model::Response::LINEAR,
        blue: sue_model::Response::LINEAR,
        channel: 0,
    };
    correction(paint, cx, filter);
}

fn correction_hue(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let filter = Filter::HueSaturation {
        hue: 0.0,
        saturation: 0.0,
        luminosity: 0.0,
    };
    correction(paint, cx, filter);
}

fn correction_balance(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let filter = Filter::ColorBalance {
        shifts: [[0.0; 3]; 3],
        range: 1,
    };
    correction(paint, cx, filter);
}

fn correction_invert(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    correction(paint, cx, Filter::Invert);
}

fn correction_posterize(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    correction(paint, cx, Filter::Posterize { levels: 4 });
}

fn correction_binarize(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    correction(paint, cx, Filter::Binarize { threshold: 0.5 });
}

fn correction_gradient_map(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let filter = Filter::GradientMap {
        from: paint.main,
        to: paint.sub,
    };
    correction(paint, cx, filter);
}

/// Text: the text dialog, for words in the middle of the canvas.
fn new_text(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let middle = paint
        .picture()
        .and_then(|picture| cx.world.arena.get_by_id(picture).ok())
        .and_then(picture::size)
        .map_or([0.0, 0.0], |[w, h]| [w as f32 / 2.0, h as f32 / 2.0]);
    let mut lettering = crate::lettering::Lettering::new(middle, paint.drawing_color());
    lettering.center = true;
    paint.dialog = Some(Dialog::Text(None, lettering));
}

fn show_rulers(paint: &mut SuePaint, _: &mut AppletContext<'_>, _: Call<'_>) {
    if let Some(doc) = paint.doc_mut() {
        doc.show_rulers = !doc.show_rulers;
    }
}

fn delete_ruler(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let Some(picture) = paint.picture() else {
        return;
    };
    let rulers = crate::rulers::Rulers::of(&cx.world.arena, picture);
    let mut edit = doc::Edit::new(tr!("delete-ruler"));
    for key in crate::rulers::ALL {
        if rulers.text(key).is_some() {
            edit = edit.then(SetProperty::remove(picture, key));
        }
    }
    if !edit.is_empty() {
        SuePaint::apply(cx, edit);
    }
}

/// A new raster layer over the current one: empty, or filled with the
/// drawing color.
fn new_raster(paint: &mut SuePaint, cx: &mut AppletContext<'_>, filled: bool) {
    let Some(picture) = paint.picture() else {
        return;
    };
    let arena = &cx.world.arena;
    let name = if filled {
        tr!("fill")
    } else {
        doc::new_layer_name(arena, picture)
    };
    let fill = filled.then(|| {
        let rgb = paint.drawing_color();
        [rgb[0], rgb[1], rgb[2], 255]
    });
    match doc::add_raster_layer(arena, picture, paint.layer(), name, fill) {
        Ok((spawn, id)) => apply_and_pick(paint, cx, spawn, id),
        Err(error) => cx.fail(error),
    }
}

fn new_layer(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    new_raster(paint, cx, false);
}

fn new_fill(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    new_raster(paint, cx, true);
}

/// A placeholder that keeps the New Vector Layer button and its icon.
fn new_vector(_: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    cx.notify("Vector layers are not available yet.".to_owned());
}

fn new_paper(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if let Some(picture) = paint.picture() {
        let (spawn, _) = doc::add_paper(
            &cx.world.arena,
            picture,
            sue_core::Color::srgb8(255, 255, 255),
        );
        SuePaint::apply(cx, spawn);
    }
}

fn duplicate(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let (Some(picture), Some(layer)) = (paint.picture(), paint.layer()) else {
        return;
    };
    // Every picked layer is copied, as one step; the copies are picked.
    let picked = paint.picked_layers(&cx.world.arena);
    if picked.len() > 1 {
        match doc::duplicate_layers(&cx.world.arena, picture, &picked) {
            Ok((edit, copies)) => {
                if SuePaint::apply(cx, edit)
                    && let Some(doc) = paint.doc_mut()
                    && let Some((top, rest)) = copies.split_last()
                {
                    doc.layer = Some(*top);
                    doc.picked = rest.to_vec();
                }
            }
            Err(error) => cx.fail(error),
        }
        return;
    }
    match doc::duplicate(&cx.world.arena, picture, layer) {
        Ok((spawn, id)) => apply_and_pick(paint, cx, spawn, id),
        Err(error) => cx.fail(error),
    }
}

/// Deletes the current layer and every picked one, a folder with what it
/// holds (asking first for folders, see `SuePaint::delete_layers`).
fn delete(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.delete_layers(cx, false);
}

fn toggle_visible(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.toggle_layer(cx, picture::VISIBLE, true);
}

fn comps(paint: &mut SuePaint, _: &mut AppletContext<'_>, _: Call<'_>) {
    if paint.picture().is_some() {
        paint.dialog = Some(Dialog::Comps(crate::dialogs::CompsDialog::default()));
    }
}

fn new_3d(paint: &mut SuePaint, _: &mut AppletContext<'_>, _: Call<'_>) {
    if paint.picture().is_some() {
        paint.dialog = Some(Dialog::Shape3D(0));
    }
}

/// Clip Studio Paint's 3D drawing figure, standing, to pose.
fn new_figure(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let name = tr!("drawing-figure");
    paint.add_3d_layer(cx, &name, crate::figure::new_model(&name));
}

/// Clip Studio Paint 5.0's 3D hand, to pose.
fn new_hand(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let name = tr!("n-3d-hand");
    paint.add_3d_layer(
        cx,
        &name,
        crate::figure::new_of(&name, crate::figure::Kind::Hand),
    );
}

/// Clip Studio Paint 5.1's 3D head, to pose.
fn new_head(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let name = tr!("n-3d-head");
    paint.add_3d_layer(
        cx,
        &name,
        crate::figure::new_of(&name, crate::figure::Kind::Head),
    );
}

fn rasterize(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    let (Some(picture), Some(layer)) = (paint.picture(), paint.layer()) else {
        return;
    };
    // A File Object layer keeps the file's pixels as they are and is a
    // raster layer from then on.
    if SuePaint::is_file_object(&cx.world.arena, layer) {
        SuePaint::apply(
            cx,
            doc::Edit::new(tr!("rasterize"))
                .then(SetProperty::remove(layer, crate::studio::FILE_OBJECT)),
        );
        return;
    }
    match doc::rasterize(&cx.world.arena, picture, layer) {
        Ok((edit, id)) => apply_and_pick(paint, cx, edit, id),
        Err(error) => cx.fail(error),
    }
}

fn toggle_reference(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    if let Some(layer) = paint.layer() {
        let on = doc::is_reference(&cx.world.arena, layer);
        SuePaint::apply(cx, doc::set(layer, doc::REFERENCE, !on));
    }
}

fn toggle_clip(paint: &mut SuePaint, cx: &mut AppletContext<'_>, _: Call<'_>) {
    paint.toggle_layer(cx, picture::CLIP, false);
}

/// Checked while the current layer is a mask layer.
fn mask_layer_state(paint: &SuePaint, facts: &Facts<'_>, _: Call<'_>) -> ItemState {
    paint
        .layer_info(facts.arena)
        .filter(|info| info.kind == LayerKind::Raster && !doc::is_folder(facts.arena, info.id))
        .map_or(ItemState::off(), |info| {
            flag(doc::is_masking(facts.arena, info.id))
        })
}

/// Where Move Up, Move Down, Bring to Front and Send to Back take the
/// current layer.
#[derive(Clone, Copy)]
enum Order {
    Front,
    Up,
    Down,
    Back,
}

pub(super) const COMMANDS: &[Command<SuePaint>] = &[
    c("layer.new.raster_top", "new-raster-layer", new_raster_top).icon("layer-new"),
    c("layer.new", "raster-layer-2", new_layer)
        .icon("layer-new")
        .keys("Ctrl+Shift+N"),
    c("layer.new.vector", "vector-layer-2", new_vector).icon("layer-new-vector"),
    c("layer.new.text", "text", new_text).icon("tool-text"),
    c("layer.new.balloon", "balloon", new_balloon).icon("tool-balloon"),
    c("layer.new.fill", "fill", new_fill).icon("tool-fill"),
    c("layer.new.tone", "tone-ellipsis", new_tone).icon("tone"),
    c("layer.new.paper", "paper-2", new_paper)
        .icon("layer-paper")
        .state(new_paper_state),
    c("layer.new.3d", "n-3d-layer", new_3d).icon("cube"),
    c("layer.new.figure", "n-3d-drawing-figure", new_figure).icon("material-pose"),
    c("layer.new.hand", "n-3d-hand", new_hand).icon("material-pose"),
    c("layer.new.head", "n-3d-head", new_head).icon("material-pose"),
    c("layer.new.frame", "frame-border-folder-ellipsis", new_frame).icon("tool-frame"),
    c(
        "layer.correction.brightness",
        "brightness-contrast-ellipsis",
        correction_brightness,
    )
    .icon("sun"),
    c(
        "layer.correction.levels",
        "level-correction-ellipsis",
        correction_levels,
    )
    .icon("palette-color-sliders"),
    c(
        "layer.correction.curve",
        "tone-curve-ellipsis",
        correction_curve,
    )
    .icon("pressure-curve"),
    c(
        "layer.correction.hue",
        "hue-saturation-luminosity-ellipsis",
        correction_hue,
    )
    .icon("palette-color-wheel"),
    c(
        "layer.correction.balance",
        "color-balance-ellipsis",
        correction_balance,
    )
    .icon("palette-color-sliders"),
    c(
        "layer.correction.invert",
        "reverse-gradient",
        correction_invert,
    )
    .icon("reverse"),
    c(
        "layer.correction.posterize",
        "posterization-ellipsis",
        correction_posterize,
    )
    .icon("palette-color-set"),
    c(
        "layer.correction.binarize",
        "binarization-ellipsis",
        correction_binarize,
    )
    .icon("layer-color-mode"),
    c(
        "layer.correction.gradient_map",
        "gradient-map-ellipsis",
        correction_gradient_map,
    )
    .icon("tool-gradient"),
    c(
        "layer.folder_insert",
        "create-folder-and-insert-layer",
        folder_insert,
    )
    .icon("move-to")
    .keys("Ctrl+G"),
    c("layer.new.folder", "new-layer-folder", new_folder).icon("layer-new-folder"),
    c("layer.ungroup", "ungroup-layer-folder", ungroup)
        .icon("folder-open")
        .keys("Ctrl+Shift+G"),
    c(
        "layer.from_selection",
        "new-layer-from-selection",
        from_selection,
    )
    .icon("copy")
    .state(from_selection_state),
    c("layer.duplicate", "duplicate-layer", duplicate).icon("layer-duplicate"),
    c("layer.delete", "delete-layer", delete).icon("delete"),
    c("layer.delete_empty", "empty-layers", delete_empty).icon("delete"),
    c("layer.delete_hidden", "hidden-layers", delete_hidden).icon("eye-off"),
    c(
        "layer.hide_drafts",
        "hide-all-visible-draft-layers",
        hide_drafts,
    )
    .icon("layer-draft"),
    c("layer.ruler.delete", "delete-ruler", delete_ruler)
        .icon("delete")
        .state(delete_ruler_state),
    c("layer.ruler.show", "show-ruler", show_rulers)
        .icon("tool-ruler")
        .state(show_rulers_state),
    // Ruler/Frame's frame commands (FGV-1), on the panels the Object
    // tool picked.
    c(
        "layer.frame.divide_equally",
        "divide-frame-border-equally-ellipsis",
        divide_frame,
    )
    .icon("tool-frame")
    .state(frame_picked_state),
    c("layer.frame.combine", "combine-frames", combine_frames)
        .icon("tool-frame")
        .state(frame_picked_state),
    c("layer.toggle.visible", "show-layer", toggle_visible)
        .icon("eye")
        .state(visible_state),
    c("layer.rename", "change-layer-name-ellipsis", rename).icon("rename"),
    c("layer.toggle.clip", "clip-to-layer-below", toggle_clip)
        .icon("layer-clip")
        .keys("Ctrl+Alt+G")
        .state(clip_state),
    c(
        "layer.toggle.reference",
        "set-as-reference-layer",
        toggle_reference,
    )
    .icon("layer-reference")
    .state(reference_state),
    c("layer.toggle.mask", "set-as-mask-layer", toggle_mask_layer)
        .icon("layer-mask")
        .state(mask_layer_state),
    c("layer.toggle.draft", "set-as-draft-layer", toggle_draft)
        .icon("layer-draft")
        .state(draft_state),
    c("layer.toggle.lock", "lock-layer", toggle_lock)
        .icon("lock")
        .state(lock_state),
    c(
        "layer.toggle.lock_alpha",
        "lock-transparent-pixels",
        toggle_lock_alpha,
    )
    .icon("layer-lock-alpha")
    .state(on_raster),
    c(
        "layer.toggle.layer_color",
        "switch-using-layer-color",
        toggle_layer_color,
    )
    .icon("layer-color")
    .keys("Ctrl+B")
    .state(layer_color_state),
    c("layer.properties", "layer-property", properties).icon("layer-property"),
    c("layer.comps", "layer-comps-ellipsis", comps).icon("layers"),
    c("layer.select_above", "select-layer-above", select_above)
        .icon("chevron-up")
        .keys("Alt+]"),
    c("layer.select_below", "select-layer-below", select_below)
        .icon("chevron-down")
        .keys("Alt+["),
    c("layer.select_all", "select-all-layers", select_all).icon("all"),
    c("layer.select_none", "deselect-layers", select_none).icon("deselect"),
    c(
        "layer.selection.overlap",
        "select-overlapping-area",
        |_, _, _| {},
    )
    .icon("select-shrink")
    .state(|_, _, _| super::when(false)),
    c("layer.order.front", "bring-to-front", order_front).icon("sort-up"),
    c("layer.order.up", "move-up", order_up)
        .icon("arrow-up")
        .keys("Ctrl+]"),
    c("layer.order.down", "move-down", order_down)
        .icon("arrow-down")
        .keys("Ctrl+["),
    c("layer.order.back", "send-to-back", order_back).icon("sort-down"),
    c(
        "layer.transfer_down",
        "transfer-to-lower-layer",
        transfer_down,
    )
    .icon("layer-transfer-down"),
    c("layer.merge_down", "merge-with-layer-below", merge_down)
        .icon("layer-merge-down")
        .keys("Ctrl+E")
        .state(merge_down_state),
    c(
        "layer.merge_selected",
        "merge-selected-layers",
        merge_selected,
    )
    .icon("layer-merge-down")
    .keys("Alt+Shift+E")
    .state(merge_selected_state),
    c(
        "layer.merge_visible_here",
        "merge-visible-layers",
        merge_visible_here,
    )
    .icon("layers")
    .keys("Ctrl+Shift+E"),
    c(
        "layer.merge_visible",
        "merge-visible-to-new-layer",
        merge_visible,
    )
    .icon("layers"),
    c("layer.flatten", "flatten-image", flatten).icon("picture"),
    c("layer.rasterize", "rasterize", rasterize)
        .icon("picture")
        .state(rasterize_state),
    c("layer.convert", "convert-layer-ellipsis", convert)
        .icon("replace")
        .state(on_raster),
    c(
        "layer.lines_tones_vector",
        "convert-to-vector-lines-and-tones",
        |_, _, _| {},
    )
    .icon("extract-line")
    .state(|_, _, _| super::when(false)),
    c(
        "layer.palette_color.choose",
        "change-palette-color",
        choose_palette_color,
    )
    .icon("palette-color-set"),
    c(
        "layer.palette_color.none",
        "no-palette-color",
        no_palette_color,
    )
    .icon("palette-color-set"),
    // Ruler/Frame's links (FGV-1).
    c("layer.ruler.link_layer", "link-ruler-to-layer", link_ruler)
        .icon("tool-ruler")
        .state(link_ruler_state),
];

#[cfg(test)]
#[path = "test_layer.rs"]
mod tests;
