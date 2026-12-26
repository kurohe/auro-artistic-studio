//! The Sue Paint studio: its state between frames, the commands behind the
//! menus and shortcuts, and the applet the shell runs.
//!
//! The studio keeps no picture of its own (backbone rule 1). Every open
//! canvas tab is a picture entity in the shared arena; the studio holds its
//! view, its screen image ([`Compositor`]), the current layer and the
//! selection. Pictures appear as tabs as soon as they exist in the arena,
//! from a New dialog, an opened file, a loaded project or a redo.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use egui::{Pos2, Rect, vec2};
use sue_core::{Arena, EntityId, PixelFormat, RasterTile2D, ReversibleTransaction, Value};

use sue_model::picture::{self, LayerKind};
use sue_wm::{AppletContext, AppletId, ArenaEdit, Menu, MenuBar};

use crate::color::{self, History};
use crate::composite::Compositor;
use crate::dialogs::Dialog;
use crate::doc::{self};
use crate::select::{Selection};
use crate::tools::Toolbox;
use crate::view::View;

#[path = "manage_applet.rs"]
mod applet;
#[path = "../materials/manage_assets.rs"]
mod assets;
pub(crate) use assets::{FILE_OBJECT, THEME_DENSITY};
#[path = "../files/manage_clipboard.rs"]
mod clipboard;
#[path = "manage_edit.rs"]
mod edit;
#[path = "../files/manage_exports.rs"]
pub(crate) mod exports;
#[path = "../files/manage_files.rs"]
mod files;
#[path = "../comic/manage_frame.rs"]
mod frame;
#[path = "manage_gesture.rs"]
mod gesture;
pub(crate) use gesture::Gesture;
#[path = "import_many.rs"]
pub(crate) mod import_many;
#[path = "../layers/manage_layers.rs"]
mod layers;
pub(crate) use layers::ASK_DELETE_FOLDERS;
#[path = "../materials/manage_materials_2.rs"]
mod materials;
#[path = "manage_media.rs"]
mod media;
#[path = "../rulers/manage_rulers.rs"]
mod rulers;
#[path = "../selection/manage_selection_mode.rs"]
mod selection_mode;
#[path = "../files/manage_saving.rs"]
mod saving;
#[path = "../materials/manage_texture_box.rs"]
mod texture_box;
pub(crate) use texture_box::{TextureBox, TextureTile};
#[path = "../layers/lift_layer_pixels.rs"]
pub(crate) mod lift;
#[path = "../three_d/manage_three.rs"]
mod three;
#[path = "../three_d/draw_3d_preview.rs"]
mod three_preview;

#[path = "track_open_documents.rs"]
mod track_open_documents;
use track_open_documents::has_extension;
pub(crate) use track_open_documents::opens;
pub use track_open_documents::last_stroke;
pub(crate) use track_open_documents::saw_view;
pub use track_open_documents::last_view;
pub use track_open_documents::probe_canvas;
pub use track_open_documents::canvas_probed;
pub(crate) use track_open_documents::probe_with;
pub(crate) use track_open_documents::texture_key;
pub(crate) use track_open_documents::me_id;
pub use track_open_documents::mirror;
pub(crate) use track_open_documents::to_rgba;

/// Fingers on the canvas since the first came down: whether, when they
/// lift, it was a tap of two (undo) or three (redo) fingers.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TouchTap {
    /// When the first finger came down.
    pub began: f64,
    /// The most fingers down at once.
    pub most: usize,
    /// How far the fingers moved, in points.
    pub travel: f32,
    /// The view's zoom and pan when they came down: a pinch or a drag
    /// changes them, and is no tap.
    pub view: (f32, egui::Vec2),
}

/// The applet id.
pub const ID: &str = "sue-paint";

/// The picture files Sue Paint opens as canvases.
const OPENS: &[&str] = &[
    "clip", "png", "jpg", "jpeg", "jxl", "psd", "psb", "webp", "tif", "tiff", "bmp", "gif", "tga",
    "qoi", "ico", "ppm", "pgm", "pbm", "pnm", "pam",
];

/// The brush files Sue Paint makes sub tools of when one is handed to
/// Sue. A picture can be a brush tip too, but handed to Sue it is a
/// picture; the Tool Group palette imports it as a brush.
const BRUSHES: &[&str] = &["abr", "gbr", "gih"];

/// The sound files that go on the timeline.
const SOUNDS: &[&str] = &["wav", "flac", "mp3", "ogg", "aif", "aiff", "m4a"];

