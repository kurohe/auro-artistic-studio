//! Tool Property's Refer multiple and exclude rows.

use egui::Ui;
use sue_wm::Theme;
use sue_wm::icons::Icon;
use sue_wm::ui::{self, Space};

use super::{Category, Rows};
use crate::fill::{Exclude, Refer, Target};
use crate::tools::SubTool;

/// The choices of Refer multiple: every way of looking at more than the
/// editing layer, in Tool Property's order.
const MULTIPLE: [Refer; 4] = [Refer::All, Refer::Selected, Refer::Folder, Refer::Reference];

/// What Close and fill's Target color offers: which of the closed areas
/// fill, judged on the editing layer.
pub(crate) const CLOSE_TARGETS: [Target; 7] = [
    Target::All,
    Target::Transparent,
    Target::NotTransparent,
    Target::Black,
    Target::NotBlack,
    Target::WhiteOrClear,
    Target::NotWhiteOrClear,
];

/// Refer multiple: whether more than the editing layer is looked at,
/// which layers, and the five kinds of layer it can leave out, as a row
/// of toggles (lit: left out).
pub(super) fn refer_rows(ui: &mut Ui, rows: &mut Rows<'_>, sub: &mut SubTool) {
    rows.check(
        ui,
        "refer-multiple",
        Category::Reference,
        &tr!("refer-multiple"),
        Some(&tr!("refer-multiple-hint")),
        &mut sub.refer_multiple,
    );
    if !sub.refer_multiple {
        return;
    }
    let names: Vec<String> = MULTIPLE.iter().map(|refer| refer.label()).collect();
    let mut chosen = MULTIPLE
        .iter()
        .position(|refer| *refer == sub.refer)
        .unwrap_or(0);
    if rows.choice(
        ui,
        "refer-layers",
        Category::Reference,
        &tr!("refer"),
        &mut chosen,
        &names,
    ) {
        sub.set_referred(MULTIPLE[chosen]);
    }
    let mut exclude = sub.exclude;
    rows.row(ui, "exclude", Category::Reference, |ui, theme, enabled| {
        exclude_row(ui, &mut exclude, true, enabled, theme);
    });
    sub.exclude = exclude;
}

/// The Exclude row: draft, text, editing (when `editing` offers it),
/// paper and locked layers, each a toggle with its name in its tooltip.
pub(super) fn exclude_row(
    ui: &mut Ui,
    exclude: &mut Exclude,
    editing: bool,
    enabled: bool,
    theme: &Theme,
) {
    let offers_editing = editing;
    let Exclude {
        drafts,
        text,
        paper,
        locked,
        editing,
    } = exclude;
    let toggles: [(&str, Icon, String, &mut bool); 5] = [
        (
            "drafts",
            Icon::LayerDraft,
            tr!("exclude-draft-layers"),
            drafts,
        ),
        ("text", Icon::ToolText, tr!("exclude-text-layers"), text),
        ("editing", Icon::Edit, tr!("exclude-editing-layer"), editing),
        (
            "paper",
            Icon::LayerPaper,
            tr!("exclude-paper-layers"),
            paper,
        ),
        ("locked", Icon::Lock, tr!("exclude-locked-layers"), locked),
    ];
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = theme.space(Space::S1);
        super::name_cell(ui, &tr!("exclude"), super::name_width(theme), theme);
        for (salt, icon, name, on) in toggles {
            if salt == "editing" && !offers_editing {
                continue;
            }
            let response = ui::icon_button(("sue-paint-exclude", salt), icon, &name)
                .selected(*on)
                .enabled(enabled)
                .show(ui, theme);
            if response.clicked() {
                *on = !*on;
            }
        }
    });
}

