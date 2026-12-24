//! Generated `.clip` documents for tests: procedural pixels (checkers,
//! gradients, seeded noise, dots on tile edges), every layer kind and
//! flag the model holds, deep folders, every blend number, and foreign
//! data under names no code has heard of.
//!
//! Nothing here comes from a file Clip Studio made: every document is
//! built in code, so tests prove that Sue's reader and writer agree and
//! keep what they do not understand. Whether Clip Studio opens what Sue
//! writes is checked by hand (the hands-on gate of D13).

use super::kinds::{
    ClipAlign, ClipAnimationFolder, ClipAudio, ClipBalloon, ClipBalloonShape, ClipCamera, ClipCel,
    ClipComp, ClipCompState, ClipContent, ClipCorrection, ClipEffects, ClipFill, ClipFrame,
    ClipGradient, ClipGradientRepeat, ClipGradientShape, ClipInterpolation, ClipKey, ClipLine,
    ClipPanel, ClipPicture, ClipPoint, ClipRuler, ClipRulerKind, ClipStop, ClipTail, ClipText,
    ClipTextRun, ClipThreeD, ClipTimeline, ClipTone, ClipTrack, ClipVector,
};
use super::model::{
    ClipBitmap, ClipChunk, ClipDocument, ClipLayer, ClipMask, ClipRow, ClipShape, ClipTable,
    Columns,
};
use super::schema::{BLENDS, LAYER_COLUMNS, OFFSCREEN_COLUMNS, names, table_sql};
use crate::sqlite::Value;

/// `doc` as the writer lays it out in Clip Studio's own terms: a layer
/// whose content Clip Studio's storage holds gets Clip Studio's
/// `LayerType` for it, and a fill or gradient layer with no mask gets the
/// white mask, switched on, that Clip Studio gives one. What a test that
/// writes `doc` and reads it back compares with.
#[must_use]
pub fn as_clip_studio_stores(doc: &ClipDocument) -> ClipDocument {
    fn walk(layers: &mut [ClipLayer], width: u32, height: u32) {
        for layer in layers {
            walk(&mut layer.children, width, height);
            if layer.is_folder() {
                continue;
            }
            let Some(content) = layer
                .content
                .as_ref()
                .filter(|content| super::native::clip_studio_fit(content).is_some())
            else {
                continue;
            };
            match content {
                ClipContent::Fill(_) | ClipContent::Gradient(_) => {
                    layer.layer_type = super::native::GENERATED;
                    if layer.mask.is_none() {
                        layer.mask = Some(ClipMask {
                            offset: [-layer.offset[0], -layer.offset[1]],
                            offscreen_offset: [0, 0],
                            bitmap: ClipBitmap::gray(width, height, &[], true),
                        });
                        layer.set_mask_enabled(true);
                    }
                }
                _ => layer.layer_type = super::native::DRAWN,
            }
        }
    }
    let mut doc = doc.clone();
    walk(&mut doc.root.children, doc.width, doc.height);
    doc
}

/// A small seeded random number source (splitmix64).
#[derive(Clone, Debug)]
pub struct Seeded(u64);

impl Seeded {
    /// A source started from `seed`.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// The next 64 random bits.
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number below `bound` (0 when `bound` is 0).
    pub fn below(&mut self, bound: usize) -> usize {
        if bound == 0 {
            0
        } else {
            (self.next_u64() % bound as u64) as usize
        }
    }

    /// A name of letters no code knows, starting with `Zz`.
    pub fn name(&mut self) -> String {
        let letters = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
        let len = 4 + self.below(8);
        let mut name = String::from("Zz");
        for _ in 0..len {
            name.push(char::from(letters[self.below(letters.len())]));
        }
        name
    }

    /// A random value of any kind SQLite stores.
    pub fn value(&mut self) -> Value {
        match self.below(6) {
            0 => Value::Null,
            1 => Value::Integer(self.next_u64() as i64 >> self.below(60)),
            2 => Value::Real((self.next_u64() >> 11) as f64 / 7.0),
            3 => Value::Text(format!(
                "{} \u{65e5}\u{672c} {}",
                self.name(),
                self.below(99)
            )),
            4 => {
                let len = self.below(3000);
                Value::Blob((0..len).map(|_| self.next_u64() as u8).collect())
            }
            _ => Value::Integer(0),
        }
    }
}

