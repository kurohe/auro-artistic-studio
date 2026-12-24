//! The seven typed buffer components every entity is built from.

use std::fmt;
use std::ops::Range;

use crate::codec::{CodecError, Reader, Writer};
use crate::pixels::{PixelReader, PixelWriter, TILED};
use crate::{CoreError, EntityId, Shared};

/// Discriminant of the seven typed buffer components.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ComponentKind {
    /// UTF-8 text.
    StringBuffer,
    /// Interleaved 32-bit float audio.
    PCMFloat1D,
    /// Cubic Bézier chain in 2D.
    VectorSpline2D,
    /// A tile of pixels.
    RasterTile2D,
    /// Indexed triangle mesh.
    MeshBuffer3D,
    /// Interval on the global flick clock.
    TimeSpan,
    /// Syntax or scene-graph node.
    ASTNode,
}

impl ComponentKind {
    /// Every kind, in declaration order.
    pub const ALL: [Self; 7] = [
        Self::StringBuffer,
        Self::PCMFloat1D,
        Self::VectorSpline2D,
        Self::RasterTile2D,
        Self::MeshBuffer3D,
        Self::TimeSpan,
        Self::ASTNode,
    ];

    /// The kind's canonical name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::StringBuffer => "StringBuffer",
            Self::PCMFloat1D => "PCMFloat1D",
            Self::VectorSpline2D => "VectorSpline2D",
            Self::RasterTile2D => "RasterTile2D",
            Self::MeshBuffer3D => "MeshBuffer3D",
            Self::TimeSpan => "TimeSpan",
            Self::ASTNode => "ASTNode",
        }
    }

    /// The kind with [`Self::name`] `name`.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }

    /// The class an entity gets when this kind is its base.
    #[must_use]
    pub const fn default_class(self) -> &'static str {
        match self {
            Self::StringBuffer => "sue.text",
            Self::PCMFloat1D => "sue.audio",
            Self::VectorSpline2D => "sue.vector",
            Self::RasterTile2D => "sue.image",
            Self::MeshBuffer3D => "sue.mesh",
            Self::TimeSpan => "sue.span",
            Self::ASTNode => "sue.node",
        }
    }
}

impl fmt::Display for ComponentKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

// ─── StringBuffer ───────────────────────────────────────────────────────────

/// UTF-8 text addressed by byte offsets that must fall on character boundaries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StringBuffer {
    text: String,
}

impl StringBuffer {
    /// An empty buffer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Length in bytes.
    #[must_use]
    pub fn len(&self) -> usize {
        self.text.len()
    }

    /// `true` if the buffer holds no text.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Inserts `text` at byte `offset`.
    ///
    /// # Errors
    /// [`CoreError::OutOfBounds`] or [`CoreError::NotCharBoundary`] for a bad offset.
    pub fn insert(&mut self, offset: usize, text: &str) -> Result<(), CoreError> {
        self.check_offset(offset)?;
        self.text.insert_str(offset, text);
        Ok(())
    }

    /// Removes the byte `range` and returns the removed text.
    ///
    /// # Errors
    /// [`CoreError::OutOfBounds`] or [`CoreError::NotCharBoundary`] for a bad range.
    pub fn remove(&mut self, range: Range<usize>) -> Result<String, CoreError> {
        if range.start > range.end {
            return Err(CoreError::OutOfBounds {
                offset: range.start,
                len: self.text.len(),
            });
        }
        self.check_offset(range.start)?;
        self.check_offset(range.end)?;
        Ok(self.text.drain(range).collect())
    }

    fn check_offset(&self, offset: usize) -> Result<(), CoreError> {
        if offset > self.text.len() {
            return Err(CoreError::OutOfBounds {
                offset,
                len: self.text.len(),
            });
        }
        if !self.text.is_char_boundary(offset) {
            return Err(CoreError::NotCharBoundary { offset });
        }
        Ok(())
    }
}

impl From<&str> for StringBuffer {
    fn from(text: &str) -> Self {
        Self { text: text.into() }
    }
}

impl From<String> for StringBuffer {
    fn from(text: String) -> Self {
        Self { text }
    }
}

