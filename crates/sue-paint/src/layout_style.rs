//! Layout Styles: which design Sue Paint's workspace follows. A style says
//! which palettes there are and where they sit until people move them;
//! a workspace only moves and shows palettes inside the style in use.
//!
//! The styles are a registry ([`STYLES`], read through
//! [`sue_wm::dock::DockPanel::styles`]), so adding one is adding an entry.
//! The one in use is the setting [`KEY`], a person's preference like the
//! theme, never part of a document. Its id is saved data (the settings
//! file, the command `window.layout_style.<id>` and the layout files), so
//! it never changes; its name is one language key.
//!
//! Sue Paint has one active layout: a vertically scrolling strip of rows.
//! Legacy style identifiers are ignored so old settings cannot restore
//! the retired dock arrangement.

use sue_rice::RiceSchema;
use sue_wm::Choice;
use sue_wm::dock::LayoutStyle;

use crate::dock::Palette;

/// The setting that names the style in use.
pub(crate) const KEY: &str = "sue_paint.layout_style";

/// The active vertically scrolling workspace.
pub(crate) const SUE_PAINT: &str = "sue_paint";

/// The commands that choose a style: `window.layout_style.<id>`.
pub(crate) const COMMAND_PREFIX: &str = "window.layout_style.";

/// Sue Paint's scrolling layout is the sole selectable default.
pub(crate) static STYLES: [LayoutStyle<Palette>; 1] = [
    LayoutStyle {
        id: SUE_PAINT,
        label: "layout-style-sue-paint",
        available: true,
        layout: crate::dock::scrolling_layout,
    },
];

/// The style the settings name; an unknown one, or one that is not built
/// yet, is the default (someone can still type it into the settings
/// file).
#[must_use]
pub(crate) fn current(_rice: &RiceSchema) -> &'static LayoutStyle<Palette> {
    &STYLES[0]
}

/// The style a registry id names, built or not.
#[must_use]
pub(crate) fn by_id(id: &str) -> Option<&'static LayoutStyle<Palette>> {
    STYLES.iter().find(|style| style.id == id)
}

/// The name people read for `style`.
#[must_use]
pub(crate) fn label(style: &LayoutStyle<Palette>) -> String {
    sue_lang::text_or("paint", style.label, style.id)
}

/// Every style as a choice for Settings: the ones not built yet are shown
/// grayed out, so they can be seen but not chosen.
#[must_use]
pub(crate) fn choices() -> Vec<Choice> {
    STYLES
        .iter()
        .map(|style| Choice::new(style.id, label(style)).enabled(style.available))
        .collect()
}

/// The name of the file in Sue Paint's data folder that keeps `file` for
/// the style `id`: the default style keeps the names Sue Paint always
/// used (`layout.txt`), another style puts its id before the extension
/// (`layout.sue_paint.txt`), so switching styles and back loses nothing.
#[must_use]
pub(crate) fn file_for(id: &str, file: &str) -> String {
    match file.rsplit_once('.') {
        Some((stem, extension)) => format!("{stem}.{id}.{extension}"),
        None => format!("{file}.{id}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrolling_layout_is_the_only_available_default() {
        assert_eq!(STYLES.len(), 1);
        assert_eq!(STYLES[0].id, SUE_PAINT);
        assert!(STYLES[0].available);
        assert_eq!(current(&RiceSchema::new()).id, SUE_PAINT);
        assert_eq!(choices().len(), 1);
        assert!(choices()[0].enabled);
    }

    #[test]
    fn old_style_names_cannot_select_the_deprecated_layout() {
        for id in ["classic", "no-such-style", ""] {
            let rice = RiceSchema::parse(&format!(
                "sue_paint {{\n  layout_style: \"{id}\";\n}}\n"
            )).expect("valid settings");
            assert_eq!(current(&rice).id, SUE_PAINT);
        }
    }
}
