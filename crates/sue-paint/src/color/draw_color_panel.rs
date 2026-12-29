//! The color palettes: the wheel and the sliders. Every control is one of `sue_wm::ui`'s, so each
//! takes the keyboard, shows its focus ring and names itself.

use egui::{Rect, Ui, vec2};
use sue_wm::Theme;
use sue_wm::ui::{self, Density, Space};

use crate::color::{self, Hsv};
use crate::colorsets::SliderMode;
use crate::dialogs::{cmyk_of, rgb_of_cmyk};
use crate::panels::child;
use crate::studio::SuePaint;

#[path = "draw_color_theory.rs"]
mod theory;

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

/// The height of one slider band when there are three.
fn band_height(ui: &Ui) -> f32 {
    Density::of(ui).control_height() * 0.75
}

/// The room all the slider bands share: three bands' worth in every mode,
/// so CMYK's four are each thinner instead of taking more room.
fn bands_room(ui: &Ui) -> f32 {
    band_height(ui) * 3.0
}

/// A slider row of the color palettes: `name`, the track (painted with
/// `colors`, the color each place on it gives; none for a plain one) and
/// no field (the fields share a line under the sliders). `true` when the value changed.
#[allow(clippy::too_many_arguments, reason = "one row, said in full")]
fn slider_row(
    ui: &mut Ui,
    salt: impl egui::AsIdSalt,
    name: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f64>,
    unit: &str,
    colors: &[egui::Color32],
    height: f32,
    theme: &Theme,
) -> bool {
    let mut wide = f64::from(*value);
    let response = ui::slider(("sue-paint-color-slider", salt), &mut wide, range)
        .suffix(unit)
        .gradient(colors)
        .field(false)
        .flush();
    // The band fills its row, so the bands touch.
    let rect = ui.allocate_space(vec2(ui.available_width(), height)).1;
    let response = response.show_at(ui, rect, theme);
    let changed = ui::tooltip(response, &ui::Tip::new(name), theme).changed();
    if changed {
        *value = wide as f32;
    }
    changed
}

impl SuePaint {
    /// Color: a square as wide as the palette and as tall as the room
    /// over the sliders allows, then the hue band and the sliders.
    pub(crate) fn color_panel(&mut self, ui: &mut Ui, rect: Rect, theme: &Theme) {
        // No margins: the square and the bands meet the palette's edges.
        let mut inner = child(ui, rect, "color-merged");
        inner.spacing_mut().item_spacing.y = 0.0;
        // The slider bands, then the line of fields.
        // Color Theory has one band fewer, and the square takes its room.
        let fewer = if self.color_ui.slider_mode == SliderMode::Theory {
            band_height(&inner)
        } else {
            0.0
        };
        let below = bands_room(&inner) - fewer + Density::of(&inner).control_height();
        let height = (inner.available_height() - below).max(80.0);
        egui::ScrollArea::vertical()
            .id_salt("sue-paint-color-merged")
            .show(&mut inner, |ui| {
                if self.color_ui.slider_mode == SliderMode::Theory {
                    self.theory_square(ui, height, theme);
                } else {
                    let hsv = Hsv::from_rgb(color::unit(self.drawing_color()));
                    let hue = if hsv.s > 0.0 { hsv.h } else { self.hue };
                    let size = vec2(ui.available_width(), height);
                    if let Some((s, v)) = sue_wm::color_square(ui, size, [hue, hsv.s, hsv.v]) {
                        self.set_drawing_color(color::bytes(Hsv { h: hue, s, v }.to_rgb()));
                        self.hue = hue;
                    }
                }
                self.color_sliders(ui, theme);
            });
    }

