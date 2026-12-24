//! The Layer palette and the thumbnail of a layer.
//!
//! Its parts, top to bottom: the blend mode and opacity of the current
//! layer; rows of buttons, each a command of the Layer menu (its icon,
//! its name and key in the tooltip, grayed with the reason when it cannot
//! run); the search bar while searching; and the list of layers, in one
//! pane or two. Each row holds, from the left: the eye, over a strip that
//! shows the palette color and opens the color popup when clicked,
//! the pen on the layer being edited or a box that picks it with others,
//! the thumbnail, the mode and opacity over the
//! name, the mode icon beside the name (normal, draft or reference; a click
//! on it opens the choice), the effect badges and, at the right end, the
//! lock button.

use egui::{Align2, Color32, CornerRadius, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2};
use sue_draw::BlendChoice;
use sue_core::txn::SetProperty;
use sue_core::{EntityId, Value};
use sue_model::BlendMode;
use sue_model::picture::{self, LayerKind};
use sue_wm::icons::Icon as WmIcon;
use sue_wm::ui::tokens::{Density, Radius, Space, TextRole};
use sue_wm::ui::tooltip::{Tip, tooltip};
use sue_wm::{AppletContext, Facts, Theme};

use super::search_layer::SearchLayer;
use crate::anim::DropPlace;
use crate::doc;
use crate::icons::Icon;
use crate::panels::child;
use crate::studio::{SuePaint, texture_key};

#[path = "draw_layer_rows.rs"]
mod draw_layer_rows;
#[path = "handle_layer_rows.rs"]
mod handle_layer_rows;

/// How strongly a palette color tints its cells of a row (1 is the color
/// as it is; less lets the row's own color show through and darkens it).
const TINT: f32 = 0.75;

/// How see-through the copy of a dragged row is.
const GHOST: f32 = 0.7;

/// The size of the question asked before folders are deleted (until the
/// dialog host sizes dialogs by their content).
pub(crate) const DELETE_FOLDERS_SIZE: egui::Vec2 = egui::Vec2::new(400.0, 220.0);

/// What the Layer palette keeps between frames.
#[derive(Clone, Debug, Default)]
pub(crate) struct LayerPalette {
    /// The list shows in two panes, one over the other, each scrolled on
    /// its own (Clip Studio Paint's Split Layer List).
    pub two_panes: bool,
    /// Searching, and for what (Search Layer).
    pub search: Option<SearchLayer>,
    /// The ruler menu is open.
    pub ruler_menu: bool,
    /// The layer whose mode menu (normal, draft, reference) is open.
    pub(crate) mode_menu: Option<EntityId>,
    /// Where the buttons that take a dragged layer were last drawn: New
    /// Raster Layer (a copy) and New Layer Folder (wrapped in one).
    pub(crate) drop_targets: Vec<(Rect, &'static str)>,
    /// Where every button of the palette was last drawn, with its command.
    pub(crate) buttons: Vec<(Rect, &'static str)>,
    /// A press on an eye that goes on over other eyes (see [`EyeSweep`]).
    pub(crate) eye_sweep: Option<EyeSweep>,
}

/// A press on a layer's eye held and moved over the eyes of other
/// layers: each shows or hides as the first one did, and the whole sweep
/// is one step to undo.
#[derive(Clone, Debug, Default)]
pub(crate) struct EyeSweep {
    /// Shown (`true`) or hidden.
    visible: bool,
    /// The layers it changed, each with what it had before.
    old: Vec<(EntityId, Option<Value>)>,
}

/// The switches over the list, as Clip Studio Paint has them: each a
/// command, or one of the palette's own (`palette.*`).
const SWITCHES: [&str; 6] = [
    "layer.toggle.clip",
    "layer.toggle.lock_alpha",
    "layer.toggle.layer_color",
    "palette.ruler",
    "palette.two_panes",
    "palette.search",
];

/// The actions over the list.
const ACTIONS: [&str; 7] = [
    "layer.new",
    "layer.new.vector",
    "layer.new.folder",
    "layer.duplicate",
    "layer.transfer_down",
    "layer.merge_down",
    "layer.delete",
];

/// What a layer is for: drawn as usual, a draft (left out of exports) or a
/// reference (other tools look at it). A layer is one of the three.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LayerMode {
    Normal,
    Draft,
    Reference,
    /// The layer's pixels mask the layers below it in its folder.
    Mask,
    /// The layer takes what its pixels cover from the layers below it in
    /// its folder, to move, warp or paint; leaving the mode gives it back.
    Selection,
}

impl LayerMode {
    const ALL: [Self; 5] = [
        Self::Normal,
        Self::Draft,
        Self::Reference,
        Self::Mask,
        Self::Selection,
    ];

