//! PARTDOC

use super::*;

impl Out {
    pub(super) fn has(&self, name: &str) -> bool {
        self.columns
            .iter()
            .any(|column| column.eq_ignore_ascii_case(name))
    }

    /// Adds `column` to the shape.
    pub(super) fn add(&mut self, column: &str, definition: &str) -> Result<(), String> {
        let close = self
            .sql
            .rfind(')')
            .ok_or("a table's shape in the document is broken")?;
        self.sql.insert_str(close, &format!(", {definition}"));
        self.columns.push(column.to_owned());
        Ok(())
    }

    /// The table, with the columns its rows need and the shape lacks
    /// added at the end.
    pub(super) fn finish(mut self) -> Result<NewTable, String> {
        let rows = std::mem::take(&mut self.rows);
        for row in &rows {
            for (name, value) in &row.typed {
                let blank = matches!(value, Value::Null | Value::Integer(0))
                    || matches!(value, Value::Text(text) if text.is_empty())
                    || matches!(value, Value::Real(real) if *real == 0.0);
                // Clip Studio's own columns of a kind of layer are
                // written even when they hold 0, as Clip Studio writes them.
                let native = definition(NATIVE_LAYER_COLUMNS, name).is_some();
                if (!blank || native) && !self.has(name) {
                    let definition = definition(self.defaults, name)
                        .or_else(|| definition(NATIVE_LAYER_COLUMNS, name))
                        .map_or_else(|| format!("{name} INTEGER DEFAULT NULL"), str::to_owned);
                    self.add(name, &definition)?;
                }
            }
            for (name, _) in &row.kept {
                if !self.has(name) {
                    self.add(name, &quoted(name))?;
                }
            }
        }
        let key = rowid_column(&self.sql);
        let lookup = |list: &[(&str, Value)], name: &str| {
            list.iter()
                .find(|(column, _)| column.eq_ignore_ascii_case(name))
                .map(|(_, value)| value.clone())
        };
        let rows = rows
            .iter()
            .zip(1_i64..)
            .map(|(row, rowid)| {
                let values = self
                    .columns
                    .iter()
                    .enumerate()
                    .map(|(i, name)| {
                        if Some(i) == key {
                            return Value::Null;
                        }
                        lookup(&row.typed, name)
                            .or_else(|| column(&row.kept, name).cloned())
                            .or_else(|| lookup(&row.made, name))
                            .unwrap_or(Value::Null)
                    })
                    .collect();
                (rowid, values)
            })
            .collect();
        Ok(NewTable {
            name: self.name.to_owned(),
            sql: self.sql,
            rows,
        })
    }

}

/// A table kept whole, its rowid column stored as NULL again.
pub(super) fn kept_table(table: &ClipTable) -> NewTable {
    let key = rowid_column(&table.sql);
    NewTable {
        name: table.name.clone(),
        sql: table.sql.clone(),
        rows: table
            .rows
            .iter()
            .map(|(rowid, values)| {
                let mut values = values.clone();
                if let Some(key) = key
                    && values.get(key) == Some(&Value::Integer(*rowid))
                {
                    values[key] = Value::Null;
                }
                (*rowid, values)
            })
            .collect(),
    }
}