/// A checker of `width` by `height` in straight RGBA8: squares of 7 by 5,
/// colored by position, every other one clear.
#[must_use]
pub fn checker(width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(width as usize * height as usize * 4);
    for y in 0..height {
        for x in 0..width {
            let on = (x / 7 + y / 5) % 2 == 0;
            out.extend_from_slice(&[
                (x * 255 / width.max(1)) as u8,
                (y * 255 / height.max(1)) as u8,
                90,
                if on { 255 } else { 0 },
            ]);
        }
    }
    out
}

/// A gradient: red across, green down, alpha rising to the right.
#[must_use]
pub fn gradient(width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(width as usize * height as usize * 4);
    for y in 0..height {
        for x in 0..width {
            let a = (x * 254 / width.max(1)) as u8 + 1;
            out.extend_from_slice(&[x as u8, y as u8, (x + y) as u8, a]);
        }
    }
    out
}

/// Seeded noise, partly clear.
#[must_use]
pub fn noise(width: u32, height: u32, seed: u64) -> Vec<u8> {
    let mut random = Seeded::new(seed);
    (0..width as usize * height as usize)
        .flat_map(|_| {
            let bits = random.next_u64();
            let a = if bits & 3 == 0 { 0 } else { (bits >> 8) as u8 };
            [
                (bits >> 16) as u8,
                (bits >> 24) as u8,
                (bits >> 32) as u8,
                a,
            ]
        })
        .collect()
}

/// Single opaque dots on both sides of every tile edge.
#[must_use]
pub fn tile_edges(width: u32, height: u32) -> Vec<u8> {
    let (w, h) = (width as usize, height as usize);
    let mut out = vec![0_u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let edge = |v: usize| v.is_multiple_of(256) || v % 256 == 255;
            if edge(x) && edge(y) {
                let o = (y * w + x) * 4;
                out[o..o + 4].copy_from_slice(&[200, 10, 60, 255]);
            }
        }
    }
    out
}

/// A one channel picture: a ramp with seeded specks.
#[must_use]
pub fn ramp(width: u32, height: u32, seed: u64) -> Vec<u8> {
    let mut random = Seeded::new(seed);
    let (w, h) = (width as usize, height as usize);
    (0..w * h)
        .map(|i| {
            if random.below(17) == 0 {
                random.next_u64() as u8
            } else {
                ((i % w) * 255 / w.max(1)) as u8 ^ ((i / w * 3) as u8)
            }
        })
        .take(w * h.max(1))
        .collect()
}

fn layer(name: &str, left: i64, top: i64, width: u32, height: u32, rgba: &[u8]) -> ClipLayer {
    ClipLayer::raster(name, left, top, ClipBitmap::color(width, height, rgba))
}

