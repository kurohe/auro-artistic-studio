//! Sue Paint's palettes form a vertically scrolling, rotated Niri-style
//! workspace. Each stored dock column becomes a full-width row; groups in
//! that row sit side by side, can be resized, dragged or tabbed, and the
//! canvas is a tile like the palettes, so a row may hold it beside them.
//! The shared dock engine
//! ([`sue_wm::dock`]) owns groups, tabs, splitters, drop targets and saved
//! layout state; this module draws Sue Paint's palettes.

use egui::{Id, Rect, Ui, Vec2, vec2};
use sue_wm::dock::{
    Column, DockPanel, Group, Holder, LayoutStyle, TAB_STRIP, TabFace, Target,
};
use sue_wm::icons::Icon as WmIcon;
use sue_wm::{AppletContext, Theme};

use crate::studio::{Panels, SuePaint};

use sue_wm::dock::Row;
pub(crate) use sue_wm::dock::Side;

/// Where every palette is.
pub(crate) type Dock = sue_wm::dock::DockLayout<Palette>;

/// A palette people can dock, tab or collapse.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Palette {
    /// The command bar.
    CommandBar,
    /// Quick Access: sets of buttons with their names.
    QuickAccess,
    /// The tool strip.
    Tools,
    /// Sub Tool and Tool Property.
    SubTool,
    /// The brush size presets.
    BrushSize,
    /// The color wheel and sliders.
    Color,
    /// The color set and history.
    ColorSet,
    /// The navigator and sub view.
    Navigator,
    /// The layers, their properties, history and animation cels.
    Layer,
    /// The materials.
    Material,
    /// The current layer's properties and effects.
    LayerProperty,
    /// The undo history.
    History,
    /// The light table and cel buttons.
    Cels,
    /// A picture to look at or pick colors from.
    SubView,
    /// Recorded steps to play again.
    AutoAction,
    /// Things kept to use again.
    ItemBank,
    /// The pointer's place and the canvas's size.
    Info,
    /// The animation timeline.
    Timeline,
    /// Tool Property, torn off Sub Tool's tabs.
    ToolProperty,
    /// The brush size presets, torn off Sub Tool's tabs.
    BrushGrid,
    /// Color Slider, torn off the color wheel's tabs.
    ColorSlider,
    /// Color History, torn off the color set's tabs.
    ColorHistory,
    /// Sub Tool Detail: every setting of the picked sub tool.
    SubToolDetail,
    /// The canvas: a tile of the workspace like the palettes, which can
    /// share a row with them.
    Canvas,
}

/// The color palettes, grouped as tabs in the scrolling workspace.
pub(crate) const COLOR_PALETTES: [Palette; 4] = [
    Palette::Color,
    Palette::ColorSlider,
    Palette::ColorSet,
    Palette::ColorHistory,
];

/// A group of `tabs`, the first one showing.
fn tabs(tabs: &[Palette], weight: f32) -> Group<Palette> {
    Group {
        tabs: tabs.to_vec(),
        active: 0,
        weight,
    }
}

/// Sue Paint's rotated Niri workspace: rows of palette windows above and
/// below the canvas. Each stored dock column becomes a horizontal row; the
/// canvas is one of the tiles, so it may share its row with palettes.
#[must_use]
pub(crate) fn scrolling_layout() -> Dock {
    let mut dock = Dock::empty();
    dock.top = vec![Group::one(Palette::CommandBar, 1.0)];
    dock.top_height = 44.0;
    dock.left = vec![
        Column::of(&[
            (Palette::Tools, 0.22),
            (Palette::QuickAccess, 0.78),
        ], 240.0),
        Column {
            groups: vec![
                Group::one(Palette::SubTool, 0.27),
                Group::one(Palette::ToolProperty, 0.22),
                Group::one(Palette::BrushSize, 0.16),
                tabs(&COLOR_PALETTES, 0.29),
            ],
            width: 360.0,
        },
        // The canvas is a tile like the palettes: a row of its own until
        // someone drops a palette beside it.
        Column::of(&[(Palette::Canvas, 1.0)], 600.0),
    ];
    dock.right = vec![
        Column {
            groups: vec![
                tabs(&[
                    Palette::Navigator,
                    Palette::SubView,
                    Palette::ItemBank,
                    Palette::Info,
                ], 0.34),
                Group::one(Palette::LayerProperty, 0.24),
                tabs(&[Palette::Layer, Palette::History, Palette::AutoAction], 0.42),
            ],
            width: 360.0,
        },
        Column::of(&[
            (Palette::Material, 0.5),
            (Palette::Cels, 0.5),
        ], 240.0),
    ];
    dock.bottom = vec![Group::one(Palette::Timeline, 1.0)];
    dock.bottom_height = TIMELINE_HEIGHT.max(220.0);
    dock
}