impl Writer<'_> {
    /// `id` when it is set and free in table `table` (0 `Layer`, 1
    /// `Mipmap`, 2 `MipmapInfo`, 3 `Offscreen`), otherwise a fresh one.
    pub(super) fn id(&mut self, table: usize, id: i64) -> i64 {
        if id != 0 && self.used[table].insert(id) {
            return id;
        }
        self.next += 1;
        self.used[table].insert(self.next);
        self.next
    }

    /// The rows of one bitmap of layer `layer`; answers its mipmap id.
    pub(super) fn bitmap(&mut self, layer: i64, bitmap: &ClipBitmap) -> i64 {
        let offscreen = self.id(3, bitmap.ids[2]);
        let level = self.id(2, bitmap.ids[1]);
        let mipmap = self.id(1, bitmap.ids[0]);
        let external = if bitmap.external.is_empty() || self.externals.contains(&bitmap.external) {
            self.ids.external()
        } else {
            bitmap.external.clone()
        };
        self.externals.insert(external.clone());
        if let Some(blocks) = &bitmap.blocks {
            self.exta.push((external.clone(), payload_bytes(blocks)));
        }
        let (canvas, int) = (self.canvas, Value::Integer);
        self.offscreens.rows.push(Row {
            typed: vec![
                ("MainId", int(offscreen)),
                ("LayerId", int(layer)),
                ("Attribute", Value::Blob(attribute_of(bitmap))),
                ("BlockData", Value::Blob(external.into_bytes())),
            ],
            kept: bitmap.rows[2].clone(),
            made: vec![("CanvasId", int(canvas))],
        });
        self.levels.rows.push(Row {
            typed: vec![
                ("MainId", int(level)),
                ("LayerId", int(layer)),
                ("Offscreen", int(offscreen)),
            ],
            kept: bitmap.rows[1].clone(),
            made: vec![
                ("CanvasId", int(canvas)),
                ("ThisScale", Value::Real(100.0)),
                ("NextIndex", int(0)),
            ],
        });
        self.mipmaps.rows.push(Row {
            typed: vec![
                ("MainId", int(mipmap)),
                ("LayerId", int(layer)),
                ("BaseMipmapInfo", int(level)),
            ],
            kept: bitmap.rows[0].clone(),
            made: vec![("CanvasId", int(canvas)), ("MipmapCount", int(1))],
        });
        self.thumbnails.push((
            i64::try_from(self.thumbnails.len()).unwrap_or(0) + 1,
            vec![
                Value::Null,
                int(mipmap),
                int(canvas),
                int(layer),
                int(i64::from(self.doc.width)),
                int(i64::from(self.doc.height)),
                int(offscreen),
                int(0),
                int(-1),
            ],
        ));
        mipmap
    }

    /// Keeps the stroke row `index` for layer `id`. When another layer
    /// already keeps it (a layer duplicated in Sue keeps its original's
    /// columns), this one gets a copy of the row and its strokes, so no
    /// two layers share one row; `out` then points at the copy.
    pub(super) fn keep_stroke(&mut self, index: i64, id: i64, out: &mut NativeRow) {
        if let std::collections::hash_map::Entry::Vacant(slot) = self.vectors.kept.entry(index) {
            slot.insert(id);
            return;
        }
        let Some(payload) = kept_table_named(self.doc, "VectorObjectList")
            .and_then(|table| native::stroke_row(table, index))
            .and_then(|(_, chunk)| kept_chunk(self.doc, &chunk))
        else {
            return;
        };
        let main = self.vectors.next;
        self.vectors.next += 1;
        let external = self.ids.external();
        self.externals.insert(external.clone());
        self.vectors
            .chunks
            .push((external.clone(), payload.to_vec()));
        self.vectors.rows.push((main, id, external));
        out.typed
            .push(("VectorNormalStrokeIndex", Value::Integer(main)));
    }

    /// What `layer` (with row `id`) gets in Clip Studio's own storage:
    /// its fill, gradient, text or vector lines where the survey shows
    /// how, its palette color and its layer color's sub color. A layer
    /// whose kept columns already say the same keeps them as they are.
    #[expect(
        clippy::too_many_lines,
        reason = "one pass from top to bottom; split up, its steps would be read out of order"
    )]
    pub(super) fn native(&mut self, layer: &ClipLayer, id: i64) -> NativeRow {
        let mut out = NativeRow::default();
        let int = Value::Integer;
        let kept_int = |name: &str| column(&layer.columns, name).and_then(Value::int);
        if let Some(color) = layer.palette_color {
            let kept = (kept_int("LayerUsePaletteColor").unwrap_or(0) != 0)
                .then(|| native::color_columns(&layer.columns, PALETTE))
                .flatten();
            if kept != Some(color) {
                out.typed.push(("LayerUsePaletteColor", int(1)));
                for (name, channel) in PALETTE.into_iter().zip(color) {
                    out.typed.push((name, int(native::quad_column(channel))));
                }
            }
        }
        if layer.draw_color.enabled()
            && let Some(sub) = layer.effects.as_ref().and_then(|effects| effects.sub_color)
            && native::color_columns(&layer.columns, SUB_COLOR) != Some(sub)
        {
            for (name, channel) in SUB_COLOR.into_iter().zip(sub) {
                out.typed.push((name, int(native::quad_column(channel))));
            }
        }
        let stroke = kept_int("VectorNormalStrokeIndex").filter(|index| *index != 0);
        let Some(content) = layer
            .content
            .as_ref()
            .filter(|content| native::clip_studio_fit(content).is_some())
        else {
            if let Some(index) = stroke {
                self.keep_stroke(index, id, &mut out);
            }
            return out;
        };
        let dpi = self.doc.dpi;
        let reads = native::as_clip_studio_reads(content, dpi);
        let kept = native::content_of_columns(&layer.columns).or_else(|| {
            stroke
                .and_then(|index| kept_strokes(self.doc, index))
                .map(ClipContent::Vector)
        });
        // A kept stroke row stays unless new strokes take its place.
        let replaced = !(reads.is_some() && kept == reads);
        if let Some(index) = stroke
            && !(replaced && matches!(content, ClipContent::Vector(_)))
        {
            self.keep_stroke(index, id, &mut out);
        }
        if !replaced {
            return out;
        }
        match content {
            ClipContent::Fill(_) | ClipContent::Gradient(_) => {
                let Some(info) = native::gradation_info(content) else {
                    return out;
                };
                out.typed.extend([
                    ("LayerType", int(native::GENERATED)),
                    ("LayerMasking", int(1)),
                    ("GradationFillInfo", Value::Blob(info)),
                    ("DrawToRenderOffscreenType", int(60)),
                    ("DrawToRenderMipmapType", int(32)),
                    ("MoveOffsetAndExpandType", int(30)),
                    ("FixOffsetAndExpandType", int(30)),
                    ("RenderBoundForLayerMoveType", int(30)),
                    ("SetRenderThumbnailInfoType", int(30)),
                    ("DrawRenderThumbnailType", int(30)),
                ]);
                if matches!(content, ClipContent::Gradient(_)) {
                    out.typed.push(("GradationFillColorMixingInfo", int(1)));
                }
                // Clip Studio gives a fill or gradient layer a mask, white
                // and with nothing stored in it.
                if layer.mask.is_none() {
                    out.mask = Some(ClipMask {
                        offset: [-layer.offset[0], -layer.offset[1]],
                        offscreen_offset: [0, 0],
                        bitmap: ClipBitmap::gray(self.doc.width, self.doc.height, &[], true),
                    });
                }
            }
            ClipContent::Text(text) => {
                let blobs = native::text_blobs(text, dpi);
                out.typed.extend([
                    ("LayerType", int(native::DRAWN)),
                    ("DrawToRenderOffscreenType", int(40)),
                    ("DrawToRenderMipmapType", int(40)),
                    ("MoveOffsetAndExpandType", int(50)),
                    ("MaterialContentType", int(110)),
                    ("TextLayerType", int(0)),
                    ("TextLayerString", Value::Blob(blobs.string)),
                    ("TextLayerAttributes", Value::Blob(blobs.attributes)),
                    ("TextLayerAddAttributesV01", Value::Blob(blobs.add)),
                    ("TextLayerAttributesVersion", int(1)),
                    // The layer keeps its own name.
                    ("TextLayerNameAutoChangeEnabled", int(0)),
                ]);
            }
            ClipContent::Vector(vector) => {
                let main = self.vectors.next;
                self.vectors.next += 1;
                let external = self.ids.external();
                self.externals.insert(external.clone());
                self.vectors.chunks.push((
                    external.clone(),
                    native::vector_bytes(vector, self.vectors.brush),
                ));
                self.vectors.rows.push((main, id, external));
                self.vectors.drawn = true;
                out.typed.extend([
                    ("LayerType", int(native::DRAWN)),
                    ("DrawToRenderOffscreenType", int(10)),
                    ("VectorNormalStrokeIndex", int(main)),
                    ("VectorNormalFillIndex", int(0)),
                    ("VectorNormalBalloonIndex", int(0)),
                    ("VectorNormalType", int(0)),
                    ("MixSubColorForEveryPlot", int(1)),
                ]);
            }
            _ => {}
        }
        out
    }

    /// The rows of one layer, given its id and the next one's.
    pub(super) fn layer(&mut self, layer: &ClipLayer, id: i64, next: i64, root: bool) {
        let first = if layer.is_folder() || root {
            self.nodes(&layer.children)
        } else {
            0
        };
        // Clip Studio needs a bitmap on every folder, an empty one at the
        // least: it closes when it opens a file with a folder that has
        // none (seen in Clip Studio Paint 5.0.4 on 2026-11-16).
        let empty = (layer.pixels.is_none() && layer.is_folder())
            .then(|| ClipBitmap::empty(self.doc.width, self.doc.height));
        let render = layer
            .pixels
            .as_ref()
            .or(empty.as_ref())
            .map(|bitmap| self.bitmap(id, bitmap));
        let native = if root || layer.is_folder() {
            NativeRow::default()
        } else {
            self.native(layer, id)
        };
        let mask = layer
            .mask
            .as_ref()
            .or(native.mask.as_ref())
            .map(|mask| (mask, self.bitmap(id, &mask.bitmap)));
        let uuid = if layer.uuid.is_empty() || self.uuids.contains(&layer.uuid) {
            self.ids.uuid()
        } else {
            layer.uuid.clone()
        };
        self.uuids.insert(uuid.clone());
        if layer.draft || layer.reference {
            self.marks.push((id, layer.draft, layer.reference));
        }
        if !root {
            for (kind, data) in layer_parts(layer) {
                self.parts.push((id, kind, data));
            }
        }
        let int = Value::Integer;
        let mut typed = vec![
            ("MainId", int(id)),
            ("LayerName", Value::Text(layer.name.clone())),
            ("LayerType", int(layer.layer_type)),
            ("LayerFolder", int(layer.folder)),
            ("LayerLock", int(layer.lock)),
            ("LayerClip", int(layer.clip)),
            ("LayerOpacity", int(layer.opacity)),
            ("LayerComposite", int(layer.composite)),
            ("LayerVisibility", int(layer.visibility)),
            ("LayerOffsetX", int(layer.offset[0])),
            ("LayerOffsetY", int(layer.offset[1])),
            ("LayerRenderOffscrOffsetX", int(layer.render_offset[0])),
            ("LayerRenderOffscrOffsetY", int(layer.render_offset[1])),
            ("LayerUuid", Value::Text(uuid)),
            ("DrawColorEnable", int(layer.draw_color.enable)),
            ("DrawColorMainRed", int(layer.draw_color.main[0])),
            ("DrawColorMainGreen", int(layer.draw_color.main[1])),
            ("DrawColorMainBlue", int(layer.draw_color.main[2])),
            ("LayerNextIndex", int(next)),
        ];
        if layer.is_folder() || root {
            typed.push(("LayerFirstChildIndex", int(first)));
        }
        if native.mask.is_some() {
            // The mask made for a fill or gradient layer is on.
            for (name, value) in &mut typed {
                if *name == "LayerVisibility" {
                    *value = int(layer.visibility | 2);
                }
            }
        }
        for (name, value) in native.typed {
            match typed.iter_mut().find(|(known, _)| *known == name) {
                Some(slot) => slot.1 = value,
                None => typed.push((name, value)),
            }
        }
        if let Some(render) = render {
            typed.push(("LayerRenderMipmap", int(render)));
        }
        if let Some((mask, mipmap)) = mask {
            typed.extend([
                ("LayerLayerMaskMipmap", int(mipmap)),
                ("LayerMaskOffsetX", int(mask.offset[0])),
                ("LayerMaskOffsetY", int(mask.offset[1])),
                ("LayerMaskOffscrOffsetX", int(mask.offscreen_offset[0])),
                ("LayerMaskOffscrOffsetY", int(mask.offscreen_offset[1])),
            ]);
        }
        let made = vec![
            ("CanvasId", int(self.canvas)),
            ("LayerMasking", int(if root { 32 } else { 0 })),
            ("LayerSelect", int(0)),
            ("LayerUsePaletteColor", int(0)),
            ("LayerNoticeablePaletteColor", int(0)),
            ("LayerPaletteRed", int(0)),
            ("LayerPaletteGreen", int(0)),
            ("LayerPaletteBlue", int(0)),
            ("LayerFirstChildIndex", int(0)),
            ("LayerRenderMipmap", int(0)),
            ("LayerLayerMaskMipmap", int(0)),
            ("LayerMaskOffsetX", int(0)),
            ("LayerMaskOffsetY", int(0)),
            ("LayerMaskOffscrOffsetX", int(0)),
            ("LayerMaskOffscrOffsetY", int(0)),
            ("LayerRenderThumbnail", int(render.unwrap_or(0))),
            (
                "LayerLayerMaskThumbnail",
                int(mask.map_or(0, |(_, mipmap)| mipmap)),
            ),
        ];
        if !root && layer.folder == 0 {
            self.top = id;
        }
        self.layers.rows.push(Row {
            typed,
            kept: layer.columns.clone(),
            made,
        });
    }

    /// Writes `layers` (bottom first) as the children of a folder;
    /// answers the first one's id.
    pub(super) fn nodes(&mut self, layers: &[ClipLayer]) -> i64 {
        let ids: Vec<i64> = layers.iter().map(|layer| self.id(0, layer.id)).collect();
        for (i, layer) in layers.iter().enumerate() {
            let next = ids.get(i + 1).copied().unwrap_or(0);
            self.layer(layer, ids[i], next, false);
        }
        ids.first().copied().unwrap_or(0)
    }

}