/// A document of the raster subset over a `width` by `height` canvas:
/// paper, color layers, a layer reaching off the canvas, a one channel
/// layer, masks on and off with their own offsets, nested folders with
/// their own blend, clipping and closed state, lock bits, draft and
/// reference marks, and one small layer for every blend number Clip
/// Studio has.
#[must_use]
pub fn raster_subset(width: u32, height: u32, seed: u64) -> ClipDocument {
    let mut doc = ClipDocument::new(width, height, 350.0);
    let (w, h) = (i64::from(width), i64::from(height));
    let mut paper = ClipLayer::paper("Paper", [250, 240, 200], width, height);
    paper.lock = 1;
    let back = layer("Back", 0, 0, width, height, &checker(width, height));

    // Pixels that reach past every edge of the canvas.
    let (ow, oh) = (width + 40, height + 30);
    let mut off = layer("Off canvas", -20, -15, ow, oh, &noise(ow, oh, seed));
    off.render_offset = [3, -2];
    off.set_opacity_u8(200);
    off.set_blend(*b"mul ");

    // A gray layer, laid out as Clip Studio stores one: an alpha plane and
    // a gray plane.
    let (gw, gh) = (width.div_ceil(2), height.div_ceil(2));
    let mut gray = ClipLayer::raster(
        "Gray",
        5,
        7,
        ClipBitmap::gray_layer(gw, gh, &ramp(gw, gh, seed), &ramp(gw, gh, seed ^ 3)),
    );
    gray.columns
        .push(("LayerColorTypeIndex".to_owned(), Value::Integer(1)));
    gray.reference = true;

    // Masks on and off, offset from their layers.
    let mut masked = layer("Masked", 0, 0, width, height, &gradient(width, height));
    let (mw, mh) = (width.div_ceil(3) + 1, height.div_ceil(3) + 1);
    masked.mask = Some(ClipMask {
        offset: [w / 4, h / 5],
        offscreen_offset: [1, 2],
        bitmap: ClipBitmap::gray(mw, mh, &ramp(mw, mh, seed ^ 1), true),
    });
    masked.set_mask_enabled(true);
    masked.lock = 3;
    let mut unmasked = layer("Mask off", 2, 3, width, height, &checker(width, height));
    unmasked.mask = Some(ClipMask {
        offset: [-3, 4],
        offscreen_offset: [0, 0],
        bitmap: ClipBitmap::gray(mw, mh, &ramp(mw, mh, seed ^ 2), false),
    });
    unmasked.set_mask_enabled(false);
    unmasked.draft = true;
    unmasked.reference = true;

    // Folders: closed, multiply, clipped, half opaque, five deep.
    let mut inner = ClipLayer::folder("Inner");
    inner.children.push(layer(
        "Edges",
        0,
        0,
        width,
        height,
        &tile_edges(width, height),
    ));
    let mut clipped = layer(
        "Clipped",
        1,
        1,
        width / 2 + 1,
        height / 2 + 1,
        &noise(width / 2 + 1, height / 2 + 1, seed ^ 3),
    );
    clipped.clip = 1;
    clipped.set_visible(false);
    inner.children.push(clipped);
    for depth in 0..5 {
        let mut outer = ClipLayer::folder(&format!("Depth {depth}"));
        outer.set_open(depth % 2 == 0);
        outer.set_blend(if depth == 2 { *b"mul " } else { *b"pass" });
        outer.clip = i64::from(depth == 3);
        outer.opacity = 128 + i64::from(depth);
        outer.lock = i64::from(depth);
        outer.draft = depth == 1;
        outer.children.push(inner);
        inner = outer;
    }

    // Every blend number, Glow Dodge and Add Glow among them.
    let mut blends = ClipLayer::folder("Blends");
    for (number, _) in BLENDS.iter().filter(|(number, _)| *number >= 0) {
        let mut one = layer(
            &format!("Blend {number}"),
            *number,
            0,
            3,
            2,
            &gradient(3, 2),
        );
        one.composite = *number;
        blends.children.push(one);
    }
    let empty = ClipLayer::raster("Empty", 0, 0, ClipBitmap::color(width, height, &[]));

    doc.root.children = vec![
        paper, back, off, gray, masked, unmasked, inner, blends, empty,
    ];
    // Every folder holds its empty bitmap, as in a file Clip Studio
    // saves (the writer would add it, and the file read back would then
    // differ from what was built).
    fn bitmaps_on_folders(layers: &mut [ClipLayer], width: u32, height: u32) {
        for layer in layers {
            if layer.is_folder() && layer.pixels.is_none() {
                layer.pixels = Some(ClipBitmap::empty(width, height));
            }
            bitmaps_on_folders(&mut layer.children, width, height);
        }
    }
    bitmaps_on_folders(&mut doc.root.children, width, height);
    doc.sue = Some(b"SUE\0FILE a picture's own project".to_vec());
    doc
}

