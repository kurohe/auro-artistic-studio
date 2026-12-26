//! The filter window: preview, OK and Cancel.

use crate::find_layers::{FindLayer as _, LayerFacts as _};
use super::*;

// ----- Gradient Map ------------------------------------------------------------

/// Gradient Map: the set and its gradients, the bar of stops, the stop
/// being edited and the mixing curve.
pub(super) fn gradient_ui(ui: &mut Ui, map: &mut GradientMap, params: &mut Params<'_>, theme: &Theme) {
    let colors = params.colors;
    let mut stop = params.library.as_deref().map_or(0, |library| library.stop);
    // The sets and their gradients at the left, the gradient being
    // edited at the right.
    ui.columns(2, |columns| {
        if let Some(library) = params.library.as_deref_mut() {
            gradient_sets_ui(&mut columns[0], map, library, colors, theme);
            stop = library.stop;
        }
        let ui = &mut columns[1];
        stop = stop.min(map.stops().len().saturating_sub(1));
        gradient_bar(ui, map, &mut stop, theme);
        stop_ui(ui, map, &mut stop, [colors[0], colors[1], colors[0]], theme);
        heading(ui, &tr!("mixing-rate"), theme);
        let side = Density::of(ui).control_height() * 4.0;
        curve_ui(ui, "gradient-mix", &mut map.mix, side, theme);
    });
    if let Some(library) = params.library.as_deref_mut() {
        library.stop = stop;
    }
}

/// The set list and its gradients, with Add, Duplicate and Delete.
pub(super) fn gradient_sets_ui(
    ui: &mut Ui,
    map: &mut GradientMap,
    library: &mut GradientLibrary,
    colors: [[u8; 3]; 2],
    theme: &Theme,
) {
    let names: Vec<String> = library
        .sets
        .iter()
        .map(|(_, set)| set.name.clone())
        .collect();
    let mut set = library.set.min(names.len().saturating_sub(1));
    ui.horizontal(|ui| {
        let label = tr!("gradient-set");
        ui.label(
            egui::RichText::new(&label)
                .font(theme.text_font(TextRole::Body))
                .color(theme.text),
        );
        let response = ui::dropdown("sue-paint-gradient-set", &mut set, &names)
            .label(&label)
            .show(ui, theme);
        ui::tooltip(response, &Tip::new(&label), theme);
    });
    if set != library.set {
        library.set = set;
        library.picked = None;
    }
    // The gradients of the set, each as a strip of its own colors.
    let strip = vec2(ui.available_width(), Density::of(ui).control_height());
    let mut picked = None;
    let list = Density::of(ui).control_height() * 6.0;
    egui::ScrollArea::vertical()
        .id_salt("sue-paint-gradient-list")
        .max_height(list)
        .show(ui, |ui| {
            if let Some((_, current)) = library.current() {
                for (index, gradient) in current.gradients.iter().enumerate() {
                    let (rect, response) = ui.allocate_exact_size(strip, Sense::click());
                    let shown = gradient.map.with_colors(colors[0], colors[1]);
                    let swatch = rect
                        .split_left_right_at_fraction(0.45)
                        .0
                        .shrink(theme.space(Space::S1));
                    paint_gradient(ui.painter(), swatch, &shown, theme);
                    // Before one is picked, the gradient the dialog opened with
                    // shows as the one being edited when it is in the set.
                    let on = library
                        .picked
                        .map_or_else(|| looks_alike(&shown, map), |at| at == index);
                    if on {
                        ui.painter().rect_stroke(
                            rect,
                            theme.radius(Radius::Xs),
                            theme.selected_stroke(),
                            egui::StrokeKind::Inside,
                        );
                    } else if response.hovered() {
                        ui.painter().rect_filled(
                            rect,
                            theme.radius(Radius::Xs),
                            theme.fill_hover(),
                        );
                    }
                    ui.painter().text(
                        pos2(swatch.right() + theme.space(Space::S4), rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        &gradient.name,
                        theme.text_font(TextRole::Body),
                        theme.text,
                    );
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(egui::Role::Button, true, on, &gradient.name)
                    });
                    ui::focus_ring(ui, &response, theme.radius(Radius::Xs), theme);
                    if response.clicked() {
                        picked = Some((index, shown));
                    }
                    ui::tooltip(response, &Tip::new(&gradient.name), theme);
                }
            }
        });
    if let Some((index, shown)) = picked {
        library.picked = Some(index);
        library.stop = 0;
        *map = shown;
    }
    ui.horizontal(|ui| {
        let own = library.current().is_some_and(|(file, _)| file.is_some());
        let add = tr!("gradient-add");
        if ui::icon_button("sue-paint-gradient-add", Icon::Plus, &add)
            .show(ui, theme)
            .clicked()
        {
            library.add(tr!("gradient-new-name"), *map);
        }
        let duplicate = tr!("gradient-duplicate");
        let can_copy = library.picked.is_some();
        if ui::icon_button("sue-paint-gradient-duplicate", Icon::Duplicate, &duplicate)
            .enabled(can_copy)
            .show(ui, theme)
            .clicked()
            && let Some((_, current)) = library.current()
            && let Some(gradient) = library.picked.and_then(|at| current.gradients.get(at))
        {
            let name = tr!("gradient-copy-name", name = gradient.name.clone());
            let copy = gradient.map;
            library.add(name, copy);
        }
        let delete = tr!("gradient-delete");
        if ui::icon_button("sue-paint-gradient-delete", Icon::Delete, &delete)
            .enabled(own && library.picked.is_some())
            .show(ui, theme)
            .clicked()
        {
            library.delete();
        }
    });
    if let Some(text) = &library.note {
        note(ui, text, theme);
    }
}