    /// The Color Slider palette: a switch between hue, saturation and
    /// value; red, green and blue; and cyan, magenta, yellow and black;
    /// and Color Theory, their sliders, then one line of equal cells: each slider's number,
    /// the hex code and the chooser.
    pub(super) fn color_sliders(&mut self, ui: &mut Ui, theme: &Theme) {
        ui.spacing_mut().item_spacing.y = 0.0;
        // The bands split their room evenly: HSV and RGB have three, CMYK four.
        let count = if self.color_ui.slider_mode == SliderMode::Cmyk { 4.0 } else { 3.0 };
        let height = bands_room(ui) / count;
        // The hue band, under the square in HSV.
        let now = Hsv::from_rgb(color::unit(self.drawing_color()));
        let mut hue = if now.s > 0.0 { now.h } else { self.hue };
        if self.color_ui.slider_mode == SliderMode::Theory {
            hue = theory::base_hue(ui, hue);
        }
        let band = stops(|t| color::bytes(Hsv { h: t * 359.0, s: 1.0, v: 1.0 }.to_rgb()));
        let name = tr!("color-h");
        if self.color_ui.slider_mode.is_hsv() {
            let row = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), height));
            if slider_row(ui, "hue", &name, &mut hue, 0.0..=359.0, "\u{b0}", &band, height, theme) {
                self.set_drawing_color(color::bytes(Hsv { h: hue, ..now }.to_rgb()));
                self.hue = hue;
                theory::set_base_hue(ui, hue);
            }
            if self.color_ui.slider_mode == SliderMode::Theory {
                self.harmony_marks(ui, row, hue);
            }
        }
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
                        height,
                        theme,
                    );
                }
                if changed {
                    next = Some(values.map(|value| value.round().clamp(0.0, 255.0) as u8));
                }
            }
            SliderMode::Hsv | SliderMode::Theory => {
                let hsv = Hsv::from_rgb(color::unit(rgb));
                let mut values = [
                    if hsv.s > 0.0 { hsv.h } else { self.hue },
                    hsv.s * 100.0,
                    hsv.v * 100.0,
                ];
                let mut changed = false;
                let names = [tr!("color-h"), tr!("color-s"), tr!("color-v")];
                let now = [values[0], values[1] / 100.0, values[2] / 100.0];
                // Color Theory has its curve band in place of the value slider.
                let on_curve = self.color_ui.slider_mode == SliderMode::Theory;
                // Nor does it have a saturation band.
                let sliders = if on_curve { 1 } else { 3 };
                for (index, name) in names.iter().enumerate().take(sliders).skip(1) {
                    // Saturation and value run between the color's own
                    // ends.
                    let colors = stops(|t| {
                        let [h, s, v] = match index {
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
                        0.0..=100.0,
                        "%",
                        &colors,
                        height,
                        theme,
                    );
                }
                if on_curve {
                    let under = theory::curve_colors(ui);
                    let last = (under.len() - 1) as f32;
                    // The handle sits at the color nearest the drawing color.
                    let far = |c: &[u8; 3]| {
                        (0..3).map(|i| u32::from(c[i].abs_diff(rgb[i])).pow(2)).sum::<u32>()
                    };
                    let nearest = (0..under.len()).min_by_key(|&i| far(&under[i])).unwrap_or(0);
                    let mut at = nearest as f32 / last * 100.0;
                    let colors: Vec<egui::Color32> = under
                        .iter()
                        .map(|&[r, g, b]| egui::Color32::from_rgb(r, g, b))
                        .collect();
                    let name = &names[2];
                    if slider_row(ui, "curve", name, &mut at, 0.0..=100.0, "%", &colors, height, theme) {
                        next = Some(under[(at / 100.0 * last).round() as usize]);
                    }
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
                        height,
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
            if self.color_ui.slider_mode.is_hsv() {
                self.hue = hue;
            }
        }
        self.color_fields(ui, theme);
    }

    /// The line under the sliders: a number field for each slider, the hex
    /// code, and the chooser over three cells, one for each of its answers.
    fn color_fields(&mut self, ui: &mut Ui, theme: &Theme) {
        let mode = self.color_ui.slider_mode;
        let rgb = self.drawing_color();
        let hsv = Hsv::from_rgb(color::unit(rgb));
        let hue = if hsv.s > 0.0 { hsv.h } else { self.hue };
        // Name, value, highest value and unit, in the sliders' order.
        let mut fields = vec![(tr!("color-h"), hue, 359.0, "\u{b0}")];
        match mode {
            SliderMode::Hsv | SliderMode::Theory => fields.extend([
                (tr!("color-s"), hsv.s * 100.0, 100.0, "%"),
                (tr!("color-v"), hsv.v * 100.0, 100.0, "%"),
            ]),
            SliderMode::Rgb => fields.extend(
                [tr!("color-r"), tr!("color-g"), tr!("color-b")]
                    .into_iter()
                    .zip(rgb)
                    .map(|(name, value)| (name, f32::from(value), 255.0, "")),
            ),
            SliderMode::Cmyk => fields.extend(
                [tr!("color-c"), tr!("color-m"), tr!("color-y"), tr!("color-k")]
                    .into_iter()
                    .zip(cmyk_of(rgb))
                    .map(|(name, ink)| (name, ink * 100.0, 100.0, "%")),
            ),
        }

        // The hue has a field only where it has a band.
        let skip = usize::from(!mode.is_hsv());
        let shown = fields.len() - skip;

        // The fields, one cell for the hex code, three for the chooser.
        let count = shown + 1 + SliderMode::ALL.len();
        let gap = theme.space(Space::S1);
        let height = Density::of(ui).control_height();
        let line = ui.allocate_space(vec2(ui.available_width(), height)).1;
        let cell = ((line.width() - gap * (count - 1) as f32) / count as f32).max(0.0);
        let span = |first: usize, cells: usize| {
            Rect::from_min_size(
                line.min + vec2(first as f32 * (cell + gap), 0.0),
                vec2(cell * cells as f32 + gap * (cells - 1) as f32, height),
            )
        };

        let mut changed = None;
        for (index, (name, value, high, unit)) in fields.iter_mut().enumerate().skip(skip) {
            let mut wide = f64::from(*value);
            let response = ui::number_field(("sue-paint-color-field", index), &mut wide)
                .range(0.0..=*high)
                .suffix(unit)
                .label(name)
                .show_at(ui, span(index - skip, 1), theme);
            if ui::tooltip(response, &ui::Tip::new(name), theme).changed() {
                *value = wide as f32;
                changed = Some(index);
            }
        }
        if let Some(index) = changed {
            let values: Vec<f32> = fields.iter().map(|field| field.1).collect();
            let hue = values[0];
            let next = if index == 0 {
                Hsv { h: hue, ..hsv }.to_rgb()
            } else {
                Hsv {
                    h: hue,
                    s: values[1] / 100.0,
                    v: values[2] / 100.0,
                }
                .to_rgb()
            };
            let next = match mode {
                SliderMode::Rgb if index > 0 => {
                    [1, 2, 3].map(|at| values[at].round().clamp(0.0, 255.0) as u8)
                }
                SliderMode::Cmyk if index > 0 => {
                    rgb_of_cmyk([1, 2, 3, 4].map(|at| values[at] / 100.0))
                }
                _ => color::bytes(next),
            };
            self.set_drawing_color(next);
            // A typed hue stays while the color is gray.
            if index == 0 || mode.is_hsv() {
                self.hue = hue;
            }
        }

        let response = ui::text_field("sue-paint-color-hex", &mut self.hex)
            .label(&tr!("hex"))
            .show_at(ui, span(shown, 1), theme);
        if response.lost_focus() {
            match color::parse_hex(&self.hex) {
                Some(rgb) => self.set_drawing_color(rgb),
                None => self.hex = color::hex(self.drawing_color()),
            }
        }

        let modes: Vec<String> = SliderMode::ALL.iter().map(|mode| mode.label()).collect();
        let chosen = SliderMode::ALL.iter().position(|each| *each == mode);
        let picked = ui::segmented("sue-paint-color-slider-mode", &modes, chosen)
            .full_width()
            .show_at(ui, span(shown + 1, SliderMode::ALL.len()), theme)
            .picked;
        if let Some(mode) = picked.and_then(|index| SliderMode::ALL.get(index)) {
            self.color_ui.slider_mode = *mode;
        }
    }
}