/// One open canvas tab.
#[derive(Debug)]
pub(crate) struct Doc {
    pub picture: EntityId,
    pub view: View,
    pub compositor: Compositor,
    pub layer: Option<EntityId>,
    /// The animation frame shown (from 0).
    pub frame: u32,
    /// The animation folder (timeline track) being edited.
    pub track: usize,
    /// Playing since then, from that frame.
    pub playing: Option<(sue_platform::time::Instant, u32)>,
    /// Strokes follow the special and symmetrical rulers (Snap to Special
    /// Ruler).
    pub ruler_on: bool,
    /// Strokes that start near a curve, figure or pen ruler follow it
    /// (Snap to Ruler).
    pub snap_ruler: bool,
    /// The rulers show, and strokes follow them (Show Ruler).
    pub show_rulers: bool,
    /// Layers picked with the current one (Ctrl+click), for Merge
    /// Selected Layers.
    pub picked: Vec<EntityId>,
    pub selection: Option<Selection>,
    pub last_selection: Option<Selection>,
    pub edges: Option<Vec<[[f32; 2]; 2]>>,
    /// The window of its own this canvas shows in, by the number its
    /// view is named with (`None`: a tab of the canvas column).
    pub window: Option<u64>,
}

/// Which palettes show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools, reason = "one switch per palette")]
pub(crate) struct Panels {
    pub command_bar: bool,
    pub tool: bool,
    pub sub_tool: bool,
    pub tool_property: bool,
    pub brush_size: bool,
    pub color: bool,
    pub color_set: bool,
    pub navigator: bool,
    pub layer: bool,
    pub timeline: bool,
}

impl Default for Panels {
    fn default() -> Self {
        Self {
            command_bar: true,
            tool: true,
            sub_tool: true,
            tool_property: true,
            brush_size: true,
            color: true,
            color_set: true,
            navigator: true,
            layer: true,
            timeline: true,
        }
    }
}

/// A slider dragging a property: it changes in place and becomes one undo
/// step when the drag ends.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LiveProperty {
    pub id: EntityId,
    pub key: String,
    pub old: Option<Value>,
}

/// Pixels copied from a layer and where they came from.
#[derive(Clone, Debug)]
pub(crate) struct Clip {
    pub raster: RasterTile2D,
    pub origin: [u32; 2],
}

