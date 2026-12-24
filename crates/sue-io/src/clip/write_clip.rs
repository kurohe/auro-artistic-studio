//! Writing a [`ClipDocument`]: its layers as rows, each bitmap with its
//! chunk, everything kept from a file it was read from in its place, laid
//! out as chunks around a fresh database.
//!
//! [`encode_clip`] writes the [`Psd`] records Sue Paint saves today
//! through the same model.

use std::collections::{HashMap, HashSet};

use super::kinds::ClipContent;
use super::model::{
    ClipBitmap, ClipDocument, ClipHead, ClipLayer, ClipMask, ClipShape, ClipTable, Columns, FOLDER,
    column,
};
use super::native::{self, NATIVE_LAYER_COLUMNS};
use super::offscreen::{attribute_of, payload_bytes};
use super::parts::{self, VERSION};
use super::read::MODELED;
use super::schema::{
    ANIMATION_CUT_BANK_COLUMNS, CANVAS_COLUMNS, CANVAS_ITEM_BANK_COLUMNS, EXTERNAL_CHUNK_SQL,
    EXTERNAL_NAMES_SQL, LAYER_COLUMNS, LAYER_COMP_MANAGER_COLUMNS, LAYER_THUMBNAIL_COLUMNS,
    MIPMAP_COLUMNS, MIPMAP_INFO_COLUMNS, OFFSCREEN_COLUMNS, PROJECT_COLUMNS,
    SUE_DOCUMENT_PART_COLUMNS, SUE_DOCUMENT_PART_SQL, SUE_LAYER_PART_COLUMNS, SUE_LAYER_PART_SQL,
    SUE_LAYER_SQL, SUE_PROJECT_SQL, composite_of, definition, names, quoted, rowid_column,
    sql_columns, table_sql,
};
use crate::psd::{Psd, PsdKind, PsdLayer};
use crate::sqlite::{self, NewTable, Value};

#[path = "gather_clip_layers.rs"]
mod gather_clip_layers;
#[path = "gather_clip_layers_and_encode.rs"]
mod gather_clip_layers_and_encode;
use gather_clip_layers::kept_table;
use gather_clip_layers::kept_table_named;
use gather_clip_layers::cell;
use gather_clip_layers::highest_main;
use gather_clip_layers::append_row;
use gather_clip_layers::highest;
use gather_clip_layers::chunk;
use gather_clip_layers::raise_max_index;
use gather_clip_layers::part_row;
use gather_clip_layers::push_kept;
pub use gather_clip_layers_and_encode::document_of;
pub use gather_clip_layers_and_encode::encode_clip;

// ----- Fresh ids ------------------------------------------------------------------

/// A 64-bit fingerprint of a document, so ids made for it differ from
/// those of any other document.
struct Fingerprint(u64);

impl Fingerprint {
    fn word(&mut self, value: u64) {
        self.0 = (self.0 ^ value)
            .wrapping_mul(0x0000_0100_0000_01b3)
            .rotate_left(29);
    }

    fn bytes(&mut self, bytes: &[u8]) {
        self.word(bytes.len() as u64);
        let (words, rest) = bytes.as_chunks::<8>();
        for word in words {
            self.word(u64::from_le_bytes(*word));
        }
        let mut last = [0; 8];
        last[..rest.len()].copy_from_slice(rest);
        self.word(u64::from_le_bytes(last));
    }

    fn layer(&mut self, layer: &ClipLayer) {
        self.bytes(layer.name.as_bytes());
        for value in [
            layer.layer_type,
            layer.folder,
            layer.opacity,
            layer.composite,
            layer.visibility,
            layer.offset[0],
            layer.offset[1],
        ] {
            self.word(value as u64);
        }
        let mask = layer.mask.as_ref().map(|mask| &mask.bitmap);
        for bitmap in [layer.pixels.as_ref(), mask].into_iter().flatten() {
            self.bytes(&attribute_of(bitmap));
            for block in bitmap.blocks.iter().flat_map(|blocks| &blocks.blocks) {
                self.word(u64::from(block.index));
                self.bytes(block.data.as_deref().unwrap_or_default());
            }
        }
        for (kind, data) in layer_parts(layer) {
            self.bytes(kind.as_bytes());
            self.bytes(&data);
        }
        for child in &layer.children {
            self.layer(child);
        }
        self.word(u64::MAX);
    }
}

