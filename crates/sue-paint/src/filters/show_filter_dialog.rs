//! The filter dialogs: their settings with a live preview, the quick
//! looks' gallery, the gradient map's stops and sets, and keeping a
//! filter's result.
//!
//! Every control is one of Sue's own (`sue_wm::ui`): it shows a focus
//! ring when the keys reach it, and a tooltip with its name.

use sue_wm::ui::DotPaint;
use egui::{Rect, Sense, Ui, pos2, vec2};
use sue_core::{EntityId, RasterTile2D};
use sue_wm::icons::Icon;
use sue_wm::ui::{self, Density, Radius, Space, TextRole, Tip};
use sue_wm::{AppletContext, DocumentEdit, Theme, widgets};

use super::Outcome;
use crate::doc;
use crate::filters::{Filter, LEVELS_SAME, SMART_LEVELS};
use crate::gradient_bar::{
    GradientLibrary, color, gradient_bar, looks_alike, number, paint_gradient, stop_ui,
};
use crate::gradient_map::GradientMap;
use crate::select::Selection;
use crate::studio::SuePaint;

#[path = "draw_filter_parameters.rs"]
mod draw_filter_parameters;
#[path = "run_filter_dialog.rs"]
mod run_filter_dialog;
use draw_filter_parameters::filter_params;
use draw_filter_parameters::curve_ui;
use draw_filter_parameters::pad_picture;
use run_filter_dialog::gradient_ui;
use run_filter_dialog::filter_ui;

/// Small pictures for a dialog's gallery, uploaded once.
#[derive(Clone, Default)]
pub(crate) struct Thumbs(pub Vec<egui::TextureHandle>);

impl std::fmt::Debug for Thumbs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Thumbs({})", self.0.len())
    }
}

/// A filter's dialog: the settings, the layer it previews on and the
/// layer's pixels from before.
#[derive(Clone, Debug)]
pub(crate) struct FilterDialog {
    pub filter: Filter,
    pub layer: EntityId,
    pub before: Vec<u8>,
    pub size: [u32; 2],
    pub selection: Option<Selection>,
    pub offset: [i64; 2],
    pub shown: Option<Filter>,
    pub preview: bool,
    /// The quick looks' small previews of this layer, made once.
    pub thumbs: Thumbs,
    /// It works on a merged layer made for it (Apply to all): Cancel
    /// takes that layer away again.
    pub merged: bool,
    /// The main and sub drawing colors when it opened, for gradient stops
    /// that take them.
    pub colors: [[u8; 3]; 2],
    /// The layer, small, for the pad that places a blur's centre.
    pub pad: Thumbs,
}

impl FilterDialog {
    pub(crate) fn new(
        filter: Filter,
        layer: EntityId,
        raster: &RasterTile2D,
        selection: Option<Selection>,
        offset: [i64; 2],
    ) -> Self {
        Self {
            filter: filter.upgraded(),
            layer,
            before: raster.bytes().map(<[u8]>::to_vec).unwrap_or_default(),
            size: [raster.width(), raster.height()],
            selection,
            offset,
            shown: None,
            preview: true,
            thumbs: Thumbs::default(),
            merged: false,
            colors: [[0, 0, 0], [255, 255, 255]],
            pad: Thumbs::default(),
        }
    }

    /// The same dialog with the drawing colors `main` and `sub`: gradient
    /// stops that take them show them.
    #[must_use]
    pub(crate) fn with_colors(mut self, main: [u8; 3], sub: [u8; 3]) -> Self {
        self.colors = [main, sub];
        if let Filter::Gradient { map } = &mut self.filter {
            *map = map.with_colors(main, sub);
        }
        self
    }

    /// The layer's pixels with `filter` applied to the originals.
    fn result(&self, filter: Filter) -> Vec<u8> {
        let mut pixels = self.before.clone();
        filter.apply(
            &mut pixels,
            self.size[0],
            self.size[1],
            self.selection.as_ref(),
            self.offset,
        );
        pixels
    }

    /// Writes `pixels` into the layer in place (a preview, not history).
    fn show(&self, cx: &mut AppletContext<'_>, pixels: &[u8]) {
        if let Some(bytes) = doc::raster_mut(cx.world.current_mut(), self.layer)
            .and_then(RasterTile2D::bytes_mut)
            .filter(|bytes| bytes.len() == pixels.len())
        {
            bytes.copy_from_slice(pixels);
        }
    }