/// The Timeline's height under the canvas until a person drags it: room
/// for the ruler, a folder's row of frames with its thumbnails and two
/// more tracks, as Clip Studio Paint's animation workspace gives it.
pub(crate) const TIMELINE_HEIGHT: f32 = 250.0;

/// Every palette.
const PALETTES: [Palette; 24] = [
    Palette::CommandBar,
    Palette::QuickAccess,
    Palette::Tools,
    Palette::SubTool,
    Palette::BrushSize,
    Palette::Color,
    Palette::ColorSet,
    Palette::Navigator,
    Palette::Layer,
    Palette::Material,
    Palette::LayerProperty,
    Palette::History,
    Palette::Cels,
    Palette::SubView,
    Palette::AutoAction,
    Palette::ItemBank,
    Palette::Info,
    Palette::Timeline,
    Palette::ToolProperty,
    Palette::BrushGrid,
    Palette::ColorSlider,
    Palette::ColorHistory,
    Palette::SubToolDetail,
    Palette::Canvas,
];

/// The Window menu's commands that show each palette.
const WINDOW_COMMANDS: [(&str, Palette); 23] = [
    ("window.command_bar", Palette::CommandBar),
    ("window.quick_access", Palette::QuickAccess),
    ("window.tool", Palette::Tools),
    ("window.sub_tool", Palette::SubTool),
    ("window.tool_property", Palette::ToolProperty),
    ("window.brush_size", Palette::BrushSize),
    ("window.color_wheel", Palette::Color),
    ("window.color_set", Palette::ColorSet),
    ("window.navigator", Palette::Navigator),
    ("window.layer", Palette::Layer),
    ("window.timeline", Palette::Timeline),
    ("window.brush_grid", Palette::BrushGrid),
    ("window.color_slider", Palette::ColorSlider),
    ("window.color_history", Palette::ColorHistory),
    ("window.sub_tool_detail", Palette::SubToolDetail),
    ("window.material", Palette::Material),
    ("window.sub_view", Palette::SubView),
    ("window.layer_property", Palette::LayerProperty),
    ("window.history", Palette::History),
    ("window.cels", Palette::Cels),
    ("window.auto_actions", Palette::AutoAction),
    ("window.item_bank", Palette::ItemBank),
    ("window.info", Palette::Info),
];

impl Palette {
    /// What its window and icon are called.
    pub fn title(self) -> String {
        match self {
            Self::CommandBar => tr!("command-bar"),
            Self::QuickAccess => tr!("quick-access"),
            Self::Tools => tr!("tool"),
            Self::SubTool => tr!("sub-tool"),
            Self::BrushSize => tr!("tool-sliders"),
            Self::Color => tr!("color-wheel"),
            Self::ColorSet => tr!("color-set"),
            Self::Navigator => tr!("navigator"),
            Self::Layer => tr!("layer-2"),
            Self::Material => tr!("material"),
            Self::LayerProperty => tr!("layer-property"),
            Self::History => tr!("history"),
            Self::Cels => tr!("animation-cels"),
            Self::SubView => tr!("sub-view"),
            Self::AutoAction => tr!("auto-actions"),
            Self::ItemBank => tr!("item-bank"),
            Self::Info => tr!("info"),
            Self::Timeline => tr!("timeline"),
            Self::ToolProperty => tr!("tool-settings"),
            Self::BrushGrid => tr!("brush-size"),
            Self::ColorSlider => tr!("color-slider"),
            Self::ColorHistory => tr!("color-history"),
            Self::SubToolDetail => tr!("sub-tool-detail"),
            Self::Canvas => tr!("canvas"),
        }
    }

    /// `true` when the Window menu shows it.
    pub fn shown(self, panels: &Panels) -> bool {
        match self {
            Self::CommandBar => panels.command_bar,
            Self::Tools => panels.tool,
            Self::SubTool => panels.sub_tool,
            Self::ToolProperty => panels.tool_property,
            Self::BrushSize => panels.brush_size,
            Self::Color => panels.color,
            Self::ColorSet => panels.color_set,
            Self::Navigator => panels.navigator,
            Self::Layer => panels.layer,
            Self::Timeline => panels.timeline,
            Self::QuickAccess
            | Self::Material
            | Self::LayerProperty
            | Self::History
            | Self::Cels
            | Self::SubView
            | Self::AutoAction
            | Self::ItemBank
            | Self::Info
            | Self::BrushGrid
            | Self::ColorSlider
            | Self::ColorHistory
            | Self::SubToolDetail
            | Self::Canvas => true,
        }
    }