/// Adds foreign data under names from `seed`: chunks of unknown kinds,
/// whole tables, columns on the layer, canvas and bitmap rows, rows no
/// layer reaches (a second mipmap level with its own stored bitmap), and
/// a column of `ExternalChunk`.
#[expect(
    clippy::too_many_lines,
    reason = "one pass from top to bottom; split up, its steps would be read out of order"
)]
pub fn add_foreign(doc: &mut ClipDocument, seed: u64) {
    let mut random = Seeded::new(seed);
    // Chunks of kinds no reader knows.
    for _ in 0..3 {
        let kind = loop {
            let name = random.name().into_bytes();
            let kind = [name[2], name[3], name[4], name[5]];
            if ![*b"Head", *b"Exta", *b"SQLi", *b"Foot"].contains(&kind) {
                break kind;
            }
        };
        let len = random.below(500);
        let data = (0..len)
            .map(|_| random.next_u64().to_le_bytes()[0])
            .collect();
        doc.foreign.chunks.push(ClipChunk { kind, data });
    }
    // Whole tables.
    for _ in 0..3 {
        let name = random.name();
        let columns: Vec<String> = (0..1 + random.below(6)).map(|_| random.name()).collect();
        let definitions: Vec<String> = columns
            .iter()
            .enumerate()
            .map(|(i, column)| {
                let kind = ["INTEGER", "TEXT", "BLOB", "REAL", ""][(i + column.len()) % 5];
                format!("{column} {kind}").trim_end().to_owned()
            })
            .collect();
        let rows = (1..=random.below(40) as i64)
            .map(|rowid| (rowid * 3, columns.iter().map(|_| random.value()).collect()))
            .collect();
        doc.foreign.tables.push(ClipTable {
            sql: format!("CREATE TABLE {name}({})", definitions.join(", ")),
            name,
            columns,
            rows,
        });
    }
    // One with a rowid column, as Clip Studio's tables have.
    let name = random.name();
    doc.foreign.tables.push(ClipTable {
        sql: table_sql(&name, "MainId INTEGER DEFAULT NULL, Data BLOB DEFAULT NULL"),
        columns: vec!["_PW_ID".to_owned(), "MainId".to_owned(), "Data".to_owned()],
        rows: (1..=5)
            .map(|rowid| {
                (
                    rowid,
                    vec![
                        Value::Integer(rowid),
                        Value::Integer(rowid * 9),
                        random.value(),
                    ],
                )
            })
            .collect(),
        name,
    });
    // Columns no code knows, declared in the shapes.
    let layer_column = random.name();
    let canvas_column = random.name();
    let offscreen_column = random.name();
    doc.foreign.shapes.push(ClipShape {
        table: "Layer".to_owned(),
        sql: table_sql(
            "Layer",
            &format!("{LAYER_COLUMNS}, {layer_column} BLOB DEFAULT NULL"),
        ),
        columns: std::iter::once("_PW_ID".to_owned())
            .chain(names(LAYER_COLUMNS))
            .chain(std::iter::once(layer_column.clone()))
            .collect(),
    });
    doc.foreign.shapes.push(ClipShape {
        table: "Offscreen".to_owned(),
        sql: table_sql(
            "Offscreen",
            &format!("{OFFSCREEN_COLUMNS}, {offscreen_column} TEXT DEFAULT NULL"),
        ),
        columns: std::iter::once("_PW_ID".to_owned())
            .chain(names(OFFSCREEN_COLUMNS))
            .chain(std::iter::once(offscreen_column.clone()))
            .collect(),
    });
    let values = |layer: &mut ClipLayer, random: &mut Seeded| {
        layer.columns.push((layer_column.clone(), random.value()));
        if let Some(bitmap) = &mut layer.pixels {
            bitmap.rows[2].push((offscreen_column.clone(), random.value()));
        }
    };
    fn each(layer: &mut ClipLayer, f: &mut dyn FnMut(&mut ClipLayer)) {
        f(layer);
        for child in &mut layer.children {
            each(child, f);
        }
    }
    each(&mut doc.root, &mut |layer| values(layer, &mut random));
    // A column the shape does not declare: the writer adds it.
    doc.canvas_columns
        .push((canvas_column, Value::Text("kept".to_owned())));
    // A second mipmap level of the first layer: rows nothing reads and a
    // stored bitmap no layer reaches.
    let external = "extrnlidZZ00000000000000000000000000000001".to_owned();
    let level: Columns = vec![
        ("MainId".to_owned(), Value::Integer(90_001)),
        ("CanvasId".to_owned(), Value::Integer(1)),
        ("LayerId".to_owned(), Value::Integer(3)),
        ("ThisScale".to_owned(), Value::Real(50.0)),
        ("Offscreen".to_owned(), Value::Integer(90_002)),
        ("NextIndex".to_owned(), Value::Integer(0)),
    ];
    let offscreen: Columns = vec![
        ("MainId".to_owned(), Value::Integer(90_002)),
        ("CanvasId".to_owned(), Value::Integer(1)),
        ("LayerId".to_owned(), Value::Integer(3)),
        ("Attribute".to_owned(), Value::Blob(vec![1, 2, 3])),
        (
            "BlockData".to_owned(),
            Value::Blob(external.clone().into_bytes()),
        ),
        (offscreen_column, Value::Null),
    ];
    doc.foreign.rows.push(ClipRow {
        table: "MipmapInfo".to_owned(),
        columns: level,
    });
    doc.foreign.rows.push(ClipRow {
        table: "Offscreen".to_owned(),
        columns: offscreen,
    });
    let mut data = (external.len() as u64).to_be_bytes().to_vec();
    data.extend_from_slice(external.as_bytes());
    data.extend_from_slice(&7_u64.to_be_bytes());
    data.extend_from_slice(b"pixels!");
    doc.foreign.chunks.push(ClipChunk {
        kind: *b"Exta",
        data,
    });
    // A column of `ExternalChunk` for that bitmap.
    doc.foreign.shapes.push(ClipShape {
        table: "ExternalChunk".to_owned(),
        sql: format!(
            "CREATE TABLE ExternalChunk(ExternalID BLOB, Offset INTEGER, {} INTEGER)",
            "ZzWhen"
        ),
        columns: vec![
            "ExternalID".to_owned(),
            "Offset".to_owned(),
            "ZzWhen".to_owned(),
        ],
    });
    doc.foreign.external.push((
        external,
        vec![("ZzWhen".to_owned(), Value::Integer(20_261_114))],
    ));
    doc.foreign.preamble = b"between".to_vec();
    doc.foreign.foot = b"foot".to_vec();
    doc.foreign.trailing = b"tail".to_vec();
}