// ----- The dialogs ------------------------------------------------------------------

/// A filter dialog's body: its settings, the preview switch, OK and Cancel.
pub(super) fn filter_ui(
    ui: &mut Ui,
    dialog: &mut FilterDialog,
    library: &mut GradientLibrary,
    theme: &Theme,
) -> Outcome {
    let mut outcome = Outcome::Open;
    if let Filter::Quick { .. } = dialog.filter {
        quick_gallery(ui, dialog, theme);
    }
    let mut filter = dialog.filter;
    filter_params(
        ui,
        &mut filter,
        &mut Params {
            colors: dialog.colors,
            library: Some(library),
            layer: Some((&dialog.before, dialog.size)),
            pad: &mut dialog.pad,
        },
        theme,
    );
    dialog.filter = filter;
    check(ui, "preview", &tr!("preview"), &mut dialog.preview, theme);
    note(
        ui,
        &if dialog.selection.is_some() {
            tr!("changes-selected-area-layer")
        } else {
            tr!("changes-the-whole-layer")
        },
        theme,
    );
    ok_cancel(ui, &mut outcome, theme);
    outcome
}

/// The Quick Filters' or Quick Effects' gallery: every look as a small
/// picture of this layer with its name; a click picks it.
pub(super) fn quick_gallery(ui: &mut Ui, dialog: &mut FilterDialog, theme: &Theme) {
    let Filter::Quick {
        effect,
        look,
        strength,
    } = dialog.filter
    else {
        return;
    };
    let count = usize::from(crate::quick::LOOKS);
    let picture = Density::of(ui).control_height() * 2.4;
    if dialog.thumbs.0.len() != count {
        // The layer, small, once; each look on it.
        let [width, height] = dialog.size;
        let scale = (picture / width.max(height).max(1) as f32).min(1.0);
        let (tw, th) = (
            ((width as f32 * scale) as u32).max(1),
            ((height as f32 * scale) as u32).max(1),
        );
        let mut small = vec![0_u8; (tw * th * 4) as usize];
        for y in 0..th {
            for x in 0..tw {
                let (sx, sy) = (
                    ((x as f32 + 0.5) / scale) as u32,
                    ((y as f32 + 0.5) / scale) as u32,
                );
                let from = ((sy.min(height - 1) * width + sx.min(width - 1)) * 4) as usize;
                let to = ((y * tw + x) * 4) as usize;
                if let Some(pixel) = dialog.before.get(from..from + 4) {
                    small[to..to + 4].copy_from_slice(pixel);
                }
            }
        }
        dialog.thumbs.0 = (0..count)
            .map(|index| {
                let mut pixels = small.clone();
                crate::quick::apply(&mut pixels, tw, th, effect, index as u8, 1.0);
                // Over white, as the layer shows on paper.
                for pixel in pixels.as_chunks_mut::<4>().0 {
                    let a = f32::from(pixel[3]) / 255.0;
                    for value in &mut pixel[..3] {
                        *value = (f32::from(*value) * a + 255.0 * (1.0 - a)).round() as u8;
                    }
                    pixel[3] = 255;
                }
                ui.ctx().load_texture(
                    format!("sue-paint-quick-{effect}-{index}"),
                    egui::ColorImage::from_rgba_unmultiplied([tw as usize, th as usize], &pixels),
                    egui::TextureOptions::LINEAR,
                )
            })
            .collect();
    }
    let gap = theme.space(Space::S3);
    let caption = theme.text_size(TextRole::Caption);
    let room = theme.space(Space::S5);
    let tile = vec2(picture + room, picture + caption + caption + gap);
    let columns = ((ui.available_width() / (tile.x + gap)) as usize).max(1);
    egui::Grid::new(("sue-paint-quick", effect))
        .spacing(egui::Vec2::splat(gap))
        .show(ui, |ui| {
            for (index, texture) in dialog.thumbs.0.iter().enumerate() {
                let (rect, response) = ui.allocate_exact_size(tile, Sense::click());
                let chosen = usize::from(look) == index;
                let corner = theme.radius(Radius::Sm);
                if chosen {
                    ui.painter()
                        .rect_filled(rect, corner, theme.fill_selected());
                } else if response.hovered() {
                    ui.painter().rect_filled(rect, corner, theme.fill_hover());
                }
                let shown = Rect::from_center_size(
                    pos2(rect.center().x, rect.top() + gap + picture / 2.0),
                    texture.size_vec2(),
                );
                pad_picture(ui.painter(), texture, shown);
                let name = crate::quick::name(effect, index as u8);
                ui.painter().text(
                    pos2(rect.center().x, rect.bottom() - caption),
                    egui::Align2::CENTER_CENTER,
                    &name,
                    theme.text_font(TextRole::Caption),
                    theme.text,
                );
                response.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::Button, true, chosen, &name)
                });
                ui::focus_ring(ui, &response, corner, theme);
                if response.clicked() {
                    dialog.filter = Filter::Quick {
                        effect,
                        look: index as u8,
                        strength,
                    };
                }
                ui::tooltip(response, &Tip::new(&name), theme);
                if (index + 1) % columns == 0 {
                    ui.end_row();
                }
            }
        });
}

