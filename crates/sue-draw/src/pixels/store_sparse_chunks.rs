//! An empty plane with no edges, holding pixels only where something was
//! painted: square chunks, each with smaller copies for seeing it from far
//! away.

use std::collections::BTreeMap;

/// Side of a chunk at full size, in pixels.
pub const CHUNK: usize = 256;

/// Levels of detail: full size, half, quarter and eighth.
pub const LEVELS: usize = 4;

/// A straight-alpha RGBA pixel.
pub type Rgba = [u8; 4];

/// A chunk's place on the plane, in chunks: `[x, y]`.
pub type ChunkAt = [i64; 2];

const CLEAR: Rgba = [0; 4];

/// One chunk: its pixels at every level, full size first.
#[derive(Debug, Clone)]
struct Chunk {
    levels: [Vec<Rgba>; LEVELS],
}

impl Chunk {
    fn new() -> Self {
        Self {
            levels: std::array::from_fn(|level| vec![CLEAR; (CHUNK >> level) * (CHUNK >> level)]),
        }
    }

    /// Makes the smaller copy pixels over the full-size pixel `[x, y]` again.
    fn shrink_at(&mut self, mut x: usize, mut y: usize) {
        for level in 1..LEVELS {
            let above = CHUNK >> (level - 1);
            x /= 2;
            y /= 2;
            let from = &self.levels[level - 1];
            let four = [(0, 0), (1, 0), (0, 1), (1, 1)]
                .map(|(dx, dy)| from[(y * 2 + dy) * above + x * 2 + dx]);
            self.levels[level][y * (above / 2) + x] = average(four);
        }
    }
}

/// The mean of four pixels, colors weighed by their alpha so clear pixels
/// lend no color.
fn average(four: [Rgba; 4]) -> Rgba {
    let alpha: u32 = four.iter().map(|p| u32::from(p[3])).sum();
    if alpha == 0 {
        return CLEAR;
    }
    let channel = |c: usize| {
        let sum: u32 = four.iter().map(|p| u32::from(p[c]) * u32::from(p[3])).sum();
        ((sum + alpha / 2) / alpha) as u8
    };
    [channel(0), channel(1), channel(2), ((alpha + 2) / 4) as u8]
}

/// The chunk holding the plane's pixel `[x, y]`, and the pixel's place in it.
fn locate([x, y]: [i64; 2]) -> (ChunkAt, usize, usize) {
    let side = CHUNK as i64;
    (
        [x.div_euclid(side), y.div_euclid(side)],
        x.rem_euclid(side) as usize,
        y.rem_euclid(side) as usize,
    )
}

/// The level to show at `zoom` screen pixels to a picture pixel: the
/// smallest copy that still has a pixel for every screen pixel.
#[must_use]
pub fn level_for(zoom: f32) -> usize {
    (1..LEVELS)
        .rev()
        .find(|level| zoom * (1 << level) as f32 <= 1.0)
        .unwrap_or(0)
}

/// The painted chunks of an endless plane.
#[derive(Debug, Clone, Default)]
pub struct Plane {
    chunks: BTreeMap<ChunkAt, Chunk>,
}

impl Plane {
    /// The pixel at `at`; clear where nothing was painted.
    #[must_use]
    pub fn pixel(&self, at: [i64; 2]) -> Rgba {
        let (chunk, x, y) = locate(at);
        self.chunks
            .get(&chunk)
            .map_or(CLEAR, |chunk| chunk.levels[0][y * CHUNK + x])
    }

    /// Writes the pixel at `at`. Writing clear where there is no chunk
    /// makes none.
    pub fn set_pixel(&mut self, at: [i64; 2], color: Rgba) {
        let (key, x, y) = locate(at);
        if color[3] == 0 && !self.chunks.contains_key(&key) {
            return;
        }
        let chunk = self.chunks.entry(key).or_insert_with(Chunk::new);
        chunk.levels[0][y * CHUNK + x] = color;
        chunk.shrink_at(x, y);
    }

    /// Chunk `at`'s pixels at `level`, `CHUNK >> level` a side; `None` when
    /// it was never painted or there is no such level.
    #[must_use]
    pub fn chunk(&self, at: ChunkAt, level: usize) -> Option<&[Rgba]> {
        let chunk = self.chunks.get(&at)?;
        chunk.levels.get(level).map(Vec::as_slice)
    }

    /// The painted chunks showing in `[x0, y0, x1, y1]` (picture pixels,
    /// ends excluded), and the level to show them at: the one for `zoom`,
    /// made coarser while their pixels number more than `budget`. At the
    /// coarsest level it stays there, over budget or not.
    #[must_use]
    pub fn view(
        &self,
        [x0, y0, x1, y1]: [i64; 4],
        zoom: f32,
        budget: usize,
    ) -> (usize, Vec<ChunkAt>) {
        if x0 >= x1 || y0 >= y1 {
            return (level_for(zoom), Vec::new());
        }
        let side = CHUNK as i64;
        let columns = x0.div_euclid(side)..=(x1 - 1).div_euclid(side);
        let rows = y0.div_euclid(side)..=(y1 - 1).div_euclid(side);
        // Only painted chunks are walked, however far out the view is.
        let seen: Vec<ChunkAt> = self
            .chunks
            .keys()
            .filter(|[x, y]| columns.contains(x) && rows.contains(y))
            .copied()
            .collect();
        let mut level = level_for(zoom);
        while level + 1 < LEVELS && seen.len() * (CHUNK >> level) * (CHUNK >> level) > budget {
            level += 1;
        }
        (level, seen)
    }

    /// Drops the chunks erased to nothing.
    pub fn trim(&mut self) {
        self.chunks
            .retain(|_, chunk| chunk.levels[0].iter().any(|p| p[3] != 0));
    }
}