// ----- Clip Studio's own tables of vector layers ------------------------------------

/// The kept table `name`, when the document has one.
pub(super) fn kept_table_named<'a>(doc: &'a ClipDocument, name: &str) -> Option<&'a ClipTable> {
    doc.foreign.tables.iter().find(|table| table.name == name)
}

/// The value of `name` in a kept row.
pub(super) fn cell<'a>(table: &'a ClipTable, values: &'a [Value], name: &str) -> Option<&'a Value> {
    let at = table.columns.iter().position(|column| column == name)?;
    values.get(at)
}

/// The highest `MainId` of a kept table.
pub(super) fn highest_main(table: &ClipTable) -> i64 {
    table
        .rows
        .iter()
        .filter_map(|(_, values)| cell(table, values, "MainId").and_then(Value::int))
        .max()
        .unwrap_or(0)
}

/// Whether two values say the same: a whole number and a real are the
/// same number either way (SQLite stores a real with no fraction as a
/// whole number, and reads it back as one).
pub(super) fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Integer(_) | Value::Real(_), Value::Integer(_) | Value::Real(_)) => {
            a.real() == b.real()
        }
        _ => a == b,
    }
}

/// The stroke data of a kept chunk, by its id.
pub(super) fn kept_chunk<'a>(doc: &'a ClipDocument, id: &str) -> Option<&'a [u8]> {
    doc.foreign.chunks.iter().find_map(|chunk| {
        let (found, payload) = (super::super::container::Chunk {
            kind: chunk.kind,
            offset: 0,
            data: &chunk.data,
        })
        .external()
        .ok()?;
        (&chunk.kind == b"Exta" && found == id).then_some(payload)
    })
}