// ─── PCMFloat1D ─────────────────────────────────────────────────────────────

/// Interleaved 32-bit float PCM audio.
#[derive(Clone, Debug, PartialEq)]
pub struct PCMFloat1D {
    sample_rate: u32,
    channels: u16,
    samples: Vec<f32>,
}

impl PCMFloat1D {
    /// Wraps interleaved `samples`.
    ///
    /// # Errors
    /// [`CoreError::InvalidBuffer`] if the rate or channel count is zero, or the
    /// sample count is not a multiple of the channel count.
    pub fn new(sample_rate: u32, channels: u16, samples: Vec<f32>) -> Result<Self, CoreError> {
        if sample_rate == 0 {
            return Err(CoreError::InvalidBuffer("sample rate must be non-zero"));
        }
        if channels == 0 {
            return Err(CoreError::InvalidBuffer("channel count must be non-zero"));
        }
        if !samples.len().is_multiple_of(usize::from(channels)) {
            return Err(CoreError::InvalidBuffer(
                "sample count must be a multiple of the channel count",
            ));
        }
        Ok(Self {
            sample_rate,
            channels,
            samples,
        })
    }

    /// Samples per second, per channel.
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Number of interleaved channels.
    #[must_use]
    pub fn channels(&self) -> u16 {
        self.channels
    }

    /// Number of frames (samples per channel).
    #[must_use]
    pub fn frames(&self) -> usize {
        self.samples.len() / usize::from(self.channels)
    }

    /// The interleaved samples.
    #[must_use]
    pub fn samples(&self) -> &[f32] {
        &self.samples
    }
}

// ─── VectorSpline2D ─────────────────────────────────────────────────────────

/// A chain of cubic Bézier segments stored as `3n + 1` knots:
/// `p0, c0a, c0b, p1, c1a, c1b, p2, …`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VectorSpline2D {
    knots: Vec<[f32; 2]>,
    closed: bool,
}

impl VectorSpline2D {
    /// Wraps a knot list.
    ///
    /// # Errors
    /// [`CoreError::InvalidBuffer`] unless the list is empty or has `3n + 1` knots.
    pub fn new(knots: Vec<[f32; 2]>, closed: bool) -> Result<Self, CoreError> {
        if !knots.is_empty() && !(knots.len() - 1).is_multiple_of(3) {
            return Err(CoreError::InvalidBuffer(
                "a cubic Bézier chain needs 3n + 1 knots",
            ));
        }
        Ok(Self { knots, closed })
    }

    /// The knots.
    #[must_use]
    pub fn knots(&self) -> &[[f32; 2]] {
        &self.knots
    }

    /// `true` if the last point connects back to the first.
    #[must_use]
    pub fn closed(&self) -> bool {
        self.closed
    }
}

// ─── RasterTile2D ───────────────────────────────────────────────────────────

/// Pixel layout of a [`RasterTile2D`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PixelFormat {
    /// One 8-bit channel.
    Gray8,
    /// Four 8-bit channels.
    Rgba8,
    /// Four 32-bit float channels (HDR / linear light).
    RgbaF32,
}

impl PixelFormat {
    /// The byte that names this format in a file. Codes are never reused.
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::Gray8 => 0,
            Self::Rgba8 => 1,
            Self::RgbaF32 => 2,
        }
    }

    /// The format a file's code names, if this build knows it.
    #[must_use]
    pub const fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::Gray8),
            1 => Some(Self::Rgba8),
            2 => Some(Self::RgbaF32),
            _ => None,
        }
    }

    /// Channels per pixel.
    #[must_use]
    pub const fn channels(self) -> usize {
        match self {
            Self::Gray8 => 1,
            Self::Rgba8 | Self::RgbaF32 => 4,
        }
    }

    /// Bytes per pixel.
    #[must_use]
    pub const fn bytes_per_pixel(self) -> usize {
        match self {
            Self::Gray8 => 1,
            Self::Rgba8 => 4,
            Self::RgbaF32 => 16,
        }
    }
}

