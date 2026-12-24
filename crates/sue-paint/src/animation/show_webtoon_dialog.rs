//! Export Webtoon's settings.

use egui::{RichText, Ui};
use sue_wm::Theme;

use super::{Outcome, ok_cancel};

/// A whole number field over `value`, from `least` to `most`, with
/// `suffix` after it.
fn whole_field(
    ui: &mut Ui,
    salt: &str,
    value: &mut f64,
    (least, most): (f64, f64),
    suffix: &str,
    theme: &Theme,
) {
    sue_wm::ui::number_field(("sue-paint-story", salt), value)
        .range(least..=most)
        .suffix(suffix)
        .show(ui, theme);
    *value = value.round();
}

/// A line of help under a form.
fn note(ui: &mut Ui, text: &str, theme: &Theme) {
    ui.label(
        RichText::new(text)
            .size(theme.small_size)
            .color(theme.text_muted()),
    );
}

/// Export Webtoon: where it is cut and how wide the pieces are.
pub(super) fn webtoon_ui(ui: &mut Ui, height: &mut u32, width: &mut u32, theme: &Theme) -> Outcome {
    let mut outcome = Outcome::Open;
    let px = tr!("px");
    sue_wm::ui::form_grid(ui, "sue-paint-webtoon", theme, |form| {
        form.row(&tr!("split-every"), |ui| {
            let mut split = f64::from(*height);
            whole_field(ui, "split", &mut split, (200.0, 20_000.0), &px, theme);
            *height = split as u32;
        });
        form.row(&tr!("output-width"), |ui| {
            let mut wide = f64::from(*width);
            whole_field(ui, "webtoon-width", &mut wide, (100.0, 4000.0), &px, theme);
            *width = wide as u32;
        });
    });
    note(ui, &tr!("tall-canvas-cut-into-numbered-pictures"), theme);
    ok_cancel(ui, &mut outcome);
    outcome
}