/// The strokes the kept `VectorObjectList` row `index` points at.
pub(super) fn kept_strokes(doc: &ClipDocument, index: i64) -> Option<super::super::kinds::ClipVector> {
    let table = kept_table_named(doc, "VectorObjectList")?;
    let (_, id) = native::stroke_row(table, index)?;
    native::vector_of(kept_chunk(doc, &id)?)
}

/// Appends a row of `values` (by column name) to a kept table; a column
/// the table lacks is added to it.
pub(super) fn append_row(table: &mut ClipTable, values: &[(&str, Value)]) {
    for (name, _) in values {
        if !table.columns.iter().any(|column| column == name)
            && let Some(close) = table.sql.rfind(')')
        {
            table.sql.insert_str(close, &format!(", {name}"));
            table.columns.push((*name).to_owned());
            for (_, row) in &mut table.rows {
                row.push(Value::Null);
            }
        }
    }
    let key = rowid_column(&table.sql);
    let rowid = table
        .rows
        .iter()
        .map(|(rowid, _)| *rowid)
        .max()
        .unwrap_or(0)
        + 1;
    let row = table
        .columns
        .iter()
        .enumerate()
        .map(|(i, name)| {
            if Some(i) == key {
                return Value::Integer(rowid);
            }
            values
                .iter()
                .find(|(column, _)| column == name)
                .map_or(Value::Null, |(_, value)| value.clone())
        })
        .collect();
    table.rows.push((rowid, row));
}