    /// The palette a Window menu command shows, or hides when it shows:
    /// every palette is one of its own, opened as itself.
    pub fn of_window_command(command: &str) -> Option<Self> {
        WINDOW_COMMANDS
            .iter()
            .find(|(found, _)| *found == command)
            .map(|(_, palette)| *palette)
    }

    /// Its icon from Sue's icon set (so an icon pack replaces it): the
    /// icon of the Window menu command that shows it.
    pub fn symbol(self) -> WmIcon {
        self.window_command()
            .and_then(|command| crate::commands::registry().find(command))
            .and_then(|(command, _)| WmIcon::from_name(command.icon))
            .unwrap_or(WmIcon::Info)
    }

    /// The Window menu command that shows it.
    pub fn window_command(self) -> Option<&'static str> {
        WINDOW_COMMANDS
            .iter()
            .find(|(_, palette)| *palette == self)
            .map(|(command, _)| *command)
    }

    /// The palette whose tab this one was in Sue Paint 0.0.75, before
    /// every palette was one of its own; a layout kept then that lacks it
    /// gets it back as a tab beside its host, where it showed.
    pub fn old_host(self) -> Option<Self> {
        match self {
            Self::ToolProperty | Self::BrushGrid => Some(Self::SubTool),
            Self::ColorSlider => Some(Self::Color),
            Self::ColorHistory => Some(Self::ColorSet),
            _ => None,
        }
    }

}

impl DockPanel for Palette {
    fn all() -> &'static [Self] {
        &PALETTES
    }

    fn key(self) -> &'static str {
        match self {
            Self::CommandBar => "command_bar",
            Self::QuickAccess => "quick_access",
            Self::Tools => "tool",
            Self::SubTool => "sub_tool",
            Self::BrushSize => "brush_size",
            Self::Color => "color",
            Self::ColorSet => "color_set",
            Self::Navigator => "navigator",
            Self::Layer => "layer",
            Self::Material => "material",
            Self::LayerProperty => "layer_property",
            Self::History => "history",
            Self::Cels => "animation_cels",
            Self::SubView => "sub_view",
            Self::AutoAction => "auto_action",
            Self::ItemBank => "item_bank",
            Self::Info => "info",
            Self::Timeline => "timeline",
            Self::ToolProperty => "tool_property",
            Self::BrushGrid => "brush_grid",
            Self::ColorSlider => "color_slider",
            Self::ColorHistory => "color_history",
            Self::SubToolDetail => "sub_tool_detail",
            Self::Canvas => "canvas",
        }
    }

    /// Its key, or (in layouts saved before keys) its title.
    fn named(text: &str) -> Option<Self> {
        PALETTES
            .into_iter()
            .find(|palette| palette.key() == text)
            .or_else(|| PALETTES.into_iter().find(|palette| palette.title() == text))
    }

    fn fixed_width(self) -> Option<f32> {
        match self {
            Self::Tools => Some(46.0),
            Self::BrushSize => Some(120.0),
            _ => None,
        }
    }

    /// Sub Tool Detail is nowhere until it is opened (Tool Property's
    /// wrench, Window), and then floats beside the palettes.
    fn optional(self) -> bool {
        self == Self::SubToolDetail
    }

    fn float_size(self) -> Vec2 {
        match self {
            Self::CommandBar => vec2(620.0, 44.0),
            Self::Tools => vec2(44.0, 420.0),
            Self::BrushSize => vec2(120.0, 360.0),
            Self::Layer => vec2(300.0, 420.0),
            Self::Timeline => vec2(640.0, 220.0),
            Self::SubToolDetail => vec2(640.0, 660.0),
            _ => vec2(260.0, 320.0),
        }
    }

    /// Every palette but the command bar and the tool palette, which
    /// have a grip, has the dock's header: its one title.
    fn headed(self) -> bool {
        !matches!(self, Self::CommandBar | Self::Tools | Self::Canvas)
    }

    fn canvas(self) -> bool {
        self == Self::Canvas
    }

    /// The menu button's room, at the header's left; a palette as narrow
    /// as Tool Sliders has its menu button under it instead.
    fn header_inset(self) -> f32 {
        if self.fixed_width().is_some() {
            0.0
        } else {
            TAB_STRIP
        }
    }

    fn anchored(self) -> bool {
        matches!(self, Self::Tools | Self::Canvas)
    }

    /// Every layout style, the default ("Clip Studio") first.
    fn styles() -> &'static [LayoutStyle<Self>] {
        &crate::layout_style::STYLES
    }
}

impl SuePaint {
    /// The name of `palette`'s view in the Hub.
    fn palette_view(palette: Palette) -> String {
        format!("palette:{palette:?}")
    }

