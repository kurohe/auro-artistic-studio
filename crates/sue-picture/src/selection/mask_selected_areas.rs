//! Selections: a coverage mask over the picture that brushes, fills,
//! clears and filters stay inside. Rectangles, ellipses and lasso shapes
//! replace, add to, subtract from or intersect the mask; a layer's pixels
//! become a selection by their alpha.

use sue_core::RasterTile2D;

/// The shape a selection or figure drag keeps (Clip Studio Paint's
/// Aspect).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Aspect {
    /// Any shape.
    #[default]
    Free,
    /// As wide as tall.
    Square,
    /// `width` to `height`.
    Ratio {
        /// Parts across.
        width: f32,
        /// Parts down.
        height: f32,
    },
}

impl Aspect {
    /// Its stable name in saved settings (a ratio adds its numbers).
    #[must_use]
    pub fn id(self) -> String {
        match self {
            Self::Free => "free".to_owned(),
            Self::Square => "square".to_owned(),
            Self::Ratio { width, height } => format!("ratio {width} {height}"),
        }
    }

    /// The aspect named `id` ([`Self::id`]).
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        let mut words = id.split_whitespace();
        match words.next()? {
            "free" => Some(Self::Free),
            "square" => Some(Self::Square),
            "ratio" => {
                let width: f32 = words.next()?.parse().ok()?;
                let height: f32 = words.next()?.parse().ok()?;
                (width > 0.0 && height > 0.0).then_some(Self::Ratio { width, height })
            }
            _ => None,
        }
    }

    /// Where a drag from `from` to `to` ends once it keeps this shape: the
    /// longer side rules, and the corner stays on the side it was dragged
    /// to.
    #[must_use]
    pub fn constrain(self, from: [f32; 2], to: [f32; 2]) -> [f32; 2] {
        let (rw, rh) = match self {
            Self::Free => return to,
            Self::Square => (1.0, 1.0),
            Self::Ratio { width, height } => (width.max(1e-3), height.max(1e-3)),
        };
        let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
        // The size that holds the drag: whichever side asks more.
        let scale = (dx.abs() / rw).max(dy.abs() / rh);
        let sign = |value: f32| if value < 0.0 { -1.0 } else { 1.0 };
        [
            from[0] + sign(dx) * rw * scale,
            from[1] + sign(dy) * rh * scale,
        ]
    }
}

/// How a new shape combines with the selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Op {
    /// The shape alone.
    #[default]
    Replace,
    /// The selection plus the shape.
    Add,
    /// The selection minus the shape.
    Subtract,
    /// Where both overlap.
    Intersect,
}

impl Op {
    /// Every operation.
    pub const ALL: [Self; 4] = [Self::Replace, Self::Add, Self::Subtract, Self::Intersect];

    /// What people read.
    #[must_use]
    pub fn label(self) -> String {
        match self {
            Self::Replace => tr!("new-2"),
            Self::Add => tr!("add-2"),
            Self::Subtract => tr!("subtract"),
            Self::Intersect => tr!("intersect"),
        }
    }
}

/// A selection mask, 0 (out) to 255 (in) per pixel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    width: u32,
    height: u32,
    mask: Vec<u8>,
}