/// Backing storage of a [`RasterTile2D`]. The samples sit in a [`Shared`]
/// buffer, so a clone is another handle to the same samples and copies
/// none of them.
#[derive(Clone, Debug, PartialEq)]
pub enum PixelStorage {
    /// 8-bit channels (`Gray8`, `Rgba8`).
    U8(Shared<Vec<u8>>),
    /// 32-bit float channels (`RgbaF32`).
    F32(Shared<Vec<f32>>),
}

/// A rectangular tile of pixels.
///
/// The pixels are shared and copy-on-write. `clone` is a snapshot that
/// costs a reference count: a clone of a raster, of its entity or of the
/// whole arena reads the pixels as they were at that moment, on any
/// thread, for as long as it lives. The first write after a snapshot was
/// taken ([`Self::bytes_mut`]) copies the
/// buffer once, and only if the snapshot is still alive; a raster nobody
/// else holds is written in place. [`crate::shared_copies`] counts the
/// copies.
///
/// Every 256 px tile ([`crate::pixels::TILE_SIZE`]) carries a revision
/// ([`Self::tile_revisions`]): a number no other write anywhere was
/// given, set whenever the tile may have changed. Each way to write the
/// pixels sets it ([`Self::bytes_mut`] for
/// every tile, [`Self::bytes_mut_in`] for the tiles a rectangle touches),
/// and a clone keeps the revisions of what it shares, so two tiles with
/// one revision hold the same pixels. Saving uses it to skip tiles that
/// did not change. Revisions are not part of the file and play no part in
/// `==`.
#[derive(Clone, Debug)]
pub struct RasterTile2D {
    width: u32,
    height: u32,
    format: PixelFormat,
    pixels: PixelStorage,
    revisions: Vec<u64>,
}

impl PartialEq for RasterTile2D {
    /// Same size, format and pixels; tile revisions do not count.
    fn eq(&self, other: &Self) -> bool {
        self.width == other.width
            && self.height == other.height
            && self.format == other.format
            && self.pixels == other.pixels
    }
}

/// A revision no tile was given before, in this run.
fn fresh_revision() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// The revisions of a new `width` by `height` raster: one fresh number.
fn new_revisions(width: u32, height: u32) -> Vec<u64> {
    let size = crate::pixels::TILE_SIZE;
    let count = width.div_ceil(size) as usize * height.div_ceil(size) as usize;
    vec![fresh_revision(); count]
}

/// From how many samples a buffer is asked for in a way that can fail
/// first, and blank 8-bit buffers are shared ([`RasterTile2D::blank`]).
const LARGE_BUFFER: usize = 1 << 20;

/// Whether `len` samples of `T` can be had now. `vec!` ends the program
/// when there is no memory; a canvas too large for the computer must be
/// an error someone can read instead.
fn fits_in_memory<T>(len: usize) -> Result<(), CoreError> {
    if len < LARGE_BUFFER {
        return Ok(());
    }
    let mut probe: Vec<T> = Vec::new();
    probe
        .try_reserve_exact(len)
        .map_err(|_| CoreError::InvalidBuffer("not enough memory for a picture this large"))
}

/// The blank 8-bit buffers alive now, by length: watched, never held.
static BLANKS: std::sync::Mutex<Vec<(usize, std::sync::Weak<Vec<u8>>)>> =
    std::sync::Mutex::new(Vec::new());

/// A zeroed 8-bit buffer of `len` samples: the one other blank rasters
/// of that length still share, else a new one.
fn blank_bytes(len: usize) -> Result<Shared<Vec<u8>>, CoreError> {
    if len < LARGE_BUFFER {
        return Ok(Shared::new(vec![0; len]));
    }
    let mut blanks = BLANKS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    blanks.retain(|(_, watched)| watched.strong_count() > 0);
    if let Some(shared) = blanks
        .iter()
        .filter(|(length, _)| *length == len)
        .find_map(|(_, watched)| Shared::revive(watched))
    {
        return Ok(shared);
    }
    fits_in_memory::<u8>(len)?;
    let shared = Shared::new(vec![0; len]);
    blanks.push((len, shared.watch()));
    Ok(shared)
}