    /// The palette a view of the Hub is, if it is one.
    fn palette_of_view(view: &str) -> Option<Palette> {
        PALETTES
            .iter()
            .copied()
            .find(|palette| Self::palette_view(*palette) == view)
    }

    /// Sue Paint has no page of its own: every canvas gets a window of its
    /// own in the Hub (the palettes follow [`Self::sync_hub_palettes`]),
    /// and the Hub comes back.
    pub(crate) fn open_in_hub(&mut self, cx: &mut AppletContext<'_>) {
        for index in 0..self.docs.len() {
            if self.docs[index].window.is_none() {
                self.float_canvas(index, cx);
            }
        }
        cx.request(sue_wm::ShellRequest::Hub);
    }

    /// Draws a palette that is a panel of the Hub; `false` when `view` is
    /// not one.
    pub(crate) fn palette_window_ui(
        &mut self,
        view: &str,
        ui: &mut Ui,
        cx: &mut AppletContext<'_>,
    ) -> bool {
        let Some(palette) = Self::palette_of_view(view) else {
            return false;
        };
        if !self.hub_palettes.contains(&palette) {
            // It went back to the page: so does the window.
            cx.request(sue_wm::ShellRequest::CloseView {
                applet: crate::studio::me_id(),
                view: view.to_owned(),
            });
            return true;
        }
        let theme = cx.theme.clone();
        let area = ui.max_rect();
        // The panel draws whole whatever Sue Paint's page does, as a
        // canvas window does.
        let kept = (self.hide, self.cover, self.ready);
        (self.hide, self.cover, self.ready) = (0.0, 1.0, true);
        self.draw_palette(ui, palette, area, true, cx, &theme);
        (self.hide, self.cover, self.ready) = kept;
        true
    }

    /// The panel of a palette closed: it goes back to the page's dock.
    /// `false` when `view` is not a palette's.
    pub(crate) fn palette_window_closed(&mut self, view: &str) -> bool {
        let Some(palette) = Self::palette_of_view(view) else {
            return false;
        };
        self.hub_palettes.retain(|open| *open != palette);
        // Closed for good, as its Close does: only the Window menu (the
        // switch) brings it back, so it is not opened again next frame.
        self.set_switch(palette, false);
        self.hub_extra.retain(|held| *held != palette);
        true
    }

    /// Keeps the Hub's palette panels as the Window menu's switches have
    /// them: a palette that is on and has no panel gets one, one that is
    /// off loses its panel.
    pub(crate) fn sync_hub_palettes(&mut self, cx: &mut AppletContext<'_>) {
        // Once: the palettes without a switch that the studio's layout
        // shows (the saved one, else the style's) start in the Hub too,
        // unless they were closed for good.
        if !self.hub_seeded {
            self.hub_seeded = true;
            let style = self.style_layout();
            for palette in PALETTES {
                if palette != Palette::Canvas
                    && (self.dock.is_open(palette) || style.is_open(palette))
                    && !self.dock.is_closed(palette)
                    && !self.hub_extra.contains(&palette)
                {
                    self.hub_extra.push(palette);
                }
            }
        }
        for palette in PALETTES {
            let want = self.hub_wanted(palette);
            let open = self.hub_palettes.contains(&palette);
            if want && !open {
                self.hub_palettes.push(palette);
                cx.request(sue_wm::ShellRequest::OpenView {
                    applet: crate::studio::me_id(),
                    view: Self::palette_view(palette),
                    title: self.tab_face(palette).name,
                });
            } else if !want && open {
                self.hub_palettes.retain(|held| *held != palette);
                cx.request(sue_wm::ShellRequest::CloseView {
                    applet: crate::studio::me_id(),
                    view: Self::palette_view(palette),
                });
            }
        }
    }

    /// Sets the default arrangement's palettes on and every other off.
    /// Call before [`Self::sync_hub_palettes`].
    pub(crate) fn use_default_palettes(&mut self) {
        self.panels = Panels {
            command_bar: false,
            tool: true,
            sub_tool: true,
            tool_property: true,
            brush_size: true,
            color: true,
            color_set: false,
            navigator: false,
            layer: true,
            timeline: false,
        };
        self.panels_seen = self.panels;
        self.hidden_all = None;
        // The one palette shown that has no switch.
        self.hub_extra = vec![Palette::ColorSlider];
        self.hub_pending.clear();
        // Nothing else is seeded from a kept or style layout.
        self.hub_seeded = true;
    }