    fn of(arena: &sue_core::Arena, info: &doc::LayerInfo) -> Self {
        if doc::is_selecting(arena, info.id) {
            Self::Selection
        } else if doc::is_masking(arena, info.id) {
            Self::Mask
        } else if doc::is_reference(arena, info.id) {
            Self::Reference
        } else if info.style.draft {
            Self::Draft
        } else {
            Self::Normal
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Draft => "draft",
            Self::Reference => "reference",
            Self::Mask => "mask",
            Self::Selection => "selection",
        }
    }

    fn icon(self) -> WmIcon {
        match self {
            Self::Normal => WmIcon::Layers,
            Self::Draft => WmIcon::LayerDraft,
            Self::Reference => WmIcon::LayerReference,
            Self::Mask => WmIcon::LayerMask,
            Self::Selection => WmIcon::LayerSelection,
        }
    }

    fn label(self) -> String {
        match self {
            Self::Normal => tr!("layer-mode-normal"),
            Self::Draft => tr!("layer-mode-draft"),
            Self::Reference => tr!("layer-mode-reference"),
            Self::Mask => tr!("layer-mode-mask"),
            Self::Selection => tr!("layer-mode-selection"),
        }
    }

    /// Whether the layer can be in this mode: only a layer of pixels can
    /// be a mask or a selection.
    fn fits(self, info: &doc::LayerInfo, is_folder: bool) -> bool {
        !matches!(self, Self::Mask | Self::Selection)
            || (!is_folder && info.kind == LayerKind::Raster)
    }