impl RasterTile2D {
    /// A zero-filled tile with a buffer of its own.
    ///
    /// # Errors
    /// [`CoreError::InvalidBuffer`] for a zero or overflowing size, or
    /// one there is no memory for.
    pub fn new(width: u32, height: u32, format: PixelFormat) -> Result<Self, CoreError> {
        let len = Self::sample_count(width, height, format)?;
        let pixels = match format {
            PixelFormat::Gray8 | PixelFormat::Rgba8 => {
                fits_in_memory::<u8>(len)?;
                PixelStorage::U8(Shared::new(vec![0; len]))
            }
            PixelFormat::RgbaF32 => {
                fits_in_memory::<f32>(len)?;
                PixelStorage::F32(Shared::new(vec![0.0; len]))
            }
        };
        Ok(Self {
            width,
            height,
            format,
            pixels,
            revisions: new_revisions(width, height),
        })
    }

    /// A zero-filled tile for a layer nothing is drawn on yet. Large
    /// blank tiles of one size share one buffer of zeros until each is
    /// first written (copy-on-write, as any shared pixels), so the blank
    /// pages of a comic and the new layers of a page cost no memory
    /// until they are drawn on: eight pages at 600 dots an inch took
    /// 835 MB before a line was drawn, and a few hundred pages more than
    /// a computer has, which ended the program.
    ///
    /// # Errors
    /// As [`Self::new`].
    pub fn blank(width: u32, height: u32, format: PixelFormat) -> Result<Self, CoreError> {
        if format == PixelFormat::RgbaF32 {
            return Self::new(width, height, format);
        }
        let len = Self::sample_count(width, height, format)?;
        Ok(Self {
            width,
            height,
            format,
            pixels: PixelStorage::U8(blank_bytes(len)?),
            revisions: new_revisions(width, height),
        })
    }

    /// Wraps 8-bit pixel data without copying it.
    ///
    /// # Errors
    /// [`CoreError::InvalidBuffer`] if `format` is not 8-bit or the length is wrong.
    pub fn from_bytes(
        width: u32,
        height: u32,
        format: PixelFormat,
        bytes: Vec<u8>,
    ) -> Result<Self, CoreError> {
        if format == PixelFormat::RgbaF32 {
            return Err(CoreError::InvalidBuffer("RgbaF32 tiles need f32 samples"));
        }
        if bytes.len() != Self::sample_count(width, height, format)? {
            return Err(CoreError::InvalidBuffer(
                "pixel byte count does not match size",
            ));
        }
        Ok(Self {
            width,
            height,
            format,
            pixels: PixelStorage::U8(Shared::new(bytes)),
            revisions: new_revisions(width, height),
        })
    }

    /// Wraps `RgbaF32` samples without copying them.
    ///
    /// # Errors
    /// [`CoreError::InvalidBuffer`] if the sample count does not match the size.
    pub fn from_f32(width: u32, height: u32, samples: Vec<f32>) -> Result<Self, CoreError> {
        if samples.len() != Self::sample_count(width, height, PixelFormat::RgbaF32)? {
            return Err(CoreError::InvalidBuffer("sample count does not match size"));
        }
        Ok(Self {
            width,
            height,
            format: PixelFormat::RgbaF32,
            pixels: PixelStorage::F32(Shared::new(samples)),
            revisions: new_revisions(width, height),
        })
    }

    fn sample_count(width: u32, height: u32, format: PixelFormat) -> Result<usize, CoreError> {
        if width == 0 || height == 0 {
            return Err(CoreError::InvalidBuffer("tile dimensions must be non-zero"));
        }
        (width as usize)
            .checked_mul(height as usize)
            .and_then(|pixels| pixels.checked_mul(format.channels()))
            .ok_or(CoreError::InvalidBuffer("tile size overflows usize"))
    }

    /// Width in pixels.
    #[must_use]
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Pixel layout.
    #[must_use]
    pub fn format(&self) -> PixelFormat {
        self.format
    }

    /// The backing storage.
    #[must_use]
    pub fn pixels(&self) -> &PixelStorage {
        &self.pixels
    }

