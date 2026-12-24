//! Text drawn into pixels: lines laid out across, or in columns down and
//! right to left as manga balloons read, in an installed font, each glyph's
//! outline filled with anti-aliased coverage. Studios that put text in
//! pictures (a paint studio's text layers, titles over video) draw it here.
//!
//! The filling is the accumulation rasterizer that Sue's icons use too:
//! [`sue_wm::icons::raster::fill`].

use sue_wm::icons::raster::fill;
use ttf_parser::{Face, OutlineBuilder};

/// Text to draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextSpec<'a> {
    /// The words, lines apart by `\n`.
    pub text: &'a str,
    /// The font family (empty: Sue's own).
    pub font: &'a str,
    /// Size in pixels (the em).
    pub size: f32,
    /// The ink, sRGB.
    pub rgb: [u8; 3],
    /// Where it starts: the top left corner (top right for columns), or
    /// its middle when `center` is set.
    pub at: [f32; 2],
    /// Centered on `at`, every line centered too.
    pub center: bool,
    /// In columns, top to bottom and right to left.
    pub vertical: bool,
    /// Extra room between letters, in ems (0 for the font's own).
    pub tracking: f32,
    /// Line spacing, times the font's own (0 or 1 for the font's own).
    pub leading: f32,
    /// How the lines line up with each other.
    pub justify: Justify,
    /// A curve the words follow, their baseline on it (empty: straight).
    /// Lines after the first follow it further down.
    pub path: &'a [[f32; 2]],
    /// Readings (ruby, furigana) set small over the words they read (to
    /// their right in columns). Not drawn on a curve.
    pub ruby: &'a [Ruby],
    /// Bold, italic, underline and strike through.
    pub style: TextStyle,
}

/// How words are set: heavier, slanted, with a line under or through
/// them. A family with a bold or italic face of its own draws with it;
/// else the letters are made heavier or slanted (Sue's own font has one
/// face).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextStyle {
    /// Heavier letters.
    pub bold: bool,
    /// Slanted letters.
    pub italic: bool,
    /// A line under the words (beside them in columns).
    pub underline: bool,
    /// A line through the words.
    pub strike: bool,
}

/// How far a made italic leans: across per unit up.
const SLANT: f32 = 0.21;
/// How much heavier a made bold is, in ems.
const EMBOLDEN: f32 = 0.045;

/// A reading set over some of the words: the characters it covers
/// (counted as [`CaretSlot`]s count them) and what it says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ruby {
    /// The characters it reads.
    pub range: std::ops::Range<usize>,
    /// The reading.
    pub text: String,
}

/// Ruby is half the size of the words it reads.
const RUBY_SCALE: f32 = 0.5;

/// Edges of a glyph in pixels, as lines.
struct Outline {
    lines: Vec<[[f32; 2]; 2]>,
    start: [f32; 2],
    last: [f32; 2],
    origin: [f32; 2],
    scale: f32,
    /// The glyph's turn: the cosine and sine of its angle.
    turn: [f32; 2],
    /// How far it leans: across per unit up (0 upright).
    slant: f32,
}

impl Outline {
    fn point(&self, x: f32, y: f32) -> [f32; 2] {
        let (lx, ly) = ((x + y * self.slant) * self.scale, -y * self.scale);
        let [c, s] = self.turn;
        [
            self.origin[0] + lx * c - ly * s,
            self.origin[1] + lx * s + ly * c,
        ]
    }

    fn line(&mut self, to: [f32; 2]) {
        self.lines.push([self.last, to]);
        self.last = to;
    }
}

impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        let p = self.point(x, y);
        self.start = p;
        self.last = p;
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.point(x, y);
        self.line(p);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (from, control, to) = (self.last, self.point(x1, y1), self.point(x, y));
        for step in 1..=8 {
            let t = step as f32 / 8.0;
            let u = 1.0 - t;
            self.line([
                u * u * from[0] + 2.0 * u * t * control[0] + t * t * to[0],
                u * u * from[1] + 2.0 * u * t * control[1] + t * t * to[1],
            ]);
        }
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (from, c1, c2, to) = (
            self.last,
            self.point(x1, y1),
            self.point(x2, y2),
            self.point(x, y),
        );
        for step in 1..=12 {
            let t = step as f32 / 12.0;
            let u = 1.0 - t;
            let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            self.line([
                a * from[0] + b * c1[0] + c * c2[0] + d * to[0],
                a * from[1] + b * c1[1] + c * c2[1] + d * to[1],
            ]);
        }
    }

    fn close(&mut self) {
        if self.last != self.start {
            let start = self.start;
            self.line(start);
        }
    }
}

/// Lays `coverage` of a `w` by `h` box at `min` over the pixels in `rgb`.
fn blend(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    coverage: &[f32],
    min: [i64; 2],
    w: usize,
    rgb: [u8; 3],
) {
    for (index, cover) in coverage.iter().enumerate() {
        if *cover <= 0.0 {
            continue;
        }
        let (x, y) = (min[0] + (index % w) as i64, min[1] + (index / w) as i64);
        if x < 0 || y < 0 || x >= i64::from(width) || y >= i64::from(height) {
            continue;
        }
        let at = ((y as u32 * width + x as u32) * 4) as usize;
        let under = f32::from(pixels[at + 3]) / 255.0;
        let alpha = cover + under * (1.0 - cover);
        for channel in 0..3 {
            let mixed = f32::from(rgb[channel]) * cover
                + f32::from(pixels[at + channel]) * under * (1.0 - cover);
            pixels[at + channel] = (mixed / alpha.max(1e-6)).round().clamp(0.0, 255.0) as u8;
        }
        pixels[at + 3] = (alpha * 255.0).round() as u8;
    }
}

/// Draws one glyph with its origin (on the baseline) at `origin`; returns
/// its box.
#[allow(
    clippy::too_many_arguments,
    reason = "a glyph, where, and the pixels it lands on"
)]
fn glyph(
    face: &Face<'_>,
    id: ttf_parser::GlyphId,
    (origin, turn): ([f32; 2], [f32; 2]),
    scale: f32,
    slant: f32,
    pixels: &mut [u8],
    width: u32,
    height: u32,
    rgb: [u8; 3],
) -> Option<[f32; 4]> {
    let mut outline = Outline {
        lines: Vec::new(),
        start: origin,
        last: origin,
        origin,
        scale,
        turn,
        slant,
    };
    face.outline_glyph(id, &mut outline)?;
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for point in outline.lines.iter().flatten() {
        (x0, y0, x1, y1) = (
            x0.min(point[0]),
            y0.min(point[1]),
            x1.max(point[0]),
            y1.max(point[1]),
        );
    }
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let min = [x0.floor() - 1.0, y0.floor() - 1.0];
    let (w, h) = (
        (x1.ceil() - min[0] + 2.0) as usize,
        (y1.ceil() - min[1] + 2.0) as usize,
    );
    let coverage = fill(&outline.lines, min, w, h);
    blend(
        pixels,
        width,
        height,
        &coverage,
        [min[0] as i64, min[1] as i64],
        w,
        rgb,
    );
    Some([x0, y0, x1, y1])
}

/// How lines line up with each other: their starts, middles or ends
/// (tops, middles or bottoms in columns).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Justify {
    /// Lines start together (left, or top in columns).
    #[default]
    Start,
    /// Lines are centered on each other.
    Middle,
    /// Lines end together (right, or bottom in columns).
    End,
}

/// One line laid out: each glyph's origin on the baseline and its turn
/// (cosine and sine), and the caret places before each character and
/// after the last (`[top, bottom]`).
struct LaidLine {
    glyphs: Vec<(char, [f32; 2], [f32; 2])>,
    slots: Vec<[[f32; 2]; 2]>,
}