/// Sue Paint.
pub struct SuePaint {
    pub(crate) toolbox: Toolbox,
    pub(crate) main: [u8; 3],
    pub(crate) sub: [u8; 3],
    pub(crate) sub_active: bool,
    /// Painting with the transparent color: brushes erase (CSP's C).
    pub(crate) transparent: bool,
    /// The menu bar and command bar are hidden (CSP's Shift+Tab).
    pub(crate) menus_hidden: bool,
    /// The palettes that are panels of the Hub's Home, not in this page's
    /// dock.
    pub(crate) hub_palettes: Vec<crate::dock::Palette>,
    /// The palettes without a switch of their own that were asked for
    /// (Window menu, a command) and so are panels of the Hub.
    pub(crate) hub_extra: Vec<crate::dock::Palette>,
    /// The palettes the studio's layout shows were put in the Hub already.
    pub(crate) hub_seeded: bool,
    /// The studio's windows (palettes and canvases) are out on the Hub:
    /// they stay hidden until a project opens, New makes a canvas or the
    /// Window menu shows one.
    pub(crate) studio_shown: bool,
    /// Palettes the Window menu showed while the rest of the studio was
    /// still hidden: only these are out on the Hub until it is shown.
    pub(crate) hub_pending: Vec<crate::dock::Palette>,
    /// The last egui frame the Hub ran the studio's upkeep in, so it runs
    /// once a frame however many of Sue Paint's panels the Hub draws.
    pub(crate) hub_frame_nr: Option<u64>,
    /// The canvases the Hub already gave a window, so one the person
    /// docked back is not thrown out again.
    pub(crate) hub_floated: Vec<EntityId>,
    /// Where the palettes are docked, floating or collapsed.
    pub(crate) dock: crate::dock::Dock,
    /// The Sub View's reference pictures.
    pub(crate) sub_view: crate::subview::SubView,
    /// The Selection tool's layer while a selection is being drawn with the
    /// Figure and brush tools, until Confirm selection.
    pub(crate) selection_session: Option<EntityId>,
    /// The outlines round what is painted on that layer, as vector lines
    /// (layer pixels), and the stamp of the pixels they were traced from.
    pub(crate) sketch_edges: Option<(u64, Vec<sue_draw::FittedLine>)>,
    /// Confirm selection was pressed; the next frame does it.
    pub(crate) selection_confirm: bool,
    /// The confirmed selection in the transform box.
    pub(crate) selection_lift: Option<selection_mode::SelectionLift>,
    /// The color sets.
    pub(crate) color_sets: crate::colorsets::ColorSets,
    /// The color set's settings menu is open.
    pub(crate) set_menu: bool,
    /// What the color palettes keep between frames: the Color Slider's
    /// mode, the Color Set's menu and the swatch being dragged.
    pub(crate) color_ui: crate::colorsets::ColorUi,
    /// Navigator or Sub View.
    pub(crate) nav_tab: u8,
    /// Each picture's version when last saved or opened, for the tabs'
    /// modified dot.
    pub(crate) clean: HashMap<EntityId, u64>,
    /// Where in the undo history each picture was last saved or opened
    /// (File, Revert goes back there).
    pub(crate) saved_at: HashMap<EntityId, sue_core::NodeId>,
    /// The `.clip` file each picture was opened from or saved to (Save
    /// writes it again).
    pub(crate) clip_paths: HashMap<EntityId, PathBuf>,
    /// Where Save writes each canvas that does not go in the project: a
    /// `.clip` or a flat picture it was opened from.
    pub(crate) save_targets: HashMap<EntityId, saving::SaveTarget>,
    /// The question Save is asking, if any.
    pub(crate) save_ask: Option<saving::SaveAsk>,
    /// The part of the active picture on screen, `[x0, y0, x1, y1]`, and
    /// the picture pixels a side one screen pixel spans there (see
    /// `composite::view_step`), as of the last frame.
    pub(crate) on_screen: ([u32; 4], u32),
    /// The pictures opened or saved lately, newest first (File, Open
    /// Recent), from the work Sue remembers.
    pub(crate) recent_files: Vec<PathBuf>,
    /// The revision of the work Sue remembers they were read at.
    pub(crate) recent_seen: Option<u64>,
    /// The Auto Actions palette's actions.
    pub(crate) auto: crate::extras::AutoActions,
    /// The Item Bank's sub tools.
    pub(crate) item_bank: Vec<crate::extras::Item>,
    /// The registered workspaces.
    pub(crate) workspaces: Vec<crate::extras::Workspace>,
    /// The workspace Reset to Default goes back to, once people chose one
    /// (Use Current Workspace as Default).
    pub(crate) default_workspace: Option<crate::extras::Workspace>,
    /// Canvas presets registered in the New dialog.
    pub(crate) canvas_presets: Vec<crate::dialogs::CanvasPreset>,
    /// Every open canvas shows at once, side by side (Window, Canvas,
    /// Tile).
    pub(crate) tiled: bool,
    /// How pictures go on paper (File, Print Settings).
    pub(crate) print: crate::print::PrintSettings,
    /// The command bar's buttons (Command Bar Settings).
    pub(crate) bar: crate::bar_items::Bar,
    /// Quick Access's sets of buttons.
    pub(crate) quick_access: crate::bar_items::QuickAccess,
    /// The bars' popovers and the button being dragged.
    pub(crate) bar_ui: crate::bar_items::BarUi,
    /// Rulers along the canvas's top and left (View, Ruler Bar).
    pub(crate) ruler_bar: bool,
    /// The canvas's scrollbars show (View, Scroll Bar).
    pub(crate) scroll_bars: bool,
    /// The pointer is down on the canvas.
    pub(crate) drawing: bool,
    /// Edit, Advanced Fill's settings, kept between uses.
    pub(crate) advanced_fill: crate::dialogs::AdvancedFill,
    /// `display.interface` as the rice has it (for the Interface menu).
    pub(crate) interface: String,
    /// Strokes near a grid line follow it (View, Snap to Grid).
    pub(crate) snap_grid: bool,
    /// Screen tone layers are tinted (View, Tone Area).
    pub(crate) tone_area: bool,
    /// The View menu's safety margin, vector paths and playback rate.
    pub(crate) view_marks: crate::commands::ViewMarks,
    /// The picture shows as printed (View, Color Profile, Preview).
    pub(crate) proof_on: bool,
    /// Which of [`crate::proof::PROFILES`].
    pub(crate) proof_profile: usize,
    /// The proofed picture and the version and profile it was made for.
    pub(crate) proof_cache: Option<(u64, usize, Vec<u8>)>,
    /// The tone area mask and the version it was made for.
    pub(crate) tone_cache: Option<(u64, [u32; 2], Vec<u8>)>,
    /// The layout the studio was last drawn in, to lay the palettes out
    /// again when it changes.
    pub(crate) laid_for: Option<sue_platform::FormFactor>,
    /// The desktop's palette layout, kept while a tablet layout shows.
    pub(crate) desk_dock: Option<crate::dock::Dock>,
    /// The Window menu's palettes as the dock last drew them, so a palette
    /// shown again comes to the front of its tabs.
    pub(crate) panels_seen: Panels,
    /// The palette layout as last written to the data folder, and since
    /// when (in the input's seconds) it differs, to write it again.
    pub(crate) layout_kept: Vec<String>,
    pub(crate) layout_changed: Option<f64>,
    /// The fingers on the canvas: each touch's id and where it is.
    pub(crate) touches: Vec<(u64, Pos2)>,
    /// A touch gesture in progress: when it began, the most fingers it had
    /// and how far they moved, for two- and three-finger taps.
    pub(crate) touch_gesture: Option<TouchTap>,
    pub(crate) hue: f32,
    pub(crate) recent: History,
    pub(crate) docs: Vec<Doc>,
    pub(crate) active: usize,
    pub(crate) closed: HashSet<EntityId>,
    pub(crate) menus: Vec<Menu>,
    /// When to build the menus again, in another language.
    pub(crate) language: sue_lang::Watch,
    /// The shortcuts as Settings has them, for the menus and the shell.
    pub(crate) bound: sue_wm::shortcuts::Bound,
    /// The key each command palette entry shows, as Settings has it, and
    /// the settings' revision it was read at.
    pub(crate) palette_keys: (Option<u64>, Vec<(String, String)>),
    pub(crate) menubar: MenuBar,
    pub(crate) dialog: Option<Dialog>,
    /// The color popup, while it is open.
    pub(crate) color_picking: Option<crate::dialogs::ColorPicking>,
    /// The last press on the Ruler tool and when it was: a press close by
    /// in time is the second of a double-click.
    pub(crate) last_ruler_click: Option<(std::time::Instant, egui::Pos2)>,
    pub(crate) gesture: Option<Gesture>,
    /// Puppet warp, while it is on.
    pub(crate) warp: Option<WarpSession>,
    /// The points of a curve ruler being placed (picture pixels).
    pub(crate) curve_points: Vec<[f32; 2]>,
    /// A command a palette asked for, run when the palette has a context.
    pub(crate) pending_command: Option<&'static str>,
    /// Effect line settings changed in Tool Property, to draw again.
    pub(crate) pending_effect: Option<(EntityId, crate::manga::EffectLines)>,
    /// The Transform launcher shows under a transform's box.
    pub(crate) transform_launcher: bool,
    /// The Text launcher shows under the current text layer.
    pub(crate) text_launcher: bool,
    /// The Object launcher shows under the current layer's drawing with
    /// the Operation tool.
    pub(crate) object_launcher: bool,
    /// Where the Object launcher's layer has its drawing: the layer, its
    /// revision, and the picture pixels it covers (none when empty).
    pub(crate) object_bounds: Option<(EntityId, u64, Option<[f32; 4]>)>,
    /// How Export Webtoon cuts and scales the picture.
    pub(crate) webtoon: (u32, u32),
    /// The timeline drives what shows (Enable Timeline).
    pub(crate) timeline_on: bool,
    /// The timeline's sound mixed, and what it was mixed from.
    pub(crate) audio_mix: Option<(u64, sue_core::Shared<sue_core::PCMFloat1D>)>,
    /// The lap of playback the sound was started for (`None` while
    /// stopped).
    pub(crate) audio_lap: Option<i64>,
    /// An audio clip being dragged in the timeline: its track, where the
    /// drag began (frame) and the clip's start then.
    pub(crate) audio_drag: Option<(usize, i64, i64)>,
    /// Where the Timeline palette looks: its zoom, the first frame at its
    /// left and how far its tracks are scrolled.
    pub(crate) timeline_view: crate::panels::timeline::TimelineView,
    /// What the Timeline palette keeps besides its view: the frames
    /// picked, its clipboard, export settings waiting for their file,
    /// the thumbnail size and time unit, and the drags under way.
    pub(crate) anim_ui: crate::panels::timeline::AnimUi,
    /// A 3D layer's view being changed in Tool Property, and its view and
    /// pixels from before.
    pub(crate) view3d_before: Option<(EntityId, crate::three::View3D, Vec<u8>)>,
    /// A 3D layer view Tool Property asked for this frame, and whether its
    /// slider was let go.
    pub(crate) pending_view3d: Option<(EntityId, crate::three::View3D)>,
    pub(crate) view3d_release: bool,
    /// The drawing figure's joint picked to pose.
    pub(crate) figure_joint: Option<usize>,
    /// Posing keeps every joint within what a body can do.
    pub(crate) figure_limits: bool,
    /// A figure's pose being changed in Tool Property, its pose and pixels
    /// from before; the pose asked for this frame; and whether it is let go.
    pub(crate) pose_before: Option<(EntityId, crate::figure::Pose, Vec<u8>)>,
    pub(crate) pending_pose: Option<(EntityId, crate::figure::Pose)>,
    pub(crate) pose_release: bool,
    /// A 3D layer and its model as they were before a drag of Tool
    /// Property or the canvas changed them in place, to record the drag
    /// as one step when it is let go.
    pub(crate) three_draft: Option<crate::studio::three::Draft3d>,
    /// The 3D layer the GPU is drawing while it is dragged.
    pub(crate) live_3d: Option<sue_core::EntityId>,
    /// The object placement and the body shape Tool Property asked for
    /// this frame, shown at once and kept when let go.
    pub(crate) pending_place: Option<(EntityId, crate::three::Placement)>,
    /// How Tool Property asked an imported model to look this frame:
    /// properties of its model (its colors, morph targets and limits).
    pub(crate) pending_look: Option<(EntityId, Vec<(&'static str, sue_core::Value)>)>,
    /// A camera being set up and not keyed yet: its folder, the frame and
    /// where it stands.
    pub(crate) camera_pending: Option<(EntityId, u32, crate::camera::Camera)>,
    /// One camera value being set in Tool Property and not keyed yet:
    /// its folder, the frame, the value's channel and what it is set to.
    pub(crate) camera_value: Option<(EntityId, u32, &'static str, f64)>,
    /// Edit Layers with Active Keyframes: a layer whose keyframes are on
    /// takes strokes, drawn where they show.
    pub(crate) edit_keyed: bool,
    /// The Material palette: the kind it shows (0 all, then by the kinds
    /// registered) and the material picked, by name.
    pub(crate) material_kind: u8,
    pub(crate) material_pick: Option<String>,
    /// Material thumbnails, by a hash of the material.
    pub(crate) material_thumbs: HashMap<u64, Vec<u8>>,
    /// What the Information, Item Bank, Auto Action, Sub View and
    /// Material palettes keep besides the fields above (their options,
    /// kept pictures, sets and filters).
    pub(crate) extras: crate::extras::Extras,
    /// The kinds of material, registered at start.
    pub(crate) material_kinds: crate::materials::MaterialKinds,
    /// The Hub's Materials place (drawn by `hub_ui`), and the old cache
    /// it clears once.
    pub(crate) hub: crate::hub::MaterialsPlace,
    /// The New canvas page of phones and tablets.
    pub(crate) new_canvas: crate::mobile::NewCanvas,
    /// The canvas shows without its tabs and status strip (Simple Mode).
    pub(crate) bare: bool,
    /// Studio Mode's fullscreen and modifier keys.
    pub(crate) touch: crate::studio_mode::Touch,
    /// Each recording picture's compositor version at its last timelapse
    /// frame, the version it is waiting to settle on, and its next frame
    /// number.
    pub(crate) timelapse: HashMap<EntityId, (u64, u64, usize)>,
    /// How the timelapse being exported is laid out.
    pub(crate) timelapse_export: crate::timelapse::Export,
    /// Scale/Rotate or Free Transform, while it is on.
    pub(crate) transform: Option<crate::transform_ui::TransformSession>,
    /// Words being typed on the canvas with the Text tool.
    pub(crate) typing: Option<crate::lettering::Typing>,
    /// The keys held this frame (Shift frees a transform's aspect).
    pub(crate) modifiers: egui::Modifiers,
    /// Onion skin shows the cels around the current frame.
    pub(crate) onion: bool,
    /// The light table shows (Enable Light Table).
    pub(crate) light_table: bool,
    /// How much the light table's layers show, 0 to 1.
    pub(crate) light_opacity: f32,
    /// The light table's layers show in one color (Color mode).
    pub(crate) light_color: bool,
    /// The cel's own light table shows (Show cel-specific light table).
    pub(crate) light_cel: bool,
    /// The general light table shows on every cel (Show general light
    /// table).
    pub(crate) light_general: bool,
    /// How much the general light table's layers show, 0 to 1.
    pub(crate) general_opacity: f32,
    /// The opacity slider sets the general light table's (Switch opacity
    /// target); else the cel's.
    pub(crate) opacity_general: bool,
    /// Dragging on the canvas moves the light table's layers (Light table
    /// tool).
    pub(crate) light_tool: bool,
    /// The one color the light table's layers show in while Color mode is
    /// on (Change layer color).
    pub(crate) light_tint: [u8; 3],
    /// Copy stamp: where Alt and click set it to copy from, and how far
    /// from the brush that is once a stroke starts (picture pixels).
    pub(crate) stamp: Option<([f32; 2], Option<[f32; 2]>)>,
    /// The cel kept as the one being drawn whatever the frame (Lock
    /// current animation cel as editing target).
    pub(crate) cel_lock: Option<sue_core::EntityId>,
    /// The layer being dragged in the Layer palette.
    pub(crate) layer_drag: Option<EntityId>,
    /// Playback starts over at the end.
    pub(crate) looping: bool,
    /// How hard the window's touch presses (its force, through the pen
    /// pressure curve) while it is down: a stroke drawn from the
    /// pointer's events alone takes it.
    pub(crate) pressure: Option<f32>,
    /// The pen pressure curve every tool uses (Pen Pressure Settings).
    pub(crate) pen_curve: sue_model::Response,
    /// The hint about fitting pen pressure was given (once a run).
    /// The pen's eraser end picks the Eraser, and turning the pen back the
    /// tool before (Clip Studio Paint).
    pub(crate) eraser_end: crate::tools::EraserEnd,
    pub(crate) panels: Panels,
    pub(crate) set_tab: u8,
    pub(crate) tool_tab: u8,
    pub(crate) layer_tab: u8,
    pub(crate) renaming: Option<(EntityId, String)>,
    pub(crate) live: Option<LiveProperty>,
    pub(crate) grid: bool,
    pub(crate) pixel_grid: bool,
    pub(crate) show_selection: bool,
    pub(crate) clipboard: Option<Clip>,
    pub(crate) hex: String,
    pub(crate) viewport: Rect,
    pub(crate) pointer: Option<Pos2>,
    pub(crate) thumbs: HashMap<EntityId, (u64, Vec<u8>, [u32; 2])>,
    pub(crate) preview: Option<(u64, Vec<u8>)>,
    /// Each sub tool's sample stroke for the Sub Tool list, by its tip.
    pub(crate) sub_previews: std::collections::HashMap<u64, Vec<u8>>,
    pub(crate) last_dir: Option<PathBuf>,
    /// An encoded export waiting for the save dialog to say where it goes.
    pub(crate) pending_export: Option<Vec<u8>>,
    pub(crate) shown: bool,
    /// The time of the pointer sample being handled and the time between
    /// samples this frame, in seconds.
    pub(crate) clock: (f64, f32),
    /// How far the panels are out of view while the studio comes in or
    /// goes out (0 when all are in place).
    pub(crate) hide: f32,
    /// `true` once the studio is all in and takes input.
    pub(crate) ready: bool,
    /// How opaque the view's ground and picture are, 0 to 1.
    pub(crate) cover: f32,
    /// `true` while the studio is the one the shell shows (not leaving).
    pub(crate) present: bool,
    /// The id of the layout style in use (`sue_paint.layout_style`, as
    /// `layout_style::current` reads it), to follow a change made in
    /// Settings, by the Window menu or by undo.
    pub(crate) layout_style: &'static str,
    /// While Hide All Palettes hides them: the palettes and the dock as
    /// they were, which Show All Palettes puts back exactly.
    pub(crate) hidden_all: Option<(Panels, crate::dock::Dock)>,
    /// A collapsed palette opened from the strip stays open as a tab until
    /// its icon is clicked again (Display palette as tab), instead of
    /// closing on a click elsewhere (Display palette as pop-up).
    pub(crate) strip_as_tab: bool,
    /// The registered workspace last used, checked in Window, Workspace
    /// and named by Reload.
    pub(crate) current_workspace: Option<String>,
    /// Each layout style left this run and its palettes as they were, so
    /// switching styles and back loses nothing even without a data folder.
    pub(crate) kept_styles: Vec<(&'static str, Vec<String>)>,
    /// A Figure line under way between clicks: a Curve to bend, a
    /// Bezier Curve's handles (see `canvas/shape.rs`).
    /// What the modifier keys, the wheel and the right and middle
    /// buttons do on the canvas, read from its file on first use.
    pub(crate) modifier_keys: Option<crate::modifier_keys::ModifierKeys>,
    /// A tool picked by holding its key, to go back from when the key
    /// comes up.
    pub(crate) held_tool: Option<crate::modifier_keys::HeldTool>,
    /// The transform under way was started by Move layer to move the
    /// selected pixels, and ends when the drag does.
    pub(crate) move_lift: bool,
    /// How a turn of the view snaps: its step in degrees (0 turns
    /// freely), and whether Shift snaps it (by that step, else 45).
    pub(crate) turning: (f32, bool),
    /// How transforms, Mesh Transformation and Puppet warp behave: their
    /// Tool Property, kept between one use and the next.
    pub(crate) transform_prefs: crate::transform_ui::TransformPrefs,
    /// Where the Light table tool's centre of rotation is, from the middle
    /// of its box (picture pixels): it goes along when the box moves.
    pub(crate) light_centre: [f32; 2],
    /// The canvas chrome between frames: canvases in windows of their
    /// own, pictures dropped on the canvas, the tab menu.
    pub(crate) chrome: crate::canvas::Chrome,
    /// The frame border panels the Object tool picked last, by layer
    /// and index, for Divide Frame Border Equally and Combine Frames.
    pub(crate) comic_picked: Option<(EntityId, Vec<usize>)>,
    /// What the tool palettes keep between frames: Sub Tool Detail's
    /// category, the naming dialog, the arrangement last kept.
    pub(crate) tool_palettes: crate::panels::ToolPalettes,
    /// What the Layer palette keeps between frames: two panes, the
    /// search, the palette color menu, where its buttons are.
    pub(crate) layer_palette: crate::panels::LayerPalette,
    /// File's export settings dialog, Batch Convert Pictures, and the
    /// file each canvas was last written to (see `studio/files.rs`).
    pub(crate) files: files::Files,
    /// Edit, Pick Screen Color while it waits for the click.
    pub(crate) screen_pick: Option<sue_platform::screen::ScreenPick>,
    /// A screen pick asked for by its command, started on the next frame
    /// (`true` hides Sue's windows while it waits).
    pub(crate) screen_pick_asked: Option<bool>,
    /// The gradient sets, read the first time a gradient map opens.
    pub(crate) gradients: crate::dialogs::GradientLibrary,
    /// The exports running in the background.
    pub(crate) exports: exports::Exports,
    /// Show Edited Cel Only: the cel being drawn shows in its animation
    /// folder in place of the one the frame shows.
    pub(crate) edited_cel_only: bool,
    /// Check Cel Motion or Check Surrounding Cels by Key Input under way.
    pub(crate) cel_peek: Option<crate::panels::timeline::CelPeek>,
    /// The sub tools saved as defaults, the brush shapes registered and
    /// the brush tip picker (`brush_rows`).
    /// The Pictor's Texture box: the picture in it.
    pub(crate) texture_box: TextureBox,
    /// File, New's template, put on the new canvas on the next frame, so
    /// it is a step of that canvas's own history.
    pub(crate) pending_template: Option<String>,
}

/// How the brush engine took a stroke (for the runtime tests).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrokeSeen {
    /// The sub tool's name.
    pub sub: String,
    /// Laid through its paint behaviours (dabs, mixing, pictures,
    /// paper), not as a round tip's coverage.
    pub behaviours: bool,
    /// Kept as a line of a vector layer.
    pub vector: bool,
}

impl Default for SuePaint {
    fn default() -> Self {
        Self {
            toolbox: Toolbox::default(),
            main: [0, 0, 0],
            sub: [255, 255, 255],
            sub_active: false,
            hue: 0.0,
            recent: History::default(),
            saved_at: HashMap::new(),
            clip_paths: HashMap::new(),
            save_targets: HashMap::new(),
            save_ask: None,
            on_screen: ([0, 0, u32::MAX, u32::MAX], 1),
            recent_files: Vec::new(),
            recent_seen: None,
            canvas_presets: Vec::new(),
            auto: crate::extras::AutoActions::default(),
            item_bank: Vec::new(),
            workspaces: Vec::new(),
            default_workspace: None,
            tiled: false,
            print: crate::print::PrintSettings::default(),
            bar: crate::bar_items::Bar::default(),
            quick_access: crate::bar_items::QuickAccess::default(),
            bar_ui: crate::bar_items::BarUi::default(),
            ruler_bar: false,
            scroll_bars: true,
            drawing: false,
            advanced_fill: crate::dialogs::AdvancedFill::default(),
            interface: "auto".to_owned(),
            snap_grid: false,
            tone_area: false,
            view_marks: crate::commands::ViewMarks::default(),
            proof_on: false,
            proof_profile: 0,
            proof_cache: None,
            tone_cache: None,
            laid_for: None,
            desk_dock: None,
            panels_seen: Panels::default(),
            layout_kept: Vec::new(),
            layout_changed: None,
            touches: Vec::new(),
            touch_gesture: None,
            docs: Vec::new(),
            active: 0,
            closed: HashSet::new(),
            menus: crate::menus::menus(),
            language: sue_lang::Watch::default(),
            bound: sue_wm::shortcuts::Bound::default(),
            palette_keys: (None, Vec::new()),
            menubar: MenuBar::new(),
            dialog: None,
            color_picking: None,
            last_ruler_click: None,
            gesture: None,
            warp: None,
            curve_points: Vec::new(),
            pending_effect: None,
            pending_command: None,
            transform_launcher: true,
            text_launcher: true,
            object_launcher: true,
            object_bounds: None,
            webtoon: (1280, 800),
            timeline_on: true,
            audio_mix: None,
            audio_lap: None,
            audio_drag: None,
            timeline_view: crate::panels::timeline::TimelineView::default(),
            anim_ui: crate::panels::timeline::AnimUi::default(),
            camera_pending: None,
            camera_value: None,
            edit_keyed: false,
            view3d_before: None,
            pending_view3d: None,
            figure_joint: None,
            figure_limits: true,
            pose_before: None,
            pending_pose: None,
            pose_release: false,
            three_draft: None,
            live_3d: None,
            pending_place: None,
            pending_look: None,
            view3d_release: false,
            material_kind: 0,
            material_pick: None,
            material_thumbs: HashMap::new(),
            extras: crate::extras::Extras::default(),
            material_kinds: crate::materials::MaterialKinds::builtin(),
            hub: crate::hub::MaterialsPlace::default(),
            new_canvas: crate::mobile::NewCanvas::default(),
            bare: false,
            touch: crate::studio_mode::Touch::default(),
            timelapse: HashMap::new(),
            timelapse_export: crate::timelapse::Export::default(),
            transform: None,
            typing: None,
            modifiers: egui::Modifiers::NONE,
            onion: false,
            light_table: true,
            light_opacity: 0.5,
            light_color: false,
            light_cel: true,
            light_general: false,
            general_opacity: 0.5,
            opacity_general: false,
            light_tool: false,
            light_tint: crate::anim::LIGHT_TABLE_TINT
                .map(|channel| (channel * 255.0).round() as u8),
            stamp: None,
            cel_lock: None,
            layer_drag: None,
            looping: true,
            pressure: None,
            pen_curve: crate::dialogs::DEFAULT_PEN_PRESSURE
                .parse()
                .unwrap_or_default(),
            eraser_end: crate::tools::EraserEnd::default(),
            panels: Panels::default(),
            set_tab: 0,
            tool_tab: 1,
            layer_tab: 0,
            renaming: None,
            live: None,
            grid: false,
            pixel_grid: true,
            show_selection: true,
            clipboard: None,
            hex: color::hex([0, 0, 0]),
            viewport: Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0)),
            pointer: None,
            thumbs: HashMap::new(),
            preview: None,
            sub_previews: std::collections::HashMap::new(),
            last_dir: None,
            transparent: false,
            menus_hidden: false,
            hub_palettes: Vec::new(),
            hub_extra: Vec::new(),
            hub_seeded: false,
            studio_shown: false,
            hub_pending: Vec::new(),
            hub_frame_nr: None,
            hub_floated: Vec::new(),
            dock: crate::dock::Dock::default(),
            sub_view: crate::subview::SubView::default(),
            selection_session: None,
            sketch_edges: None,
            selection_confirm: false,
            selection_lift: None,
            color_sets: crate::colorsets::ColorSets::default(),
            set_menu: false,
            color_ui: crate::colorsets::ColorUi::default(),
            nav_tab: 0,
            clean: HashMap::new(),
            pending_export: None,
            shown: false,
            clock: (0.0, 1.0 / 60.0),
            hide: 0.0,
            ready: true,
            cover: 1.0,
            present: false,
            layout_style: crate::layout_style::SUE_PAINT,
            hidden_all: None,
            strip_as_tab: false,
            current_workspace: None,
            kept_styles: Vec::new(),
            modifier_keys: None,
            held_tool: None,
            move_lift: false,
            turning: (0.0, true),
            transform_prefs: crate::transform_ui::TransformPrefs::default(),
            light_centre: [0.0; 2],
            chrome: crate::canvas::Chrome::default(),
            comic_picked: None,
            tool_palettes: crate::panels::ToolPalettes::default(),
            layer_palette: crate::panels::LayerPalette::default(),
            files: files::Files::default(),
            screen_pick: None,
            screen_pick_asked: None,
            gradients: crate::dialogs::GradientLibrary::default(),
            exports: exports::Exports::default(),
            edited_cel_only: false,
            cel_peek: None,
            texture_box: TextureBox::default(),
            pending_template: None,
        }
    }
}

thread_local! {
    /// The last brush stroke begun on this thread (the one that runs the
    /// studio's frames).
    static LAST_STROKE: std::cell::RefCell<Option<StrokeSeen>> =
        const { std::cell::RefCell::new(None) };
}

/// What the canvas showed of an animation in its last frame: the frame
/// it showed (the playhead's, or another while Check Cel Motion or Check
/// Surrounding Cels shows one) and the cels it hid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewSeen {
    /// The frame shown.
    pub frame: u32,
    /// The cels not shown.
    pub hidden: std::collections::HashSet<EntityId>,
}