    /// Asks the Hub to lay the palettes and `canvases` (their views'
    /// names) out in the default arrangement: color across the top; below
    /// it the tools, the canvas, and the Sub Tool group.
    pub(crate) fn arrange_default(
        &self,
        canvases: &[String],
        active: usize,
        cx: &mut AppletContext<'_>,
    ) {
        let view = Self::palette_view;
        let top = format!(
            "1@1={},{}",
            view(Palette::ColorSlider),
            view(Palette::Color)
        );
        let main = format!(
            "0.095@0={},{};0.563@{active}={};0.342@2={},{},{}",
            view(Palette::Tools),
            view(Palette::BrushSize),
            canvases.join(","),
            view(Palette::Layer),
            view(Palette::ToolProperty),
            view(Palette::SubTool),
        );
        cx.request(sue_wm::ShellRequest::Command(format!(
            "hub-arrange:{}|{top}/{main}",
            crate::studio::me_id().as_str()
        )));
    }

    /// `true` when `palette` should be a panel of the Hub: a palette with a
    /// switch in [`Panels`] while its switch is on, any other once something
    /// asked for it (the Window menu, a command) and until it is closed.
    fn hub_wanted(&self, palette: Palette) -> bool {
        // Loaded on the Hub but hidden until something asks for the studio;
        // meanwhile only what the Window menu showed is out.
        if !self.studio_shown && !self.hub_pending.contains(&palette) {
            return false;
        }
        match palette {
            Palette::CommandBar => self.panels.command_bar && !self.menus_hidden,
            Palette::Tools
            | Palette::SubTool
            | Palette::ToolProperty
            | Palette::BrushSize
            | Palette::Color
            | Palette::ColorSet
            | Palette::Navigator
            | Palette::Layer
            | Palette::Timeline => palette.shown(&self.panels),
            Palette::Canvas => false,
            other => self.hub_extra.contains(&other),
        }
    }

    /// Draws one palette into `rect`. `headed`: the dock drew its title
    /// already (its header, or a window's title bar), so the palette
    /// draws none of its own.
    pub(crate) fn draw_palette(
        &mut self,
        ui: &mut Ui,
        palette: Palette,
        rect: Rect,
        headed: bool,
        cx: &mut AppletContext<'_>,
        theme: &Theme,
    ) {
        if palette == Palette::Canvas {
            // The studio draws the canvas into the work area itself.
            return;
        }
        ui.painter().rect_filled(rect, 0.0, theme.panel);
        // A palette subtracts its margins and buttons from the room it
        // has, and egui panics on a negative size. So it always lays out
        // in a room of at least `ROOM`, and what does not fit in `rect`
        // is clipped, never left out: a small window still has its
        // insides.
        const ROOM: Vec2 = vec2(96.0, 72.0);
        let clip = ui.clip_rect();
        // The tool strip lays itself out to the width that shows (one lane
        // when narrow), so it is given no wider room than the window.
        let room = if palette == Palette::Tools { vec2(24.0, ROOM.y) } else { ROOM };
        let full = egui::Rect::from_min_size(
            rect.min,
            vec2(rect.width().max(room.x), rect.height().max(room.y)),
        );
        ui.set_clip_rect(rect.intersect(clip));
        let rect = full;
        let flag = Id::unique(crate::panels::HEADED);
        ui.ctx().data_mut(|data| data.insert_temp(flag, headed));
        match palette {
            Palette::CommandBar => self.command_bar(ui, rect, cx, theme),
            Palette::QuickAccess => self.quick_access_panel(ui, rect, cx, theme),
            Palette::Tools => self.tool_strip(ui, rect, cx, theme),
            Palette::SubTool => self.tool_panel(ui, rect, cx, theme),
            Palette::BrushSize => self.size_column(ui, rect, theme),
            Palette::Color => self.color_panel(ui, rect, theme),
            Palette::ColorSet => self.color_set_panel(ui, rect, cx, theme),
            Palette::Navigator => self.navigator(ui, rect, cx, theme),
            Palette::Layer => self.layer_panel(ui, rect, cx, theme),
            Palette::Timeline => self.timeline_panel(ui, rect, cx, theme),
            other => self.single_palette(ui, other, rect, cx, theme),
        }
        ui.ctx().data_mut(|data| data.remove::<bool>(flag));
        ui.set_clip_rect(clip);
    }

    /// How `palette`'s tab looks in a dock header: its name, its icon and
    /// the keys of the Window menu item that shows it.
    pub(crate) fn tab_face(&self, palette: Palette) -> TabFace {
        TabFace {
            name: palette.title(),
            icon: Some(palette.symbol()),
            keys: palette
                .window_command()
                .map(|command| self.keys_of(command))
                .unwrap_or_default(),
        }
    }

    /// The arrangement of the layout style in use: where a palette goes
    /// back to when it is shown again, and what Reset to Default makes.
    pub(crate) fn style_layout(&self) -> Dock {
        Palette::style_layout(self.layout_style)
    }

