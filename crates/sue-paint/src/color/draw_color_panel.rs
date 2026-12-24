//! The color palettes: the wheel and the sliders. Every control is one of `sue_wm::ui`'s, so each
//! takes the keyboard, shows its focus ring and names itself.

use egui::{Id, Rect, Ui, UiBuilder};
use sue_wm::Theme;
use sue_wm::ui::{self, Density, Space};

use crate::color::{self, Hsv};
use crate::colorsets::SliderMode;
use crate::dialogs::{cmyk_of, rgb_of_cmyk};
use crate::panels::child;
use crate::studio::SuePaint;

/// How many control heights the label column of a slider row is wide.
const LABEL_ROWS: f32 = 0.9;

/// How many colors a color slider's track is painted with.
const STOPS: usize = 13;

/// The colors along a color slider's track: what `at(t)` gives from `t`
/// 0 to 1.
fn stops(at: impl Fn(f32) -> [u8; 3]) -> Vec<egui::Color32> {
    (0..STOPS)
        .map(|index| {
            let [r, g, b] = at(index as f32 / (STOPS - 1) as f32);
            egui::Color32::from_rgb(r, g, b)
        })
        .collect()
}

/// A slider row of the color palettes: `name`, the track (painted with
/// `colors`, the color each place on it gives; none for a plain one) and
/// its field. `true` when the value changed.
#[allow(clippy::too_many_arguments, reason = "one row, said in full")]
fn slider_row(
    ui: &mut Ui,
    salt: impl egui::AsIdSalt,
    name: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f64>,
    unit: &str,
    colors: &[egui::Color32],
    theme: &Theme,
) -> bool {
    let mut wide = f64::from(*value);
    let label = Density::of(ui).control_height() * LABEL_ROWS;
    let response = ui::slider(("sue-paint-color-slider", salt), &mut wide, range)
        .label(name)
        .label_width(label)
        .suffix(unit)
        .gradient(colors)
        .show(ui, theme);
    let changed = ui::tooltip(response, &ui::Tip::new(name), theme).changed();
    if changed {
        *value = wide as f32;
    }
    changed
}

impl SuePaint {
    pub(crate) fn color_panel(&mut self, ui: &mut Ui, rect: Rect, theme: &Theme) {
        use crate::dock::Palette;
        let tabs = [
            (tr!("color-wheel"), Palette::Color.symbol(), true, None),
            (
                tr!("color-slider"),
                Palette::ColorSlider.symbol(),
                true,
                Some(Palette::ColorSlider),
            ),
        ];
        let (body, tab) = self.torn_header(ui, rect, &tabs, self.color_tab, theme);
        self.color_tab = tab;
        match self.color_tab {
            0 => self.color_wheel(ui, body, theme),
            _ => {
                let mut inner = child(ui, body.shrink(theme.space(Space::S4)), "color-sliders");
                self.color_sliders(&mut inner, theme);
            }
        }
    }

    /// The Color Wheel palette: just the wheel, as large as the palette
    /// allows. The main and sub colors live in the tool strip and the
    /// numbers in the Color Slider palette, so neither is repeated here.
    fn color_wheel(&mut self, ui: &mut Ui, body: Rect, _theme: &Theme) {
        // The square with its hue bar fills the whole palette, no padding.
        let size = body.size();
        let area = Rect::from_center_size(body.center(), size);
        // Sue's own color wheel, the one every color control shares.
        let [r, g, b] = self.drawing_color();
        let mut rgba = [r, g, b, u8::MAX];
        let mut wheel = ui.new_child(UiBuilder::new().max_rect(area));
        let pick =
            sue_wm::color_wheel_sized(&mut wheel, Id::unique("sue-paint-wheel"), &mut rgba, size);
        if pick.changed {
            let [h, s, _] = sue_wm::hsv_of([rgba[0], rgba[1], rgba[2]]);
            if s > 0.0 {
                self.hue = h;
            }
            self.set_drawing_color([rgba[0], rgba[1], rgba[2]]);
        }
    }

