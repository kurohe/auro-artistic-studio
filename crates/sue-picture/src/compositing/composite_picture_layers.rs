//! Compositing: a picture's layers, read from the arena, laid over each
//! other with the shared blend modes ([`sue_model::BlendMode`]).
//!
//! [`render`] composites any rectangle (exports, merges, the eyedropper).
//! A [`Compositor`] keeps the screen image of one picture by 64 pixel
//! tiles: when the layers changed behind its back (undo, a property, a
//! new layer, another animation frame) it composites the tiles that show
//! something else, each from the layers that show in it, on every core,
//! and keeps composited tiles for a state seen again; while a stroke is
//! drawn, only the painted rectangle.

#[cfg(test)]
#[path = "folder_compositing_check_behavior.rs"]
mod folders_tests;
#[path = "gather_layers_to_composite.rs"]
mod gather;
#[cfg(test)]
#[path = "layer_operations_check_redraw.rs"]
mod layer_ops_tests;
#[path = "preview_small_pictures.rs"]
mod preview;
#[path = "composite_pixel_rows.rs"]
mod rows;
#[path = "composite_during_strokes.rs"]
mod stroke;
#[path = "redraw_changed_screen_tiles.rs"]
mod tiles;
#[cfg(test)]
#[path = "screen_tiles_match_full_composite.rs"]
mod tiles_tests;
#[path = "view_one_animation_frame.rs"]
mod view;

pub use preview::{preview, signature, thumbnail};
pub use stroke::view_step;
pub(crate) use tiles::each_index;
pub use view::{FrameView, Skin, flatten_view, render_view};

use sue_core::{Arena, EntityId, RasterTile2D};
use sue_model::picture;

use gather::Occupancy;
use stroke::Focus;

/// What a render includes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderOptions {
    /// Paper layers.
    pub paper: bool,
    /// Draft layers.
    pub drafts: bool,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            paper: true,
            drafts: true,
        }
    }
}

/// The threads of the job pool compositing shares, once one is shared
/// (see [`share_pool`]); 0 until then.
static POOL_THREADS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Has compositing (and everything that asks [`workers`]) split big jobs
/// into no more parts than `pool` has threads, so the brush worker and the
/// compositor share one set of cores instead of each taking all of them.
/// A pool without threads ([`sue_core::JobPool::inline`]) makes every
/// composite run on the calling thread, as the browser must.
pub fn share_pool(pool: &sue_core::JobPool) {
    POOL_THREADS.store(pool.threads().max(1), std::sync::atomic::Ordering::Relaxed);
}

/// How many threads big jobs split into: the shared pool's threads once
/// one is shared ([`share_pool`]), else `SUE_THREADS` when set (1 measures
/// what the browser, which has no threads, goes through), else the cores.
#[must_use]
pub fn workers() -> usize {
    let shared = POOL_THREADS.load(std::sync::atomic::Ordering::Relaxed);
    if shared > 0 {
        return shared;
    }
    static COUNT: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *COUNT.get_or_init(|| {
        std::env::var("SUE_THREADS")
            .ok()
            .and_then(|value| value.parse::<usize>().ok())
            .filter(|count| *count > 0)
            .unwrap_or_else(|| {
                std::thread::available_parallelism().map_or(1, std::num::NonZero::get)
            })
    })
}

/// Runs `work` on each of `items`, split over at most [`workers`] threads
/// when there is more than one item, and answers the results in the
/// order of `items`.
pub fn split<I: Sync, T: Send>(items: &[I], work: impl Fn(&I) -> T + Sync) -> Vec<T> {
    let threads = workers().min(items.len());
    if threads <= 1 {
        return items.iter().map(&work).collect();
    }
    let per = items.len().div_ceil(threads);
    std::thread::scope(|scope| {
        let jobs: Vec<_> = items
            .chunks(per)
            .map(|chunk| {
                let work = &work;
                scope.spawn(move || chunk.iter().map(work).collect::<Vec<_>>())
            })
            .collect();
        jobs.into_iter()
            .flat_map(|job| job.join().unwrap_or_default())
            .collect()
    })
}

/// A stroke being painted that is not in its layer's pixels yet: the
/// brush worker's buffer, shown by the compositor over the layer as it
/// grows (see [`Compositor::set_live`]) and merged into the layer as one
/// edit when the pen lifts.
pub trait LiveStroke: Send + Sync + std::fmt::Debug {
    /// The layer it is painted on.
    fn layer(&self) -> EntityId;

    /// The layer pixels `[x0, y0, x1, y1]` it may change, or `None` while
    /// it changes nothing.
    fn bounds(&self) -> Option<[i64; 4]>;

    /// The layer's straight RGBA (0 to 1) at layer pixel `(x, y)` with the
    /// stroke on it, where `under` is the layer's own pixel there.
    fn over(&self, x: i64, y: i64, under: [f32; 4]) -> [f32; 4];
}