    /// 8-bit channel data, if the tile is 8-bit.
    #[must_use]
    pub fn bytes(&self) -> Option<&[u8]> {
        match &self.pixels {
            PixelStorage::U8(bytes) => Some(bytes.as_slice()),
            PixelStorage::F32(_) => None,
        }
    }

    /// 8-bit channel data, mutably. The length is fixed.
    ///
    /// Copies the buffer first if a snapshot of it is alive (see the type);
    /// the snapshot keeps the bytes it had. Asking is what copies, not
    /// writing, so ask only when about to write.
    /// Every tile counts as changed ([`Self::tile_revisions`]); a caller
    /// that writes only part of the raster says which with
    /// [`Self::bytes_mut_in`].
    pub fn bytes_mut(&mut self) -> Option<&mut [u8]> {
        match &mut self.pixels {
            PixelStorage::U8(bytes) => {
                self.revisions.fill(fresh_revision());
                Some(bytes.make_mut().as_mut_slice())
            }
            PixelStorage::F32(_) => None,
        }
    }

    /// 8-bit channel data, mutably, for a write that stays inside the
    /// rectangle `[x, y, width, height]`: only the tiles it touches count
    /// as changed. Writing outside it is a bug that a save would miss, so
    /// a caller that cannot name its rectangle uses [`Self::bytes_mut`].
    /// The rectangle is clipped to the raster.
    pub fn bytes_mut_in(&mut self, rect: [u32; 4]) -> Option<&mut [u8]> {
        match &mut self.pixels {
            PixelStorage::U8(bytes) => {
                mark_tiles(&mut self.revisions, self.width, self.height, rect);
                Some(bytes.make_mut().as_mut_slice())
            }
            PixelStorage::F32(_) => None,
        }
    }

    /// The revision of each 256 px tile ([`crate::pixels::TILE_SIZE`]), in
    /// rows from the top left. Two tiles of the same place with the same
    /// revision hold the same pixels; a write gives the tiles it may
    /// change a revision never used before.
    #[must_use]
    pub fn tile_revisions(&self) -> &[u64] {
        &self.revisions
    }

    /// Float channel data, if the tile is `RgbaF32`.
    #[must_use]
    pub fn f32_samples(&self) -> Option<&[f32]> {
        match &self.pixels {
            PixelStorage::F32(samples) => Some(samples.as_slice()),
            PixelStorage::U8(_) => None,
        }
    }

    /// Size of the pixel data in bytes. Every raster that shares one
    /// buffer reports it, so a sum over snapshots counts it more than once.
    #[must_use]
    pub fn byte_len(&self) -> usize {
        match &self.pixels {
            PixelStorage::U8(bytes) => bytes.len(),
            PixelStorage::F32(samples) => samples.len() * size_of::<f32>(),
        }
    }

    /// `true` while a snapshot shares this raster's pixels, which is when
    /// the next [`Self::bytes_mut`] copies
    /// them.
    #[must_use]
    pub fn is_shared(&self) -> bool {
        match &self.pixels {
            PixelStorage::U8(bytes) => bytes.is_shared(),
            PixelStorage::F32(samples) => samples.is_shared(),
        }
    }
}

/// Gives the tiles of a `width` by `height` raster that `[x, y, w, h]`
/// touches one fresh revision.
fn mark_tiles(revisions: &mut [u64], width: u32, height: u32, [x, y, w, h]: [u32; 4]) {
    let size = crate::pixels::TILE_SIZE;
    let right = x.saturating_add(w).min(width);
    let bottom = y.saturating_add(h).min(height);
    if x >= right || y >= bottom {
        return;
    }
    let columns = width.div_ceil(size) as usize;
    let revision = fresh_revision();
    for row in (y / size)..=((bottom - 1) / size) {
        for column in (x / size)..=((right - 1) / size) {
            if let Some(slot) = revisions.get_mut(row as usize * columns + column as usize) {
                *slot = revision;
            }
        }
    }
}

// ─── MeshBuffer3D ───────────────────────────────────────────────────────────