    /// The Color Slider palette: a switch between hue, saturation and
    /// value; red, green and blue; and cyan, magenta, yellow and black,
    /// their sliders, and the hex code.
    pub(super) fn color_sliders(&mut self, ui: &mut Ui, theme: &Theme) {
        let modes: Vec<String> = SliderMode::ALL.iter().map(|mode| mode.label()).collect();
        let chosen = SliderMode::ALL
            .iter()
            .position(|mode| *mode == self.color_ui.slider_mode);
        let picked = ui::segmented("sue-paint-color-slider-mode", &modes, chosen)
            .full_width()
            .show(ui, theme)
            .picked;
        if let Some(mode) = picked.and_then(|index| SliderMode::ALL.get(index)) {
            self.color_ui.slider_mode = *mode;
        }
        ui.add_space(theme.space(Space::S2));
        let rgb = self.drawing_color();
        let mut next = None;
        match self.color_ui.slider_mode {
            SliderMode::Rgb => {
                let mut values = rgb.map(f32::from);
                let mut changed = false;
                let names = [tr!("color-r"), tr!("color-g"), tr!("color-b")];
                for (index, name) in names.iter().enumerate() {
                    let colors = stops(|t| {
                        let mut at = rgb;
                        at[index] = (t * 255.0).round() as u8;
                        at
                    });
                    changed |= slider_row(
                        ui,
                        ("rgb", index),
                        name,
                        &mut values[index],
                        0.0..=255.0,
                        "",
                        &colors,
                        theme,
                    );
                }
                if changed {
                    next = Some(values.map(|value| value.round().clamp(0.0, 255.0) as u8));
                }
            }
            SliderMode::Hsv => {
                let hsv = Hsv::from_rgb(color::unit(rgb));
                let mut values = [
                    if hsv.s > 0.0 { hsv.h } else { self.hue },
                    hsv.s * 100.0,
                    hsv.v * 100.0,
                ];
                let mut changed = false;
                let names = [tr!("color-h"), tr!("color-s"), tr!("color-v")];
                let now = [values[0], values[1] / 100.0, values[2] / 100.0];
                for (index, name) in names.iter().enumerate() {
                    let (range, unit) = if index == 0 {
                        (0.0..=359.0, "\u{b0}")
                    } else {
                        (0.0..=100.0, "%")
                    };
                    // Hue shows every hue at full strength, so it reads
                    // even on a gray; saturation and value run between
                    // the color's own ends.
                    let colors = stops(|t| {
                        let [h, s, v] = match index {
                            0 => [t * 359.0, 1.0, 1.0],
                            1 => [now[0], t, now[2]],
                            _ => [now[0], now[1], t],
                        };
                        color::bytes(Hsv { h, s, v }.to_rgb())
                    });
                    changed |= slider_row(
                        ui,
                        ("hsv", index),
                        name,
                        &mut values[index],
                        range,
                        unit,
                        &colors,
                        theme,
                    );
                }
                if changed {
                    self.hue = values[0];
                    next = Some(color::bytes(
                        Hsv {
                            h: values[0],
                            s: values[1] / 100.0,
                            v: values[2] / 100.0,
                        }
                        .to_rgb(),
                    ));
                }
            }
            SliderMode::Cmyk => {
                let mut values = cmyk_of(rgb).map(|ink| ink * 100.0);
                let mut changed = false;
                let names = [
                    tr!("color-c"),
                    tr!("color-m"),
                    tr!("color-y"),
                    tr!("color-k"),
                ];
                let inks = values.map(|ink| ink / 100.0);
                for (index, name) in names.iter().enumerate() {
                    let colors = stops(|t| {
                        let mut at = inks;
                        at[index] = t;
                        rgb_of_cmyk(at)
                    });
                    changed |= slider_row(
                        ui,
                        ("cmyk", index),
                        name,
                        &mut values[index],
                        0.0..=100.0,
                        "%",
                        &colors,
                        theme,
                    );
                }
                if changed {
                    next = Some(rgb_of_cmyk(values.map(|ink| ink / 100.0)));
                }
            }
        }
        if let Some(rgb) = next {
            let hue = self.hue;
            self.set_drawing_color(rgb);
            // A hue set on its slider stays while the color is gray.
            if self.color_ui.slider_mode == SliderMode::Hsv {
                self.hue = hue;
            }
        }
        ui.add_space(theme.space(Space::S2));
        let label = Density::of(ui).control_height() * LABEL_ROWS;
        ui::form_row(ui, &tr!("hex"), label, theme, |ui| {
            let response = ui::text_field("sue-paint-color-hex", &mut self.hex)
                .label(&tr!("hex"))
                .show(ui, theme);
            let response = ui::tooltip(response, &ui::Tip::new(&tr!("hex")), theme);
            if response.lost_focus() {
                match color::parse_hex(&self.hex) {
                    Some(rgb) => self.set_drawing_color(rgb),
                    None => self.hex = color::hex(self.drawing_color()),
                }
            }
        });
    }
}