/// The parts of a layer Sue stores in its own table, by part name, in the
/// order they are written.
fn layer_parts(layer: &ClipLayer) -> Vec<(&'static str, Vec<u8>)> {
    let mut out = Vec::new();
    if let Some(content) = &layer.content {
        out.push((content.kind(), parts::encode_content(content)));
    }
    if let Some(effects) = &layer.effects {
        out.push(("effects", parts::encode_effects(effects)));
    }
    if let Some(color) = layer.palette_color {
        out.push(("palette-color", parts::encode_color(color)));
    }
    if !layer.rulers.is_empty() {
        out.push(("rulers", parts::encode_rulers(&layer.rulers)));
    }
    if let Some(picture) = &layer.thumbnail {
        out.push(("thumbnail", parts::encode_picture(picture)));
    }
    out
}

/// The parts of the document Sue stores in its own table.
fn document_parts(doc: &ClipDocument) -> Vec<(&'static str, Vec<u8>)> {
    let mut out = Vec::new();
    if !doc.comps.is_empty() {
        out.push(("comps", parts::encode_comps(&doc.comps)));
    }
    if let Some(timeline) = &doc.timeline {
        out.push(("timeline", parts::encode_timeline(timeline)));
    }
    if let Some(picture) = &doc.preview {
        out.push(("preview", parts::encode_picture(picture)));
    }
    out
}

/// Fresh ids for one document: each new one differs from the last.
struct Ids {
    seed: u64,
    count: u64,
}

impl Ids {
    fn new(doc: &ClipDocument) -> Self {
        let mut print = Fingerprint(0xcbf2_9ce4_8422_2325);
        print.word(u64::from(doc.width) << 32 | u64::from(doc.height));
        print.word(doc.dpi.to_bits());
        print.layer(&doc.root);
        print.bytes(doc.sue.as_deref().unwrap_or_default());
        for (kind, data) in document_parts(doc) {
            print.bytes(kind.as_bytes());
            print.bytes(&data);
        }
        Self {
            seed: print.0,
            count: 0,
        }
    }

    /// The next 16 bytes.
    fn next(&mut self) -> [u8; 16] {
        let mut out = [0_u8; 16];
        for chunk in out.chunks_mut(8) {
            self.count += 1;
            let mut z = self
                .seed
                .wrapping_add(self.count.wrapping_mul(0x9e37_79b9_7f4a_7c15));
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            chunk.copy_from_slice(&(z ^ (z >> 31)).to_be_bytes());
        }
        out
    }

    /// A layer id in Clip Studio's spelling.
    fn uuid(&mut self) -> String {
        let hex = hex(&self.next());
        format!(
            "{}-{}-{}-{}-{}",
            &hex[..10],
            &hex[10..14],
            &hex[14..18],
            &hex[18..22],
            &hex[22..32]
        )
    }