/// Composites the rectangle `[x0, y0, x1, y1]` of `picture` as straight
/// RGBA8, row by row.
#[must_use]
pub fn render(arena: &Arena, picture: EntityId, rect: [u32; 4], options: RenderOptions) -> Vec<u8> {
    render_view(arena, picture, rect, options, None)
}

/// The whole picture flattened into one straight RGBA8 raster.
#[must_use]
pub fn flatten(arena: &Arena, picture: EntityId, options: RenderOptions) -> Option<RasterTile2D> {
    flatten_view(arena, picture, options, None)
}

/// The screen image of one picture, kept in step with the arena.
#[derive(Debug)]
pub struct Compositor {
    picture: EntityId,
    size: [u32; 2],
    display: Vec<u8>,
    seen: Vec<(EntityId, u64)>,
    version: u64,
    view: Option<FrameView>,
    /// The rectangles repainted lately, by the version each made, so a
    /// texture can take just what changed (see [`Self::changed_since`]).
    changes: std::collections::VecDeque<(u64, Vec<[u32; 4]>)>,
    /// The newest version no longer on record: what changed up to it is
    /// unknown.
    forgotten: u64,
    /// The layer being painted and the stacks around it.
    focus: Option<Focus>,
    /// Each layer's [`Occupancy`], for the revision and offset it was
    /// found at.
    occupancy: std::collections::HashMap<EntityId, (u64, [i64; 2], std::sync::Arc<Occupancy>)>,
    /// The stroke being painted, shown over its layer (see
    /// [`Self::set_live`]).
    live: Option<std::sync::Arc<dyn LiveStroke>>,
    /// Each layer's palette color shows on the canvas (see
    /// [`Self::set_palette_colors`]).
    palette_colors: bool,
    /// The layer a selection is being drawn on (see
    /// [`Self::set_selection_sketch`]).
    sketch: Option<EntityId>,
    /// There was no memory for the screen image, and nobody was told yet.
    starved: bool,
    /// What each tile showed when the screen image was last known to
    /// match the arena (see [`Looks`]).
    looks: Option<Looks>,
    /// How many looks in a row found the arena unchanged while the looks
    /// were out of date.
    calm: u8,
    /// The composited tiles kept, for a state of the layers seen again.
    tiles: tiles::TileCache,
    /// The tiles a change of the layers touched that are not composited
    /// yet (see [`Self::sync_within`]), by their place in rows from the
    /// top left.
    waiting: std::collections::BTreeSet<u32>,
    /// The tiles a stroke's refresh painted through its kept stacks
    /// (see `stroke::Focus`, which keeps bytes): a step off at most, and
    /// composited again once the stroke is over.
    rough: std::collections::BTreeSet<u32>,
    /// The view changed since the last look (see [`Self::set_view`]).
    view_changed: bool,
    /// The version of the last change of what the picture shows (see
    /// [`Self::content_version`]).
    content: u64,
    /// How many tiles a second the last timed composite made.
    rate: f64,
    /// How many waiting tiles are composited at once whatever time a
    /// frame is given.
    small_change: usize,
}

/// What each 64 pixel tile of the picture showed, as a number a tile
/// (see `tiles::tile_hashes`), at the arena state `signature`. The screen
/// image is trusted to match them only while the compositor's own record
/// of the arena is that same signature: a stroke repaints its tiles and
/// moves the record on without them.
#[derive(Debug)]
struct Looks {
    signature: Vec<(EntityId, u64)>,
    hashes: Vec<u64>,
}

/// Versions come from one count for every compositor, so a texture made
/// from another one (a picture closed and opened again) never passes for
/// this one's.
fn next_version() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

impl Compositor {
    /// A compositor for `picture`; it renders on the first [`Self::sync`].
    #[must_use]
    pub fn new(picture: EntityId) -> Self {
        let version = next_version();
        Self {
            picture,
            size: [0, 0],
            display: Vec::new(),
            seen: Vec::new(),
            version,
            view: None,
            changes: std::collections::VecDeque::new(),
            forgotten: version,
            focus: None,
            occupancy: std::collections::HashMap::new(),
            live: None,
            palette_colors: false,
            sketch: None,
            starved: false,
            looks: None,
            calm: 0,
            tiles: tiles::TileCache::default(),
            waiting: std::collections::BTreeSet::new(),
            rough: std::collections::BTreeSet::new(),
            view_changed: false,
            content: version,
            rate: 0.0,
            small_change: tiles::SMALL_CHANGE,
        }
    }

    /// Whether the screen image could not be made for want of memory
    /// since the last call: true once, for a word to the person.
    pub fn take_starved(&mut self) -> bool {
        std::mem::take(&mut self.starved)
    }