    /// The edit that makes every layer of `ids` this mode (the other two
    /// switched off), one step to undo; `None` when they all are.
    fn edit(self, arena: &sue_core::Arena, ids: &[EntityId]) -> Option<doc::Edit> {
        let mut edit = doc::Edit::new(tr!("set-layer-mode", mode = self.label()));
        let mut changed = false;
        for id in ids {
            let Ok(entity) = arena.get_by_id(*id) else {
                continue;
            };
            for (key, wanted) in [
                (picture::DRAFT, self == Self::Draft),
                (doc::REFERENCE, self == Self::Reference),
                (doc::MASKING, self == Self::Mask),
            ] {
                let now = entity
                    .property(key)
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                if now != wanted {
                    edit = edit.then(SetProperty::new(*id, key, wanted));
                    changed = true;
                }
            }
            // Selection takes pixels from the layers below and gives them
            // back on leaving; only one layer at a time takes, so two
            // selection layers never cut the same pixels in one step.
            let selecting = doc::is_selecting(arena, *id);
            if selecting && self != Self::Selection {
                if let Some(release) = doc::release(arena, *id) {
                    edit = edit.then(release);
                    changed = true;
                }
            } else if !selecting && self == Self::Selection && *id == ids[0] {
                if let Ok(absorb) = doc::absorb(arena, *id) {
                    edit = edit.then(absorb);
                    changed = true;
                }
            }
        }
        changed.then_some(edit)
    }
}

/// What happened in the list this frame, done once it is drawn.
#[derive(Default)]
struct RowEvents {
    /// A plain click: the layer becomes the only one picked.
    pick: Option<EntityId>,
    /// A right click on a picked layer: it becomes the current one and
    /// every picked layer stays picked.
    current: Option<EntityId>,
    /// Ctrl+click or the box: the layer joins the picked ones or leaves.
    also: Option<EntityId>,
    /// Shift+click: every layer from the current one to it.
    range: Option<EntityId>,
    /// Ctrl+click on the thumbnail: a selection of what it holds.
    select_from: Option<EntityId>,
    /// A cel of an animation folder was clicked: the playhead goes where it
    /// starts.
    cel: Option<(usize, u32)>,
    toggle: Option<(EntityId, bool)>,
    /// A row's palette color button was clicked: Color Settings opens for
    /// the layer.
    palette: Option<EntityId>,
    /// A row's lock was clicked: the layer locks (`true`) or unlocks.
    lock: Option<(EntityId, bool)>,
    /// A row's mode was chosen: the layer becomes normal, a draft or a
    /// reference.
    mode: Option<(EntityId, LayerMode)>,
    rename: Option<(EntityId, String, bool)>,
    fold: Option<(EntityId, bool)>,
    reopen: Option<(EntityId, crate::filters::Filter, String)>,
    dragging: Option<EntityId>,
    dropped: Option<EntityId>,
    /// The row a dragged layer is over, and where in it.
    onto: Option<(EntityId, DropPlace)>,
    /// An eye was pressed: the layer shows or hides, and a sweep begins.
    sweep_from: Option<(EntityId, bool)>,
    /// The eyes the pointer is held over while a sweep goes on.
    swept: Vec<EntityId>,
    menu: Option<String>,
    /// Where the pointer is.
    pointer: Option<Pos2>,
    /// The main button is held.
    pointer_down: bool,
}

/// The sizes of the palette, from the theme's tokens.
struct Metrics {
    gap: f32,
    pad: f32,
    /// Twice the pad: around the dragged row's copy.
    wide: f32,
    /// A folder's picture in its row: two icons high.
    folder: f32,
    button: f32,
    icon: f32,
    row: f32,
    indent: f32,
    thumb: egui::Vec2,
}

impl Metrics {
    fn of(theme: &Theme) -> Self {
        let density = Density::Compact;
        let row = density.row() * 2.0;
        let pad = theme.space(Space::S2);
        let high = row - pad * 2.0;
        Self {
            gap: theme.space(Space::S1),
            pad,
            wide: theme.space(Space::S4),
            folder: density.icon() * 2.0,
            button: density.icon_button(),
            icon: density.icon(),
            row,
            indent: theme.space(Space::S5),
            thumb: egui::Vec2::new(high * 4.0 / 3.0, high),
        }
    }
}

/// The icon of the shared set named `name`, or a plain one.
fn wm_icon(name: &str) -> WmIcon {
    WmIcon::from_name(name).unwrap_or(WmIcon::Layers)
}

/// A square button of the palette at `rect`: the icon, the name and keys
/// in its tooltip with `why` under them, read out by name. Returns its
/// response.
#[allow(clippy::too_many_arguments, reason = "one button and all it says")]
fn palette_button(
    ui: &Ui,
    rect: Rect,
    icon: WmIcon,
    name: &str,
    keys: &str,
    why: &str,
    on: Option<bool>,
    enabled: bool,
    theme: &Theme,
) -> egui::Response {
    let mut button = sue_wm::ui::icon_button(("sue-paint-layer-button", name), icon, "")
        .enabled(enabled)
        .quiet();
    if let Some(on) = on {
        button = button.selected(on);
    }
    let response = button.show_at(ui, rect, theme);
    response.widget_info(|| match on {
        Some(on) => egui::WidgetInfo::selected(egui::Role::Button, enabled, on, name),
        None => egui::WidgetInfo::labeled(egui::Role::Button, enabled, name),
    });
    tooltip(response, &Tip::new(name).shortcut(keys).help(why), theme)
}

impl SuePaint {
    /// Why `command` cannot run now, in the words of its tooltip; empty
    /// when it can.
    fn why_not(&self, command: &str, arena: &sue_core::Arena) -> String {
        let info = self.layer_info(arena);
        let folder = info
            .as_ref()
            .is_some_and(|info| doc::is_folder(arena, info.id));
        let paper = info
            .as_ref()
            .is_some_and(|info| info.kind == LayerKind::Paper);
        match command {
            _ if info.is_none() => tr!("why-pick-a-layer"),
            "layer.merge_down" | "layer.transfer_down" if paper => tr!("why-not-on-paper"),
            "layer.merge_down" | "layer.transfer_down" => tr!("why-needs-raster-below"),
            "layer.merge_selected" => tr!("why-pick-two-layers"),
            "layer.rasterize" => tr!("why-nothing-to-rasterize"),
            "layer.convert" if folder => tr!("why-not-on-a-folder"),
            "layer.convert" => tr!("why-needs-raster-or-vector"),
            "layer.delete" => tr!("why-last-layer"),
            _ if folder => tr!("why-not-on-a-folder"),
            _ if paper => tr!("why-not-on-paper"),
            _ => tr!("why-needs-a-raster-layer"),
        }
    }