    /// Hides `palette` for good, as its Close does in Clip Studio Paint,
    /// floating, docked or collapsed: only the Window menu shows it again.
    /// A palette with a switch of its own in [`Panels`] keeps its place;
    /// any other leaves the layout and comes back where the style has it.
    pub(crate) fn close_palette(&mut self, palette: Palette) {
        self.hub_extra.retain(|held| *held != palette);
        let panels = &mut self.panels;
        match palette {
            Palette::CommandBar => panels.command_bar = false,
            Palette::Tools => panels.tool = false,
            Palette::SubTool => panels.sub_tool = false,
            Palette::ToolProperty => panels.tool_property = false,
            Palette::BrushSize => panels.brush_size = false,
            Palette::Color => panels.color = false,
            Palette::ColorSet => panels.color_set = false,
            Palette::Navigator => panels.navigator = false,
            Palette::Layer => panels.layer = false,
            Palette::Timeline => panels.timeline = false,
            // The canvas stays.
            Palette::Canvas => return,
            other => self.dock.close(other),
        }
        if self.dock.popped == Some(palette) {
            self.dock.popped = None;
        }
        if self.dock.menu == Some(palette) {
            self.dock.menu = None;
        }
    }

    /// `true` while `palette` shows: its switch is on and it is open
    /// (docked in a row or column that is not folded, floating, in a
    /// window) or opened beside the strip. Only an icon, it is not.
    pub(crate) fn palette_showing(&self, palette: Palette) -> bool {
        // The studio lives on the Hub: a palette shows when it is out
        // there. (Not hidden, not waiting for the studio to be shown.)
        if self.hub_palettes.contains(&palette) {
            return true;
        }
        if !self.studio_shown {
            return false;
        }
        let folded_row = match self.dock.find(palette) {
            Some((Holder::Top, _)) => self.dock.row_folded[Row::Top.index()],
            Some((Holder::Bottom, _)) => self.dock.row_folded[Row::Bottom.index()],
            _ => false,
        };
        palette.shown(&self.panels)
            && ((self.dock.is_open(palette) && !folded_row) || self.dock.popped == Some(palette))
    }

    /// Shows `palette` as the Window menu does: its switch on, at the
    /// front of its tabs, open beside the strip if it is an icon there;
    /// a palette the layout lacks (closed for good) goes back where the
    /// style in use has it.
    pub(crate) fn show_palette(&mut self, palette: Palette) {
        // A palette shown while all are hidden: the rest come back too.
        if self.hidden_all.is_some() {
            self.toggle_hide_all();
        }
        self.set_switch(palette, true);
        if !self.studio_shown && !self.hub_pending.contains(&palette) {
            self.hub_pending.push(palette);
        }
        if !self.hub_extra.contains(&palette) {
            self.hub_extra.push(palette);
        }
        if !self.dock.has(palette) {
            self.place_as_style(palette);
        }
        // The Animation Cels palette takes layers dragged from the Layer
        // palette, so shown by its Window item it docks in a column of its
        // own beside the Layer palette's, both whole and in sight, rather
        // than popping out of its icon over them and closing at the first
        // click elsewhere.
        if palette == Palette::Cels
            && self.dock.iconized.contains(&palette)
            && let Some(Holder::Column(side, _)) =
                self.dock.find(Palette::Layer).map(|(holder, _)| holder)
        {
            self.dock.put(
                palette,
                Target::Column {
                    side,
                    beside: Some((Palette::Layer, true)),
                },
            );
            self.dock.choose(Palette::Layer);
        }
        self.dock.choose(palette);
        if self.dock.iconized.contains(&palette) {
            self.dock.put(palette, Target::Column { side: Side::Right, beside: None });
        }
        // In a row folded into icons: the row opens.
        match self.dock.find(palette) {
            Some((Holder::Top, _)) => self.dock.row_folded[Row::Top.index()] = false,
            Some((Holder::Bottom, _)) => self.dock.row_folded[Row::Bottom.index()] = false,
            _ => {}
        }
    }