/// Sets `name` of the rows of a kept table whose `MainId` is `main`.
pub(super) fn set_cell(table: &mut ClipTable, main: i64, name: &str, value: &Value) {
    let (Some(key), Some(at)) = (
        table.columns.iter().position(|column| column == "MainId"),
        table.columns.iter().position(|column| column == name),
    ) else {
        return;
    };
    for (_, row) in &mut table.rows {
        if row.get(key).and_then(Value::int) == Some(main) {
            row[at] = value.clone();
        }
    }
}

/// The last row of a list linked by `NextIndex` in a kept table, from
/// the row `first`.
pub(super) fn last_of_list(table: &ClipTable, first: i64) -> Option<i64> {
    let mut at = first;
    let mut seen = HashSet::new();
    loop {
        if at == 0 || !seen.insert(at) {
            return None;
        }
        let next = table.rows.iter().find_map(|(_, values)| {
            (cell(table, values, "MainId")?.int()? == at)
                .then(|| cell(table, values, "NextIndex").and_then(Value::int))?
        })?;
        if next == 0 {
            return Some(at);
        }
        at = next;
    }
}

impl Brush {
    pub(super) fn of(doc: &ClipDocument) -> Self {
        let graphs_table = kept_table_named(doc, "BrushEffectorGraphData");
        let pen = native::pen_graphs();
        let found_graphs: Option<Vec<i64>> = graphs_table.and_then(|table| {
            pen.iter()
                .map(|(number, size, points)| {
                    table.rows.iter().find_map(|(_, values)| {
                        let same = cell(table, values, "ControlNumber").and_then(Value::int)
                            == Some(*number)
                            && cell(table, values, "ControlDataSize").and_then(Value::int)
                                == Some(*size)
                            && cell(table, values, "ControlPoints").and_then(Value::bytes)
                                == Some(points.as_slice());
                        if same {
                            cell(table, values, "MainId").and_then(Value::int)
                        } else {
                            None
                        }
                    })
                })
                .collect()
        });
        let (graphs, add_graphs) = match found_graphs.as_deref() {
            Some(&[a, b]) => ([a, b], false),
            _ => {
                let top = graphs_table.map_or(0, highest_main);
                ([top + 1, top + 2], true)
            }
        };
        let styles = kept_table_named(doc, "BrushStyle");
        let template = native::pen_style(graphs.map(|id| u32::try_from(id).unwrap_or(0)));
        let found_style = styles.and_then(|table| {
            table.rows.iter().find_map(|(_, values)| {
                template
                    .iter()
                    .all(|(name, value)| {
                        cell(table, values, name).is_some_and(|kept| same(kept, value))
                    })
                    .then(|| cell(table, values, "MainId").and_then(Value::int))?
            })
        });
        match found_style {
            Some(style) if !add_graphs => Self {
                style,
                graphs,
                add_style: false,
                add_graphs,
            },
            _ => Self {
                style: styles.map_or(0, highest_main) + 1,
                graphs,
                add_style: true,
                add_graphs,
            },
        }
    }

