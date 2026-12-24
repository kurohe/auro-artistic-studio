#![doc = include_str!("icon_rules.md")]

#[path = "cache_icon_textures.rs"]
mod cache;
#[path = "fit_icons_to_pixels.rs"]
pub mod fit;
#[path = "packs/replace_icons_with_packs.rs"]
pub mod pack;
#[path = "read_path_data.rs"]
pub mod path;
#[path = "fill_outlines_smoothly.rs"]
pub mod raster;
#[path = "draw_contact_sheet.rs"]
pub mod sheet;
#[path = "stroke_lines_into_polygons.rs"]
pub mod stroke;
#[path = "write_icons_as_svg.rs"]
mod svg;
#[path = "load_tabler_icons.rs"]
mod tabler;

use egui::{Color32, Painter, Rect, pos2, vec2};

pub use cache::cached;
pub use svg::svg;

/// What every icon draws now that the hand-drawn art is gone: a plain
/// square, so that icon-only buttons can still be seen.
const PLACEHOLDER: Art = Art {
    keyline: Keyline::Square,
    line: &[Part::Stroke("M3.75 3.75 H20.25 V20.25 H3.75 Z")],
    solid: &[],
};

/// The same for an icon with a solid twin, so that it keeps one.
const PLACEHOLDER_SOLID: Art = Art {
    solid: PLACEHOLDER.line,
    ..PLACEHOLDER
};