    /// Shows the setting live on the layer when it changed, unless the
    /// pointer is down on a slow filter; answers the dialog that now
    /// shows it, if it changed.
    pub(super) fn show_preview(
        &self,
        ctx: &egui::Context,
        cx: &mut AppletContext<'_>,
    ) -> Option<Self> {
        let pointer_down = ctx.input(|input| input.pointer.any_down());
        let wanted = if self.preview {
            Some(self.filter)
        } else {
            None
        };
        let cheap = !matches!(
            self.filter,
            Filter::GaussianBlur { .. }
                | Filter::Sharpen { .. }
                | Filter::Mosaic { .. }
                | Filter::LineExtraction { .. }
                | Filter::MotionBlur { .. }
                | Filter::RadialBlur { .. }
                | Filter::ZoomBlur { .. }
                | Filter::LineWidth { .. }
                | Filter::Wave { .. }
                | Filter::Pinch { .. }
                | Filter::Polar { .. }
                | Filter::Ripple { .. }
                | Filter::Twirl { .. }
                | Filter::ZigZag { .. }
                | Filter::Crystallize { .. }
                | Filter::JpegNoise { .. }
                | Filter::Quick { .. }
                | Filter::SmartSmooth { .. }
                | Filter::Fisheye { .. }
                | Filter::Aberration { .. }
                | Filter::Glow { .. }
                | Filter::DropShadow { .. }
                | Filter::Inflate { .. }
                | Filter::Retro { .. }
                | Filter::PerlinNoise { .. }
                | Filter::Unsharp { .. }
                | Filter::Dust { .. }
                | Filter::CurvedSurface { .. }
                | Filter::Artistic { .. }
        );
        if wanted != self.shown && (cheap || !pointer_down) {
            let pixels = match wanted {
                Some(filter_now) => self.result(filter_now),
                None => self.before.clone(),
            };
            self.show(cx, &pixels);
            let mut updated = self.clone();
            updated.shown = wanted;
            return Some(updated);
        }
        None
    }
}

/// How large a filter's dialog is before the screen clamps it, so every
/// control and OK and Cancel fit.
pub(super) fn dialog_size(filter: &Filter) -> egui::Vec2 {
    vec2(width(filter), rows(filter).mul_add(ROW, BASE))
}

/// How large a correction layer's dialog is.
pub(super) fn correction_size(filter: &Filter) -> egui::Vec2 {
    vec2(width(filter), rows(filter).mul_add(ROW, BASE - ROW))
}

/// A dialog's width: the gradient map's two columns need more.
fn width(filter: &Filter) -> f32 {
    match filter.upgraded() {
        Filter::Gradient { .. } => WIDE,
        _ => NARROW,
    }
}

/// The width of most filter dialogs, and of the gradient map's.
const NARROW: f32 = 400.0;
const WIDE: f32 = 680.0;

/// A row of controls in a dialog, with its gap.
const ROW: f32 = 38.0;
/// The dialog's frame, its title and the row of OK and Cancel.
const BASE: f32 = 190.0;

/// How many rows of controls a filter's settings take.
fn rows(filter: &Filter) -> f32 {
    match filter.upgraded() {
        Filter::Gradient { .. } => 12.0,
        Filter::ChannelLevels { .. } => 8.0,
        Filter::ToneCurve { .. } => 8.0,
        Filter::Artistic { .. } => 11.5,
        Filter::RadialBlur { .. } | Filter::ZoomBlur { .. } => 8.0,
        Filter::PerlinNoise { .. } => 6.0,
        Filter::DropShadow { .. } => 6.0,
        Filter::FocusLines { .. } | Filter::SpeedLines { .. } => 5.0,
        Filter::ColorBalance { .. } | Filter::SmartSmooth { .. } | Filter::Glow { .. } => 4.0,
        _ => 3.0,
    }
}

// ----- Keeping the result ----------------------------------------------------------