/// Where along `path` arc length `s` is, and which way the path goes
/// there; before its start and past its end it carries on straight.
fn along(path: &[[f32; 2]], lengths: &[f32], s: f32) -> ([f32; 2], [f32; 2]) {
    let last = path.len() - 1;
    let index = lengths
        .iter()
        .position(|length| *length >= s)
        .unwrap_or(last)
        .clamp(1, last);
    let (a, b) = (path[index - 1], path[index]);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx.hypot(dy).max(1e-6);
    let tangent = [dx / length, dy / length];
    let t = s - lengths[index - 1];
    ([a[0] + tangent[0] * t, a[1] + tangent[1] * t], tangent)
}

/// [`lay_out`] along `spec.path`: each line's baseline on the curve (later
/// lines further down), each glyph turned with it.
fn lay_out_on_path(spec: &TextSpec<'_>, metrics: &Metrics<'_>) -> Vec<LaidLine> {
    let path = spec.path;
    let leading = if spec.leading > 0.0 {
        spec.leading
    } else {
        1.0
    };
    let line_height = metrics.line_height * leading;
    let tracking = spec.tracking * spec.size;
    // Which way is down from the curve at each of its points.
    let normals: Vec<[f32; 2]> = (0..path.len())
        .map(|index| {
            let (a, b) = (
                path[index.saturating_sub(1)],
                path[(index + 1).min(path.len() - 1)],
            );
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let length = dx.hypot(dy).max(1e-6);
            [-dy / length, dx / length]
        })
        .collect();
    spec.text
        .split('\n')
        .enumerate()
        .map(|(number, line)| {
            // Each line follows its own curve, the first one moved down,
            // so lines inside a bend do not crowd.
            let below = number as f32 * line_height;
            let curve: Vec<[f32; 2]> = path
                .iter()
                .zip(&normals)
                .map(|(p, n)| [p[0] + n[0] * below, p[1] + n[1] * below])
                .collect();
            let mut lengths = vec![0.0_f32];
            for pair in curve.windows(2) {
                let step = (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]);
                lengths.push(lengths[lengths.len() - 1] + step);
            }
            let total = lengths[lengths.len() - 1];
            let wide: f32 = line
                .chars()
                .map(|ch| metrics.advance(ch, spec.size) + tracking)
                .sum::<f32>()
                - if line.is_empty() { 0.0 } else { tracking };
            let mut s = match spec.justify {
                Justify::Start => 0.0,
                Justify::Middle => (total - wide) / 2.0,
                Justify::End => total - wide,
            };
            let slot = |s: f32| {
                let (base, tangent) = along(&curve, &lengths, s);
                let normal = [-tangent[1], tangent[0]];
                [
                    [
                        base[0] - normal[0] * metrics.ascender,
                        base[1] - normal[1] * metrics.ascender,
                    ],
                    [
                        base[0] - normal[0] * metrics.descender,
                        base[1] - normal[1] * metrics.descender,
                    ],
                ]
            };
            let mut laid = LaidLine {
                glyphs: Vec::new(),
                slots: Vec::new(),
            };
            for ch in line.chars() {
                let advance = metrics.advance(ch, spec.size);
                laid.slots.push(slot(s));
                // Turned about its middle, so it sits on the curve there.
                let (middle, tangent) = along(&curve, &lengths, s + advance / 2.0);
                laid.glyphs.push((
                    ch,
                    [
                        middle[0] - tangent[0] * advance / 2.0,
                        middle[1] - tangent[1] * advance / 2.0,
                    ],
                    tangent,
                ));
                s += advance + tracking;
            }
            let end = if line.is_empty() { s } else { s - tracking };
            laid.slots.push(slot(end));
            laid
        })
        .collect()
}

/// The font and its sizes for `spec`.
struct Metrics<'a> {
    face: Face<'a>,
    scale: f32,
    ascender: f32,
    descender: f32,
    line_height: f32,
}

impl Metrics<'_> {
    fn advance(&self, ch: char, size: f32) -> f32 {
        self.face
            .glyph_index(ch)
            .and_then(|id| self.face.glyph_hor_advance(id))
            .map_or(size * 0.5, |units| f32::from(units) * self.scale)
    }
}