    /// The brush tables with the pen in them; `canvas` is the canvas row's
    /// id. Answers the tables changed or made, and the manager's id.
    pub(super) fn tables(&self, doc: &ClipDocument, canvas: i64) -> (Vec<ClipTable>, i64) {
        let table = |name: &str, sql: &str| {
            kept_table_named(doc, name)
                .cloned()
                .unwrap_or_else(|| ClipTable {
                    name: name.to_owned(),
                    sql: sql.to_owned(),
                    columns: sql_columns(sql),
                    rows: Vec::new(),
                })
        };
        let int = Value::Integer;
        let mut manager = table("BrushStyleManager", native::BRUSH_MANAGER_SQL);
        if manager.rows.is_empty() {
            append_row(
                &mut manager,
                &[
                    ("MainId", int(1)),
                    ("CanvasId", int(canvas)),
                    ("FirstGraphData", int(0)),
                    ("FirstPatternImage", int(0)),
                    ("FirstPattern", int(0)),
                    ("FirstFixedSpray", int(0)),
                    ("FirstBrushStyle", int(0)),
                    ("FirstFillStyle", int(0)),
                ],
            );
        }
        let (_, first_row) = &manager.rows[0];
        let manager_id = cell(&manager, first_row, "MainId")
            .and_then(Value::int)
            .unwrap_or(1);
        let first = |name: &str| {
            cell(&manager, &manager.rows[0].1, name)
                .and_then(Value::int)
                .unwrap_or(0)
        };
        let (first_graph, first_style) = (first("FirstGraphData"), first("FirstBrushStyle"));
        let mut graphs = table("BrushEffectorGraphData", native::BRUSH_GRAPH_SQL);
        if self.add_graphs {
            match last_of_list(&graphs, first_graph) {
                Some(last) => set_cell(&mut graphs, last, "NextIndex", &int(self.graphs[0])),
                None => set_cell(
                    &mut manager,
                    manager_id,
                    "FirstGraphData",
                    &int(self.graphs[0]),
                ),
            }
            for (i, (number, size, points)) in native::pen_graphs().into_iter().enumerate() {
                let next = if i == 0 { self.graphs[1] } else { 0 };
                append_row(
                    &mut graphs,
                    &[
                        ("MainId", int(self.graphs[i])),
                        ("CanvasId", int(canvas)),
                        ("NextIndex", int(next)),
                        ("ControlNumber", int(number)),
                        ("ControlDataSize", int(size)),
                        ("ControlPoints", Value::Blob(points)),
                    ],
                );
            }
        }
        let mut styles = table("BrushStyle", native::BRUSH_STYLE_SQL);
        if self.add_style {
            match last_of_list(&styles, first_style) {
                Some(last) => set_cell(&mut styles, last, "NextIndex", &int(self.style)),
                None => set_cell(
                    &mut manager,
                    manager_id,
                    "FirstBrushStyle",
                    &int(self.style),
                ),
            }
            let mut row = vec![
                ("MainId", int(self.style)),
                ("CanvasId", int(canvas)),
                ("NextIndex", int(0)),
            ];
            row.extend(native::pen_style(
                self.graphs.map(|id| u32::try_from(id).unwrap_or(0)),
            ));
            append_row(&mut styles, &row);
        }
        (vec![manager, graphs, styles], manager_id)
    }

}