    /// How a palette button stands now: its name, icon, keys, whether it
    /// is on and whether it works, and why not.
    fn button_state(
        &self,
        command: &str,
        cx: &AppletContext<'_>,
    ) -> (String, WmIcon, String, Option<bool>, bool) {
        match command {
            "palette.ruler" => (
                tr!("set-showing-area-of-ruler"),
                WmIcon::ToolRuler,
                crate::key_lookup::all_chords(cx.rice(), "layer.ruler.show"),
                Some(
                    self.layer_palette.ruler_menu || self.doc().is_some_and(|doc| doc.show_rulers),
                ),
                true,
            ),
            "palette.two_panes" => (
                tr!("split-layer-list"),
                WmIcon::ViewList,
                String::new(),
                Some(self.layer_palette.two_panes),
                true,
            ),
            "palette.search" => (
                tr!("search-layer"),
                WmIcon::Search,
                String::new(),
                Some(self.layer_palette.search.is_some()),
                true,
            ),
            _ => {
                let registry = crate::commands::registry();
                let state = self.state(command, &Facts::of(cx));
                let icon = registry
                    .find(command)
                    .map_or(WmIcon::Layers, |(found, _)| wm_icon(found.icon));
                (
                    registry
                        .label(command)
                        .unwrap_or_else(|| command.to_owned()),
                    icon,
                    crate::key_lookup::all_chords(cx.rice(), command),
                    state.checked,
                    state.enabled,
                )
            }
        }
    }

    /// Lays out and draws the palette's buttons from `top`, wrapping to a
    /// new row when one is full. Returns the command of a clicked button
    /// and where the buttons end.
    fn palette_buttons(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        top: f32,
        cx: &AppletContext<'_>,
        theme: &Theme,
    ) -> (Option<&'static str>, f32) {
        let metrics = Metrics::of(theme);
        let step = metrics.button + metrics.gap;
        let mut clicked = None;
        let (mut x, mut y) = (body.left() + metrics.pad, top);
        let mut buttons = Vec::new();
        let mut targets = Vec::new();
        // How many buttons a line holds; a set that needs more than one
        // line is spread evenly over its lines (six and six, not ten and
        // two), so no line ends with a lone pair.
        let room = body.width() - metrics.pad * 2.0;
        let fits = (((room + metrics.gap) / step).floor() as usize).max(1);
        for (row, commands) in [&SWITCHES[..], &ACTIONS[..]].into_iter().enumerate() {
            if row > 0 {
                x = body.left() + metrics.pad;
                y += step;
            }
            let lines = commands.len().div_ceil(fits);
            let per_line = commands.len().div_ceil(lines.max(1));
            for (index, command) in commands.iter().enumerate() {
                if index > 0 && index % per_line == 0 {
                    x = body.left() + metrics.pad;
                    y += step;
                }
                let rect = Rect::from_min_size(pos2(x, y), egui::Vec2::splat(metrics.button));
                x += step;
                let (name, icon, keys, on, enabled) = self.button_state(command, cx);
                let why = if enabled {
                    String::new()
                } else {
                    self.why_not(command, &cx.world.arena)
                };
                let response =
                    palette_button(ui, rect, icon, &name, &keys, &why, on, enabled, theme);
                if response.clicked() && enabled {
                    clicked = Some(*command);
                }
                if matches!(*command, "layer.new" | "layer.new.folder") {
                    targets.push((rect, *command));
                }
                buttons.push((rect, *command));
            }
        }
        self.layer_palette.drop_targets = targets;
        self.layer_palette.buttons = buttons;
        (clicked, y + step)
    }