/// The generated documents every round trip test runs over, by name.
#[must_use]
pub fn documents() -> Vec<(String, ClipDocument)> {
    let mut out = Vec::new();
    for (width, height) in [(1, 1), (64, 48), (257, 257), (300, 520)] {
        out.push((
            format!("raster subset {width} by {height}"),
            raster_subset(width, height, u64::from(width * 31 + height)),
        ));
    }
    for seed in [1, 2, 3] {
        let mut doc = raster_subset(80, 60, seed);
        add_foreign(&mut doc, seed);
        out.push((format!("foreign data, seed {seed}"), doc));
    }
    for (width, height) in [(1, 1), (90, 70), (300, 260)] {
        out.push((
            format!("every kind {width} by {height}"),
            every_kind(width, height, u64::from(width + height)),
        ));
    }
    let mut both = every_kind(40, 30, 9);
    add_foreign(&mut both, 9);
    out.push(("every kind with foreign data".to_owned(), both));
    out.push(("empty canvas".to_owned(), ClipDocument::new(10, 10, 72.0)));
    out
}

/// A short text in two runs, the second bold, italic and larger.
fn two_runs(at: [f32; 2]) -> ClipText {
    ClipText {
        runs: vec![
            ClipTextRun {
                text: "Hello\n".to_owned(),
                font: "Sue Sans".to_owned(),
                size: 12.0,
                color: [0, 0, 0, 255],
                bold: false,
                italic: false,
            },
            ClipTextRun {
                text: "w\u{f6}rld \u{65e5}\u{672c}".to_owned(),
                font: "Sue Serif".to_owned(),
                size: 18.5,
                color: [200, 20, 40, 255],
                bold: true,
                italic: true,
            },
        ],
        at,
        frame: Some([120.0, 40.0]),
        vertical: false,
        align: ClipAlign::Center,
        line_spacing: 1.25,
    }
}

/// A small picture of `width` by `height` from `seed`.
#[must_use]
pub fn small_picture(width: u32, height: u32, seed: u64) -> ClipPicture {
    ClipPicture {
        width,
        height,
        rgba: noise(width, height, seed),
    }
}