    /// A layout from its kept lines, palettes the lines lack placed as
    /// `model` (the style in use) has them; a palette that was a tab of
    /// another in Sue Paint 0.0.75 goes back beside that palette instead
    /// ([`Self::rejoin_old_tabs`]), so a layout kept then looks as it did.
    pub(crate) fn read_layout(lines: &[String], model: &Dock) -> Option<Dock> {
        let mut bare = model.clone();
        for palette in PALETTES {
            if palette.old_host().is_some() {
                bare.close(palette);
            }
        }
        let mut dock = Dock::from_lines_with(lines, &bare)?;
        let floating = std::mem::take(&mut dock.floating);
        let windows = std::mem::take(&mut dock.windows);
        let icons = std::mem::take(&mut dock.iconized);
        for (palette, rect) in floating.into_iter().chain(windows) {
            dock.put(palette, Target::Column { side: Side::Right, beside: None });
            if let Some((Holder::Column(Side::Right, index), _)) = dock.find(palette) {
                dock.set_row_height(Side::Right, index, rect.height().max(palette.min_height()));
            }
        }
        for palette in icons {
            dock.put(palette, Target::Column { side: Side::Right, beside: None });
        }
        Self::rejoin_old_tabs(&mut dock);
        for palette in PALETTES {
            if dock.has(palette) || dock.is_closed(palette) || model.is_closed(palette) || palette.optional() {
                continue;
            }
            match model.find(palette) {
                Some((Holder::Top, _)) => dock.put(palette, Target::Top),
                Some((Holder::Bottom, _)) => dock.put(palette, Target::Bottom),
                Some((Holder::Column(side, _), _)) => dock.put(
                    palette,
                    Target::Column { side, beside: None },
                ),
                _ => dock.put(palette, Target::Column { side: Side::Right, beside: None }),
            }
        }
        Some(dock)
    }

    /// Puts every palette `dock` lacks (and did not close for good) that
    /// was a tab of another palette in Sue Paint 0.0.75 back as a tab of
    /// that palette (or into its icon's group).
    fn rejoin_old_tabs(dock: &mut Dock) {
        for palette in PALETTES {
            let Some(host) = palette.old_host() else {
                continue;
            };
            if dock.has(palette) || dock.is_closed(palette) {
                continue;
            }
            if dock.find(host).is_some() {
                dock.put(
                    palette,
                    Target::Join {
                        anchor: host,
                        before: false,
                    },
                );
                dock.choose(host);
            } else if dock.iconized.contains(&host) {
                dock.join_icon(palette, host);
            }
        }
    }

    /// Hide All Palettes, and Show All Palettes while they are hidden:
    /// hiding keeps the palettes and the dock exactly as they are and
    /// leaves only the command bar; showing puts that back.
    pub(crate) fn toggle_hide_all(&mut self) {
        if let Some((panels, dock)) = self.hidden_all.take() {
            self.panels = panels;
            self.dock = dock;
            // Shown again: nothing counts as newly shown.
            self.panels_seen = panels;
            return;
        }
        self.hidden_all = Some((self.panels, self.dock.clone()));
        let command_bar = self.panels.command_bar;
        self.panels = Panels {
            command_bar,
            tool: false,
            sub_tool: false,
            tool_property: false,
            brush_size: false,
            color: false,
            color_set: false,
            navigator: false,
            layer: false,
            timeline: false,
        };
        for palette in PALETTES {
            if !matches!(palette, Palette::CommandBar | Palette::Canvas) {
                self.dock.remove(palette);
            }
        }
        self.dock.popped = None;
        self.dock.menu = None;
    }

    /// Shows `palette`, or hides it for good when it shows.
    pub(crate) fn toggle_palette(&mut self, palette: Palette) {
        if self.palette_showing(palette) {
            self.close_palette(palette);
        } else {
            self.show_palette(palette);
        }
    }

    /// Turns `palette`'s switch in [`Panels`] on or off, if it has one.
    fn set_switch(&mut self, palette: Palette, on: bool) {
        let panels = &mut self.panels;
        match palette {
            Palette::CommandBar => panels.command_bar = on,
            Palette::Tools => panels.tool = on,
            Palette::SubTool => panels.sub_tool = on,
            Palette::ToolProperty => panels.tool_property = on,
            Palette::BrushSize => panels.brush_size = on,
            Palette::Color => panels.color = on,
            Palette::ColorSet => panels.color_set = on,
            Palette::Navigator => panels.navigator = on,
            Palette::Layer => panels.layer = on,
            Palette::Timeline => panels.timeline = on,
            _ => {}
        }
    }