/// The highest `MainId` in the document's layers, bitmaps and kept rows
/// of those tables, and the highest layer a kept row of Sue's own layer
/// tables names.
pub(super) fn highest(doc: &ClipDocument) -> i64 {
    fn walk(layer: &ClipLayer, top: &mut i64) {
        *top = (*top).max(layer.id);
        let mask = layer.mask.as_ref().map(|mask| &mask.bitmap);
        for bitmap in [layer.pixels.as_ref(), mask].into_iter().flatten() {
            *top = bitmap.ids.iter().fold(*top, |top, id| top.max(*id));
        }
        for child in &layer.children {
            walk(child, top);
        }
    }
    let mut top = 2;
    walk(&doc.root, &mut top);
    for row in &doc.foreign.rows {
        if ["Layer", "Mipmap", "MipmapInfo", "Offscreen"].contains(&row.table.as_str())
            && let Some(id) = column(&row.columns, "MainId").and_then(Value::int)
        {
            top = top.max(id);
        }
        // A kept row of Sue's own tables names its layer: a new layer
        // must never take that id, or the row would ride on it.
        if ["SueLayer", "SueLayerPart"].contains(&row.table.as_str())
            && let Some(id) = column(&row.columns, "LayerId").and_then(Value::int)
        {
            top = top.max(id);
        }
    }
    top
}