/// Every correction kind Sue stores, with settings away from their
/// defaults.
#[must_use]
pub fn corrections() -> Vec<ClipCorrection> {
    let stop = |at, color| ClipStop { at, color };
    vec![
        ClipCorrection::BrightnessContrast {
            brightness: 12.5,
            contrast: -30.0,
        },
        ClipCorrection::HueSaturationLuminosity {
            hue: -170.0,
            saturation: 40.0,
            luminosity: -5.5,
        },
        ClipCorrection::Posterize { levels: 6 },
        ClipCorrection::Invert,
        ClipCorrection::Levels {
            input: [10.0, 240.0],
            gamma: 1.4,
            output: [5.0, 250.0],
        },
        ClipCorrection::ToneCurve {
            curves: [
                vec![[0.0, 0.0], [128.0, 150.0], [255.0, 255.0]],
                vec![[0.0, 10.0], [255.0, 245.0]],
                Vec::new(),
                vec![[64.0, 32.0]],
            ],
        },
        ClipCorrection::ColorBalance {
            shadows: [10.0, -20.0, 30.0],
            midtones: [0.0, 5.0, -5.0],
            highlights: [-100.0, 100.0, 0.5],
            keep_luminosity: true,
        },
        ClipCorrection::Threshold { level: 127.5 },
        ClipCorrection::GradientMap {
            stops: vec![
                stop(0.0, [10, 0, 40, 255]),
                stop(0.6, [250, 120, 0, 255]),
                stop(1.0, [255, 255, 230, 255]),
            ],
        },
    ]
}

/// A vector line of `count` points in `color`.
fn line(count: usize, color: [u8; 4]) -> ClipLine {
    ClipLine {
        points: (0..count)
            .map(|i| ClipPoint {
                at: [i as f32 * 7.5, (i * i) as f32 * 0.5 - 3.0],
                pressure: (i as f32 / count as f32).min(1.0),
                width: 1.0 - i as f32 * 0.01,
                opacity: 0.9,
                corner: i % 3 == 1,
            })
            .collect(),
        width: 4.25,
        color,
        brush: "sue.pen.g".to_owned(),
        closed: count > 3,
    }
}