    /// The blend mode and opacity of the current layer, in `area`.
    fn blend_and_opacity(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        current: Option<&doc::LayerInfo>,
        cx: &mut AppletContext<'_>,
        theme: &Theme,
    ) {
        let arena = &cx.world.arena;
        let folder = current.is_some_and(|info| doc::is_folder(arena, info.id));
        let mut choice = BlendChoice::for_layer(
            folder,
            &BlendMode::ALL,
            &BlendMode::FOLDER,
            current.map(|info| info.style.blend),
        );
        let names: Vec<String> = choice
            .modes
            .iter()
            .map(|mode| sue_lang::translate("model", mode.label()))
            .collect();
        let can_blend = current.is_some_and(|info| info.kind != LayerKind::Paper);
        let gap = theme.space(Space::S2);
        let field = theme.space(Space::S9) + theme.space(Space::S6);
        let split = area.left() + (area.width() * 0.45).max(field);
        let blend_rect = Rect::from_min_max(area.min, pos2(split - gap, area.bottom()));
        let wedge_rect = Rect::from_min_max(
            pos2(split, area.top()),
            pos2(area.right() - field - gap, area.bottom()),
        );
        let number_rect = Rect::from_min_max(pos2(area.right() - field, area.top()), area.max);
        let mut opacity = current.map_or(100.0, |info| f64::from(info.style.opacity) * 100.0);
        let (changed, wedge, typed) = Density::Compact.scope(ui, |ui| {
            let label = tr!("blending-mode");
            let changed = sue_wm::ui::dropdown("sue-paint-blend", &mut choice.chosen, &names)
                .label(&label)
                .enabled(can_blend)
                .show_at(ui, blend_rect, theme)
                .changed();
            let opacity_name = tr!("opacity");
            let wedge = sue_wm::ui::wedge("sue-paint-layer-opacity", &mut opacity, 0.0..=100.0)
                .label(&opacity_name)
                .enabled(current.is_some())
                .show_at(ui, wedge_rect, theme);
            let typed = sue_wm::ui::number_field("sue-paint-layer-opacity-number", &mut opacity)
                .range(0.0..=100.0)
                .decimals(0)
                .suffix("%")
                .label(&opacity_name)
                .enabled(current.is_some())
                .show_at(ui, number_rect, theme);
            (changed, wedge, typed)
        });
        let Some(info) = current else {
            return;
        };
        // The wheel over the list steps it, and each step shows on the
        // canvas at once (the dropdown changes as it is stepped).
        if changed && let Some(mode) = choice.picked() {
            Self::apply(cx, doc::set(info.id, picture::BLEND, mode.name()));
        }
        let response = if typed.changed() || typed.lost_focus() {
            typed
        } else {
            wedge
        };
        self.live_property(
            cx,
            &response,
            info.id,
            picture::OPACITY,
            Value::Float(opacity / 100.0),
        );
    }

    pub(crate) fn layer_panel(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        cx: &mut AppletContext<'_>,
        theme: &Theme,
    ) {
        use crate::dock::Palette;
        let tabs = [
            (tr!("layer-2"), Icon::Layers, true, None),
            (
                tr!("layer-property"),
                Icon::LayerProperty,
                true,
                Some(Palette::LayerProperty),
            ),
            (tr!("history"), Icon::History, true, Some(Palette::History)),
            (tr!("animation-cels"), Icon::Cel, true, Some(Palette::Cels)),
        ];
        let (body, tab) = self.torn_header(ui, rect, &tabs, self.layer_tab, theme);
        self.layer_tab = tab;
        let Some(picture_id) = self.picture() else {
            ui.painter().text(
                body.center(),
                Align2::CENTER_CENTER,
                tr!("no-canvas"),
                theme.text_font(TextRole::Caption),
                theme.text_muted(),
            );
            return;
        };
        let current = self.layer_info(&cx.world.arena);
        match self.layer_tab {
            1 => {
                let pad = theme.space(Space::S4);
                let mut inner = child(ui, body.shrink(pad), "layer-property");
                self.layer_property(&mut inner, current.as_ref(), cx, theme);
                return;
            }
            2 => {
                self.history_tab(ui, body, cx, theme);
                return;
            }
            3 => {
                self.cels_tab(ui, body, cx, theme);
                return;
            }
            _ => {}
        }
        let metrics = Metrics::of(theme);
        let control = Density::Compact.control_height();
        let top = Rect::from_min_size(
            body.min + egui::Vec2::splat(metrics.pad),
            egui::Vec2::new(body.width() - metrics.pad * 2.0, control),
        );
        self.blend_and_opacity(ui, top, current.as_ref(), cx, theme);
        let (clicked, below) =
            self.palette_buttons(ui, body, top.bottom() + metrics.pad, cx, theme);
        if let Some(command) = clicked {
            self.palette_command(command, cx);
            return;
        }
        let ruler = self
            .layer_palette
            .buttons
            .iter()
            .find(|(_, command)| *command == "palette.ruler")
            .map(|(rect, _)| *rect);
        if let Some(anchor) = ruler {
            self.ruler_menu(ui, anchor, cx, theme);
        }
        // The search bar, then the list, top layer first.
        let mut list_top = below;
        ui.painter()
            .hline(body.x_range(), list_top, theme.hairline());
        let searched = Rect::from_min_max(pos2(body.left(), list_top), body.max);
        list_top += self.search_layer_bar(ui, searched, theme);
        let list = Rect::from_min_max(pos2(body.left(), list_top), body.max);
        let stack = doc::layers(&cx.world.arena, picture_id);
        let mut events = RowEvents {
            pointer: ui.ctx().pointer_latest_pos(),
            pointer_down: ui.input(|input| input.pointer.primary_down()),
            ..RowEvents::default()
        };
        if self.layer_palette.two_panes && list.height() > metrics.row * 2.0 {
            let middle = list.center().y;
            let upper = Rect::from_min_max(list.min, pos2(list.right(), middle));
            let lower = Rect::from_min_max(pos2(list.left(), middle), list.max);
            self.layer_rows(ui, upper, "upper", &stack, cx, theme, &mut events);
            ui.painter().hline(list.x_range(), middle, theme.hairline());
            self.layer_rows(ui, lower, "lower", &stack, cx, theme, &mut events);
        } else {
            self.layer_rows(ui, list, "one", &stack, cx, theme, &mut events);
        }
        self.drag_feedback(ui, &stack, theme);
        self.row_events(events, &stack, cx);
    }

