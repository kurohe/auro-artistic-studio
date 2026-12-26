//! Brush size and opacity: their presets, ranges and the dropdown of
//! presets. Tool Property and Tool Sliders both take them from here.

use std::ops::RangeInclusive;

use egui::{Rect, Ui, pos2, vec2};
use sue_wm::Theme;
use sue_wm::ui::{Density, Space};

/// Brush Size's sizes, Clip Studio Paint's steps from a hair to a broom.
pub(crate) const SIZES: [f32; 40] = [
    0.7, 1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 10.0, 12.0, 15.0, 17.0, 20.0, 25.0,
    30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 100.0, 120.0, 150.0, 170.0, 200.0, 250.0, 300.0, 400.0,
    500.0, 600.0, 700.0, 800.0, 1000.0, 1200.0, 1500.0, 1700.0, 2000.0,
];

/// The opacities (percent) the opacity dropdown has.
const OPACITIES: [f32; 10] =
    [10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0];

/// The sizes a brush size slider runs between, logarithmically.
pub(crate) const SIZE_SLIDER: RangeInclusive<f32> = 0.5..=1000.0;

/// A size as Brush Size writes it under its dot.
pub(crate) fn size_text(size: f32) -> String {
    if size.fract() == 0.0 {
        format!("{size:.0}")
    } else {
        format!("{size}")
    }
}

/// Tool Property's brush size row: its slider and its dropdown. Tool Sliders
/// shows this same one. `true` when the size changed.
pub(crate) fn size_row(ui: &mut Ui, theme: &Theme, size: &mut f32, enabled: bool) -> bool {
    let mut shown = f64::from(*size);
    let range = f64::from(*SIZE_SLIDER.start())..=f64::from(*SIZE_SLIDER.end());
    let slider = sue_wm::ui::slider(("sue-paint-size-slider", ui.scope_id()), &mut shown, range)
        .logarithmic()
        .decimals(1);
    let (changed, field) = slider_and_field(ui, theme, slider, &tr!("brush-size"), enabled);
    if changed {
        *size = shown as f32;
    }
    let picked = size_dropdown(ui, field, *size, !enabled, theme);
    if let Some(picked) = picked {
        *size = picked;
    }
    changed || picked.is_some()
}

/// Tool Property's opacity row, as [`size_row`] is. `opacity` is 0 to 1,
/// shown in percent.
pub(crate) fn opacity_row(ui: &mut Ui, theme: &Theme, opacity: &mut f32, enabled: bool) -> bool {
    let mut shown = f64::from(*opacity * 100.0);
    let slider = sue_wm::ui::slider(("sue-paint-opacity-slider", ui.scope_id()), &mut shown, 0.0..=100.0)
        .decimals(0);
    let (changed, field) = slider_and_field(ui, theme, slider, &tr!("opacity"), enabled);
    if changed {
        *opacity = shown as f32 / 100.0;
    }
    let picked = opacity_dropdown(ui, field, *opacity, !enabled, theme);
    if let Some(picked) = picked {
        *opacity = picked;
    }
    changed || picked.is_some()
}

/// Lays out `slider` and leaves room for its dropdown: on one line after the
/// name, or each on a line of its own in a narrow palette. Returns whether
/// the slider changed and where the dropdown goes.
fn slider_and_field<'a>(
    ui: &mut Ui,
    theme: &Theme,
    slider: sue_wm::ui::Slider<'a>,
    label: &'a str,
    enabled: bool,
) -> (bool, Rect) {
    let height = Density::of(ui).control_height();
    let gap = theme.space(Space::S2);
    let field_width = height * 3.0;
    let name = super::name_width(theme);
    let slider = slider.field(false).enabled(enabled);
    if ui.available_width() < name + field_width * 2.0 {
        ui.label(label);
        let width = ui.available_width();
        // `show`, not `show_at`: a very thin palette stands it upright.
        let changed = slider.name(label).show(ui, theme).changed();
        let field = ui.allocate_space(vec2(width, height)).1;
        return (changed, field);
    }
    let width = super::field_room(ui, theme);
    let line = ui.allocate_space(vec2(width, height)).1;
    let split = line.right() - field_width;
    let track = Rect::from_min_max(line.min, pos2(split - gap, line.bottom()));
    let field = Rect::from_min_max(pos2(split, line.top()), line.max);
    let slider = slider.label(label).label_width(name);
    let changed = slider.show_at(ui, track, theme).changed();
    (changed, field)
}

/// The size dropdown. The size picked or typed, if any.
fn size_dropdown(
    ui: &mut Ui,
    field: Rect,
    size: f32,
    locked: bool,
    theme: &Theme,
) -> Option<f32> {
    let dropdown = Dropdown {
        box_id: "sue-paint-tool-size-box",
        combo_id: "sue-paint-tool-size-combo",
        label: tr!("brush-size"),
        presets: &SIZES,
        scale: 1.0,
        range: 0.5..=2000.0,
        text: size_text,
    };
    dropdown.show(ui, field, size, locked, theme)
}

/// The opacity dropdown, shown in percent. The opacity (0 to 1) picked or
/// typed, if any.
fn opacity_dropdown(
    ui: &mut Ui,
    field: Rect,
    opacity: f32,
    locked: bool,
    theme: &Theme,
) -> Option<f32> {
    let dropdown = Dropdown {
        box_id: "sue-paint-tool-opacity-box",
        combo_id: "sue-paint-tool-opacity-combo",
        label: tr!("opacity"),
        presets: &OPACITIES,
        scale: 100.0,
        range: 0.01..=1.0,
        text: |percent| size_text(percent.round()),
    };
    dropdown.show(ui, field, opacity, locked, theme)
}

/// A dropdown of presets over a text field.
struct Dropdown {
    box_id: &'static str,
    combo_id: &'static str,
    label: String,
    presets: &'static [f32],
    /// What the value is multiplied by to be shown.
    scale: f32,
    /// What a typed value is held within.
    range: RangeInclusive<f32>,
    text: fn(f32) -> String,
}

/// A dropdown's text and the value it last showed, kept between frames.
#[derive(Clone, Default)]
struct Shown {
    text: String,
    value: f32,
}

impl Dropdown {
    /// A preset picked or a number typed takes at once; otherwise it shows
    /// `value`.
    fn show(
        self,
        ui: &mut Ui,
        field: Rect,
        value: f32,
        locked: bool,
        theme: &Theme,
    ) -> Option<f32> {
        let id = ui.scope_id().with(self.box_id);
        let mut shown: Shown = ui.data_mut(|data| data.get_temp(id)).unwrap_or_default();
        if shown.value != value {
            shown.text = (self.text)(value * self.scale);
            shown.value = value;
        }
        let presets: Vec<String> = self.presets.iter().map(|preset| size_text(*preset)).collect();
        let response = sue_wm::ui::combo((self.combo_id, ui.scope_id()), &mut shown.text, presets.as_slice())
            .label(&self.label)
            .enabled(!locked)
            .show_at(ui, field, theme);
        let mut taken = None;
        if response.changed()
            && !locked
            && let Ok(typed) = shown.text.trim().parse::<f32>()
            && typed > 0.0
        {
            let value = (typed / self.scale).clamp(*self.range.start(), *self.range.end());
            shown.value = value;
            taken = Some(value);
        }
        ui.data_mut(|data| data.insert_temp(id, shown));
        taken
    }
}
