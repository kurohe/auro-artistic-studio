/// One rectangle of an 8-bit raster, before and after an edit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RasterPatch {
    /// Left edge, in pixels.
    pub x: u32,
    /// Top edge, in pixels.
    pub y: u32,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The rectangle's bytes before the edit, row by row.
    pub before: Vec<u8>,
    /// The rectangle's bytes after the edit, row by row.
    pub after: Vec<u8>,
}

impl RasterPatch {
    /// Copies a rectangle of `raster`, row by row. `None` if the raster is
    /// not 8-bit or the rectangle does not fit inside it.
    #[must_use]
    pub fn read(raster: &RasterTile2D, x: u32, y: u32, width: u32, height: u32) -> Option<Vec<u8>> {
        let (stride, pixel, row) = patch_layout(raster, x, y, width, height)?;
        let bytes = raster.bytes()?;
        let mut out = Vec::with_capacity(row * height as usize);
        for line in 0..height as usize {
            let at = (y as usize + line) * stride + x as usize * pixel;
            out.extend_from_slice(&bytes[at..at + row]);
        }
        Some(out)
    }

    /// A patch of `before` and the rectangle as `raster` holds it now (after
    /// an edit that already happened in place). `None` as for [`Self::read`]
    /// or if `before` has the wrong length.
    #[must_use]
    pub fn capture(
        raster: &RasterTile2D,
        [x, y, width, height]: [u32; 4],
        before: Vec<u8>,
    ) -> Option<Self> {
        let after = Self::read(raster, x, y, width, height)?;
        (after.len() == before.len()).then_some(Self {
            x,
            y,
            width,
            height,
            before,
            after,
        })
    }

    fn write(&self, raster: &mut RasterTile2D, after: bool) -> Result<(), TxnError> {
        let (stride, pixel, row) = patch_layout(raster, self.x, self.y, self.width, self.height)
            .ok_or_else(|| TxnError::new("the patch does not fit the raster"))?;
        let source = if after { &self.after } else { &self.before };
        if source.len() != row * self.height as usize {
            return Err(TxnError::new("the patch has the wrong size"));
        }
        // Only the tiles under the patch change, so a save after an undo
        // re-encodes no other tile.
        let bytes = raster
            .bytes_mut_in([self.x, self.y, self.width, self.height])
            .ok_or_else(|| TxnError::new("the raster is not 8-bit"))?;
        for line in 0..self.height as usize {
            let at = (self.y as usize + line) * stride + self.x as usize * pixel;
            bytes[at..at + row].copy_from_slice(&source[line * row..(line + 1) * row]);
        }
        Ok(())
    }
}

/// Row stride, bytes per pixel and bytes per patch row, if the rectangle
/// fits an 8-bit raster.
fn patch_layout(
    raster: &RasterTile2D,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
) -> Option<(usize, usize, usize)> {
    let fits = width > 0
        && height > 0
        && x.checked_add(width)
            .is_some_and(|right| right <= raster.width())
        && y.checked_add(height)
            .is_some_and(|bottom| bottom <= raster.height());
    if !fits || raster.format() == PixelFormat::RgbaF32 {
        return None;
    }
    let pixel = raster.format().bytes_per_pixel();
    Some((
        raster.width() as usize * pixel,
        pixel,
        width as usize * pixel,
    ))
}

/// Pixels an edit changed in one entity's raster base: a brush stroke, a
/// fill or a filter. Only the touched rectangles are stored, before and
/// after; apply writes `after`, revert writes `before`. Usually recorded
/// with [`crate::UndoStack::record`] once the edit happened in place.
#[derive(Clone, Debug)]
pub struct RasterEdit {
    id: EntityId,
    label: String,
    patches: Vec<RasterPatch>,
}

impl RasterEdit {
    /// An edit of the raster of `id`.
    pub fn new(id: EntityId, label: impl Into<String>, patches: Vec<RasterPatch>) -> Self {
        Self {
            id,
            label: label.into(),
            patches,
        }
    }

    /// The edited entity.
    #[must_use]
    pub fn id(&self) -> EntityId {
        self.id
    }

    /// The changed rectangles.
    #[must_use]
    pub fn patches(&self) -> &[RasterPatch] {
        &self.patches
    }

    /// `true` if nothing changed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.patches.is_empty()
    }

    fn write(&self, arena: &mut Arena, after: bool) -> Result<(), TxnError> {
        let entity = arena.get_by_id_mut(self.id)?;
        let Some(ComponentData::RasterTile2D(raster)) =
            entity.component_mut(ComponentKind::RasterTile2D)
        else {
            return Err(TxnError::new("the entity has no raster"));
        };
        // Check every patch first, so a bad one changes nothing.
        for patch in &self.patches {
            patch_layout(raster, patch.x, patch.y, patch.width, patch.height)
                .ok_or_else(|| TxnError::new("the patch does not fit the raster"))?;
        }
        let order: Box<dyn Iterator<Item = &RasterPatch>> = if after {
            Box::new(self.patches.iter())
        } else {
            Box::new(self.patches.iter().rev())
        };
        for patch in order {
            patch.write(raster, after)?;
        }
        Ok(())
    }
}

impl ReversibleTransaction<Arena> for RasterEdit {
    fn label(&self) -> String {
        self.label.clone()
    }

    fn apply(&mut self, arena: &mut Arena) -> Result<(), TxnError> {
        self.write(arena, true)
    }

    fn revert(&mut self, arena: &mut Arena) -> Result<(), TxnError> {
        self.write(arena, false)
    }
}