impl SuePaint {
    /// Keeps `filter`'s result on its layer and, for a tonal correction,
    /// on every layer picked with it (Clip Studio Paint 5.0), as one step.
    pub(crate) fn keep_filter(&mut self, cx: &mut AppletContext<'_>, filter: &FilterDialog) {
        if let Filter::Gradient { map } = &filter.filter {
            self.gradients.keep(map);
        }
        let after = filter.result(filter.filter);
        filter.show(cx, &after);
        let label = filter.filter.label();
        let mut edit = crate::doc::Edit::new(label.clone());
        let mut changed = false;
        if let Some(patch) = doc::diff_patch(&filter.before, &after, filter.size[0], filter.size[1])
        {
            edit = edit.then(sue_core::txn::RasterEdit::new(
                filter.layer,
                label.clone(),
                vec![patch],
            ));
            changed = true;
        }
        if filter.filter.to_text().is_some() && !filter.merged {
            for (layer, patch) in self.correct_picked(cx, filter) {
                edit = edit.then(sue_core::txn::RasterEdit::new(
                    layer,
                    label.clone(),
                    vec![patch],
                ));
                changed = true;
            }
        }
        if changed {
            cx.record(DocumentEdit { document: cx.world.current.unwrap_or_default(), edit: edit });
        }
    }

    /// Runs `dialog`'s filter on the other unlocked raster layers picked
    /// with the current one, in place; answers each changed layer with
    /// its patch, to record.
    fn correct_picked(
        &mut self,
        cx: &mut AppletContext<'_>,
        dialog: &FilterDialog,
    ) -> Vec<(sue_core::EntityId, sue_core::txn::RasterPatch)> {
        let (Some(_picture), Some(picked)) =
            (self.picture(), self.doc().map(|doc| doc.picked.clone()))
        else {
            return Vec::new();
        };
        let infos = doc::layers(cx.world.current());
        let mut out = Vec::new();
        for layer in picked.into_iter().filter(|layer| *layer != dialog.layer) {
            let Some(info) = infos.iter().find(|info| {
                info.id == layer
                    && info.kind == sue_model::picture::LayerKind::Raster
                    && !info.locked
                    && !doc::is_folder(cx.world.current(), info.id)
            }) else {
                continue;
            };
            let Some(raster) = doc::raster_mut(cx.world.current_mut(), layer) else {
                continue;
            };
            let (width, height) = (raster.width(), raster.height());
            let Some(bytes) = raster.bytes_mut() else {
                continue;
            };
            let before = bytes.to_vec();
            dialog.filter.apply(
                bytes,
                width,
                height,
                dialog.selection.as_ref(),
                info.style.offset,
            );
            if let Some(patch) = doc::diff_patch(&before, bytes, width, height) {
                out.push((layer, patch));
            }
        }
        if !out.is_empty()
            && let Some(doc) = self.doc_mut()
        {
            doc.compositor
                .refresh(cx.world.current(), [0, 0, u32::MAX, u32::MAX]);
        }
        out
    }

    /// A filter's dialog, with the gradient sets read on first use.
    pub(super) fn filter_dialog_ui(
        &mut self,
        ui: &mut Ui,
        dialog: &mut FilterDialog,
        cx: &AppletContext<'_>,
        theme: &Theme,
    ) -> Outcome {
        self.gradients.load(crate::colorsets::folder(cx));
        filter_ui(ui, dialog, &mut self.gradients, theme)
    }

    /// A correction layer's dialog, with the gradient sets.
    pub(super) fn correction_dialog_ui(
        &mut self,
        ui: &mut Ui,
        filter: &mut Filter,
        cx: &AppletContext<'_>,
        theme: &Theme,
    ) -> Outcome {
        self.gradients.load(crate::colorsets::folder(cx));
        let colors = [self.main, self.sub];
        let mut outcome = Outcome::Open;
        let mut pad = Thumbs::default();
        filter_params(
            ui,
            filter,
            &mut Params {
                colors,
                library: Some(&mut self.gradients),
                layer: None,
                pad: &mut pad,
            },
            theme,
        );
        note(ui, &tr!("changes-every-layer-under-one"), theme);
        ok_cancel(ui, &mut outcome, theme);
        if outcome == Outcome::Ok
            && let Filter::Gradient { map } = filter
        {
            self.gradients.keep(map);
        }
        outcome
    }
}

// ----- Controls -----------------------------------------------------------------