/// Lays `spec` out as [`draw_text`] draws it.
fn lay_out(spec: &TextSpec<'_>, metrics: &Metrics<'_>) -> Vec<LaidLine> {
    if spec.path.len() >= 2 && !spec.vertical {
        return lay_out_on_path(spec, metrics);
    }
    let lines: Vec<&str> = spec.text.split('\n').collect();
    let leading = if spec.leading > 0.0 {
        spec.leading
    } else {
        1.0
    };
    let tracking = spec.tracking * spec.size;
    let mut out = Vec::with_capacity(lines.len());
    if spec.vertical {
        // Columns right to left, each character in an em square.
        let column = spec.size * 1.2 * leading;
        let step = spec.size * 1.05 + tracking;
        let tall = |line: &str| line.chars().count() as f32 * step;
        let longest = lines.iter().map(|line| tall(line)).fold(0.0, f32::max);
        let (right, top) = if spec.center {
            (
                spec.at[0] + column * lines.len() as f32 / 2.0,
                spec.at[1] - longest / 2.0,
            )
        } else {
            (spec.at[0], spec.at[1])
        };
        for (index, line) in lines.iter().enumerate() {
            let middle = right - (index as f32 + 0.5) * column;
            let start = top
                + match spec.justify {
                    Justify::Start => 0.0,
                    Justify::Middle => (longest - tall(line)) / 2.0,
                    Justify::End => longest - tall(line),
                };
            let mut laid = LaidLine {
                glyphs: Vec::new(),
                slots: Vec::new(),
            };
            for (row, ch) in line.chars().enumerate() {
                let y = start + row as f32 * step;
                laid.slots
                    .push([[middle + column * 0.45, y], [middle - column * 0.45, y]]);
                let baseline = y + (spec.size * 1.05 + metrics.ascender + metrics.descender) / 2.0;
                laid.glyphs.push((
                    ch,
                    [middle - metrics.advance(ch, spec.size) / 2.0, baseline],
                    [1.0, 0.0],
                ));
            }
            let y = start + line.chars().count() as f32 * step;
            laid.slots
                .push([[middle + column * 0.45, y], [middle - column * 0.45, y]]);
            out.push(laid);
        }
    } else {
        let line_height = metrics.line_height * leading;
        let wide = |line: &str| -> f32 {
            line.chars()
                .map(|ch| metrics.advance(ch, spec.size) + tracking)
                .sum::<f32>()
                - if line.is_empty() { 0.0 } else { tracking }
        };
        let widest = lines.iter().map(|line| wide(line)).fold(0.0, f32::max);
        let total = line_height * lines.len() as f32;
        let (left, top) = if spec.center {
            (spec.at[0] - widest / 2.0, spec.at[1] - total / 2.0)
        } else {
            (spec.at[0], spec.at[1])
        };
        for (index, line) in lines.iter().enumerate() {
            let mut x = left
                + match spec.justify {
                    Justify::Start => 0.0,
                    Justify::Middle => (widest - wide(line)) / 2.0,
                    Justify::End => widest - wide(line),
                };
            let y = top + index as f32 * line_height;
            let baseline = y + metrics.ascender;
            let mut laid = LaidLine {
                glyphs: Vec::new(),
                slots: Vec::new(),
            };
            for ch in line.chars() {
                laid.slots.push([[x, y], [x, y + line_height]]);
                laid.glyphs.push((ch, [x, baseline], [1.0, 0.0]));
                x += metrics.advance(ch, spec.size) + tracking;
            }
            let end = if line.is_empty() { x } else { x - tracking };
            laid.slots.push([[end, y], [end, y + line_height]]);
            out.push(laid);
        }
    }
    out
}

/// The underline (`under`) or the strike through of a laid line: a band
/// along each glyph, a twentieth of an em thick, as quadrilaterals. In
/// columns an underline runs down the right of the column and a strike
/// down its middle.
fn rule(
    spec: &TextSpec<'_>,
    metrics: &Metrics<'_>,
    line: &LaidLine,
    under: bool,
) -> Vec<[[f32; 2]; 4]> {
    joined(glyph_rules(spec, metrics, line, under))
}