/// A document holding every kind of layer and document part the model
/// types, over a `width` by `height` canvas: fill, gradients of every
/// shape and repeat, every correction layer, text across and down, vector
/// lines, a frame border folder, balloons of every shape (one with text),
/// a 3D layer, an animation folder with cels and a blank cel, the 2D
/// camera, rulers of every kind, every layer effect, palette colors,
/// thumbnails, layer comps, the timeline with tracks, keyframes and
/// sound, and the canvas preview. Each layer's pixels stand in for what
/// Clip Studio would show.
#[must_use]
pub fn every_kind(width: u32, height: u32, seed: u64) -> ClipDocument {
    let mut doc = ClipDocument::new(width, height, 300.0);
    let (w, h) = (width as f32, height as f32);
    let pixels = |seed: u64| ClipBitmap::color(width, height, &noise(width, height, seed));
    let clear = || ClipBitmap::color(width, height, &[]);
    let stop = |at, color| ClipStop { at, color };
    let mut layers = Vec::new();

    let mut fill = ClipLayer::generated(
        "Fill",
        ClipContent::Fill(ClipFill {
            color: [30, 60, 90, 255],
        }),
        0,
        0,
        clear(),
    );
    fill.palette_color = Some([255, 0, 0]);
    layers.push(fill);
    for (shape, repeat) in [
        (ClipGradientShape::Linear, ClipGradientRepeat::Clamp),
        (ClipGradientShape::Circle, ClipGradientRepeat::Repeat),
        (ClipGradientShape::Ellipse, ClipGradientRepeat::Reflect),
        (ClipGradientShape::Linear, ClipGradientRepeat::Empty),
    ] {
        layers.push(ClipLayer::generated(
            "Gradient",
            ClipContent::Gradient(ClipGradient {
                shape,
                start: [0.0, h / 2.0],
                end: [w, h / 3.0],
                ratio: 0.5,
                repeat,
                stops: vec![
                    stop(0.0, [0, 0, 0, 255]),
                    stop(0.25, [255, 0, 0, 128]),
                    stop(1.0, [255, 255, 255, 0]),
                ],
            }),
            0,
            0,
            pixels(seed ^ 11),
        ));
    }
    for correction in corrections() {
        let name = format!("Correction {}", correction.number());
        let mut layer =
            ClipLayer::generated(&name, ClipContent::Correction(correction), 0, 0, clear());
        layer.set_blend(*b"over");
        layers.push(layer);
    }

    let mut text = ClipLayer::generated(
        "Text",
        ClipContent::Text(two_runs([4.0, 5.0])),
        2,
        3,
        pixels(seed ^ 12),
    );
    text.effects = Some(ClipEffects {
        border: Some((3.5, [255, 255, 255, 255])),
        ..ClipEffects::default()
    });
    layers.push(text);
    let mut vertical = two_runs([w - 10.0, 0.0]);
    vertical.vertical = true;
    vertical.frame = None;
    vertical.align = ClipAlign::Justify;
    layers.push(ClipLayer::generated(
        "Vertical text",
        ClipContent::Text(vertical),
        0,
        0,
        pixels(seed ^ 13),
    ));

    let mut vector = ClipLayer::generated(
        "Vector",
        ClipContent::Vector(ClipVector {
            lines: vec![
                line(3, [0, 0, 0, 255]),
                line(40, [0, 90, 200, 255]),
                line(1, [9, 9, 9, 9]),
            ],
        }),
        0,
        0,
        pixels(seed ^ 14),
    );
    vector.effects = Some(ClipEffects {
        border: None,
        tone: Some(ClipTone {
            frequency: 60.0,
            angle: 45.0,
            dot: 2,
        }),
        extract_line: Some(128.0),
        sub_color: Some([0, 255, 128]),
    });
    vector.draw_color = super::model::ClipDrawColor::rgb([10, 20, 200]);
    vector.rulers = vec![
        ClipRuler {
            kind: ClipRulerKind::Linear,
            points: vec![[0.0, 0.0], [w, h]],
            lines: 0,
            snap: true,
            everywhere: false,
        },
        ClipRuler {
            kind: ClipRulerKind::Curve,
            points: vec![[0.0, 1.0], [5.0, 9.0], [10.0, 1.0]],
            lines: 0,
            snap: false,
            everywhere: true,
        },
    ];
    layers.push(vector);

    let mut frame = ClipLayer::generated(
        "Frame 1",
        ClipContent::Frame(ClipFrame {
            panels: vec![
                ClipPanel {
                    points: vec![
                        [5.0, 5.0],
                        [w - 5.0, 5.0],
                        [w - 5.0, h / 2.0],
                        [5.0, h / 2.0],
                    ],
                    border: 2.0,
                    color: [0, 0, 0, 255],
                },
                ClipPanel {
                    points: vec![[5.0, h / 2.0 + 4.0], [w - 5.0, h - 5.0], [5.0, h - 5.0]],
                    border: 0.5,
                    color: [20, 20, 20, 200],
                },
            ],
        }),
        0,
        0,
        ClipBitmap::empty(width, height),
    );
    frame
        .children
        .push(ClipLayer::raster("Inside", 0, 0, pixels(seed ^ 15)));
    layers.push(frame);

    layers.push(ClipLayer::generated(
        "Balloon",
        ClipContent::Balloon(ClipBalloon {
            shape: ClipBalloonShape::Cloud,
            rect: [10.0, 10.0, w / 2.0, h / 3.0],
            tails: vec![ClipTail {
                points: vec![[20.0, 30.0], [25.0, 50.0], [40.0, 70.0]],
                width: 6.0,
            }],
            line_width: 1.5,
            line_color: [0, 0, 0, 255],
            fill: [255, 255, 255, 255],
            text: Some(two_runs([12.0, 12.0])),
        }),
        0,
        0,
        pixels(seed ^ 16),
    ));
    for shape in [
        ClipBalloonShape::Ellipse,
        ClipBalloonShape::Rectangle,
        ClipBalloonShape::Rounded,
        ClipBalloonShape::Flash,
    ] {
        layers.push(ClipLayer::generated(
            "Empty balloon",
            ClipContent::Balloon(ClipBalloon {
                shape,
                rect: [0.0; 4],
                tails: Vec::new(),
                line_width: 0.0,
                line_color: [0; 4],
                fill: [0; 4],
                text: None,
            }),
            0,
            0,
            clear(),
        ));
    }

    let mut three = ClipLayer::generated(
        "3D",
        ClipContent::ThreeD(ClipThreeD {
            scene: (0..300_u32).map(|i| (i * 7) as u8).collect(),
        }),
        0,
        0,
        pixels(seed ^ 17),
    );
    three.rulers = [
        ClipRulerKind::Figure,
        ClipRulerKind::Parallel,
        ClipRulerKind::Concentric,
        ClipRulerKind::Radial,
        ClipRulerKind::Symmetry,
        ClipRulerKind::Perspective,
    ]
    .into_iter()
    .map(|kind| ClipRuler {
        kind,
        points: vec![[w / 2.0, h / 2.0], [-500.0, 20.0], [900.0, 20.0]],
        lines: 6,
        snap: true,
        everywhere: true,
    })
    .collect();
    layers.push(three);

    let cel = |frame, child| ClipCel { frame, child };
    let mut animation = ClipLayer::generated(
        "Animation 1",
        ClipContent::AnimationFolder(ClipAnimationFolder {
            cels: vec![
                cel(0, Some(0)),
                cel(4, Some(1)),
                cel(8, None),
                cel(9, Some(2)),
            ],
        }),
        0,
        0,
        ClipBitmap::empty(width, height),
    );
    for i in 0..3 {
        let mut drawing = ClipLayer::raster(&format!("{}", i + 1), 0, 0, pixels(seed ^ (20 + i)));
        drawing.thumbnail = Some(small_picture(8, 6, seed ^ i));
        animation.children.push(drawing);
    }
    animation.palette_color = Some([0, 128, 255]);
    layers.push(animation);
    layers.push(ClipLayer::generated(
        "Camera 1",
        ClipContent::Camera(ClipCamera {
            center: [w / 2.0, h / 2.0],
            scale: 1.5,
            angle: -0.25,
        }),
        0,
        0,
        ClipBitmap::empty(width, height),
    ));
    doc.root.children = layers;

    let paths: Vec<_> = doc
        .paths()
        .into_iter()
        .map(|(path, layer)| (path, layer.name.clone(), layer.visible(), layer.composite))
        .collect();
    let path_of = |name: &str| {
        paths
            .iter()
            .find(|(_, layer, _, _)| layer == name)
            .map(|(path, ..)| path.clone())
            .unwrap_or_default()
    };
    doc.comps = vec![
        ClipComp {
            name: "All".to_owned(),
            states: paths
                .iter()
                .map(|(path, _, visible, composite)| ClipCompState {
                    layer: path.clone(),
                    visible: *visible,
                    opacity: 1.0,
                    composite: *composite,
                })
                .collect(),
        },
        ClipComp {
            name: "No text \u{65e5}".to_owned(),
            states: vec![ClipCompState {
                layer: path_of("Text"),
                visible: false,
                opacity: 0.5,
                composite: 2,
            }],
        },
    ];
    let key = |frame, value, interpolation| ClipKey {
        frame,
        value,
        interpolation,
    };
    doc.timeline = Some(ClipTimeline {
        name: "Timeline 1".to_owned(),
        fps: 24.0,
        frames: 24,
        playback: [0, 23],
        tracks: vec![
            ClipTrack {
                layer: path_of("Animation 1"),
                property: "x".to_owned(),
                keys: vec![
                    key(0, 0.0, ClipInterpolation::Linear),
                    key(23, f64::from(width), ClipInterpolation::Hold),
                ],
            },
            ClipTrack {
                layer: path_of("Camera 1"),
                property: "camera.scale".to_owned(),
                keys: vec![
                    key(0, 1.0, ClipInterpolation::Smooth),
                    key(12, 2.5, ClipInterpolation::Smooth),
                    key(23, 1.0, ClipInterpolation::Hold),
                ],
            },
            ClipTrack {
                layer: path_of("Inside"),
                property: "opacity".to_owned(),
                keys: Vec::new(),
            },
        ],
        audio: vec![ClipAudio {
            name: "Beat".to_owned(),
            start: 3,
            volume: 0.8,
            muted: false,
            file: b"RIFF....WAVEfmt not really a sound".to_vec(),
        }],
    });
    doc.preview = Some(small_picture(width.min(64), height.min(48), seed));
    doc
}

#[cfg(test)]
#[path = "test_clip_testkit.rs"]
mod tests;