pub(super) fn chunk(kind: [u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(16 + data.len());
    out.extend_from_slice(b"CHNK");
    out.extend_from_slice(&kind);
    out.extend_from_slice(&(data.len() as u64).to_be_bytes());
    out.extend_from_slice(data);
    out
}

/// In a kept `ElemScheme` (the table Clip Studio counts the ids it gave
/// out in), raises each table's `MaxIndex` to the highest `MainId` the
/// file now holds, so Clip Studio never gives out an id Sue used.
pub(super) fn raise_max_index(tables: &mut [NewTable]) {
    let mut highest: HashMap<String, i64> = HashMap::new();
    for table in tables.iter() {
        let columns = sql_columns(&table.sql);
        if let Some(at) = columns.iter().position(|column| column == "MainId") {
            let top = table
                .rows
                .iter()
                .filter_map(|(_, values)| values.get(at).and_then(Value::int))
                .max();
            if let Some(top) = top {
                highest.insert(table.name.clone(), top);
            }
        }
    }
    let Some(scheme) = tables.iter_mut().find(|table| table.name == "ElemScheme") else {
        return;
    };
    let columns = sql_columns(&scheme.sql);
    let (Some(name_at), Some(max_at)) = (
        columns.iter().position(|column| column == "TableName"),
        columns.iter().position(|column| column == "MaxIndex"),
    ) else {
        return;
    };
    for (_, values) in &mut scheme.rows {
        let Some(name) = values.get(name_at).and_then(Value::text) else {
            continue;
        };
        if let Some(top) = highest.get(name)
            && values.get(max_at).and_then(Value::int).unwrap_or(0) < *top
        {
            values[max_at] = Value::Integer(*top);
        }
    }
}

/// A row of one of Sue's part tables.
pub(super) fn part_row(layer: Option<i64>, kind: &str, data: Vec<u8>) -> Row {
    let mut typed = Vec::with_capacity(4);
    if let Some(id) = layer {
        typed.push(("LayerId", Value::Integer(id)));
    }
    typed.extend([
        ("Kind", Value::Text(kind.to_owned())),
        ("Version", Value::Integer(VERSION)),
        ("Data", Value::Blob(data)),
    ]);
    Row {
        typed,
        ..Row::default()
    }
}

pub(super) fn push_kept(doc: &ClipDocument, table: &str, out: &mut Out) {
    for row in doc.foreign.rows.iter().filter(|row| row.table == table) {
        out.rows.push(Row {
            kept: row.columns.clone(),
            ..Row::default()
        });
    }
}