    /// A stored bitmap's chunk id.
    fn external(&mut self) -> String {
        format!("extrnlid{}", hex(&self.next()).to_uppercase())
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

// ----- Tables ---------------------------------------------------------------------

/// One row to lay out: what the model names, what the file had, and what
/// Sue writes when neither says.
#[derive(Default)]
struct Row {
    typed: Vec<(&'static str, Value)>,
    kept: Columns,
    made: Vec<(&'static str, Value)>,
}

/// A table being written over a shape: the file's, or Sue's own.
struct Out {
    name: &'static str,
    sql: String,
    columns: Vec<String>,
    /// Sue's column list, for the definitions of columns to add.
    defaults: &'static str,
    rows: Vec<Row>,
}

impl Out {
    fn new(doc: &ClipDocument, name: &'static str, sql: String, defaults: &'static str) -> Self {
        let (sql, columns) = match doc.foreign.shape(name) {
            Some(ClipShape { sql, columns, .. }) => (sql.clone(), columns.clone()),
            None => {
                let mut columns = names(defaults);
                if rowid_column(&sql) == Some(0) {
                    columns.insert(0, "_PW_ID".to_owned());
                }
                (sql, columns)
            }
        };
        Self {
            name,
            sql,
            columns,
            defaults,
            rows: Vec::new(),
        }
    }
}

// ----- Layers ---------------------------------------------------------------------

struct Writer<'a> {
    doc: &'a ClipDocument,
    ids: Ids,
    next: i64,
    used: [HashSet<i64>; 4],
    uuids: HashSet<String>,
    externals: HashSet<String>,
    canvas: i64,
    layers: Out,
    mipmaps: Out,
    levels: Out,
    offscreens: Out,
    thumbnails: Vec<(i64, Vec<Value>)>,
    marks: Vec<(i64, bool, bool)>,
    parts: Vec<(i64, &'static str, Vec<u8>)>,
    exta: Vec<(String, Vec<u8>)>,
    /// The last layer row that is not a folder.
    top: i64,
    /// The vector layers written in Clip Studio's own storage.
    vectors: Vectors,
}

/// The vector layers of a document as Clip Studio stores them: a
/// `VectorObjectList` row each, whose strokes sit in an `Exta` chunk.
#[derive(Default)]
struct Vectors {
    /// The `MainId` of the brush the strokes are drawn with.
    brush: u32,
    /// The next free `VectorObjectList` `MainId`.
    next: i64,
    /// New rows: `MainId`, layer, chunk id.
    rows: Vec<(i64, i64, String)>,
    /// Their chunks, written after every bitmap's: where a file read
    /// back keeps them, so writing it again gives the same bytes.
    chunks: Vec<(String, Vec<u8>)>,
    /// Kept rows still pointed at, by `MainId`, with the layer that does.
    kept: HashMap<i64, i64>,
    /// Strokes were drawn anew with Sue's pen (not only copied).
    drawn: bool,
}

/// What a layer's row gets in Clip Studio's own columns beyond Sue's.
#[derive(Default)]
struct NativeRow {
    /// Columns that take the place of what the row would hold.
    typed: Vec<(&'static str, Value)>,
    /// A mask the layer needs and has not (a fill or gradient layer).
    mask: Option<ClipMask>,
}

/// The palette color's three `Layer` columns.
const PALETTE: [&str; 3] = ["LayerPaletteRed", "LayerPaletteGreen", "LayerPaletteBlue"];
/// The layer color effect's sub color.
const SUB_COLOR: [&str; 3] = ["DrawColorSubRed", "DrawColorSubGreen", "DrawColorSubBlue"];

/// Where the plain pen of Sue's vector lines is in the document's brush
/// tables: found among the kept ones, or added after them.
struct Brush {
    /// Its `BrushStyle` `MainId`.
    style: i64,
    /// Its two `BrushEffectorGraphData` `MainId`s.
    graphs: [i64; 2],
    /// The style and the graphs must be added.
    add_style: bool,
    add_graphs: bool,
}

/// Writes `doc` as a Clip Studio file.
///
/// # Errors
/// When the canvas is empty or too large, or what is kept from another
/// file does not fit (a kept table named as one Sue writes, a kept row of
/// a table Sue does not write, a shape with no columns).
#[expect(
    clippy::too_many_lines,
    reason = "one pass from top to bottom; split up, its steps would be read out of order"
)]
pub fn write(doc: &ClipDocument) -> Result<Vec<u8>, String> {
    if doc.width == 0 || doc.height == 0 || doc.width > 300_000 || doc.height > 300_000 {
        return Err(format!(
            "a canvas of {} by {} pixels cannot be saved",
            doc.width, doc.height
        ));
    }
    let mut names_seen = HashSet::new();
    for table in &doc.foreign.tables {
        if MODELED
            .iter()
            .chain(&["sqlite_sequence"])
            .any(|name| name.eq_ignore_ascii_case(&table.name))
            || !names_seen.insert(table.name.to_ascii_lowercase())
        {
            return Err(format!(
                "the kept table {} clashes with another table",
                table.name
            ));
        }
    }
    if let Some(row) = doc.foreign.rows.iter().find(|row| {
        !MODELED
            .iter()
            .any(|name| *name == row.table && *name != "ExternalChunk")
    }) {
        return Err(format!(
            "a kept row belongs to the table {}, which Auro Artistic Studio does not write",
            row.table
        ));
    }
    let canvas = if doc.canvas_id == 0 { 1 } else { doc.canvas_id };
    let mut writer = Writer {
        doc,
        ids: Ids::new(doc),
        next: highest(doc),
        used: Default::default(),
        uuids: HashSet::new(),
        externals: HashSet::new(),
        canvas,
        layers: Out::new(
            doc,
            "Layer",
            table_sql("Layer", LAYER_COLUMNS),
            LAYER_COLUMNS,
        ),
        mipmaps: Out::new(
            doc,
            "Mipmap",
            table_sql("Mipmap", MIPMAP_COLUMNS),
            MIPMAP_COLUMNS,
        ),
        levels: Out::new(
            doc,
            "MipmapInfo",
            table_sql("MipmapInfo", MIPMAP_INFO_COLUMNS),
            MIPMAP_INFO_COLUMNS,
        ),
        offscreens: Out::new(
            doc,
            "Offscreen",
            table_sql("Offscreen", OFFSCREEN_COLUMNS),
            OFFSCREEN_COLUMNS,
        ),
        thumbnails: Vec::new(),
        marks: Vec::new(),
        parts: Vec::new(),
        exta: Vec::new(),
        top: 0,
        vectors: Vectors::default(),
    };
    let brush = Brush::of(doc);
    writer.vectors.brush = u32::try_from(brush.style).unwrap_or(1);
    writer.vectors.next = kept_table_named(doc, "VectorObjectList").map_or(0, highest_main) + 1;
    // The root is 2 when it has no id of its own, as Sue has always
    // written it; layers and bitmaps count on from the highest id.
    let root = if doc.root.id == 0 && writer.next == 2 {
        writer.used[0].insert(2);
        2
    } else {
        writer.id(0, doc.root.id)
    };
    writer.layer(&doc.root, root, 0, true);
    let top_before_root = writer.top;

    // Clip Studio's own tables of vector layers: kept rows a layer still
    // points at stay (with that layer's id), the others go with their
    // chunks, and the new ones are added.
    let vectors = std::mem::take(&mut writer.vectors);
    let mut changed: Vec<ClipTable> = Vec::new();
    let mut dropped_chunks: HashSet<String> = HashSet::new();
    let kept_list = kept_table_named(doc, "VectorObjectList");
    if kept_list.is_some() || !vectors.rows.is_empty() {
        let mut list = kept_list.cloned().unwrap_or_else(|| ClipTable {
            name: "VectorObjectList".to_owned(),
            sql: native::VECTOR_OBJECT_LIST_SQL.to_owned(),
            columns: sql_columns(native::VECTOR_OBJECT_LIST_SQL),
            rows: Vec::new(),
        });
        let main = list.columns.iter().position(|column| column == "MainId");
        let layer_at = list.columns.iter().position(|column| column == "LayerId");
        let data = list
            .columns
            .iter()
            .position(|column| column == "VectorData");
        list.rows.retain_mut(|(_, values)| {
            let id = main.and_then(|at| values.get(at)).and_then(Value::int);
            match id.and_then(|id| vectors.kept.get(&id)) {
                Some(layer) => {
                    if let Some(at) = layer_at {
                        values[at] = Value::Integer(*layer);
                    }
                    true
                }
                None => {
                    if let Some(chunk) = data.and_then(|at| values.get(at)).and_then(Value::bytes) {
                        dropped_chunks.insert(String::from_utf8_lossy(chunk).into_owned());
                    }
                    false
                }
            }
        });
        for (main, layer, external) in &vectors.rows {
            append_row(
                &mut list,
                &[
                    ("MainId", Value::Integer(*main)),
                    ("CanvasId", Value::Integer(canvas)),
                    ("LayerId", Value::Integer(*layer)),
                    ("VectorData", Value::Blob(external.clone().into_bytes())),
                ],
            );
        }
        changed.push(list);
    }
    let mut brush_manager = None;
    if vectors.drawn {
        let (tables, manager) = brush.tables(doc, canvas);
        changed.extend(tables);
        brush_manager = Some(manager);
    }

    // Kept rows go after the rows of the layers.
    for row in &doc.foreign.rows {
        let out = match row.table.as_str() {
            "Layer" => &mut writer.layers,
            "Mipmap" => &mut writer.mipmaps,
            "MipmapInfo" => &mut writer.levels,
            "Offscreen" => &mut writer.offscreens,
            _ => continue,
        };
        out.rows.push(Row {
            kept: row.columns.clone(),
            ..Row::default()
        });
    }

    // The chunks: the bitmaps' offsets go into the database, and the
    // database's into the head.
    let head = match &doc.head {
        ClipHead::Sue { id } => {
            let id = if *id == [0; 16] {
                writer.ids.next()
            } else {
                *id
            };
            Head::Sue(id)
        }
        ClipHead::Raw(data) => Head::Raw(data),
    };
    let head_size = match &head {
        Head::Sue(_) => 40,
        Head::Raw(data) => data.len(),
    };
    let mut offset = 24 + doc.foreign.preamble.len() + 16 + head_size;
    let mut chunks: Vec<Vec<u8>> = Vec::new();
    let mut external = Vec::new();
    let mut exta = std::mem::take(&mut writer.exta);
    exta.extend(vectors.chunks.iter().cloned());
    for (id, payload) in &exta {
        let mut data = Vec::with_capacity(payload.len() + 64);
        data.extend_from_slice(&(id.len() as u64).to_be_bytes());
        data.extend_from_slice(id.as_bytes());
        data.extend_from_slice(&(payload.len() as u64).to_be_bytes());
        data.extend_from_slice(payload);
        external.push((id.clone(), offset));
        offset += 16 + data.len();
        chunks.push(chunk(*b"Exta", &data));
    }
    for kept in &doc.foreign.chunks {
        if &kept.kind == b"Exta"
            && let Ok((id, _)) = (super::container::Chunk {
                kind: kept.kind,
                offset: 0,
                data: &kept.data,
            })
            .external()
        {
            if dropped_chunks.contains(&id) {
                continue;
            }
            external.push((id, offset));
        }
        offset += 16 + kept.data.len();
        chunks.push(chunk(kept.kind, &kept.data));
    }
    let database_at = offset;

    let int = Value::Integer;
    let skeleton = |name: &str, columns: &str, row: Vec<Value>| match doc
        .foreign
        .tables
        .iter()
        .find(|table| table.name == name)
    {
        Some(table) => kept_table(table),
        None => NewTable {
            name: name.to_owned(),
            sql: table_sql(name, columns),
            rows: vec![(1, row)],
        },
    };
    let mut tables = vec![
        skeleton(
            "Project",
            PROJECT_COLUMNS,
            vec![
                Value::Null,
                Value::Text("1.1.0".to_owned()),
                Value::Text("Sue".to_owned()),
                int(1),
                int(1),
                int(2),
                int(3),
                int(0),
            ],
        ),
        skeleton(
            "CanvasItemBank",
            CANVAS_ITEM_BANK_COLUMNS,
            vec![Value::Null, int(1), int(0), int(0)],
        ),
        skeleton(
            "AnimationCutBank",
            ANIMATION_CUT_BANK_COLUMNS,
            vec![Value::Null, int(2), int(0), int(0), int(0), int(0)],
        ),
        skeleton(
            "LayerCompManager",
            LAYER_COMP_MANAGER_COLUMNS,
            vec![Value::Null, int(3), int(0), int(0), int(-1)],
        ),
    ];
    let mut canvas_out = Out::new(
        doc,
        "Canvas",
        table_sql("Canvas", CANVAS_COLUMNS),
        CANVAS_COLUMNS,
    );
    let dpi = if doc.dpi > 0.0 { doc.dpi } else { 72.0 };
    canvas_out.rows.push(Row {
        typed: vec![
            ("MainId", int(canvas)),
            ("CanvasWidth", Value::Real(f64::from(doc.width))),
            ("CanvasHeight", Value::Real(f64::from(doc.height))),
            ("CanvasResolution", Value::Real(dpi)),
            ("CanvasRootFolder", int(root)),
        ]
        .into_iter()
        .chain(
            brush_manager
                .filter(|_| {
                    column(&doc.canvas_columns, "BrushStyleManager")
                        .and_then(Value::int)
                        .unwrap_or(0)
                        == 0
                })
                .map(|manager| ("BrushStyleManager", int(manager))),
        )
        .collect(),
        kept: doc.canvas_columns.clone(),
        made: vec![
            ("CanvasUnit", int(0)),
            ("CanvasChannelBytes", int(1)),
            ("CanvasDefaultChannelOrder", int(33)),
            ("CanvasCurrentLayer", int(top_before_root)),
            ("CanvasDoSimulateColor", int(0)),
            ("CanvasUseColorAdjustment", int(0)),
            ("CanvasDefaultColorTypeIndex", int(0)),
            ("CanvasDefaultColorBlackChecked", int(1)),
            ("CanvasDefaultColorWhiteChecked", int(1)),
            ("CanvasDefaultToneLine", Value::Real(60.0)),
            ("CanvasDoublePage", int(0)),
            ("CanvasRenderMipmapForceSaved", int(0)),
            ("CanvasWorkTime", int(0)),
        ],
    });
    push_kept(doc, "Canvas", &mut canvas_out);
    tables.push(canvas_out.finish()?);
    let thumbnails = std::mem::take(&mut writer.thumbnails);
    let marks = std::mem::take(&mut writer.marks);
    let layer_part_rows = std::mem::take(&mut writer.parts);
    for out in [
        writer.layers,
        writer.mipmaps,
        writer.levels,
        writer.offscreens,
    ] {
        tables.push(out.finish()?);
    }
    tables.push(
        match doc
            .foreign
            .tables
            .iter()
            .find(|table| table.name == "LayerThumbnail")
        {
            Some(table) => kept_table(table),
            None => NewTable {
                name: "LayerThumbnail".to_owned(),
                sql: table_sql("LayerThumbnail", LAYER_THUMBNAIL_COLUMNS),
                rows: thumbnails,
            },
        },
    );
    let mut external_out = Out::new(
        doc,
        "ExternalChunk",
        EXTERNAL_CHUNK_SQL.to_owned(),
        "ExternalID BLOB, Offset INTEGER",
    );
    for (id, offset) in external {
        let kept = doc
            .foreign
            .external
            .iter()
            .find(|(known, _)| *known == id)
            .map(|(_, columns)| columns.clone())
            .unwrap_or_default();
        external_out.rows.push(Row {
            typed: vec![
                ("ExternalID", Value::Text(id)),
                ("Offset", int(i64::try_from(offset).unwrap_or(0))),
            ],
            kept,
            made: Vec::new(),
        });
    }
    tables.push(external_out.finish()?);
    let mut names_table = doc
        .foreign
        .tables
        .iter()
        .find(|table| table.name == "ExternalTableAndColumnName")
        .cloned()
        .unwrap_or_else(|| ClipTable {
            name: "ExternalTableAndColumnName".to_owned(),
            sql: EXTERNAL_NAMES_SQL.to_owned(),
            columns: sql_columns(EXTERNAL_NAMES_SQL),
            rows: Vec::new(),
        });
    let mut needed = vec![("Offscreen", "BlockData")];
    if !vectors.rows.is_empty() {
        needed.push(("VectorObjectList", "VectorData"));
    }
    for (table, name) in needed {
        let named = names_table.rows.iter().any(|(_, values)| {
            cell(&names_table, values, "TableName").and_then(Value::text) == Some(table)
                && cell(&names_table, values, "ColumnName").and_then(Value::text) == Some(name)
        });
        if !named {
            append_row(
                &mut names_table,
                &[
                    ("TableName", Value::Text(table.to_owned())),
                    ("ColumnName", Value::Text(name.to_owned())),
                ],
            );
        }
    }
    tables.push(kept_table(&names_table));
    let mut sue_project = Out::new(
        doc,
        "SueProject",
        SUE_PROJECT_SQL.to_owned(),
        "Version INTEGER, Data BLOB",
    );
    if let Some(sue) = &doc.sue {
        sue_project.rows.push(Row {
            typed: vec![("Data", Value::Blob(sue.clone()))],
            kept: doc.foreign.sue_columns.clone(),
            made: vec![("Version", int(1))],
        });
    }
    push_kept(doc, "SueProject", &mut sue_project);
    if !sue_project.rows.is_empty() {
        tables.push(sue_project.finish()?);
    }
    let mut sue_layer = Out::new(
        doc,
        "SueLayer",
        SUE_LAYER_SQL.to_owned(),
        "LayerId INTEGER, Draft INTEGER, Reference INTEGER",
    );
    for (id, draft, reference) in marks {
        sue_layer.rows.push(Row {
            typed: vec![
                ("LayerId", int(id)),
                ("Draft", int(i64::from(draft))),
                ("Reference", int(i64::from(reference))),
            ],
            ..Row::default()
        });
    }
    push_kept(doc, "SueLayer", &mut sue_layer);
    if !sue_layer.rows.is_empty() {
        tables.push(sue_layer.finish()?);
    }
    let mut layer_parts_out = Out::new(
        doc,
        "SueLayerPart",
        SUE_LAYER_PART_SQL.to_owned(),
        SUE_LAYER_PART_COLUMNS,
    );
    for (id, kind, data) in layer_part_rows {
        layer_parts_out.rows.push(part_row(Some(id), kind, data));
    }
    push_kept(doc, "SueLayerPart", &mut layer_parts_out);
    if !layer_parts_out.rows.is_empty() {
        tables.push(layer_parts_out.finish()?);
    }
    let mut document_parts_out = Out::new(
        doc,
        "SueDocumentPart",
        SUE_DOCUMENT_PART_SQL.to_owned(),
        SUE_DOCUMENT_PART_COLUMNS,
    );
    for (kind, data) in document_parts(doc) {
        document_parts_out.rows.push(part_row(None, kind, data));
    }
    push_kept(doc, "SueDocumentPart", &mut document_parts_out);
    if !document_parts_out.rows.is_empty() {
        tables.push(document_parts_out.finish()?);
    }
    for table in &doc.foreign.tables {
        let skeleton = [
            "Project",
            "CanvasItemBank",
            "AnimationCutBank",
            "LayerCompManager",
            "LayerThumbnail",
            "ExternalTableAndColumnName",
        ];
        if skeleton.contains(&table.name.as_str()) {
            continue;
        }
        match changed.iter().position(|made| made.name == table.name) {
            Some(at) => tables.push(kept_table(&changed.remove(at))),
            None => tables.push(kept_table(table)),
        }
    }
    for table in &changed {
        tables.push(kept_table(table));
    }
    raise_max_index(&mut tables);
    let database = sqlite::write(&tables);

    let mut out = Vec::new();
    out.extend_from_slice(b"CSFCHUNK");
    out.extend_from_slice(&0_u64.to_be_bytes());
    out.extend_from_slice(&((24 + doc.foreign.preamble.len()) as u64).to_be_bytes());
    out.extend_from_slice(&doc.foreign.preamble);
    match head {
        Head::Sue(id) => {
            let mut data = Vec::with_capacity(40);
            data.extend_from_slice(&256_u64.to_be_bytes());
            data.extend_from_slice(&(database_at as u64).to_be_bytes());
            data.extend_from_slice(&16_u64.to_be_bytes());
            data.extend_from_slice(&id);
            out.extend_from_slice(&chunk(*b"Head", &data));
        }
        Head::Raw(data) => out.extend_from_slice(&chunk(*b"Head", data)),
    }
    for chunk in &chunks {
        out.extend_from_slice(chunk);
    }
    out.extend_from_slice(&chunk(*b"SQLi", &database));
    out.extend_from_slice(&chunk(*b"Foot", &doc.foreign.foot));
    out.extend_from_slice(&doc.foreign.trailing);
    let total = out.len() as u64;
    out[8..16].copy_from_slice(&total.to_be_bytes());
    Ok(out)
}

enum Head<'a> {
    Sue([u8; 16]),
    Raw(&'a [u8]),
}

// ----- From Photoshop records, as Sue Paint saves today ---------------------------

/// A layer, or a folder of them, among Photoshop records.
enum Node<'a> {
    Pixels(&'a PsdLayer),
    Folder(&'a PsdLayer, Vec<Node<'a>>),
}