/// What a filter's settings can reach besides the filter.
struct Params<'a> {
    /// The main and sub drawing colors.
    colors: [[u8; 3]; 2],
    /// The gradient sets.
    library: Option<&'a mut GradientLibrary>,
    /// The layer's pixels and size, for the centre pad.
    layer: Option<(&'a [u8], [u32; 2])>,
    /// The centre pad's picture.
    pad: &'a mut Thumbs,
}

/// The room a slider's name takes, so the longest of them fit and the
/// tracks of a dialog line up.
fn label_room(theme: &Theme) -> f32 {
    theme.space(Space::S9) * 3.0
}

/// [`number`], its values mapped by their logarithm (sizes).
fn size(
    ui: &mut Ui,
    salt: &str,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    theme: &Theme,
) -> bool {
    let mut wide = f64::from(*value);
    let response = ui::slider(
        ("sue-paint-filter", salt),
        &mut wide,
        f64::from(*range.start())..=f64::from(*range.end()),
    )
    .label(label)
    .label_width(label_room(theme))
    .decimals(1)
    .logarithmic()
    .show(ui, theme);
    let changed = response.changed();
    ui::tooltip(response, &Tip::new(label), theme);
    if changed {
        *value = wide as f32;
    }
    changed
}

/// A slider for a whole number.
fn whole(
    ui: &mut Ui,
    salt: &str,
    label: &str,
    value: &mut u32,
    range: std::ops::RangeInclusive<u32>,
    theme: &Theme,
) -> bool {
    let mut wide = f64::from(*value);
    let response = ui::slider(
        ("sue-paint-filter", salt),
        &mut wide,
        f64::from(*range.start())..=f64::from(*range.end()),
    )
    .label(label)
    .label_width(label_room(theme))
    .step(1.0)
    .show(ui, theme);
    let changed = response.changed();
    ui::tooltip(response, &Tip::new(label), theme);
    if changed {
        *value = wide.round() as u32;
    }
    changed
}

/// A strip of `options`, `chosen` the one that holds.
fn choice(ui: &mut Ui, salt: &str, options: &[String], chosen: &mut u8, theme: &Theme) -> bool {
    let answer = ui::segmented(
        ("sue-paint-filter", salt),
        options,
        Some(usize::from(*chosen)),
    )
    .show(ui, theme);
    let name = options
        .get(usize::from(*chosen))
        .cloned()
        .unwrap_or_default();
    ui::tooltip(answer.response, &Tip::new(&name), theme);
    match answer.picked {
        Some(index) if index != usize::from(*chosen) => {
            *chosen = index as u8;
            true
        }
        _ => false,
    }
}

/// A checkbox for `value`.
fn check(ui: &mut Ui, salt: &str, label: &str, value: &mut bool, theme: &Theme) -> bool {
    let response = ui::checkbox(("sue-paint-filter", salt), label, *value).show(ui, theme);
    let clicked = response.clicked();
    ui::tooltip(response, &Tip::new(label), theme);
    if clicked {
        *value = !*value;
    }
    clicked
}

/// A line of muted text under the settings.
fn note(ui: &mut Ui, text: &str, theme: &Theme) {
    ui.label(
        egui::RichText::new(text)
            .font(theme.text_font(TextRole::Caption))
            .color(theme.text_muted()),
    );
}

/// A small heading over a group of settings.
fn heading(ui: &mut Ui, text: &str, theme: &Theme) {
    ui.label(
        egui::RichText::new(text)
            .font(theme.text_font(TextRole::Caption))
            .color(theme.text_muted()),
    );
}

/// OK and Cancel, OK the primary one, at the right.
fn ok_cancel(ui: &mut Ui, outcome: &mut Outcome, theme: &Theme) {
    ui.add_space(theme.space(Space::S4));
    crate::dialogs::button_row(ui, |ui| {
        let cancel = tr!("cancel");
        let response = ui::button("sue-paint-filter-cancel", &cancel).show(ui, theme);
        if response.clicked() {
            *outcome = Outcome::Cancel;
        }
        ui::tooltip(response, &Tip::new(&cancel).shortcut("Esc"), theme);
        let ok = tr!("ok");
        let response = ui::button("sue-paint-filter-ok", &ok)
            .primary()
            .show(ui, theme);
        if response.clicked() {
            *outcome = Outcome::Ok;
        }
        ui::tooltip(response, &Tip::new(&ok).shortcut("Enter"), theme);
    });
}

#[cfg(test)]
#[path = "test_filter.rs"]
mod tests;