    /// Runs a button of the palette: a command, or a switch of its own.
    fn palette_command(&mut self, command: &str, cx: &mut AppletContext<'_>) {
        match command {
            "palette.ruler" => self.layer_palette.ruler_menu = !self.layer_palette.ruler_menu,
            "palette.two_panes" => self.layer_palette.two_panes = !self.layer_palette.two_panes,
            "palette.search" => {
                self.layer_palette.search = match self.layer_palette.search.take() {
                    Some(_) => None,
                    None => Some(SearchLayer::default()),
                };
            }
            _ => self.run(command, cx),
        }
    }

    /// The ruler menu under `anchor` (Clip Studio Paint's Set showing area
    /// of ruler): Show Ruler, then where the rulers show; a choice other
    /// than all layers links them to the current layer.
    fn ruler_menu(&mut self, ui: &Ui, anchor: Rect, cx: &mut AppletContext<'_>, theme: &Theme) {
        if !self.layer_palette.ruler_menu {
            return;
        }
        let Some(picture) = self.picture() else {
            return;
        };
        let mut open = true;
        let mut chosen = None;
        let mut show = false;
        let mut link: Option<&str> = None;
        let linked = crate::rulers::layer_linked(&cx.world.arena, picture);
        let now = crate::rulers::ShowRange::of(&cx.world.arena, picture);
        let showing = self.doc().is_some_and(|doc| doc.show_rulers);
        sue_wm::ui::popover(
            ui.ctx(),
            Id::unique("sue-paint-ruler-menu"),
            anchor,
            &mut open,
            theme,
            |ui| {
                let label = crate::commands::registry()
                    .label("layer.ruler.show")
                    .unwrap_or_default();
                if sue_wm::ui::checkbox("sue-paint-ruler-show", &label, showing)
                    .show(ui, theme)
                    .clicked()
                {
                    show = true;
                }
                sue_wm::ui::divider(ui, theme);
                for range in crate::rulers::ShowRange::ALL {
                    if sue_wm::ui::radio(
                        ("sue-paint-ruler-range", range.id()),
                        &range.label(),
                        range == now,
                    )
                    .show(ui, theme)
                    .clicked()
                    {
                        chosen = Some(range);
                    }
                }
                sue_wm::ui::divider(ui, theme);
                let command = "layer.ruler.link_layer";
                let label = crate::commands::registry()
                    .label(command)
                    .unwrap_or_default();
                if sue_wm::ui::checkbox(("sue-paint-ruler-link", command), &label, linked)
                    .show(ui, theme)
                    .clicked()
                {
                    link = Some(command);
                }
            },
        );
        if show {
            self.run("layer.ruler.show", cx);
        }
        if let Some(command) = link {
            self.run(command, cx);
        }
        if let Some(range) = chosen {
            let layer = (range != crate::rulers::ShowRange::AllLayers)
                .then(|| self.layer())
                .flatten();
            Self::apply(cx, range.edit(picture, layer, &range.label()));
        }
        self.layer_palette.ruler_menu = open && chosen.is_none() && !show && link.is_none();
    }
}