/// `bands` with each one that carries straight on from the one before
/// (its start edge is the last one's end edge, the same way along) made
/// one with it: a rule drawn in pieces shows faint seams where the
/// pieces' soft edges meet.
fn joined(bands: Vec<[[f32; 2]; 4]>) -> Vec<[[f32; 2]; 4]> {
    let same = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01;
    let along = |band: &[[f32; 2]; 4]| {
        let d = [band[1][0] - band[0][0], band[1][1] - band[0][1]];
        let length = d[0].hypot(d[1]);
        (length > 0.0).then(|| [d[0] / length, d[1] / length])
    };
    let mut out: Vec<[[f32; 2]; 4]> = Vec::with_capacity(bands.len());
    for band in bands {
        if let Some(last) = out.last_mut()
            && same(last[1], band[0])
            && same(last[2], band[3])
            && let (Some(a), Some(b)) = (along(last), along(&band))
            && (a[0] * b[1] - a[1] * b[0]).abs() < 1e-3
            && a[0] * b[0] + a[1] * b[1] > 0.0
        {
            last[1] = band[1];
            last[2] = band[2];
            continue;
        }
        out.push(band);
    }
    out
}

/// The rule of [`rule`] as a band along each glyph.
fn glyph_rules(
    spec: &TextSpec<'_>,
    metrics: &Metrics<'_>,
    line: &LaidLine,
    under: bool,
) -> Vec<[[f32; 2]; 4]> {
    let thick = (spec.size / 20.0).max(1.0);
    let half = thick / 2.0;
    if spec.vertical {
        // Slots run [right, left] at each character's top.
        return line
            .slots
            .windows(2)
            .map(|pair| {
                let [[right, top], [left, _]] = pair[0];
                let bottom = pair[1][0][1];
                let x = if under { right } else { (right + left) / 2.0 };
                // From the top edge (first and last corners) to the
                // bottom one (second and third), as the bands across go.
                [
                    [x - half, top],
                    [x - half, bottom],
                    [x + half, bottom],
                    [x + half, top],
                ]
            })
            .collect();
    }
    // Below the baseline by a tenth of an em, or through the middle of
    // the small letters (about a quarter em up).
    let drop = if under {
        spec.size * 0.1
    } else {
        -spec.size * 0.27
    };
    let glyphs = &line.glyphs;
    glyphs
        .iter()
        .enumerate()
        .map(|(index, &(ch, origin, turn))| {
            let advance = metrics.advance(ch, spec.size);
            // To the next glyph when it follows on, so tracking leaves no
            // gap in the line.
            let end = glyphs
                .get(index + 1)
                .map(|next| next.1)
                .filter(|next| {
                    let along = (next[0] - origin[0]) * turn[0] + (next[1] - origin[1]) * turn[1];
                    along > 0.0 && along < advance * 2.0 + spec.size
                })
                .unwrap_or([origin[0] + turn[0] * advance, origin[1] + turn[1] * advance]);
            // Down from the baseline is the turn's normal.
            let normal = [-turn[1], turn[0]];
            let at = |p: [f32; 2], off: f32| [p[0] + normal[0] * off, p[1] + normal[1] * off];
            [
                at(origin, drop - half),
                at(end, drop - half),
                at(end, drop + half),
                at(origin, drop + half),
            ]
        })
        .collect()
}

