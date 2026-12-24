//! Opening files and keeping track of the open documents.

use super::*;

/// `true` when the extension of `path` is one of `extensions`, in any
/// case.
pub(super) fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extensions.contains(&extension.to_ascii_lowercase().as_str()))
}

/// `true` for a picture file Sue Paint opens as a canvas.
pub(crate) fn opens(path: &Path) -> bool {
    has_extension(path, OPENS)
}

impl Doc {
    pub(crate) fn new(picture: EntityId) -> Self {
        Self {
            picture,
            view: View::default(),
            compositor: Compositor::new(picture),
            layer: None,
            frame: 0,
            track: 0,
            playing: None,
            ruler_on: true,
            snap_ruler: true,
            show_rulers: true,
            picked: Vec::new(),
            selection: None,
            last_selection: None,
            edges: None,
            window: None,
        }
    }

    /// Replaces the selection (`None` deselects), keeping the old one for
    /// Reselect.
    pub fn set_selection(&mut self, selection: Option<Selection>) {
        let selection = selection.filter(|selection| !selection.is_empty());
        if let Some(old) = self.selection.take() {
            self.last_selection = Some(old);
        }
        self.selection = selection;
        self.edges = None;
    }

}

/// The last brush stroke begun on this thread, as the brush engine took
/// it (for the runtime tests: every brush sub tool paints through the
/// engine's worker).
#[must_use]
pub fn last_stroke() -> Option<StrokeSeen> {
    LAST_STROKE.with(|last| last.borrow().clone())
}

/// Notes `seen` as what the canvas shows of an animation now.
pub(crate) fn saw_view(seen: ViewSeen) {
    LAST_VIEW.with(|last| *last.borrow_mut() = Some(seen));
}

/// What the canvas showed of an animation in the last frame on this
/// thread (for the runtime tests).
#[must_use]
pub fn last_view() -> Option<ViewSeen> {
    LAST_VIEW.with(|last| last.borrow().clone())
}

/// Asks the canvas to read the screen colors of picture pixels `points`
/// in every frame from now on (for the runtime tests; none stops it).
pub fn probe_canvas(points: Vec<[u32; 2]>) {
    CANVAS_PROBE.with(|probe| *probe.borrow_mut() = (points, Vec::new()));
}

/// The screen colors the canvas showed at the points [`probe_canvas`]
/// asked for, in its last frame on this thread.
#[must_use]
pub fn canvas_probed() -> Vec<Option<[u8; 4]>> {
    CANVAS_PROBE.with(|probe| probe.borrow().1.clone())
}

/// Reads the points asked for off `compositor`, when any are.
pub(crate) fn probe_with(compositor: &crate::composite::Compositor) {
    CANVAS_PROBE.with(|probe| {
        let mut probe = probe.borrow_mut();
        if probe.0.is_empty() {
            return;
        }
        let seen = probe
            .0
            .iter()
            .map(|[x, y]| compositor.pixel(*x, *y))
            .collect();
        probe.1 = seen;
    });
}

/// A texture key for an entity, so each picture and thumbnail has its own.
pub(crate) fn texture_key(id: EntityId, salt: u64) -> u64 {
    let bits = id.to_u128();
    (bits as u64) ^ ((bits >> 64) as u64) ^ salt
}

impl SuePaint {
    // ----- Puppet warp ------------------------------------------------------

    // ----- Reading the state ------------------------------------------------

    /// `true` while the studio slides away.
    pub(crate) fn leaving(&self) -> bool {
        !self.present
    }

    pub(crate) fn doc(&self) -> Option<&Doc> {
        self.docs.get(self.active)
    }

    pub(crate) fn doc_mut(&mut self) -> Option<&mut Doc> {
        self.docs.get_mut(self.active)
    }

    pub(crate) fn picture(&self) -> Option<EntityId> {
        self.doc().map(|doc| doc.picture)
    }

    pub(crate) fn layer(&self) -> Option<EntityId> {
        self.doc().and_then(|doc| doc.layer)
    }

    /// The color brushes paint with.
    pub(crate) fn drawing_color(&self) -> [u8; 3] {
        if self.sub_active { self.sub } else { self.main }
    }

    /// Sets the color brushes paint with.
    pub(crate) fn set_drawing_color(&mut self, rgb: [u8; 3]) {
        if self.sub_active {
            self.sub = rgb;
        } else {
            self.main = rgb;
        }
        let hsv = color::Hsv::from_rgb(color::unit(rgb));
        if hsv.s > 0.0 && hsv.v > 0.0 {
            self.hue = hsv.h;
        }
        self.hex = color::hex(rgb);
    }

    /// The current layer's panel facts.
    pub(crate) fn layer_info(&self, arena: &Arena) -> Option<doc::LayerInfo> {
        let (picture, layer) = (self.picture()?, self.layer()?);
        doc::layers(arena, picture)
            .into_iter()
            .find(|info| info.id == layer)
    }

    /// The current layer if brushes may paint on it, or why not.
    /// The current layer if raster tools can work on it: not a vector
    /// layer, which only pens, brushes and erasers draw on.
    pub(crate) fn paintable(&self, arena: &Arena) -> Result<doc::LayerInfo, String> {
        let info = self.drawable(arena)?;
        Ok(info)
    }