/// Makes [`Icon`], the list of all of them, their names and their art
/// from one table, so that a new icon is one line.
macro_rules! icons {
    ($( $(#[$about:meta])* $icon:ident = $name:literal => $art:expr, )*) => {
        /// Every icon Sue draws. The doc comment of each is the written
        /// description it was drawn from.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Icon {
            $( $(#[$about])* $icon, )*
        }

        impl Icon {
            /// Every icon, in the order of the table.
            pub const ALL: &'static [Self] = &[ $( Self::$icon, )* ];

            /// Its name as a string, such as `layer-new`.
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self {
                    $( Self::$icon => $name, )*
                }
            }

            /// Its drawing.
            #[must_use]
            pub const fn art(self) -> &'static Art {
                match self {
                    $( Self::$icon => &$art, )*
                }
            }
        }
    };
}

icons! {
    /// A gear: a toothed wheel with a round hole in its middle. Settings.
    Settings = "settings" => PLACEHOLDER,
    /// A magnifier: a round lens with a short handle down to the right.
    /// Search.
    Search = "search" => PLACEHOLDER,
    /// A closed folder seen from the front: a box with a tab on its top
    /// left. A folder of files.
    Folder = "folder" => PLACEHOLDER,
    /// A bin: a can with a lid, a handle on the lid and two ribs. Delete.
    Delete = "delete" => PLACEHOLDER,
    /// A ring with a small letter i in it: a stem under a solid dot.
    /// Information about something.
    Info = "info" => PLACEHOLDER,
    /// A round paint brush lying from the top right down to the bottom
    /// left: a handle, and a solid pointed tuft of bristles. The brush
    /// tool.
    ToolBrush = "tool-brush" => PLACEHOLDER,
    /// A framed picture of two hills under a solid round sun. An image.
    Picture = "picture" => PLACEHOLDER,
    /// A sheet of paper with its top right corner folded down, solid,
    /// and two lines of writing. A document.
    Document = "document" => PLACEHOLDER,
    /// A star with five points. A favorite; solid when it is one.
    Star = "star" => PLACEHOLDER_SOLID,
    /// A heart. Something liked; solid when it is.
    Heart = "heart" => PLACEHOLDER_SOLID,
    /// An open eye: two lids and a round iris. Shown; solid for the
    /// state that is on.
    Eye = "eye" => PLACEHOLDER_SOLID,
    /// A padlock: a body with a keyhole and a shackle over it. Locked;
    /// solid for the state that is on.
    Lock = "lock" => PLACEHOLDER_SOLID,

    // Group A: the window, moving about and the small shared controls
    // (`chrome.rs`).
    /// A level line across the middle, a little shorter than the minus.
    /// Puts a window away, down to the bar.
    WindowMinimize = "window-minimize" => PLACEHOLDER,
    /// One box that fills the picture. Makes a window fill the screen.
    WindowMaximize = "window-maximize" => PLACEHOLDER,
    /// A box in front of the corner of a second box. Brings a window
    /// that fills the screen back to its own size.
    WindowRestore = "window-restore" => PLACEHOLDER,
    /// A large cross from corner to corner. Closes a window.
    WindowClose = "window-close" => PLACEHOLDER,
    /// A cross, clearly smaller than the one of the window. Closes or
    /// removes the thing it sits on: a tab, a tag, a search.
    Close = "close" => PLACEHOLDER,
    /// A tick: a short stroke down and a long one up to the right.
    /// Chosen, done, switched on.
    Check = "check" => PLACEHOLDER,
    /// An angle that points left. Back, the one before, fold in.
    ChevronLeft = "chevron-left" => PLACEHOLDER,
    /// An angle that points right. On, the next one, a list that opens
    /// to the side.
    ChevronRight = "chevron-right" => PLACEHOLDER,
    /// An angle that points up. Fold away, one up.
    ChevronUp = "chevron-up" => PLACEHOLDER,
    /// An angle that points down. Unfold, one down.
    ChevronDown = "chevron-down" => PLACEHOLDER,
    /// Two angles, one behind the other, that point left. Fold a whole
    /// side of the window away to the left, or go to the very first.
    ChevronsLeft = "chevrons-left" => PLACEHOLDER,
    /// Two angles, one behind the other, that point right. Fold a whole
    /// side of the window away to the right, or go to the very last.
    ChevronsRight = "chevrons-right" => PLACEHOLDER,
    /// A small solid triangle that points down. A button that opens a
    /// list under it; an open branch of a tree.
    CaretDown = "caret-down" => PLACEHOLDER,
    /// A small solid triangle that points right. A closed branch of a
    /// tree.
    CaretRight = "caret-right" => PLACEHOLDER,
    /// An arrow to the left: a shaft and an open head. Go back.
    ArrowLeft = "arrow-left" => PLACEHOLDER,
    /// An arrow to the right: a shaft and an open head. Go on.
    ArrowRight = "arrow-right" => PLACEHOLDER,
    /// An arrow that points up: a shaft and an open head. Move up.
    ArrowUp = "arrow-up" => PLACEHOLDER,
    /// An arrow that points down: a shaft and an open head. Move down.
    ArrowDown = "arrow-down" => PLACEHOLDER,
    /// Three level lines of one length, one under the other and
    /// spread over the height of the picture. Opens a menu.
    Menu = "menu" => PLACEHOLDER,
    /// Three solid dots in a row, as wide as the picture. More that did
    /// not fit.
    More = "more" => PLACEHOLDER,
    /// Three solid dots, one under the other, as tall as the picture.
    /// More, on a narrow or upright bar.
    MoreVertical = "more-vertical" => PLACEHOLDER,
    /// Six solid dots, two beside each other three times. A place to
    /// take hold of and drag.
    Grip = "grip" => PLACEHOLDER,
    /// A plus: an upright and a level line that cross. Add.
    Plus = "plus" => PLACEHOLDER,
    /// A minus: one level line across the middle, a little heavier than
    /// a stroke so that it holds its own at 16 points. Take away.
    Minus = "minus" => PLACEHOLDER,
    /// A funnel: wide at the top, with a narrow spout. Show only what
    /// passes.
    Filter = "filter" => PLACEHOLDER,
    /// An arrow that points up beside three lines that grow longer
    /// downward. Sorted from first to last.
    SortUp = "sort-up" => PLACEHOLDER,
    /// An arrow that points down beside three lines that grow shorter
    /// downward. Sorted from last to first.
    SortDown = "sort-down" => PLACEHOLDER,
    /// Four boxes, two by two. Shown as large cards.
    ViewGrid = "view-grid" => PLACEHOLDER,
    /// Nine small solid squares, three by three. Shown as small cards.
    ViewGridSmall = "view-grid-small" => PLACEHOLDER,
    /// Three rows, each a solid dot and a line. Shown as a list.
    ViewList = "view-list" => PLACEHOLDER,
    /// A box with its top right corner open and an arrow leaving
    /// through it. Opens outside Sue.
    External = "external" => PLACEHOLDER,
    /// A ring with a large angle in it that points right. Everything
    /// about one thing, on a page of its own.
    Details = "details" => PLACEHOLDER,
    /// A pushpin standing upright: a cap, a neck that widens into a
    /// plate, and a needle. Kept in place; solid when it is.
    Pin = "pin" => PLACEHOLDER_SOLID,
    /// A ring with a question mark in it. Help.
    Help = "help" => PLACEHOLDER,
    /// A triangle with round corners that stands on its base, and in it
    /// an exclamation mark. Take care: something may go wrong.
    Warning = "warning" => PLACEHOLDER,
    /// A sign with eight sides and in it an exclamation mark. Something
    /// went wrong and stopped.
    Error = "error" => PLACEHOLDER,
    /// A large question mark by itself. Sue asks and waits for an
    /// answer.
    Question = "question" => PLACEHOLDER,
    /// A ring with a large solid dot in it. The one that is chosen, of
    /// several.
    RadioOn = "radio-on" => PLACEHOLDER,
    /// An empty ring. One that is not chosen, of several.
    RadioOff = "radio-off" => PLACEHOLDER,
    /// A ring, open at the right, that runs clockwise and ends in the
    /// corner of an arrow head. Load again.
    Reload = "reload" => PLACEHOLDER,
    /// A house: a roof, walls and a door. The start page.
    Home = "home" => PLACEHOLDER,

    // Group B: files and what is done with data (`file.rs`).
    /// A sheet of paper with a folded corner and a plus on it. A new
    /// file.
    FileNew = "file-new" => PLACEHOLDER,
    /// An open folder with a sheet of paper standing up out of it
    /// behind its front. Open a file.
    FileOpen = "file-open" => PLACEHOLDER,
    /// A folder whose front leans open. A folder that shows what is in
    /// it.
    FolderOpen = "folder-open" => PLACEHOLDER,
    /// A closed folder with a plus on it. A new folder.
    FolderNew = "folder-new" => PLACEHOLDER,
    /// A storage disk: a square case with one corner cut, a shutter at
    /// the top and a label below. Save.
    Save = "save" => PLACEHOLDER,
    /// The storage disk with three dots in place of its label. Save
    /// under another name; Sue asks which.
    SaveAs = "save-as" => PLACEHOLDER,
    /// An arrow that goes from the left into a box open on that side.
    /// Bring something in from a file.
    Import = "import" => PLACEHOLDER,
    /// An arrow that leaves to the right from a box open on that side.
    /// Write something out to a file.
    Export = "export" => PLACEHOLDER,
    /// A sheet of paper with a folded corner and an arrow that leaves
    /// it to the right. Make the finished pages: a PDF.
    ExportPdf = "export-pdf" => PLACEHOLDER,
    /// A printer: a box, a sheet going in at the top and a sheet coming
    /// out at the front. Print.
    Print = "print" => PLACEHOLDER,
    /// An arrow that points down into a tray. Fetch something and keep
    /// it.
    Download = "download" => PLACEHOLDER,
    /// Two arrows side by side, one up and one down. What is being sent
    /// and fetched.
    Transfers = "transfers" => PLACEHOLDER,
    /// A sheet in front of the corner of a second sheet. Copy.
    Copy = "copy" => PLACEHOLDER,
    /// A pair of scissors, open, points up. Cut.
    Cut = "cut" => PLACEHOLDER,
    /// A clipboard: a board with a clip at its top and two lines of
    /// writing. Paste.
    Paste = "paste" => PLACEHOLDER,
    /// A sheet in front of the corner of a second sheet, with a plus on
    /// it. Make another one of this.
    Duplicate = "duplicate" => PLACEHOLDER,
    /// A text field with a little writing in it and a text cursor
    /// after the writing. Give another name.
    Rename = "rename" => PLACEHOLDER,
    /// A pencil, point down to the left, over the line it is writing.
    /// Edit.
    Edit = "edit" => PLACEHOLDER,
    /// A label with a hole for its string: square at one end, pointed
    /// at the other. A tag.
    Tag = "tag" => PLACEHOLDER,
    /// A closed folder with an arrow in it that points right. Move
    /// into a folder.
    MoveTo = "move-to" => PLACEHOLDER,
    /// A clock: a ring and two hands. Used a short while ago.
    Recent = "recent" => PLACEHOLDER,
    /// A clock whose ring runs backward and ends in the corner of an
    /// arrow head. What was done, step by step.
    History = "history" => PLACEHOLDER,
    /// Two links of a chain, joined. A link to something elsewhere.
    Link = "link" => PLACEHOLDER,
    /// A wrench lying from the bottom left up to its open jaw at the
    /// top right. Tools, repair, setting up.
    Wrench = "wrench" => PLACEHOLDER,
    /// An asterisk of six arms: the sign that stands for anything.
    /// Everything, with nothing left out.
    All = "all" => PLACEHOLDER,

    // Group C: editing and the view (`edit.rs`).
    /// An arrow that comes back to the left out of a turn. Undo.
    Undo = "undo" => PLACEHOLDER,
    /// An arrow that goes on to the right out of a turn. Redo.
    Redo = "redo" => PLACEHOLDER,
    /// A magnifier with a plus in its lens. Zoom in.
    ZoomIn = "zoom-in" => PLACEHOLDER,
    /// A magnifier with a minus in its lens. Zoom out.
    ZoomOut = "zoom-out" => PLACEHOLDER,
    /// The four corners of a frame around a small box. Show the whole
    /// picture in the window.
    ZoomFit = "zoom-fit" => PLACEHOLDER,
    /// The numbers one to one, with a colon between them. One pixel of
    /// the picture on one of the screen.
    ZoomActual = "zoom-actual" => PLACEHOLDER,
    /// An upright line with a triangle on its left that points away from
    /// it, and the same triangle mirrored, solid, on its right. Flip left
    /// to right.
    FlipHorizontal = "flip-horizontal" => PLACEHOLDER,
    /// A level line with a triangle above it that points away from it,
    /// and the same triangle mirrored, solid, below. Flip top to bottom.
    FlipVertical = "flip-vertical" => PLACEHOLDER,
    /// A box, and a quarter of a circle with an arrow head that turns
    /// over it to the left. Turn a quarter counterclockwise.
    RotateLeft = "rotate-left" => PLACEHOLDER,
    /// A box, and a quarter of a circle with an arrow head that turns
    /// over it to the right. Turn a quarter clockwise.
    RotateRight = "rotate-right" => PLACEHOLDER,
    /// An arrow that runs backward round a solid dot. Back to how it
    /// was at the start.
    Reset = "reset" => PLACEHOLDER,
    /// Two level arrows, the upper to the right and the lower to the
    /// left. The two change places.
    Swap = "swap" => PLACEHOLDER,
    /// An empty square and a solid one side by side at the bottom, and
    /// an arrow that arcs over from the first into the place of the
    /// second. Put another in its place.
    Replace = "replace" => PLACEHOLDER,
    /// An upright arrow with a head at both ends beside three lines of
    /// one length. Turn the order round.
    Reverse = "reverse" => PLACEHOLDER,
    /// A ring with a tick in it. Yes: apply it.
    Confirm = "confirm" => PLACEHOLDER,
    /// A ring with a cross in it. No: leave it.
    Cancel = "cancel" => PLACEHOLDER,
    /// The open eye, struck through from the top left to the bottom
    /// right. Hidden.
    EyeOff = "eye-off" => PLACEHOLDER,
    /// The padlock with its shackle open: one end free, lifted off the
    /// body. Not locked.
    Unlock = "unlock" => PLACEHOLDER,
    /// Two arrows that point apart, to the top right and to the bottom
    /// left corner. Fill the whole screen.
    Fullscreen = "fullscreen" => PLACEHOLDER,
    /// A keyboard: a wide box with a row of keys and a long key under
    /// them. Keyboard shortcuts.
    Keyboard = "keyboard" => PLACEHOLDER,
    /// A hand seen from its back pointing up with its index finger, the
    /// other fingers curled and the thumb out to the left. Fingers on a
    /// touch screen: whether they draw. Its solid twin is the hand filled.
    Finger = "finger" => PLACEHOLDER,
    /// A crescent moon. The dark look.
    Moon = "moon" => PLACEHOLDER,
    /// A sun: a ring with eight short rays. The light look.
    Sun = "sun" => PLACEHOLDER,
    /// A globe: a ring, the line round its middle and a narrow oval
    /// from pole to pole. The language.
    Language = "language" => PLACEHOLDER,
    /// A ring with an arrow in it that points up. A newer version.
    Update = "update" => PLACEHOLDER,
    /// An artist's palette: a round board with a bite out of its lower
    /// right where the hand holds it, and four solid dabs of paint in an
    /// arc along its upper edge. Sue Paint, the studio.
    AppPaint = "app-paint" => PLACEHOLDER,
    /// A quill: a long feather leaning from the lower left up to the top
    /// right, its shaft running on down past it to the nib. Sue Writer, the
    /// studio.
    AppWriter = "app-writer" => PLACEHOLDER,
    /// An easel with nothing on it: a blank canvas standing on three
    /// legs, ready for any kind of work. A studio or tool that has no
    /// picture of its own.
    AppGeneric = "app-generic" => PLACEHOLDER,
    /// A sheet laid out before anything is on it: a small box for a
    /// picture at the top and two lines for writing under it. A template,
    /// a ready-made start for something new.
    Template = "template" => PLACEHOLDER,
    /// A lifebuoy: a ring with a hole, bound across in four places. Work
    /// Sue kept safe when it was not saved, and bringing it back.
    Recover = "recover" => PLACEHOLDER,
    /// A closed folder with an arrow leaving it at its top right corner.
    /// Showing a folder in the system's own file manager.
    FolderReveal = "folder-reveal" => PLACEHOLDER,
    /// A wide window cut into a bar along its top, a column on each side
    /// and a large space in the middle. How a studio's palettes are laid
    /// out around the canvas: its layout style.
    LayoutStyle = "layout-style" => PLACEHOLDER,
    /// A strip of film: a frame between two rails cut into cells, with a
    /// solid play mark in the frame. A film or a video.
    Film = "film" => PLACEHOLDER,
    /// A sound wave: five upright strokes side by side, tallest in the
    /// middle. Sound, a kind of file.
    Audio = "audio" => PLACEHOLDER,
    /// A cube seen from above a corner: three faces meeting in the
    /// middle. A 3D model or scene.
    Cube = "cube" => PLACEHOLDER,
    /// A book lying open: two pages curving down to the spine. A guide to
    /// read.
    Book = "book" => PLACEHOLDER,
    /// A closed envelope: a box with its flap folded down to a point in
    /// the middle. Mail, writing to someone.
    Mail = "mail" => PLACEHOLDER,
    /// A round speech bubble with its tail at the lower left and three
    /// solid dots in a row in it. Telling the makers of Sue what you
    /// think.
    Feedback = "feedback" => PLACEHOLDER,
    /// Three shapes together: a triangle on top, a circle and a square
    /// under it. Materials, the parts kept ready to put into a work.
    Materials = "materials" => PLACEHOLDER,
    /// A filing cabinet: a tall box of two drawers, each with a pull, on
    /// two short feet. Files: everything made in Sue, kept to look
    /// through.
    Files = "files" => PLACEHOLDER,
    /// A magnifying glass held in the hand: a round lens with a glint of
    /// light along its upper left, and a solid stout handle down to the
    /// right. The zoom tool.
    ToolZoom = "tool-zoom" => PLACEHOLDER,
    /// An open hand seen from its back: four fingers up, the thumb out to
    /// the left, a round palm. The hand tool, which moves the view.
    ToolHand = "tool-hand" => PLACEHOLDER,
    /// A sheet tilted to one side, inside one curved arrow that turns
    /// nearly all the way round it, its solid head at the lower left.
    /// The tool that rotates the view of the canvas.
    ToolRotateView = "tool-rotate-view" => PLACEHOLDER,
    /// A box with an arrow pointer, solid, resting on its lower right
    /// corner. The tool that picks an object and works on it.
    ToolOperation = "tool-operation" => PLACEHOLDER,
    /// A cross of four arrows, pointing up, down, left and right. The
    /// tool that moves a layer.
    ToolMoveLayer = "tool-move-layer" => PLACEHOLDER,
    /// A box drawn with a dashed line: the marching line round a
    /// selected area. The selection tool.
    ToolSelect = "tool-select" => PLACEHOLDER,
    /// A lasso: a flat loop of rope, and the loose end of the rope
    /// hanging from its lower left and curling away to the right. The
    /// tool that selects an area drawn freehand.
    ToolSelectLasso = "tool-select-lasso" => PLACEHOLDER,
    /// A magic wand: a slim rod rising to the right, a band round it
    /// near its tip, and a solid sparkle of four points just past the
    /// tip. The tool that selects an area of one color with a click.
    ToolAutoSelect = "tool-auto-select" => PLACEHOLDER,
    /// A dropper lying from the top right down to the bottom left: a
    /// solid rubber bulb, a collar, and a glass tube that narrows to a
    /// point. The tool that picks a color from the canvas.
    ToolEyedropper = "tool-eyedropper" => PLACEHOLDER,
    /// The steel nib of a dip pen in its holder, pointing down to the
    /// bottom left: a broad pointed nib with a slit and a solid round
    /// hole. The pen tool.
    ToolPen = "tool-pen" => PLACEHOLDER,
    /// A pencil pointing down to the bottom left: a straight shaft, a
    /// sharpened cone, and a band near its end where the rubber sits.
    /// The pencil tool.
    ToolPencil = "tool-pencil" => PLACEHOLDER,
    /// A spray can: a tall body, a narrow square cap on it and a nozzle
    /// sticking out of the cap to the left, with a fan of solid drops
    /// flying from the nozzle and spreading as they go. The airbrush
    /// tool.
    ToolAirbrush = "tool-airbrush" => PLACEHOLDER,
    /// Three sparkles of four points: a large one drawn as a line, and
    /// two small solid ones beside it. The tool that stamps a trail of
    /// ornaments.
    ToolDecoration = "tool-decoration" => PLACEHOLDER,
    /// A block of rubber lying on its lower left corner, with a line
    /// across it where its sleeve ends, and the ground it rubs on. The
    /// eraser tool.
    ToolEraser = "tool-eraser" => PLACEHOLDER,
    /// Two rings side by side that overlap, solid where they overlap:
    /// two colors running into each other. The blend tool.
    ToolBlend = "tool-blend" => PLACEHOLDER,
    /// A spiral that winds inward: the picture stirred round like
    /// liquid. The liquify tool.
    ToolLiquify = "tool-liquify" => PLACEHOLDER,
    /// A bucket of paint tipped on its corner, with its handle, the
    /// paint in it solid up to a level line, and a solid drop falling
    /// from its lip.
    /// The fill tool.
    ToolFill = "tool-fill" => PLACEHOLDER,
    /// A solid upright band, and after it three columns of solid dots,
    /// each column of smaller dots than the last, the middle one set
    /// between the rows of the other two: a tone that fades from full to empty, as
    /// print shows it.
    /// The gradient tool.
    ToolGradient = "tool-gradient" => PLACEHOLDER,
    /// A circle in front of a square, the square showing behind it at
    /// the top left. The tool that draws lines and shapes.
    ToolFigure = "tool-figure" => PLACEHOLDER,
    /// A small square at the top left and a ring below it to the right,
    /// with a short slanted line rising between them to the top right:
    /// the plain shapes and lines the figure tool draws straight onto
    /// the canvas. The direct draw tool.
    ToolDirectDraw = "tool-direct-draw" => PLACEHOLDER,
    /// Eight short rays round an empty middle, the four upright ones
    /// long and the four slanted ones short: lines that crowd in on one
    /// point, as a comic draws a shock or a shout. The saturated line
    /// tool.
    ToolSaturatedLine = "tool-saturated-line" => PLACEHOLDER,
    /// Four straight bars lying one above another, of different lengths
    /// and set off to either side, as the streaks behind something that
    /// moves fast. The speed line tool.
    ToolSpeedLine = "tool-speed-line" => PLACEHOLDER,
    /// A pen outline with two small square pixels by its tip: a stroke of
    /// pixels that is also a line. The Pictor tool.
    ToolPictor = "tool-pictor" => PLACEHOLDER,
    /// A page of a comic cut into three panels: a slanted gutter across
    /// it and an upright one below. The tool that draws panel frames.
    ToolFrame = "tool-frame" => PLACEHOLDER,
    /// A speech balloon: an oval with a pointed tail down to the lower
    /// left. The tool that draws the balloons of a comic.
    ToolBalloon = "tool-balloon" => PLACEHOLDER,
    /// A flat ruler lying from the top left down to the bottom right,
    /// with three marks along one edge. The ruler tool.
    ToolRuler = "tool-ruler" => PLACEHOLDER,
    /// A capital letter T with serifs: a bar whose ends turn down, a
    /// stem and a foot. The text tool.
    ToolText = "tool-text" => PLACEHOLDER,
    /// A curved line between two small square points, with a solid
    /// round point on its middle: a drawn line and the points it is
    /// reshaped by. The tool that corrects lines.
    ToolCorrectLine = "tool-correct-line" => PLACEHOLDER,
    /// A dashed box hugging a box drawn whole that nearly fills it: the
    /// selection round everything there is. Select all.
    SelectAll = "select-all" => PLACEHOLDER,
    /// A dashed box struck through by a line from the bottom left to
    /// the top right. Deselect: the selection is let go.
    Deselect = "deselect" => PLACEHOLDER,
    /// A box cut from corner to corner: the upper left half a dashed
    /// line, the lower right half solid. Invert the selection: what was
    /// outside is now inside.
    SelectInvert = "select-invert" => PLACEHOLDER,
    /// A dashed box, and inside it one slanted line with an arrow head
    /// at each end, pushing two corners apart. Expand the selection.
    SelectExpand = "select-expand" => PLACEHOLDER,
    /// A dashed box, and inside it two arrows that come from two
    /// corners and point at each other. Shrink the selection.
    SelectShrink = "select-shrink" => PLACEHOLDER,
    /// A dashed box with a cross inside it. Clear: what is inside the
    /// selection is taken away.
    ClearInside = "clear-inside" => PLACEHOLDER,
    /// A small dashed box at the bottom left and a cross outside it, at
    /// the top right. Clear outside: what is not in the selection is
    /// taken away.
    ClearOutside = "clear-outside" => PLACEHOLDER,
    /// A dashed box with a solid drop of paint inside it. Fill: the
    /// selection is filled with the drawing color.
    FillSelection = "fill-selection" => PLACEHOLDER,
    /// Two right angles that cross at two corners and leave a square
    /// between them: the marks a picture is cut along. Crop.
    Crop = "crop" => PLACEHOLDER,
    /// A box with a solid square handle on each of its four corners:
    /// the frame a picture is scaled and turned by. Transform.
    Transform = "transform" => PLACEHOLDER,
    /// An upright horseshoe magnet with solid poles, over the edge of a
    /// ruler with three marks, the middle one longer. Snap to the ruler.
    SnapRuler = "snap-ruler" => PLACEHOLDER,
    /// An upright horseshoe magnet with solid poles, over a row of the
    /// square cells of a grid. Snap to the grid.
    SnapGrid = "snap-grid" => PLACEHOLDER,
    /// Two color chips, a solid one at the top left and an empty one at
    /// the bottom right, and two bent arrows that lead from each to the
    /// other. Swap the drawing color and the second color.
    ColorSwap = "color-swap" => PLACEHOLDER,
    // Group G: layers and the light table (`layers.rs`).
    /// Three sheets lying one over the other: the layers of a picture, and the palette that lists
    /// them.
    Layers = "layers" => PLACEHOLDER,
    /// Two sheets lying one over the other, with a plus at the lower right: a new raster layer.
    LayerNew = "layer-new" => PLACEHOLDER,
    /// A curve between two solid square anchor points, with a plus at the lower right: a new vector
    /// layer.
    LayerNewVector = "layer-new-vector" => PLACEHOLDER,
    /// A folder with a plus at its lower right corner: a new folder that layers are put into.
    LayerNewFolder = "layer-new-folder" => PLACEHOLDER,
    /// Two equal sheets, one lying behind and above the other: a copy of the layer.
    LayerDuplicate = "layer-duplicate" => PLACEHOLDER,
    /// An arrow pressing down into a sheet: the layer is merged into the one below it.
    LayerMergeDown = "layer-merge-down" => PLACEHOLDER,
    /// Two sheets one over the other, and beside them an arrow pointing down: what is drawn moves
    /// to the layer below.
    LayerTransferDown = "layer-transfer-down" => PLACEHOLDER,
    /// An arrow that bends down onto a sheet: the layer is clipped to the layer below it.
    LayerClip = "layer-clip" => PLACEHOLDER,
    /// A marker pin standing on a sheet: the layer that other tools look at.
    LayerReference = "layer-reference" => PLACEHOLDER,
    /// A sheet drawn with a broken line: a draft layer, which is neither printed nor exported.
    LayerDraft = "layer-draft" => PLACEHOLDER,
    /// A checkered square, the sign of see-through pixels, with a padlock at its lower right: the
    /// transparent pixels are locked.
    LayerLockAlpha = "layer-lock-alpha" => PLACEHOLDER,
    /// A frame with a solid round shape in it: a layer mask, which hides what lies outside the
    /// shape.
    LayerMask = "layer-mask" => PLACEHOLDER,
    /// A dashed frame around a solid round shape: a selection layer, which takes what it covers
    /// from the layers below to move or warp.
    LayerSelection = "layer-selection" => PLACEHOLDER,
    /// A layer mask with a plus at its lower right corner: a new layer mask.
    LayerMaskNew = "layer-mask-new" => PLACEHOLDER,
    /// A layer mask with a check at its lower right corner: the mask is applied to the layer for
    /// good.
    LayerMaskApply = "layer-mask-apply" => PLACEHOLDER,
    /// Two sheets one over the other, with a solid drop of paint at the lower right: the layer is
    /// shown in its layer color.
    LayerColor = "layer-color" => PLACEHOLDER,
    /// A ring whose left half is solid: the layers on the light table are each shown in one color.
    LayerColorMode = "layer-color-mode" => PLACEHOLDER,
    /// Two sheets one over the other, with a solid four pointed spark at the lower right: the
    /// effects a layer can have.
    LayerProperty = "layer-property" => PLACEHOLDER,
    /// A sheet over the edge of a second one drawn with a broken line: whether the opacity changes
    /// all the layers or each on its own.
    LayerOpacityTarget = "layer-opacity-target" => PLACEHOLDER,
    /// A sheet lying over a solid one: the paper, a layer of one color under the whole picture.
    LayerPaper = "layer-paper" => PLACEHOLDER,
    /// A solid ball and a solid block, with one line running round both at a distance: a border
    /// drawn round what is on the layer.
    BorderEffect = "border-effect" => PLACEHOLDER,
    /// A drop with a second line inside its lower left rim, where the paint gathers: the watercolor
    /// edge.
    WatercolorEdge = "watercolor-edge" => PLACEHOLDER,
    /// A solid hill with its own outline lifted off above it: the lines are taken out of a picture.
    ExtractLine = "extract-line" => PLACEHOLDER,
    /// Rows of dots that grow from small at the upper left to large at the lower right: the layer
    /// is shown as a halftone.
    Tone = "tone" => PLACEHOLDER,
    /// A lit panel with rays of light rising from it: the light table, which shows other drawings
    /// through the layer.
    LightTable = "light-table" => PLACEHOLDER,
    /// A light table with a plus at its upper right: the chosen layer is put on the light table.
    LightTableAdd = "light-table-add" => PLACEHOLDER,
    /// A light table with a minus at its upper right: the chosen layer is taken off the light
    /// table.
    LightTableRemove = "light-table-remove" => PLACEHOLDER,
    /// A light table with a page at its upper right: a picture file is put on the light table.
    LightTableFile = "light-table-file" => PLACEHOLDER,
    /// A light table with a solid pointer at its upper right: the tool that moves what lies on the
    /// light table.
    LightTableTool = "light-table-tool" => PLACEHOLDER,
    /// A cel with its peg holes, and a padlock at its lower right: the cel drawn on stays the same,
    /// whichever cel is shown.
    CelLock = "cel-lock" => PLACEHOLDER,

    // Group H: palettes, color and the brush (`palettes.rs`).
    /// A long bar with three solid keys in it: the command bar.
    PaletteCommandBar = "palette-command-bar" => PLACEHOLDER,
    /// A cup with three pens standing in it: the palette of tools.
    PaletteTools = "palette-tools" => PLACEHOLDER,
    /// A solid square with a branch running down from it to two boxes: the sub tools of the tool.
    PaletteSubTools = "palette-sub-tools" => PLACEHOLDER,
    /// Three upright sliders with round knobs at different heights: the settings of the tool.
    PaletteToolProperty = "palette-tool-property" => PLACEHOLDER,
    /// Three solid dots in a row, each much larger than the one before, filling the width: the
    /// brush sizes.
    PaletteBrushSize = "palette-brush-size" => PLACEHOLDER,
    /// Four rings of four sizes laid out in a square: the brush sizes as a grid.
    PaletteBrushGrid = "palette-brush-grid" => PLACEHOLDER,
    /// A ring with a square in it and a solid knob on the ring: the wheel of hues, and the square
    /// that sets how light and how strong the color is.
    PaletteColorWheel = "palette-color-wheel" => PLACEHOLDER,
    /// Three level bars, each with a solid knob at its own place: the color sliders.
    PaletteColorSliders = "palette-color-sliders" => PLACEHOLDER,
    /// Three color cards fanned out from one rivet: a set of colors to pick from.
    PaletteColorSet = "palette-color-set" => PLACEHOLDER,
    /// An arrow pointing back to the left over a row of three color chips, the first one solid:
    /// the colors used before.
    PaletteColorHistory = "palette-color-history" => PLACEHOLDER,
    /// A frame with a smaller frame inside it, up and to the right: the part of the picture the
    /// view shows.
    PaletteNavigator = "palette-navigator" => PLACEHOLDER,
    /// A picture with a push pin through its top: a picture kept beside the canvas to look at.
    PaletteSubView = "palette-sub-view" => PLACEHOLDER,
    /// A ball, a block and a cone standing on a shelf: the materials kept for use in pictures.
    PaletteMaterials = "palette-materials" => PLACEHOLDER,
    /// Three steps in a column, each a ring with its line of text, the rings joined by a line and
    /// the last one solid: what was done, in order.
    PaletteHistory = "palette-history" => PLACEHOLDER,
    /// A solid play mark beside three lines: a list of steps that run by themselves.
    PaletteAutoAction = "palette-auto-action" => PLACEHOLDER,
    /// A box with its lid on and a handle slot on its front: items put away to use again.
    PaletteItemBank = "palette-item-bank" => PLACEHOLDER,
    /// A cross hair beside two lines of numbers: where the pointer is and what is under it.
    PaletteInfo = "palette-info" => PLACEHOLDER,
    /// Two tracks of different lengths crossed by a playhead with a solid head: the timeline.
    PaletteTimeline = "palette-timeline" => PLACEHOLDER,
    /// Two cels lying one behind the other, peg holes along the top: the cels of an animation.
    PaletteCels = "palette-cels" => PLACEHOLDER,
    /// A curve rising in a corner between two axes, with a solid point at its end: how the pressure
    /// of the pen sets the width of the stroke.
    PressureCurve = "pressure-curve" => PLACEHOLDER,
    // Group I: animation and the timeline (`animation.rs`).
    /// A triangle that points to the right. Play.
    Play = "play" => PLACEHOLDER,
    /// A small square, well inside the square of maximize. Stop playing.
    Stop = "stop" => PLACEHOLDER,
    /// Two upright bars with round ends, side by side. Hold the playing
    /// where it is, to go on from there.
    Pause = "pause" => PLACEHOLDER,
    /// A diamond outline, the mark of a key on the timeline, with a plus
    /// at its lower right. Add a keyframe.
    KeyframeAdd = "keyframe-add" => PLACEHOLDER,
    /// The diamond of a key alone, solid when its value is keyed at
    /// this frame. Key one value.
    Keyframe = "keyframe" => PLACEHOLDER,
    /// A solid diamond on a level track that runs out of both its sides.
    /// Keyframes are on for this layer.
    Keyframes = "keyframes" => PLACEHOLDER,
    /// Two solid triangles that point to the left, the one at the front
    /// touching the back of the other, at an upright bar they run into.
    /// Go to the first frame.
    FrameFirst = "frame-first" => PLACEHOLDER,
    /// Two solid triangles that point to the right, the one at the front
    /// touching the back of the other, at an upright bar they run into.
    /// Go to the last frame.
    FrameLast = "frame-last" => PLACEHOLDER,
    /// A triangle that points to the left and leaves an upright bar
    /// behind it. One frame back.
    FramePrev = "frame-prev" => PLACEHOLDER,
    /// A triangle that points to the right and leaves an upright bar
    /// behind it. One frame on.
    FrameNext = "frame-next" => PLACEHOLDER,
    /// Two arrows that follow each other round a track: one along the
    /// top to the right, one along the bottom to the left. Play over and
    /// over.
    Loop = "loop" => PLACEHOLDER,
    /// A sheet of animation paper lying on its long side, with the three
    /// peg holes along its top: a slot, a round hole, a slot. One cel.
    Cel = "cel" => PLACEHOLDER,
    /// The sheet of a cel with a plus where its lower right corner would
    /// be. A new cel.
    CelNew = "cel-new" => PLACEHOLDER,
    /// The sheet of a cel with a solid diamond, the mark of a key on the
    /// timeline, where its lower right corner would be. This frame shows
    /// this cel.
    CelSpecify = "cel-specify" => PLACEHOLDER,
    /// A solid ball, and behind it on the left the edges of the same
    /// ball where it was the two frames before. Onion skin, the frames
    /// before and after shown through.
    OnionSkin = "onion-skin" => PLACEHOLDER,
    /// A long track crossed by a playhead with a solid head, a shorter
    /// track under it, and a plus in the lower right corner. A new
    /// timeline.
    TimelineNew = "timeline-new" => PLACEHOLDER,
    /// A folder with a solid triangle that points to the right in
    /// it. An animation folder, the folder that holds the cels of one
    /// track.
    AnimationFolder = "animation-folder" => PLACEHOLDER,

    // Group J: documents and materials (`documents.rs`).
    /// An easel: a canvas with one brush stroke on it, standing on two
    /// legs. An illustration, one picture.
    DocIllustration = "doc-illustration" => PLACEHOLDER,
    /// A tall narrow strip cut into three panels, and beside it an arrow
    /// that points down. A webtoon, one long picture to scroll.
    DocWebtoon = "doc-webtoon" => PLACEHOLDER,
    /// A page cut into three panels: one across the top and two below it
    /// with a slanted gutter between them. A comic, a story of pages.
    DocComic = "doc-comic" => PLACEHOLDER,
    /// A closed book seen from the front: a cover with a line of title,
    /// over the block of its pages, which curls round at the spine. Pages
    /// sized for a printed book.
    DocPrintBook = "doc-print-book" => PLACEHOLDER,
    /// A page with two panels across its top and a solid gear where its
    /// lower right corner would be. A comic with every setting shown.
    DocComicSettings = "doc-comic-settings" => PLACEHOLDER,
    /// A sheet lying on its long side with a small solid triangle that
    /// points to the right, over a scrub bar with a solid knob on it. An
    /// animation, a picture that plays.
    DocAnimation = "doc-animation" => PLACEHOLDER,
    /// An instant photo: a square card with a picture of one peak under
    /// a solid sun, and a blank strip below it. A picture kept as a
    /// material.
    MaterialImage = "material-image" => PLACEHOLDER,
    /// A square tile laid with bricks: three rows, the joints of each row
    /// halfway between those of the next. A pattern that repeats.
    MaterialPattern = "material-pattern" => PLACEHOLDER,
    /// A square swatch of screentone: three rows of three solid dots,
    /// small at the upper left and growing toward the lower right, so
    /// that the tone fades. A tone.
    MaterialTone = "material-tone" => PLACEHOLDER,
    /// The head of a brush seen from the side, pointing down: the metal
    /// band with a crimp across it and under it a solid tuft that swells
    /// and ends in a point. A brush tip.
    MaterialBrushTip = "material-brush-tip" => PLACEHOLDER,
    /// A drawing figure in a pose: a round head, a body, one arm up and
    /// one down, the legs in a stride. A pose for a 3D figure.
    MaterialPose = "material-pose" => PLACEHOLDER,
    /// A pencil lying from the top right down to the left, and the wavy
    /// line its point is drawing. Start drawing.
    Draw = "draw" => PLACEHOLDER,
    /// A pile: a box with two lines over it, each shorter than the one
    /// under it, as cards lie stacked. The projects, every work kept.
    Projects = "projects" => PLACEHOLDER,
    /// Two rows, each a small square picture with two lines of writing
    /// beside it. Every picture, as a list of pictures.
    PictureList = "picture-list" => PLACEHOLDER,
    // Group K: writing and text (`text.rs`).
    /// A capital letter B with its upright drawn solid and wide: the
    /// letters made heavier. Bold.
    Bold = "bold" => PLACEHOLDER,
    /// A capital letter I leaning to the right, with a bar at its head
    /// and at its foot. Italic, the letters slanted.
    Italic = "italic" => PLACEHOLDER,
    /// A capital letter U standing over a level line. Underline.
    Underline = "underline" => PLACEHOLDER,
    /// A capital letter S with a level line through its middle.
    /// Strikethrough, the letters struck out.
    Strikethrough = "strikethrough" => PLACEHOLDER,
    /// Four lines of writing, the second and the fourth shorter, all
    /// starting at the left edge. Lines aligned to the left.
    AlignLeft = "align-left" => PLACEHOLDER,
    /// Four lines of writing, the second and the fourth shorter, all
    /// centered on the middle. Lines centered.
    AlignCenter = "align-center" => PLACEHOLDER,
    /// Four lines of writing, the second and the fourth shorter, all
    /// ending at the right edge. Lines aligned to the right.
    AlignRight = "align-right" => PLACEHOLDER,
    /// Four lines of writing, every one running from edge to edge: a
    /// justified paragraph. Lines justified.
    AlignJustify = "align-justify" => PLACEHOLDER,
    /// Four lines of writing, the middle two starting further in, and a
    /// solid head at the left pointing right, into the space. Indent
    /// more.
    IndentMore = "indent-more" => PLACEHOLDER,
    /// Four lines of writing, the middle two starting further in, and a
    /// solid head at the left pointing left, out of the space. Indent
    /// less.
    IndentLess = "indent-less" => PLACEHOLDER,
    /// Two items of a list, each a solid round dot before a line of
    /// writing and a shorter line under it. A bulleted list.
    ListBullets = "list-bullets" => PLACEHOLDER,
    /// Two items of a list, numbered 1 and 2, each number before a line
    /// of writing and a shorter line under it. A numbered list.
    ListNumbers = "list-numbers" => PLACEHOLDER,
    /// A note: a wide box with rounded corners and a short tail down
    /// from its lower left, two lines of writing in it. A comment on the
    /// text.
    Comment = "comment" => PLACEHOLDER,
    /// A table of three columns and three rows, its heading row solid.
    /// A table.
    Table = "table" => PLACEHOLDER,
    /// A sheet of paper standing upright, nothing folded, with three
    /// lines of writing on it, the last one shorter. A page of text in
    /// a manuscript.
    Page = "page" => PLACEHOLDER,
    /// A sheet of paper standing upright, nothing on it but the short
    /// upright mark where typing would begin. A page not yet written.
    PageEmpty = "page-empty" => PLACEHOLDER,
    /// A ring binder standing upright: a cover with three rings across
    /// its left edge and a solid label on its front. The binder, where
    /// the parts of a manuscript are kept in order.
    Binder = "binder" => PLACEHOLDER,
    /// A capital letter A, and beside it a solid head pointing up. The
    /// letters made larger.
    TextLarger = "text-larger" => PLACEHOLDER,
    /// A small capital letter A, and beside it a solid head pointing
    /// down. The letters made smaller.
    TextSmaller = "text-smaller" => PLACEHOLDER,
    /// A capital letter A over a solid bar: the color the letters are
    /// drawn in.
    TextColor = "text-color" => PLACEHOLDER,
    /// A marker pen with a slanted tip, lying from the top right down to
    /// the bottom left, over the solid stripe it has drawn. Highlight,
    /// color laid behind the letters.
    Highlight = "highlight" => PLACEHOLDER,
    /// A capital letter A over a wavy line: a word marked as spelled
    /// wrong. Spelling.
    Spelling = "spelling" => PLACEHOLDER,
    /// A paragraph mark: a solid round bowl at the left of two tall
    /// stems. The style of a paragraph.
    Style = "style" => PLACEHOLDER,
    /// A sheet of paper with lines of writing at its top and, near its
    /// foot, a short rule over a solid dot before a line: the note at the
    /// foot of a page. A footnote.
    Footnote = "footnote" => PLACEHOLDER,
    /// Two columns of writing running down, the right one longer, and at
    /// the left an arrow with a solid head pointing down. Text written
    /// from top to bottom.
    TextVertical = "text-vertical" => PLACEHOLDER,
    /// Three short lines of writing in the middle, and a solid head on
    /// each side pointing in at them: words centered on their spot.
    TextCenter = "text-center" => PLACEHOLDER,
    /// Four index cards in two rows, each held by a solid round pin in
    /// its middle. The corkboard, where the parts of a manuscript are
    /// laid out as cards.
    Corkboard = "corkboard" => PLACEHOLDER,
    /// An outline: a line of writing after a solid dot, and two lines
    /// further in hanging from it by a bent line. The outliner, the parts
    /// of a manuscript as a tree.
    Outliner = "outliner" => PLACEHOLDER,

    // Group L: video editing (Sue VE).
    /// A clapperboard: a box with round lower corners, and over its top a
    /// slanted board with two stripes across it. Sue VE, the studio.
    AppVideo = "app-video" => PLACEHOLDER,
    /// A small box like a blade, a short line across it, and a line
    /// running down from it: cut a clip in two where it is clicked.
    ToolRazor = "tool-razor" => PLACEHOLDER,
    /// An opening bracket at the left, and beside it an arrow pointing
    /// right: trim an edge and move what follows with it.
    ToolRipple = "tool-ripple" => PLACEHOLDER,
    /// A closing and an opening bracket back to back, with an arrow head
    /// on each side pointing out: move the cut between two clips.
    ToolRoll = "tool-roll" => PLACEHOLDER,
    /// A wide box with an arrow inside pointing both ways: other frames
    /// of the clip, in the same place.
    ToolSlip = "tool-slip" => PLACEHOLDER,
    /// A box between two open boxes, and over it an arrow pointing both
    /// ways: move a clip between its neighbours.
    ToolSlide = "tool-slide" => PLACEHOLDER,
    /// A horseshoe magnet, its two poles marked by a line across each:
    /// edges snap to each other.
    Magnet = "magnet" => PLACEHOLDER,
    /// A tag hanging point down, as on a ruler: a marker.
    Marker = "marker" => PLACEHOLDER,
    /// An opening bracket, a short line before it: where the part to use
    /// begins, the in mark.
    MarkIn = "mark-in" => PLACEHOLDER,
    /// A closing bracket, a short line after it: where the part to use
    /// ends, the out mark.
    MarkOut = "mark-out" => PLACEHOLDER,
    /// An arrow pointing down into the gap between two boxes: put a clip
    /// in, moving what follows.
    Insert = "insert" => PLACEHOLDER,
    /// An arrow pointing down onto a long box: put a clip over what is
    /// there.
    Overwrite = "overwrite" => PLACEHOLDER,
    /// A four pointed star: effects.
    Effects = "effects" => PLACEHOLDER,
    /// A half dial over its middle with a needle leaning right: speed, a
    /// clip played faster or slower.
    Speed = "speed" => PLACEHOLDER,
    /// Three upright lines, each with a small square knob at its own
    /// height: the faders of a mixing desk.
    Mixer = "mixer" => PLACEHOLDER,
    /// A rounded capsule standing up in a cup, on a short stand with a
    /// foot: a microphone, recording a voice over.
    Microphone = "microphone" => PLACEHOLDER,
    /// Two axes meeting at the bottom left and a curve rising from low
    /// to a small square key at its top right: the graph editor.
    Graph = "graph" => PLACEHOLDER,
    /// A wide box with a zigzag trace across it: the video scopes.
    Scope = "scope" => PLACEHOLDER,
    /// Four corner marks of a frame: the frame's shape, its aspect ratio.
    Aspect = "aspect" => PLACEHOLDER,
    /// A wide box with two short lines and a longer one under them, as
    /// words on a screen: captions.
    Captions = "captions" => PLACEHOLDER,
}

/// Frames drawn without a window or a GPU, for the tests of this module.
#[cfg(test)]
#[path = "headless_frames_for_define_the_icon_set.rs"]
mod headless;

#[cfg(test)]
#[path = "test_define_the_icon_set.rs"]
mod tests;

// The rest of this module, one job to a file.
#[path = "describe_icon_art.rs"]
mod describe_icon_art;
pub use describe_icon_art::*;
#[path = "paint_icons.rs"]
mod paint_icons;
pub use paint_icons::*;