thread_local! {
    /// What the canvas last showed of an animation on this thread.
    static LAST_VIEW: std::cell::RefCell<Option<ViewSeen>> =
        const { std::cell::RefCell::new(None) };
}

/// Picture pixels the runtime tests asked the canvas to read as it shows
/// them, and the screen colors it read there in its last frame.
type Probe = (Vec<[u32; 2]>, Vec<Option<[u8; 4]>>);

thread_local! {
    /// What the canvas is asked to read, and read (see [`probe_canvas`]).
    static CANVAS_PROBE: std::cell::RefCell<Probe> =
        const { std::cell::RefCell::new((Vec::new(), Vec::new())) };
}

impl std::fmt::Debug for SuePaint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct(&tr!("suepaint"))
            .field("tool", &self.toolbox.tool())
            .field("docs", &self.docs.len())
            .finish_non_exhaustive()
    }
}

/// Puppet warp on one layer: its pixels from before, the pins, and what
/// the preview last showed.
#[derive(Clone, Debug)]
pub(crate) struct WarpSession {
    pub layer: EntityId,
    pub size: [u32; 2],
    pub before: Vec<u8>,
    pub pins: Vec<crate::warp::Pin>,
    pub shown: Vec<crate::warp::Pin>,
    /// The layer's offset in the picture.
    pub offset: [i64; 2],
    /// The settings the preview last showed.
    pub shown_settings: Option<crate::warp::PuppetSettings>,
    /// The mesh's triangles as the pins bend them, for Show mesh.
    pub mesh: Vec<crate::warp::Triangle>,
    /// The undo step's name: the menu item that started it (Puppet Warp
    /// or Mesh Transformation).
    pub label: String,
}

/// The settings section Sue Paint's shortcuts live in.
pub(crate) const KEYS_SECTION: &str = "sue_paint_keys";

pub(crate) use crate::commands::shortcut_table;
pub use exports::{export_at_once, hold_export_starts, hold_exports_to};
pub(crate) use files::export_dir;

#[cfg(test)]
#[path = "test_studio.rs"]
mod tests;