impl Selection {
    /// Nothing selected.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            mask: vec![0; width as usize * height as usize],
        }
    }

    /// Everything selected.
    #[must_use]
    pub fn all(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            mask: vec![255; width as usize * height as usize],
        }
    }

    /// The pixels of `raster` (straight RGBA) by their alpha.
    #[must_use]
    pub fn from_alpha(raster: &RasterTile2D) -> Self {
        let mask = raster
            .bytes()
            .map(|bytes| {
                bytes
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|pixel| pixel[3])
                    .collect()
            })
            .unwrap_or_else(|| vec![255; raster.width() as usize * raster.height() as usize]);
        Self {
            width: raster.width(),
            height: raster.height(),
            mask,
        }
    }

    /// Width and height.
    #[must_use]
    pub fn size(&self) -> [u32; 2] {
        [self.width, self.height]
    }

    /// Coverage at a pixel, 0 to 1 (0 outside the picture).
    #[must_use]
    pub fn at(&self, x: u32, y: u32) -> f32 {
        if x >= self.width || y >= self.height {
            return 0.0;
        }
        f32::from(self.mask[(y * self.width + x) as usize]) / 255.0
    }

    /// `true` if nothing is selected.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.mask.iter().all(|value| *value == 0)
    }

    /// The selected area's bounds `[x0, y0, x1, y1]`, if any.
    #[must_use]
    pub fn bounds(&self) -> Option<[u32; 4]> {
        let mut bounds: Option<[u32; 4]> = None;
        for y in 0..self.height {
            let row = &self.mask[(y * self.width) as usize..((y + 1) * self.width) as usize];
            let Some(first) = row.iter().position(|value| *value > 0) else {
                continue;
            };
            let last = row.iter().rposition(|value| *value > 0).unwrap_or(first);
            let (first, last) = (first as u32, last as u32 + 1);
            bounds = Some(match bounds {
                Some([x0, y0, x1, _]) => [x0.min(first), y0, x1.max(last), y + 1],
                None => [first, y, last, y + 1],
            });
        }
        bounds
    }

    /// The coverage, one byte a pixel, row by row.
    #[must_use]
    pub fn mask(&self) -> &[u8] {
        &self.mask
    }

    /// The selection grown by `by` pixels all round, with round corners
    /// (Expand Selected Area).
    #[must_use]
    pub fn expanded(&self, by: f32) -> Self {
        self.grown(by, 0.0)
    }

    /// The selection grown by `by` pixels, counting what lies past the
    /// picture's edge as `outside` (0 out, 1 in).
    fn grown(&self, by: f32, outside: f32) -> Self {
        let (width, height) = (i64::from(self.width), i64::from(self.height));
        let edge = crate::effects::Edge::build(
            |x, y| {
                if x < 0 || y < 0 || x >= width || y >= height {
                    outside
                } else {
                    self.at(x as u32, y as u32)
                }
            },
            [0, 0, self.width, self.height],
            by.max(0.0),
        );
        let mut out = self.clone();
        for y in 0..self.height {
            for x in 0..self.width {
                let at = (y * self.width + x) as usize;
                let grown = (edge.at(x, y) * 255.0).round() as u8;
                out.mask[at] = out.mask[at].max(grown);
            }
        }
        out
    }

    /// The selection drawn in by `by` pixels all round (Shrink Selected
    /// Area).
    #[must_use]
    pub fn shrunk(&self, by: f32) -> Self {
        // What is not selected grows in, from past the edge too.
        let mut outside = self.clone();
        outside.invert();
        let mut out = outside.grown(by, 1.0);
        out.invert();
        out
    }

    /// Paints a soft-edged disc into the selection, or out of it (the
    /// Selection pen and Erase selection).
    pub fn disc(&mut self, center: [f32; 2], radius: f32, add: bool) {
        let reach = radius + 1.0;
        let clamp = |value: f32, top: u32| (value.max(0.0) as u32).min(top);
        let (x0, x1) = (
            clamp(center[0] - reach, self.width),
            clamp(center[0] + reach + 1.0, self.width),
        );
        let (y0, y1) = (
            clamp(center[1] - reach, self.height),
            clamp(center[1] + reach + 1.0, self.height),
        );
        for y in y0..y1 {
            for x in x0..x1 {
                let away = (x as f32 + 0.5 - center[0]).hypot(y as f32 + 0.5 - center[1]);
                let cover = ((radius - away + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
                let at = (y * self.width + x) as usize;
                self.mask[at] = if add {
                    self.mask[at].max(cover)
                } else {
                    ((u16::from(self.mask[at]) * (255 - u16::from(cover)) + 127) / 255) as u8
                };
            }
        }
    }

    /// Selects everything that was not, and the other way round.
    pub fn invert(&mut self) {
        for value in &mut self.mask {
            *value = 255 - *value;
        }
    }

    fn combine(&mut self, op: Op, shape: impl Fn(u32, u32) -> u8) {
        for y in 0..self.height {
            for x in 0..self.width {
                let at = (y * self.width + x) as usize;
                let new = shape(x, y);
                let old = self.mask[at];
                self.mask[at] = match op {
                    Op::Replace => new,
                    Op::Add => old.max(new),
                    Op::Subtract => ((u16::from(old) * (255 - u16::from(new)) + 127) / 255) as u8,
                    Op::Intersect => old.min(new),
                };
            }
        }
    }

    /// The selection as seen from a layer whose pixels start at `offset`
    /// in the picture: pixel `(x, y)` of the result is picture pixel
    /// `(x + offset.x, y + offset.y)`.
    #[must_use]
    pub fn shifted(&self, offset: [i64; 2]) -> Self {
        let mut moved = Self::new(self.width, self.height);
        for y in 0..self.height {
            for x in 0..self.width {
                let (px, py) = (i64::from(x) + offset[0], i64::from(y) + offset[1]);
                if px >= 0 && py >= 0 && px < i64::from(self.width) && py < i64::from(self.height) {
                    moved.mask[(y * self.width + x) as usize] =
                        self.mask[(py as u32 * self.width + px as u32) as usize];
                }
            }
        }
        moved
    }

    /// A rectangle `[x0, y0, x1, y1]` (end exclusive).
    pub fn rect(&mut self, [x0, y0, x1, y1]: [u32; 4], op: Op) {
        self.combine(op, |x, y| {
            if x >= x0 && x < x1 && y >= y0 && y < y1 {
                255
            } else {
                0
            }
        });
    }

    /// The ellipse inside `[x0, y0, x1, y1]`, with a soft one-pixel rim.
    pub fn ellipse(&mut self, [x0, y0, x1, y1]: [f32; 4], op: Op) {
        let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let (rx, ry) = (((x1 - x0) / 2.0).abs(), ((y1 - y0) / 2.0).abs());
        self.combine(op, |x, y| {
            if rx < 0.5 || ry < 0.5 {
                return 0;
            }
            let (dx, dy) = ((x as f32 + 0.5 - cx) / rx, (y as f32 + 0.5 - cy) / ry);
            let distance = (dx * dx + dy * dy).sqrt();
            // Distance past the rim in pixels, roughly.
            let past = (distance - 1.0) * rx.min(ry);
            ((0.5 - past).clamp(0.0, 1.0) * 255.0).round() as u8
        });
    }

    /// The inside of a closed polygon (even-odd rule).
    pub fn polygon(&mut self, points: &[[f32; 2]], op: Op) {
        if points.len() < 3 {
            if op == Op::Replace || op == Op::Intersect {
                self.combine(op, |_, _| 0);
            }
            return;
        }
        let ring = points.iter().map(|&[x, y]| sue_draw::Vec2::new(x, y)).collect();
        let width = self.width;
        let inside = sue_draw::fill_outlines(&[ring], width as usize, self.height as usize);
        self.combine(op, |x, y| if inside[(y * width + x) as usize] { 255 } else { 0 });
    }

    /// The outline between selected and unselected pixels, as segments in
    /// picture pixels (for drawing marching ants).
    #[must_use]
    pub fn edges(&self) -> Vec<[[f32; 2]; 2]> {
        let inside = |x: i64, y: i64| {
            x >= 0
                && y >= 0
                && x < i64::from(self.width)
                && y < i64::from(self.height)
                && self.mask[(y as u32 * self.width + x as u32) as usize] >= 128
        };
        let mut segments = Vec::new();
        // Horizontal edges, merged into runs along each row line.
        for y in 0..=i64::from(self.height) {
            let mut run: Option<i64> = None;
            for x in 0..=i64::from(self.width) {
                let edge = x < i64::from(self.width) && inside(x, y - 1) != inside(x, y);
                match (edge, run) {
                    (true, None) => run = Some(x),
                    (false, Some(start)) => {
                        segments.push([[start as f32, y as f32], [x as f32, y as f32]]);
                        run = None;
                    }
                    _ => {}
                }
            }
        }
        // Vertical edges, merged along each column line.
        for x in 0..=i64::from(self.width) {
            let mut run: Option<i64> = None;
            for y in 0..=i64::from(self.height) {
                let edge = y < i64::from(self.height) && inside(x - 1, y) != inside(x, y);
                match (edge, run) {
                    (true, None) => run = Some(y),
                    (false, Some(start)) => {
                        segments.push([[x as f32, start as f32], [x as f32, y as f32]]);
                        run = None;
                    }
                    _ => {}
                }
            }
        }
        segments
    }
}

#[cfg(test)]
#[path = "mask_selected_areas_check_behavior.rs"]
mod tests;