/// Fills the quadrilateral `band` in `rgb`; the box it covers.
fn fill_band(
    band: [[f32; 2]; 4],
    pixels: &mut [u8],
    width: u32,
    height: u32,
    rgb: [u8; 3],
) -> Option<[f32; 4]> {
    let lines: Vec<[[f32; 2]; 2]> = (0..4).map(|i| [band[i], band[(i + 1) % 4]]).collect();
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in band {
        (x0, y0, x1, y1) = (x0.min(p[0]), y0.min(p[1]), x1.max(p[0]), y1.max(p[1]));
    }
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let min = [x0.floor() - 1.0, y0.floor() - 1.0];
    let (w, h) = (
        (x1.ceil() - min[0] + 2.0) as usize,
        (y1.ceil() - min[1] + 2.0) as usize,
    );
    let coverage = fill(&lines, min, w, h);
    blend(
        pixels,
        width,
        height,
        &coverage,
        [min[0] as i64, min[1] as i64],
        w,
        rgb,
    );
    Some([x0, y0, x1, y1])
}

/// Draws `spec` over `pixels` (RGBA8, `width` by `height`). Returns the box
/// the text covers, `[x0, y0, x1, y1]`, or `None` when nothing drew (no
/// font, no glyphs).
pub fn draw_text(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    spec: &TextSpec<'_>,
) -> Option<[f32; 4]> {
    let style = spec.style;
    // A face of the family's own for the style, else letters made so.
    let own = |bold: bool, italic: bool| {
        !spec.font.is_empty()
            && sue_wm::fonts::find(spec.font).is_some_and(|family| family.has(bold, italic))
    };
    let real = own(style.bold, style.italic);
    let (bytes, index) =
        sue_wm::fonts::face_bytes(spec.font, style.bold && real, style.italic && real)
            .or_else(|| sue_wm::fonts::face_bytes("", false, false))?;
    let made_bold = style.bold && !real;
    let slant = if style.italic && !real { SLANT } else { 0.0 };
    let metrics = metrics(Face::parse(&bytes, index).ok()?, spec.size);
    let mut covered: Option<[f32; 4]> = None;
    let laid = lay_out(spec, &metrics);
    let slots: Vec<[[f32; 2]; 2]> = laid
        .iter()
        .flat_map(|line| line.slots.iter().copied())
        .collect();
    let mut grow = |[a, b, c, d]: [f32; 4]| {
        covered = Some(covered.map_or([a, b, c, d], |[x0, y0, x1, y1]| {
            [x0.min(a), y0.min(b), x1.max(c), y1.max(d)]
        }));
    };
    // A made bold is the glyph drawn again a little along the line and
    // a little up, so upright and level strokes both grow (stems and
    // bars alike), centred on where the glyph sits.
    let heavier = spec.size * EMBOLDEN;
    let passes: &[[f32; 2]] = if made_bold {
        &[[-0.5, -0.5], [0.5, -0.5], [-0.5, 0.5], [0.5, 0.5]]
    } else {
        &[[0.0, 0.0]]
    };
    for line in &laid {
        for &(ch, origin, turn) in &line.glyphs {
            let Some(id) = metrics.face.glyph_index(ch) else {
                continue;
            };
            for &[ahead, up] in passes {
                // Up from the baseline is against the turn's normal.
                let at = [
                    origin[0] + (turn[0] * ahead + turn[1] * up) * heavier,
                    origin[1] + (turn[1] * ahead - turn[0] * up) * heavier,
                ];
                if let Some(drawn) = glyph(
                    &metrics.face,
                    id,
                    (at, turn),
                    metrics.scale,
                    slant,
                    pixels,
                    width,
                    height,
                    spec.rgb,
                ) {
                    grow(drawn);
                }
            }
        }
        for (wanted, under) in [(style.underline, true), (style.strike, false)] {
            if wanted {
                for band in rule(spec, &metrics, line, under) {
                    if let Some(drawn) = fill_band(band, pixels, width, height, spec.rgb) {
                        grow(drawn);
                    }
                }
            }
        }
    }
    if spec.path.len() < 2 {
        for ruby in spec.ruby {
            let Some(at) = ruby_at(spec, &slots, ruby, &metrics) else {
                continue;
            };
            let small = TextSpec {
                text: &ruby.text,
                size: spec.size * RUBY_SCALE,
                at,
                center: false,
                tracking: 0.0,
                leading: 0.0,
                justify: Justify::Start,
                path: &[],
                ruby: &[],
                style: TextStyle {
                    underline: false,
                    strike: false,
                    ..spec.style
                },
                ..*spec
            };
            if let Some([a, b, c, d]) = draw_text(pixels, width, height, &small) {
                covered = Some(covered.map_or([a, b, c, d], |[x0, y0, x1, y1]| {
                    [x0.min(a), y0.min(b), x1.max(c), y1.max(d)]
                }));
            }
        }
    }
    covered
}

