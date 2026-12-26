//! What OK does in the canvas dialogs.

use crate::find_layers::{FindLayer as _, LayerFacts as _};
use super::*;

/// The edit that converts `layer` as `convert` asks, and the id the
/// layer has after it (a new one when its type changes).
pub(super) fn convert_edit(
    arena: &Document,
    _picture: EntityId,
    layer: EntityId,
    convert: &ConvertDialog,
) -> Result<(Edit, EntityId), String> {
    let (mut edit, id) = match (convert.kind, false) {
        (0, true) => doc::rasterize(arena, layer)?,
        _ => (Edit::new(tr!("convert-layer")), layer),
    };
    let entity = arena.find_layer(layer).map_err(|error| error.to_string())?;
    let name = convert.name.trim();
    if !name.is_empty() && (id != layer || name != entity.name()) {
        edit = edit.then(sue_core::txn::Rename::new(id, name));
    }
    let expression = entity
        .property(crate::effects::EXPRESSION)
        .and_then(sue_core::Value::as_i64)
        .unwrap_or(0);
    if id != layer || expression != i64::from(convert.expression) {
        edit = edit.then(sue_core::txn::SetProperty::new(
            id,
            crate::effects::EXPRESSION,
            i64::from(convert.expression),
        ));
    }
    if let Some(blend) = convert.blend {
        edit = edit.then(sue_core::txn::SetProperty::new(
            id,
            sue_model::picture::BLEND,
            blend.name(),
        ));
    }
    Ok((edit, id))
}

/// View, Grid Settings: the gap between the main lines, how many parts a
/// cell is divided into, and where the grid starts.
pub(in super::super) fn grid_ui(ui: &mut Ui, grid: &mut crate::grid::Grid, theme: &Theme) -> Outcome {
    form_grid(ui, "sue-paint-grid", theme, |form| {
        let name = tr!("grid-gap");
        form.row(&name, |ui| {
            let px = tr!("px");
            let mut gap = f64::from(grid.gap);
            let reads = Reads {
                range: crate::grid::GAPS,
                decimals: 0,
                suffix: &px,
            };
            if number(ui, "sue-paint-grid-gap", &mut gap, &reads, &name, theme) {
                grid.gap = gap as f32;
            }
        });
        let name = tr!("grid-divisions");
        form.row(&name, |ui| {
            let mut divisions = f64::from(grid.divisions);
            let reads = Reads {
                range: 1.0..=f64::from(crate::grid::MOST_DIVISIONS),
                decimals: 0,
                suffix: "",
            };
            if number(
                ui,
                "sue-paint-grid-divisions",
                &mut divisions,
                &reads,
                &name,
                theme,
            ) {
                grid.divisions = divisions.round() as u32;
            }
        });
        form.row(&tr!("grid-origin"), |ui| {
            let options = [
                (0, tr!("grid-origin-top-left")),
                (1, tr!("grid-origin-center")),
            ];
            radios(
                ui,
                "sue-paint-grid-origin",
                &mut grid.origin,
                &options,
                theme,
            );
        });
    });
    note(ui, &tr!("grid-hint"), theme);
    Outcome::Open
}

impl SuePaint {
    /// Converts the layer as Convert Layer asks, as one undo step; with
    /// Keep original layer, a copy above it is converted and the layer
    /// stays as it was.
    pub(in super::super) fn convert_ok(&mut self, cx: &mut AppletContext<'_>, convert: &ConvertDialog) {
        let Some(picture) = self.picture() else {
            return;
        };
        let arena = cx.world.current();
        let made = if convert.keep {
            doc::duplicate(arena, convert.layer).map(|(first, copy)| {
                let landed = Arc::new(Mutex::new(copy));
                let found = Arc::clone(&landed);
                let settings = convert.clone();
                let step = Then {
                    label: tr!("convert-layer"),
                    first,
                    then: Some(move |arena: &Document| {
                        let (edit, id) = convert_edit(arena, picture, copy, &settings)?;
                        if let Ok(mut landed) = found.lock() {
                            *landed = id;
                        }
                        Ok(edit)
                    }),
                    second: None,
                };
                (Some(step), None, landed)
            })
        } else {
            convert_edit(arena, picture, convert.layer, convert)
                .map(|(edit, id)| (None, Some(edit), Arc::new(Mutex::new(id))))
        };
        let (kept, plain, landed) = match made {
            Ok(made) => made,
            Err(error) => {
                cx.fail(error);
                return;
            }
        };
        let applied = match (kept, plain) {
            (Some(step), _) => Self::apply(cx, step),
            (None, Some(edit)) if !edit.is_empty() => Self::apply(cx, edit),
            _ => false,
        };
        if applied
            && let Ok(id) = landed.lock()
            && let Some(doc) = self.doc_mut()
        {
            doc.layer = Some(*id);
        }
    }