    /// Shows `layer`, one a selection is being drawn on, half as solid and
    /// in plain gray (`None`: no layer so). Only the screen image changes,
    /// never the layer; composited on the next [`Self::sync`].
    pub fn set_selection_sketch(&mut self, layer: Option<EntityId>) {
        if self.sketch != layer {
            self.sketch = layer;
            self.view_changed = true;
            self.focus = None;
        }
    }

    /// Shows `live` (a stroke not yet in its layer's pixels) over its
    /// layer from now on, or stops showing one (`None`: the stroke was
    /// merged into the layer, or given up). What the old and the new
    /// stroke cover is composited again at once.
    pub fn set_live(&mut self, arena: &Arena, live: Option<std::sync::Arc<dyn LiveStroke>>) {
        let mut rects = Vec::new();
        for stroke in self.live.iter().chain(live.iter()) {
            if let Some(rect) = self.live_rect(arena, stroke.as_ref()) {
                rects.push(rect);
            }
        }
        let painted = live
            .as_ref()
            .or(self.live.as_ref())
            .map(|stroke| stroke.layer());
        self.live = live;
        if !rects.is_empty() && self.size != [0, 0] {
            self.refresh_rects(arena, &rects, painted);
        }
    }

    /// The stroke shown over its layer, if one is.
    #[must_use]
    pub fn live(&self) -> Option<&std::sync::Arc<dyn LiveStroke>> {
        self.live.as_ref()
    }

    /// The picture pixels `stroke` may change, cut to the picture.
    fn live_rect(&self, arena: &Arena, stroke: &dyn LiveStroke) -> Option<[u32; 4]> {
        let [x0, y0, x1, y1] = stroke.bounds()?;
        let offset = arena
            .get_by_id(stroke.layer())
            .map(|entity| picture::LayerStyle::of(entity).offset)
            .unwrap_or_default();
        // In the layer's own picture pixels, unclamped: the frame may
        // move them onto the canvas from outside it.
        let clamp = |value: i64| value.clamp(0, i64::from(u32::MAX)) as u32;
        let rect = [
            clamp(x0 + offset[0]),
            clamp(y0 + offset[1]),
            clamp(x1 + offset[0]),
            clamp(y1 + offset[1]),
        ];
        // Where the canvas shows them, cut to the picture.
        let [x0, y0, x1, y1] = *self
            .shown_rects(arena, &[rect], Some(stroke.layer()))
            .first()?;
        let rect = [
            x0.min(self.size[0]),
            y0.min(self.size[1]),
            x1.min(self.size[0]),
            y1.min(self.size[1]),
        ];
        (rect[0] < rect[2] && rect[1] < rect[3]).then_some(rect)
    }

    /// The picture it shows.
    #[must_use]
    pub fn picture(&self) -> EntityId {
        self.picture
    }

    /// Opaque RGBA8 pixels for the screen (a checkerboard shows through
    /// transparent areas), their size and a version that changes with them.
    #[must_use]
    pub fn display(&self) -> (&[u8], [u32; 2], u64) {
        (&self.display, self.size, self.version)
    }

    /// The screen color at a picture pixel.
    #[must_use]
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.size[0] || y >= self.size[1] {
            return None;
        }
        let at = (y as usize * self.size[0] as usize + x as usize) * 4;
        self.display.get(at..at + 4)?.try_into().ok()
    }

    /// The rectangles `[x0, y0, x1, y1]` holding every pixel that changed
    /// since `version` (none when nothing did), or `None` when that is too
    /// long ago to know.
    #[must_use]
    pub fn changed_since(&self, version: u64) -> Option<Vec<[u32; 4]>> {
        if version == self.version {
            return Some(Vec::new());
        }
        // Every change after `version` must still be on record.
        if version < self.forgotten || version > self.version {
            return None;
        }
        let mut rects: Vec<[u32; 4]> = self
            .changes
            .iter()
            .filter(|(made, _)| *made > version)
            .flat_map(|(_, rects)| rects.iter().copied())
            .collect();
        // Many small pieces cost more to send one by one than together.
        if rects.len() > 256 {
            let all = rects
                .iter()
                .fold(rects[0], |[a, b, c, d], [x0, y0, x1, y1]| {
                    [a.min(*x0), b.min(*y0), c.max(*x1), d.max(*y1)]
                });
            rects = vec![all];
        }
        Some(rects)
    }

    fn signature(&self, arena: &Arena) -> Vec<(EntityId, u64)> {
        signature(arena, self.picture)
    }

    /// Recomposites what the layers changed since the last look: the
    /// tiles that show something else, all of them at once. Returns
    /// `true` if the image changed.
    pub fn sync(&mut self, arena: &Arena) -> bool {
        self.follow(arena, None)
    }
}

#[cfg(test)]
#[path = "composite_picture_layers_check_behavior.rs"]
mod tests;