/// An indexed triangle mesh.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshBuffer3D {
    positions: Vec<[f32; 3]>,
    indices: Vec<u32>,
}

impl MeshBuffer3D {
    /// Wraps vertex positions and triangle indices.
    ///
    /// # Errors
    /// [`CoreError::InvalidBuffer`] if the index count is not a multiple of three
    /// or an index points past the last vertex.
    pub fn new(positions: Vec<[f32; 3]>, indices: Vec<u32>) -> Result<Self, CoreError> {
        if !indices.len().is_multiple_of(3) {
            return Err(CoreError::InvalidBuffer(
                "index count must be a multiple of three",
            ));
        }
        if indices
            .iter()
            .any(|&index| index as usize >= positions.len())
        {
            return Err(CoreError::InvalidBuffer("triangle index out of bounds"));
        }
        Ok(Self { positions, indices })
    }

    /// A `width × height` quad in the XY plane: the 3D projection of a 2D tile.
    #[must_use]
    pub fn quad(width: f32, height: f32) -> Self {
        Self {
            positions: vec![
                [0.0, 0.0, 0.0],
                [width, 0.0, 0.0],
                [width, height, 0.0],
                [0.0, height, 0.0],
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
        }
    }

    /// Vertex positions.
    #[must_use]
    pub fn positions(&self) -> &[[f32; 3]] {
        &self.positions
    }

    /// Triangle indices.
    #[must_use]
    pub fn indices(&self) -> &[u32] {
        &self.indices
    }
}

// ─── TimeSpan ───────────────────────────────────────────────────────────────

/// Ticks per second of the global clock. A flick divides evenly by every common
/// frame rate (24 to 120 fps) and audio sample rate (8 to 192 kHz).
pub const FLICKS_PER_SECOND: i64 = 705_600_000;

/// A half-open interval `[start, start + duration)` in flicks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TimeSpan {
    start: i64,
    duration: i64,
}

impl TimeSpan {
    /// A span starting at `start` flicks and lasting `duration` flicks.
    ///
    /// # Errors
    /// [`CoreError::InvalidBuffer`] for a negative duration or an end that overflows.
    pub fn new(start: i64, duration: i64) -> Result<Self, CoreError> {
        if duration < 0 {
            return Err(CoreError::InvalidBuffer("duration must be non-negative"));
        }
        if start.checked_add(duration).is_none() {
            return Err(CoreError::InvalidBuffer("span end overflows the clock"));
        }
        Ok(Self { start, duration })
    }

    /// A span given in seconds, rounded to the nearest flick.
    ///
    /// # Errors
    /// [`CoreError::InvalidBuffer`] for non-finite input, or as for [`TimeSpan::new`].
    pub fn from_seconds(start: f64, duration: f64) -> Result<Self, CoreError> {
        if !start.is_finite() || !duration.is_finite() {
            return Err(CoreError::InvalidBuffer("time must be finite"));
        }
        let to_flicks = |seconds: f64| (seconds * FLICKS_PER_SECOND as f64).round() as i64;
        Self::new(to_flicks(start), to_flicks(duration))
    }

    /// Start, in flicks.
    #[must_use]
    pub const fn start(self) -> i64 {
        self.start
    }

    /// Duration, in flicks.
    #[must_use]
    pub const fn duration(self) -> i64 {
        self.duration
    }

    /// Exclusive end, in flicks.
    #[must_use]
    pub const fn end(self) -> i64 {
        self.start + self.duration
    }

    /// `true` if instant `t` lies inside the span.
    #[must_use]
    pub fn contains(self, t: i64) -> bool {
        (self.start..self.end()).contains(&t)
    }
}

// ─── ASTNode ────────────────────────────────────────────────────────────────

/// A node of a syntax tree or scene graph. `span` is a byte range into the
/// entity's `StringBuffer`; children are other entities (by stable id),
/// forming a DAG.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ASTNode {
    kind: String,
    span: Range<usize>,
    children: Vec<EntityId>,
}

include!("data_buffers_wrap_syntax_nodes_and_any_type.rs");

#[cfg(test)]
#[path = "data_buffers_check_behavior.rs"]
mod tests;