    /// Grid Settings' OK: the picture's new grid, as one undo step (none
    /// when nothing changed).
    pub(in super::super) fn grid_ok(cx: &mut AppletContext<'_>, picture: EntityId, grid: crate::grid::Grid) {
        if let Some(edit) = grid.apply(cx.world.current(), picture) {
            Self::apply(cx, edit);
        }
    }

    /// Keeps the print settings, and prints when `printing`.
    pub(in super::super) fn print_ok(
        &mut self,
        cx: &mut AppletContext<'_>,
        settings: crate::print::PrintSettings,
        printing: bool,
    ) {
        self.print = settings;
        if printing {
            self.print_now(cx);
        }
    }

    /// Keeps the canvas's name, resolution and paper as one undo step.
    pub(in super::super) fn canvas_properties_ok(cx: &mut AppletContext<'_>, props: &CanvasProperties) {
        let mut edit = crate::doc::Edit::new(tr!("canvas-properties")).then(
            sue_core::txn::SetProperty::new(props.picture, sue_model::picture::DPI, props.dpi),
        );
        let name = props.name.trim();
        if !name.is_empty() {
            edit = edit.then(sue_core::txn::Rename::new(props.picture, name));
        }
        if let Some(paper) = props.paper {
            let [r, g, b] = props.paper_color;
            edit = edit
                .then(sue_core::txn::SetProperty::new(
                    paper,
                    sue_model::picture::COLOR,
                    sue_core::Color::srgb8(r, g, b),
                ))
                .then(sue_core::txn::SetProperty::new(
                    paper,
                    sue_model::picture::VISIBLE,
                    props.paper_shown,
                ));
        }
        Self::apply(cx, edit);
    }


    /// Changes the canvas size.
    pub(in super::super) fn canvas_ok(&mut self, cx: &mut AppletContext<'_>, canvas: &CanvasDialog) {
        // The canvas stays in reach while the dialog is open: another
        // picture come to the front, or this one's size changed since
        // (undone, say), is left as it is.
        let same = canvas.picture.is_some()
            && self.picture() == canvas.picture
            && self
                .picture()
                .and_then(|_| sue_model::picture::size(cx.world.current()))
                == Some(canvas.old);
        if !same {
            return;
        }
        if let Some(_picture) = self.picture() {
            match doc::resize_canvas(cx.world.current(), canvas.size, canvas.shift()) {
                Ok(edit) => {
                    Self::apply(cx, edit);
                    if let Some(doc) = self.doc_mut() {
                        doc.set_selection(None);
                    }
                }
                Err(error) => cx.fail(error),
            }
        }
    }

    /// Changes the image resolution.
    pub(in super::super) fn resolution_ok(
        &mut self,
        cx: &mut AppletContext<'_>,
        resolution: &ResolutionDialog,
    ) {
        if let Some(_picture) = self.picture() {
            match doc::resample(cx.world.current(), resolution.size, resolution.dpi) {
                Ok(edit) => {
                    Self::apply(cx, edit);
                    if let Some(doc) = self.doc_mut() {
                        doc.set_selection(None);
                    }
                }
                Err(error) => cx.fail(error),
            }
        }
    }

    /// Shows the picture as `profile` would print it.
    pub(in super::super) fn proof_ok(&mut self, profile: usize) {
        self.proof_profile = profile;
        self.proof_on = true;
    }
}