/// Where `ruby`'s small text starts (its top left, top right in columns):
/// centered over the characters it reads, just above their line (to the
/// right of their column). `None` when its characters are not there or
/// span lines.
fn ruby_at(
    spec: &TextSpec<'_>,
    slots: &[[[f32; 2]; 2]],
    ruby: &Ruby,
    metrics: &Metrics<'_>,
) -> Option<[f32; 2]> {
    if ruby.range.start >= ruby.range.end || ruby.text.is_empty() {
        return None;
    }
    let [start_top, _] = *slots.get(ruby.range.start)?;
    let [end_top, _] = *slots.get(ruby.range.end)?;
    let size = spec.size * RUBY_SCALE;
    let count = ruby.text.chars().count() as f32;
    if spec.vertical {
        // The same column: the caret's right end keeps its x.
        if (start_top[0] - end_top[0]).abs() > 0.5 {
            return None;
        }
        let tall = count * size * 1.05;
        let middle = (start_top[1] + end_top[1]) / 2.0;
        Some([start_top[0] + size * 1.2, middle - tall / 2.0])
    } else {
        // The same line: the caret's top keeps its y.
        if (start_top[1] - end_top[1]).abs() > 0.5 {
            return None;
        }
        let small = Metrics {
            face: metrics.face.clone(),
            scale: metrics.scale * RUBY_SCALE,
            ascender: metrics.ascender * RUBY_SCALE,
            descender: metrics.descender * RUBY_SCALE,
            line_height: metrics.line_height * RUBY_SCALE,
        };
        let wide: f32 = ruby.text.chars().map(|ch| small.advance(ch, size)).sum();
        let middle = (start_top[0] + end_top[0]) / 2.0;
        Some([middle - wide / 2.0, start_top[1] - small.line_height * 0.8])
    }
}

/// The sizes of `face` at `size` pixels to the em.
fn metrics(face: Face<'_>, size: f32) -> Metrics<'_> {
    let scale = size / f32::from(face.units_per_em().max(1));
    let ascender = f32::from(face.ascender()) * scale;
    let descender = f32::from(face.descender()) * scale;
    let line_height = (ascender - descender + f32::from(face.line_gap()) * scale).max(size);
    Metrics {
        face,
        scale,
        ascender,
        descender,
        line_height,
    }
}

/// Where a caret stands before the character at `index` (counted in
/// characters, line breaks too; the last one is after the end): a line
/// from `top` to `bottom`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CaretSlot {
    /// The character it stands before.
    pub index: usize,
    /// The caret's top end (its right end in columns).
    pub top: [f32; 2],
    /// The caret's bottom end (its left end in columns).
    pub bottom: [f32; 2],
}

/// Every place a caret can stand in `spec`, laid out as [`draw_text`]
/// draws it, in order. Empty when no font loads.
#[must_use]
pub fn caret_slots(spec: &TextSpec<'_>) -> Vec<CaretSlot> {
    let Some((bytes, index)) = sue_wm::fonts::face_bytes(spec.font, false, false)
        .or_else(|| sue_wm::fonts::face_bytes("", false, false))
    else {
        return Vec::new();
    };
    let Ok(face) = Face::parse(&bytes, index) else {
        return Vec::new();
    };
    let metrics = metrics(face, spec.size);
    lay_out(spec, &metrics)
        .into_iter()
        .flat_map(|line| line.slots)
        .enumerate()
        .map(|(index, [top, bottom])| CaretSlot { index, top, bottom })
        .collect()
}

#[cfg(test)]
mod tests;
