//! Row menus, dragging, deleting and thumbnails.

use crate::find_layers::{FindLayer as _, LayerFacts as _};
use super::*;

impl SuePaint {
    /// The short list a right click on a layer opens, in Clip Studio
    /// Paint's order: making layers, then rulers, settings and
    /// selections, then turning and merging.
    pub(super) fn layer_row_menu(&self) -> Vec<sue_wm::MenuItem> {
        use sue_wm::MenuItem;
        let menus = crate::menus::menus();
        let all: Vec<&MenuItem> = menus.iter().flat_map(|menu| menu.items.iter()).collect();
        // The submenu of the menus that holds `command`.
        fn holding<'m>(items: &[&'m MenuItem], command: &str) -> Option<&'m MenuItem> {
            fn has(items: &[MenuItem], command: &str) -> bool {
                items.iter().any(|item| match item {
                    MenuItem::Action { command: found, .. } => found == command,
                    MenuItem::Sub { items, .. } => has(items, command),
                    MenuItem::Separator => false,
                })
            }
            items.iter().copied().find_map(|item| match item {
                MenuItem::Sub { items: inner, .. } if has(inner, command) => {
                    let children: Vec<&MenuItem> = inner.iter().collect();
                    holding(&children, command).or(Some(item))
                }
                _ => None,
            })
        }
        let action = |command: &str| {
            let label = crate::commands::registry()
                .label(command)
                .unwrap_or_else(|| command.to_owned());
            MenuItem::action(label, command)
        };
        let sub_of = |command: &str| holding(&all, command).cloned();
        let mut items = vec![action("layer.new.raster_top")];
        items.extend(sub_of("layer.new.vector"));
        items.extend(sub_of("layer.correction.levels"));
        items.extend(
            [
                "layer.new.folder",
                "layer.folder_insert",
                "layer.ungroup",
                "layer.duplicate",
                "layer.delete",
            ]
            .map(action),
        );
        items.push(MenuItem::Separator);
        items.extend(sub_of("layer.ruler.show"));
        items.extend(sub_of("layer.toggle.draft"));
        items.extend(["layer.palette_color.choose", "layer.palette_color.none"].map(action));
        items.extend(sub_of("select.add_layer"));
        items.extend(["layer.rasterize", "layer.convert"].map(action));
        items.push(MenuItem::Separator);
        items.extend(
            [
                "layer.transfer_down",
                "layer.merge_down",
                "layer.merge_selected",
                "layer.merge_visible_here",
                "layer.merge_visible",
                "layer.flatten",
            ]
            .map(action),
        );
        items
    }

    /// While a layer is dragged: a see-through copy of its name follows
    /// the pointer, and over a button that takes no drop a no-entry sign
    /// shows (both in Sue's own look).
    pub(super) fn drag_feedback(&self, ui: &Ui, stack: &[doc::LayerInfo], theme: &Theme) {
        let (Some(dragged), Some(at)) = (self.layer_drag, ui.ctx().pointer_hover_pos()) else {
            return;
        };
        let Some(info) = stack.iter().find(|info| info.id == dragged) else {
            return;
        };
        let metrics = Metrics::of(theme);
        let painter = ui.ctx().layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            Id::unique("sue-paint-layer-ghost"),
        ));
        let takes = self
            .layer_palette
            .drop_targets
            .iter()
            .any(|(rect, _)| rect.contains(at));
        let over_button = self
            .layer_palette
            .buttons
            .iter()
            .any(|(rect, _)| rect.contains(at));
        let font = theme.text_font(TextRole::Body);
        let galley = painter.layout_no_wrap(info.name.clone(), font, theme.text);
        let ghost = Rect::from_min_size(
            at + egui::Vec2::splat(metrics.wide),
            galley.size() + egui::Vec2::splat(metrics.wide),
        );
        painter.rect_filled(
            ghost,
            theme.radius(Radius::Sm),
            theme.surface(3).linear_multiply(GHOST),
        );
        painter.galley(
            ghost.min + egui::Vec2::splat(metrics.pad),
            galley,
            theme.text,
        );
        if over_button && !takes {
            let sign = Rect::from_center_size(at, egui::Vec2::splat(metrics.icon));
            sue_wm::icons::paint(&painter, sign, WmIcon::Cancel, theme.danger());
        }
    }

    /// Does what the rows asked for this frame.
    pub(super) fn row_events(
        &mut self,
        events: RowEvents,
        stack: &[doc::LayerInfo],
        cx: &mut AppletContext<'_>,
    ) {
        if let Some(id) = events.pick
            && let Some(doc) = self.doc_mut()
        {
            if doc.layer != Some(id) {
                doc.picked.clear();
            }
            doc.layer = Some(id);
        }
        if let Some(id) = events.current
            && let Some(doc) = self.doc_mut()
        {
            doc.picked.retain(|known| *known != id);
            if let Some(before) = doc.layer.replace(id) {
                doc.picked.push(before);
            }
        }
        if let Some((track, frame)) = events.cel {
            if let Some(doc) = self.doc_mut() {
                doc.track = track;
            }
        }
        if let Some(id) = events.also
            && let Some(doc) = self.doc_mut()
            && doc.layer != Some(id)
        {
            if let Some(at) = doc.picked.iter().position(|known| *known == id) {
                doc.picked.remove(at);
            } else {
                doc.picked.push(id);
            }
        }
        if let Some(id) = events.range {
            self.pick_range(id, stack, cx.world.current());
        }
        if let Some(id) = events.select_from {
            if let Some(doc) = self.doc_mut() {
                doc.layer = Some(id);
                doc.picked.clear();
            }
            self.run("select.from_layer", cx);
        }
        if let Some((id, visible)) = events.toggle {
            // The eye of a picked layer shows or hides every picked one.
            let picked = self.picked_layers(cx.world.current());
            let ids = if picked.contains(&id) {
                picked
            } else {
                vec![id]
            };
            if let Some(edit) = doc::set_layers(cx.world.current(), &ids, picture::VISIBLE, visible) {
                Self::apply(cx, edit);
            }
        }
        if let Some(id) = events.palette {
            // The layer becomes the current one (a picked layer keeps
            // every picked layer picked), then Color Settings opens: its
            // color goes to the current and every picked layer.
            if let Some(doc) = self.doc_mut() {
                if doc.picked.contains(&id) {
                    doc.picked.retain(|known| *known != id);
                    if let Some(before) = doc.layer.replace(id) {
                        doc.picked.push(before);
                    }
                } else {
                    if doc.layer != Some(id) {
                        doc.picked.clear();
                    }
                    doc.layer = Some(id);
                }
            }
            self.open_palette_color_settings(cx.world.current());
        }
        if let Some((id, locked)) = events.lock {
            // The lock of a picked layer locks or unlocks every picked one.
            let picked = self.picked_layers(cx.world.current());
            let ids = if picked.contains(&id) {
                picked
            } else {
                vec![id]
            };
            if let Some(edit) = doc::set_layers(cx.world.current(), &ids, picture::LOCKED, locked) {
                Self::apply(cx, edit);
            }
        }
        if let Some((id, mode)) = events.mode {
            // The mode of a picked layer goes to every picked one.
            let picked = self.picked_layers(cx.world.current());
            let ids = if picked.contains(&id) {
                picked
            } else {
                vec![id]
            };
            if let Some(edit) = mode.edit(cx.world.current(), &ids)
                && Self::apply(cx, edit)
                && mode == LayerMode::Selection
            {
                // What it took goes on a mesh at once, as Mesh
                // Transformation does, to bend; any other tool (Liquify,
                // Move, a brush) works on it as on any layer.
                if let Some(doc) = self.doc_mut() {
                    doc.layer = Some(ids[0]);
                    doc.picked.clear();
                }
                self.start_transform_in(cx, crate::transform_ui::Mode::ScaleRotate, true);
                if self.transform.is_some() {
                    cx.notify(tr!("mesh-transformation-drag-points-bend-layer"));
                }
            }
        }
        // An eye pressed, and the eyes the press is held over: each
        // layer changes at once, in place, and the sweep is recorded as
        // one step when the button is let go.
        let mut swept = events.swept.clone();
        if let Some((id, visible)) = events.sweep_from {
            self.end_eye_sweep(cx);
            self.layer_palette.eye_sweep = Some(EyeSweep {
                visible,
                old: Vec::new(),
            });
            let picked = self.picked_layers(cx.world.current());
            swept = if picked.contains(&id) {
                picked
            } else {
                vec![id]
            };
        }
        if let Some(sweep) = &mut self.layer_palette.eye_sweep {
            for id in swept {
                if sweep.old.iter().any(|(known, _)| *known == id) {
                    continue;
                }
                let Ok(entity) = cx.world.current_mut().find_layer_mut(id) else {
                    continue;
                };
                sweep
                    .old
                    .push((id, entity.property(picture::VISIBLE).cloned()));
                entity
                    .properties
                    .set(picture::VISIBLE, Value::Bool(sweep.visible));
            }
        }
        if !events.pointer_down {
            self.end_eye_sweep(cx);
        }
        if let Some(command) = events.menu {
            self.run(&command, cx);
        }
        if let Some((id, open)) = events.fold {
            Self::apply(cx, doc::set(id, doc::OPEN, open));
        }
        // A press on an eye moved over other eyes sweeps them: the row
        // under the eye is not dragged by it.
        if let Some(id) = events.dragging
            && self.layer_palette.eye_sweep.is_none()
        {
            self.layer_drag = Some(id);
        }
        if let Some(dragged) = events.dropped
            && self.layer_drag.take() == Some(dragged)
        {
            let recorded = cx.history.len();
            let unkeyed = self.unkeyed_cels(cx.world.current());
            let from = self.picture().and_then(|picture| {
                doc::layers(cx.world.current())
                    .iter()
                    .position(|info| info.id == dragged)
            });
            // Let go over a frame of the timeline: the layer is placed
            // there; anywhere else it moves in the stack.
            let placed = events
                .pointer
                .is_some_and(|at| self.place_dropped(dragged, at, cx));
            if !placed {
                self.drop_layer(dragged, events.onto, events.pointer, cx);
            }
            // An Auto Action being recorded keeps where the layer went.
            if let Some(from) = from
                && cx.history.len() != recorded
            {
                self.record_layer_move(cx.world.current(), dragged, from);
            }
            // A layer dragged out of an animation folder gets a track,
            // and one dragged into one a cel on its timeline.
            self.cel_new_layers(cx, unkeyed.as_deref(), recorded);
        }
        if let Some((id, filter, text)) = events.reopen {
            self.dialog = Some(crate::dialogs::Dialog::Correction(id, filter, text, false));
        }
        if let Some((id, name, cancelled)) = events.rename {
            self.renaming = None;
            let name = name.trim().to_owned();
            let old = cx.world.current()
                .find_layer(id)
                .map(|entity| entity.name().to_owned())
                .unwrap_or_default();
            if !cancelled && !name.is_empty() && name != old {
                Self::apply(cx, sue_core::txn::Rename::new(id, name));
            }
        }
    }

    /// The body of the question asked before picked folders are deleted.
    pub(crate) fn delete_folders_ui(
        ui: &mut Ui,
        quiet: &mut bool,
        theme: &Theme,
    ) -> crate::dialogs::Outcome {
        ui.label(
            egui::RichText::new(tr!("delete-layer-folders-question"))
                .font(theme.text_font(TextRole::Body))
                .color(theme.text),
        );
        ui.add_space(theme.space(Space::S3));
        if sue_wm::ui::checkbox("sue-paint-delete-quiet", &tr!("do-not-show-again"), *quiet)
            .show(ui, theme)
            .clicked()
        {
            *quiet = !*quiet;
        }
        ui.add_space(theme.space(Space::S4));
        let mut outcome = crate::dialogs::Outcome::Open;
        ui.horizontal(|ui| {
            if sue_wm::ui::button("sue-paint-delete-folders", &tr!("delete"))
                .danger()
                .show(ui, theme)
                .clicked()
            {
                outcome = crate::dialogs::Outcome::Ok;
            }
            if sue_wm::ui::button("sue-paint-delete-keep", &tr!("cancel"))
                .show(ui, theme)
                .clicked()
            {
                outcome = crate::dialogs::Outcome::Cancel;
            }
        });
        outcome
    }

    /// Delete in that question: the folders go, and with "Do not show
    /// again" ticked Sue stops asking.
    pub(crate) fn delete_folders_ok(&mut self, cx: &mut AppletContext<'_>, quiet: bool) {
        if quiet
            && let Err(error) = cx.edit_rice(sue_rice::SetRiceValue::new(
                crate::studio::ASK_DELETE_FOLDERS,
                sue_rice::RiceValue::Bool(false),
            ))
        {
            cx.fail(error.to_string());
        }
        self.delete_layers(cx, true);
    }

    /// Shift+click: every shown layer from the current one to `to` is
    /// picked.
    pub(super) fn pick_range(&mut self, to: EntityId, stack: &[doc::LayerInfo], arena: &sue_core::Document) {
        let search = self
            .layer_palette
            .search
            .clone()
            .filter(SearchLayer::is_active);
        let unlisted = self.unlisted_layer();
        let shown: Vec<EntityId> = stack
            .iter()
            .filter(|info| !doc::is_hidden_group(arena, info.id))
            .filter(|info| unlisted != Some(info.id))
            .filter(|info| match &search {
                Some(search) => search.matches(arena, info.id),
                None => doc::folders_around(arena, info.id)
                    .iter()
                    .all(|folder| doc::is_open(arena, *folder)),
            })
            .map(|info| info.id)
            .collect();
        let Some(doc) = self.doc_mut() else {
            return;
        };
        let from = doc
            .layer
            .and_then(|layer| shown.iter().position(|id| *id == layer));
        let Some(end) = shown.iter().position(|id| *id == to) else {
            return;
        };
        let Some(start) = from else {
            doc.layer = Some(to);
            return;
        };
        let (low, high) = (start.min(end), start.max(end));
        doc.picked = shown[low..=high]
            .iter()
            .copied()
            .filter(|id| doc.layer != Some(*id))
            .collect();
    }

    /// The palette colors of the layers inside `folder`, each once, in
    /// the order they stand from the top, with their names.
    pub(crate) fn palette_colors_inside(
        arena: &sue_core::Document,
        folder: EntityId,
    ) -> Vec<(String, Color32)> {
        let mut out: Vec<(String, Color32)> = Vec::new();
        for info in doc::layers(arena).into_iter().rev() {
            if !doc::folders_around(arena, info.id).contains(&folder) {
                continue;
            }
            let Some(color) = doc::palette_color(arena, info.id) else {
                continue;
            };
            let [r, g, b] = crate::color::bytes(color.to_space(sue_core::ColorSpace::Srgb).rgb);
            let shown = Color32::from_rgb(r, g, b);
            if out.iter().any(|(_, known)| *known == shown) {
                continue;
            }
            out.push((format!("#{r:02x}{g:02x}{b:02x}"), shown));
        }
        out
    }

    /// A dragged layer let go: onto New Raster Layer it is copied, onto
    /// New Layer Folder it goes into a new folder, onto a folder in it,
    /// onto a layer right above it.
    pub(super) fn drop_layer(
        &mut self,
        dragged: EntityId,
        onto: Option<(EntityId, DropPlace)>,
        at: Option<Pos2>,
        cx: &mut AppletContext<'_>,
    ) {
        let target = at.and_then(|at| {
            self.layer_palette
                .drop_targets
                .iter()
                .find(|(rect, _)| rect.contains(at))
                .map(|(_, command)| *command)
        });
        // A picked layer brings every picked layer with it.
        let picked = self.picked_layers(cx.world.current());
        let several = picked.len() > 1 && picked.contains(&dragged);
        match target {
            Some(command) => {
                if !several && let Some(doc) = self.doc_mut() {
                    doc.layer = Some(dragged);
                    doc.picked.clear();
                }
                self.run(
                    if command == "layer.new" {
                        "layer.duplicate"
                    } else {
                        "layer.folder_insert"
                    },
                    cx,
                );
            }
            None => {
                let (Some(picture), Some(onto)) = (self.picture(), onto) else {
                    return;
                };
                let (onto, place) = onto;
                let moving = if several {
                    Self::outermost(cx.world.current(), &picked)
                } else {
                    vec![dragged]
                };
                if let Some(edit) =
                    Self::drop_several(cx.world.current(), picture, &moving, onto, place)
                {
                    Self::apply(cx, edit);
                }
            }
        }
    }

    /// Ends a sweep over the eyes: what it changed in place becomes one
    /// step to undo.
    pub(super) fn end_eye_sweep(&mut self, cx: &mut AppletContext<'_>) {
        let Some(sweep) = self.layer_palette.eye_sweep.take() else {
            return;
        };
        if sweep.old.is_empty() {
            return;
        }
        let label = doc::label(picture::VISIBLE, &Value::Bool(sweep.visible));
        let mut edit = doc::Edit::new(label);
        for (id, old) in sweep.old {
            edit = edit.then(match old {
                Some(old) => sue_core::txn::SetProperty::new(id, picture::VISIBLE, old),
                None => sue_core::txn::SetProperty::remove(id, picture::VISIBLE),
            });
        }
        cx.record(sue_wm::DocumentEdit {
            document: cx.world.current.unwrap_or_default(),
            edit: edit,
        });
    }

    /// The layers of `ids` (bottom first) that are not inside another of
    /// them: a picked folder goes with what it holds.
    pub(super) fn outermost(arena: &sue_core::Document, ids: &[EntityId]) -> Vec<EntityId> {
        ids.iter()
            .copied()
            .filter(|id| {
                !doc::folders_around(arena, *id)
                    .iter()
                    .any(|folder| ids.contains(folder))
            })
            .collect()
    }

    /// The one step that drops `moving` (bottom first) at `place` of the
    /// row of `onto`: right above or below a layer, or at the top inside
    /// a folder, in their order. Each layer's move is worked out on a
    /// copy of the arena (its pixels are shared, not copied) after the
    /// moves before it.
    pub(super) fn drop_several(
        arena: &sue_core::Document,
        _picture: EntityId,
        moving: &[EntityId],
        onto: EntityId,
        place: DropPlace,
    ) -> Option<doc::Edit> {
        use sue_core::ReversibleTransaction;
        if let [only] = moving {
            return drop_layer_at(arena, *only, onto, place);
        }
        // Above a row the top one goes first, so each next one lands
        // under it; below a layer and into a folder the bottom one goes
        // first, each next one landing over it.
        let mut order: Vec<EntityId> = moving.iter().copied().filter(|id| *id != onto).collect();
        if place == DropPlace::Above {
            order.reverse();
        }
        let mut scratch = arena.clone();
        let mut edit = doc::Edit::new(tr!("move-layer"));
        let mut any = false;
        for layer in order {
            let (Some(mut tried), Some(step)) = (
                drop_layer_at(&scratch, layer, onto, place),
                drop_layer_at(&scratch, layer, onto, place),
            ) else {
                continue;
            };
            tried.apply(&mut scratch).ok()?;
            edit = edit.then(step);
            any = true;
        }
        any.then_some(edit)
    }

    /// The thumbnail of the layer or mask `id` at `revision`, fitted into
    /// `rect` over the checkerboard of see-through pixels.
    pub(super) fn layer_thumbnail(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        id: EntityId,
        revision: u64,
        cx: &mut AppletContext<'_>,
        theme: &Theme,
    ) {
        let key = texture_key(id, 0x7448_554d_4253);
        if self
            .thumbs
            .get(&id)
            .is_none_or(|(known, _, _)| *known != revision)
            && let Some((pixels, size)) = crate::composite::thumbnail(cx.world.current(), id, [96, 72])
        {
            self.thumbs.insert(id, (revision, pixels, size));
        }
        let texture = self.thumbs.get(&id).and_then(|(revision, pixels, size)| {
            cx.textures.texture(key, *revision, *size, 4, pixels, false)
        });
        ui.painter().rect_filled(rect, 0.0, theme.void);
        if let Some(texture) = texture {
            let aspect = self
                .thumbs
                .get(&id)
                .map_or(4.0 / 3.0, |(_, _, [w, h])| *w as f32 / (*h).max(1) as f32);
            let size = if aspect > rect.width() / rect.height() {
                egui::vec2(rect.width(), rect.width() / aspect)
            } else {
                egui::vec2(rect.height() * aspect, rect.height())
            };
            let image = Rect::from_center_size(rect.center(), size);
            ui.painter().image(
                texture,
                image,
                Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            ui.painter()
                .rect_stroke(image, 0.0, theme.hairline(), StrokeKind::Outside);
        }
    }
}

/// The edit that moves `layer` above, below or into the layer `onto`.
fn drop_layer_at(
    document: &sue_core::Document,
    layer: EntityId,
    onto: EntityId,
    place: DropPlace,
) -> Option<doc::Edit> {
    if layer == onto || doc::folders_around(document, onto).contains(&layer) {
        return None;
    }
    if place == DropPlace::Into {
        return doc::set_folder(document, layer, Some(onto));
    }
    let moved = document.layer(layer)?.clone();
    let (from_parent, from) = document.position(layer)?;
    let (parent, mut index) = document.position(onto)?;
    // Taking the layer out first shifts the rows over it down by one.
    if from_parent == parent && from < index {
        index -= 1;
    }
    if place == DropPlace::Above {
        index += 1;
    }
    if from_parent == parent && from == index {
        return None;
    }
    Some(
        doc::Edit::new(tr!("move-layer"))
            .then(sue_core::txn::RemoveLayer::new(layer))
            .then(sue_core::txn::AddLayer::new(parent, index, moved)),
    )
}