    /// The current layer if pens and brushes can draw on it.
    pub(crate) fn drawable(&self, arena: &Arena) -> Result<doc::LayerInfo, String> {
        if let Some(info) = self.layer_info(arena)
            && crate::three::is_3d(arena, info.id)
        {
            return Err(tr!("n-3d-layer-draw-layer-above-use", name = info.name));
        }
        let info = self.layer_info(arena).ok_or(tr!("pick-layer-draw-first"))?;
        // A File Object layer shows its file: it is rasterized first.
        if Self::is_file_object(arena, info.id) {
            return Err(tr!("file-object-rasterize-to-draw", name = info.name));
        }
        match info.kind {
            LayerKind::Raster => {}
            LayerKind::Paper => return Err(tr!("paper-layer-cannot-drawn")),
            LayerKind::Other if doc::is_folder(arena, info.id) => {
                return Err(tr!("folder-pick-layer-draw", name = info.name));
            }
            LayerKind::Other => return Err(tr!("cannot-be-drawn-on-yet", name = info.name)),
        }
        if info.locked {
            return Err(tr!("is-locked", name = info.name));
        }
        if !info.style.visible {
            return Err(tr!("is-hidden", name = info.name));
        }
        if doc::raster(arena, info.id).is_none_or(|raster| raster.format() != PixelFormat::Rgba8) {
            return Err(tr!("is-not-an-rgba-layer", name = info.name));
        }
        Ok(info)
    }

    // ----- Keeping up with the arena ---------------------------------------

    // ----- Applying edits ---------------------------------------------------

    /// Applies an arena edit through the global history.
    pub(crate) fn apply(
        cx: &mut AppletContext<'_>,
        edit: impl ReversibleTransaction<Arena> + 'static,
    ) -> bool {
        match cx.apply(ArenaEdit(edit)) {
            Ok(_) => true,
            Err(error) => {
                cx.fail(tr!("sue-paint", error = error));
                false
            }
        }
    }

    /// Rewrites the current layer's pixels as one undo step.
    pub(crate) fn rewrite(
        &mut self,
        cx: &mut AppletContext<'_>,
        label: &str,
        change: impl FnOnce(&mut [u8], u32, u32),
    ) {
        let info = match self.paintable(&cx.world.arena) {
            Ok(info) => info,
            Err(error) => {
                cx.fail(error);
                return;
            }
        };
        match doc::rewrite(&cx.world.arena, info.id, label, change) {
            Ok(Some(edit)) => {
                Self::apply(cx, edit);
            }
            Ok(None) => cx.notify(tr!("nothing-changed", label = label)),
            Err(error) => cx.fail(error),
        }
    }

    /// Changes the view of the current tab.
    pub(crate) fn with_view(
        &mut self,
        cx: &AppletContext<'_>,
        change: impl FnOnce(&mut View, Rect, [u32; 2]),
    ) {
        let viewport = self.viewport;
        let Some(doc) = self.docs.get_mut(self.active) else {
            return;
        };
        let Some(size) = cx
            .world
            .arena
            .get_by_id(doc.picture)
            .ok()
            .and_then(picture::size)
        else {
            return;
        };
        change(&mut doc.view, viewport, size);
    }

    // ----- The frame ----------------------------------------------------------

}

/// Sue Paint's applet id.
pub(crate) fn me_id() -> AppletId {
    AppletId::new(ID).expect("a valid id")
}

/// Mirrors RGBA pixels left to right and/or top to bottom.
pub fn mirror(pixels: &mut [u8], width: u32, height: u32, flip_h: bool, flip_v: bool) {
    let source = pixels.to_vec();
    for y in 0..height {
        for x in 0..width {
            let sx = if flip_h { width - 1 - x } else { x };
            let sy = if flip_v { height - 1 - y } else { y };
            let from = ((sy * width + sx) * 4) as usize;
            let to = ((y * width + x) * 4) as usize;
            pixels[to..to + 4].copy_from_slice(&source[from..from + 4]);
        }
    }
}

/// An 8-bit RGBA copy of any raster (gray and float pictures convert).
pub(crate) fn to_rgba(raster: &RasterTile2D) -> RasterTile2D {
    let (width, height) = (raster.width(), raster.height());
    let pixels = match (raster.format(), raster.bytes(), raster.f32_samples()) {
        (PixelFormat::Rgba8, Some(bytes), _) => bytes.to_vec(),
        (PixelFormat::Gray8, Some(bytes), _) => bytes
            .iter()
            .flat_map(|value| [*value, *value, *value, 255])
            .collect(),
        (_, _, Some(samples)) => samples
            .iter()
            .map(|value| (value.clamp(0.0, 1.0) * 255.0).round() as u8)
            .collect(),
        _ => vec![0; width as usize * height as usize * 4],
    };
    RasterTile2D::from_bytes(width, height, PixelFormat::Rgba8, pixels)
        .unwrap_or_else(|_| RasterTile2D::new(1, 1, PixelFormat::Rgba8).expect("a 1 by 1 raster"))
}