impl SuePaint {
    /// Cancel on a filter: the layer as it was, and a layer merged for it
    /// taken away.
    pub(in super::super) fn filter_cancel(&mut self, cx: &mut AppletContext<'_>, filter: &FilterDialog) {
        if filter.shown.is_some() {
            filter.show(cx, &filter.before);
        }
        if filter.merged {
            // Take back the merged layer made for it.
            self.run("edit.undo", cx);
        }
    }

    /// Shows a correction layer's setting live while its dialog is open.
    pub(in super::super) fn show_correction(cx: &mut AppletContext<'_>, layer: EntityId, filter: &Filter) {
        if let Some(text) = filter.to_text()
            && let Ok(entity) = cx.world.current().find_layer(layer)
            && entity
                .property(doc::CORRECTION_FILTER)
                .and_then(sue_core::Value::as_str)
                != Some(text.as_str())
            && let Ok(entity) = cx.world.current_mut().find_layer_mut(layer)
        {
            // The setting shows live while the dialog is open.
            entity.properties.set(doc::CORRECTION_FILTER, text);
        }
    }

    /// OK on a correction layer's settings. When the dialog made the
    /// layer (`made`), its setting joins that step: one undo takes the
    /// new layer away, as Cancel would have.
    pub(in super::super) fn correction_ok(
        cx: &mut AppletContext<'_>,
        layer: EntityId,
        filter: &Filter,
        before: &str,
        made: bool,
    ) {
        let text = filter.to_text().unwrap_or_default();
        // Back as it was, then the change as one undo step.
        Self::set_correction(cx, layer, before);
        if text == before {
            return;
        }
        cx.typing.flush(cx.history);
        let making = cx.history.cursor();
        let mark = cx.history.parent(making).filter(|_| made);
        let label = cx.history.label(making).map(str::to_owned);
        if !Self::apply(cx, doc::set(layer, doc::CORRECTION_FILTER, text)) {
            return;
        }
        if let (Some(mark), Some(label)) = (mark, label) {
            let steps = cx.history.take_since(mark);
            if !steps.is_empty() {
                let mut batch = sue_core::txn::Batch::new(label);
                for step in steps {
                    batch.push(step);
                }
                cx.history.record(batch);
            }
        }
    }

    /// Cancel on a correction layer's settings: the setting as it was,
    /// and the layer taken away again when the dialog made it.
    pub(in super::super) fn correction_cancel(
        cx: &mut AppletContext<'_>,
        layer: EntityId,
        before: &str,
        made: bool,
    ) {
        Self::set_correction(cx, layer, before);
        if made {
            let _ = cx.undo(false);
        }
    }

    /// The setting shows live while the dialog is open: writes `text`
    /// on the layer in place (a preview, not history).
    pub(super) fn set_correction(cx: &mut AppletContext<'_>, layer: EntityId, text: &str) {
        if let Ok(entity) = cx.world.current_mut().find_layer_mut(layer) {
            entity
                .properties
                .set(doc::CORRECTION_FILTER, text.to_owned());
        }
    }
}