    /// Puts `palette`, which the layout lacks, where the style in use has
    /// it: as a tab of a palette its group there shares, else in a column
    /// on the same side, the same row, floating where it floats, or as an
    /// icon; a palette the style does not place floats over the canvas.
    fn place_as_style(&mut self, palette: Palette) {
        let model = self.style_layout();
        self.dock.remove(palette);
        let mates: Vec<Palette> = match model.find(palette) {
            Some((holder, index)) => {
                let groups = match holder {
                    Holder::Column(side, column) | Holder::WorkspaceRow(side, column) => {
                        let columns = match side {
                            Side::Left => &model.left,
                            Side::Right => &model.right,
                        };
                        columns.get(column).map(|column| &column.groups)
                    }
                    Holder::Top => Some(&model.top),
                    Holder::Bottom => Some(&model.bottom),
                };
                groups
                    .and_then(|groups| groups.get(index))
                    .map(|group| group.tabs.clone())
                    .unwrap_or_default()
            }
            None => Vec::new(),
        };
        if let Some(anchor) = mates
            .iter()
            .copied()
            .find(|mate| *mate != palette && self.dock.find(*mate).is_some())
        {
            self.dock.put(
                palette,
                Target::Join {
                    anchor,
                    before: false,
                },
            );
            return;
        }
        match model.find(palette) {
            Some((Holder::Column(side, _) | Holder::WorkspaceRow(side, _), _)) => self.dock.put(
                palette,
                Target::Column { side, beside: None },
            ),
            Some((Holder::Top, _)) => self.dock.put(palette, Target::Top),
            Some((Holder::Bottom, _)) => self.dock.put(palette, Target::Bottom),
            None if model.iconized.contains(&palette) => self.dock.put(
                palette,
                Target::Column { side: Side::Right, beside: None },
            ),
            None => self.dock.put(
                palette,
                Target::Column { side: Side::Right, beside: None },
            ),
        }
    }

    /// Rolls a floating `palette` up to its header, or down again.
    pub(crate) fn roll(&mut self, palette: Palette, up: bool) {
        self.dock.rolled.retain(|found| *found != palette);
        if up {
            self.dock.rolled.push(palette);
        }
    }

}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Pos2;
    use sue_wm::dock::GROUP_INSET;
    use sue_wm::dock::Target;

    fn all(_: Palette) -> bool {
        true
    }

    fn body() -> Rect {
        Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0))
    }

    #[test]
    fn the_default_is_a_vertical_strip_of_full_width_rows_and_canvas() {
        let dock = Dock::default();
        let laid = dock.layout_vertical_strip(body(), &all, 0.0);
        assert!(laid.workspace);
        assert!(laid.scroll_max > 0.0);
        assert_eq!(dock.left.len(), 3);
        assert_eq!(dock.right.len(), 2);
        assert_eq!(laid.columns.len(), 5);
        assert!(laid.center.width() > body().width() - 2.0 * GROUP_INSET - 1.0);

        let rect = |palette| {
            laid.docked()
                .find(|(found, _)| *found == palette)
                .unwrap()
                .1
        };
        // Windows in one rotated Niri column share a horizontal row.
        assert!((rect(Palette::Tools).center().y - rect(Palette::QuickAccess).center().y).abs() < 1.0);
        assert!(rect(Palette::Tools).right() < rect(Palette::QuickAccess).left());
        assert!((rect(Palette::SubTool).center().y - rect(Palette::Color).center().y).abs() < 1.0);
        assert!(rect(Palette::SubTool).right() < rect(Palette::ToolProperty).left());
        // Each row is vertically distinct; the canvas is a tile of the third.
        assert!(laid.columns[0].2.bottom() < laid.columns[1].2.top());
        assert!(laid.columns[1].2.bottom() < laid.columns[2].2.top());
        assert!(laid.columns[2].2.contains_rect(laid.center));
        assert!(laid.columns[2].2.bottom() < laid.columns[3].2.top());
        assert!(laid.columns[3].2.bottom() < laid.columns[4].2.top());
        // One scroll offset moves every row and the canvas by the same amount.
        let scrolled = dock.layout_vertical_strip(body(), &all, 100.0);
        assert!((scrolled.center.top() - laid.center.top() + 100.0).abs() < 1.0);
        assert!((scrolled.columns[0].2.top() - laid.columns[0].2.top() + 100.0).abs() < 1.0);
    }

    #[test]
    fn sides_fold_into_icons_and_close_and_come_back() {
        let mut dock = Dock::default();
        let open = dock.layout(body(), &all, 0.0);
        dock.folded[1] = true;
        let laid = dock.layout(body(), &all, 0.0);
        assert!(laid.icons.contains(&Palette::Navigator));
        assert!(!laid.docked().any(|(p, _)| p == Palette::Layer));
        dock.folded[0] = true;
        let laid = dock.layout(body(), &all, 0.0);
        assert!(
            laid.docked().any(|(p, _)| p == Palette::Tools),
            "the tools stay"
        );
        assert!(laid.left_icons.contains(&Palette::SubTool));
        dock.hidden = [true; 2];
        let back = Dock::from_lines(&dock.to_lines()).unwrap();
        assert_eq!((back.folded, back.hidden), ([true; 2], [true; 2]));
        dock.hidden = [false; 2];
        dock.folded = [false; 2];
        assert_eq!(dock.layout(body(), &all, 0.0), open);
    }


}
