    use super::*;
    use crate::clip::model::{ClipAttribute, ClipHead, ClipPixels, PAPER};
    use crate::clip::{decode_clip, read, write};

    /// Every bitmap of a layer tree with its layer's name, in writing
    /// order.
    fn bitmaps(doc: &ClipDocument) -> Vec<(String, &ClipBitmap)> {
        let mut out = Vec::new();
        for layer in doc.all_layers().into_iter().chain([&doc.root]) {
            if let Some(bitmap) = &layer.pixels {
                out.push((layer.name.clone(), bitmap));
            }
            if let Some(mask) = &layer.mask {
                out.push((format!("{} mask", layer.name), &mask.bitmap));
            }
        }
        out
    }

    /// Whether every column of `want` is in `got` with its value: the
    /// writer adds the columns it fills in itself.
    fn holds(got: &Columns, want: &Columns) -> bool {
        want.iter()
            .all(|(name, value)| crate::clip::column(got, name) == Some(value))
    }

    fn decoded(bitmap: &ClipBitmap) -> ClipPixels {
        bitmap.decode().unwrap()
    }

    #[test]
    fn writing_what_was_read_gives_the_same_bytes() {
        for (name, doc) in documents() {
            let first = write(&doc).unwrap();
            let read_back = read(&first).unwrap_or_else(|error| panic!("{name}: {error}"));
            let second = write(&read_back).unwrap();
            assert!(first == second, "{name}: the second write differs");
            assert_eq!(read(&second).unwrap(), read_back, "{name}");
        }
    }

    #[test]
    fn the_raster_subset_comes_back_as_it_was_built() {
        for (name, doc) in documents() {
            let back = read(&write(&doc).unwrap()).unwrap();
            let doc = as_clip_studio_stores(&doc);
            assert_eq!(
                (back.width, back.height, back.dpi, &back.sue),
                (doc.width, doc.height, doc.dpi, &doc.sue),
                "{name}"
            );
            let (built, read_layers) = (doc.all_layers(), back.all_layers());
            assert_eq!(built.len(), read_layers.len(), "{name}");
            for (want, got) in built.iter().zip(&read_layers) {
                let what = format!("{name}, layer {}", want.name);
                assert_eq!(
                    (
                        &got.name,
                        got.layer_type,
                        got.folder,
                        got.lock,
                        got.clip,
                        got.opacity,
                        got.composite,
                        got.visibility
                    ),
                    (
                        &want.name,
                        want.layer_type,
                        want.folder,
                        want.lock,
                        want.clip,
                        want.opacity,
                        want.composite,
                        want.visibility
                    ),
                    "{what}"
                );
                assert_eq!(
                    (got.offset, got.render_offset, got.draw_color),
                    (want.offset, want.render_offset, want.draw_color),
                    "{what}"
                );
                assert_eq!(
                    (got.draft, got.reference),
                    (want.draft, want.reference),
                    "{what}"
                );
                assert_eq!(got.children.len(), want.children.len(), "{what}");
                assert!(holds(&got.columns, &want.columns), "{what}");
                assert_eq!(got.mask.is_some(), want.mask.is_some(), "{what}");
                if let (Some(a), Some(b)) = (&got.mask, &want.mask) {
                    assert_eq!(
                        (a.offset, a.offscreen_offset),
                        (b.offset, b.offscreen_offset),
                        "{what}"
                    );
                }
                assert!(!got.uuid.is_empty() && got.id != 0, "{what}");
            }
            let (built, read_bitmaps) = (bitmaps(&doc), bitmaps(&back));
            assert_eq!(built.len(), read_bitmaps.len(), "{name}");
            for ((layer, want), (_, got)) in built.iter().zip(&read_bitmaps) {
                assert_eq!(got.attribute, want.attribute, "{name}, {layer}");
                assert_eq!(got.blocks, want.blocks, "{name}, {layer}");
                for (got, want) in got.rows.iter().zip(&want.rows) {
                    assert!(holds(got, want), "{name}, {layer}");
                }
                assert_eq!(decoded(got), decoded(want), "{name}, {layer}");
            }
            assert!(holds(&back.canvas_columns, &doc.canvas_columns), "{name}");
        }
    }

    #[test]
    fn layers_keep_what_photoshop_records_lose() {
        let doc = raster_subset(64, 48, 9);
        let back = read(&write(&doc).unwrap()).unwrap();
        let find = |name: &str| {
            back.all_layers()
                .into_iter()
                .find(|layer| layer.name == name)
                .unwrap()
                .clone()
        };
        // Paper is paper, in its color.
        let paper = find("Paper");
        assert!(paper.is_paper() && paper.layer_type == PAPER);
        assert_eq!(paper.draw_color.color(), [250, 240, 200]);
        // A gray layer is read as color: its gray spread to red, green
        // and blue, its own alpha kept.
        let gray = find("Gray");
        assert!(gray.pixels.as_ref().unwrap().is_gray());
        let pixels = gray.pixels.as_ref().unwrap().decode().unwrap();
        assert_eq!((pixels.channels, pixels.width, pixels.height), (4, 32, 24));
        let (values, alphas) = (ramp(32, 24, 9), ramp(32, 24, 9 ^ 3));
        for ((pixel, value), alpha) in pixels.data.chunks(4).zip(values).zip(alphas) {
            let want = if alpha == 0 {
                [0; 4]
            } else {
                [value, value, value, alpha]
            };
            assert_eq!(pixel, want);
        }
        // Masks are masks, on or off, where they were.
        let masked = find("Masked");
        assert!(masked.mask_enabled());
        assert_eq!(masked.mask_at(), Some([64 / 4 + 1, 48 / 5 + 2]));
        let mask = masked.mask.as_ref().unwrap();
        assert!(mask.bitmap.white());
        assert_eq!(mask.bitmap.decode().unwrap().data, ramp(23, 17, 9 ^ 1));
        let off = find("Mask off");
        assert!(!off.mask_enabled() && off.visible());
        assert_eq!(off.mask_at(), Some([2 - 3, 3 + 4]));
        assert!(off.draft && off.reference);
        // Pixels off the canvas are all there.
        let wide = find("Off canvas");
        assert_eq!(wide.pixels_at(), [-17, -17]);
        let pixels = wide.pixels.as_ref().unwrap().decode().unwrap();
        assert_eq!((pixels.width, pixels.height), (104, 78));
        let noise = noise(104, 78, 9);
        for (want, got) in noise.chunks(4).zip(pixels.data.chunks(4)) {
            assert_eq!(got, if want[3] == 0 { &[0; 4][..] } else { want });
        }
        assert_eq!((wide.opacity_u8(), wide.blend()), (200, *b"mul "));
        // Folders keep their blend, clipping, opacity and closed state.
        let folders: Vec<ClipLayer> = (0..5).map(|d| find(&format!("Depth {d}"))).collect();
        assert_eq!(folders[2].blend(), *b"mul ");
        assert_eq!(folders[0].blend(), *b"pass");
        assert!(folders[3].clipped() && !folders[2].clipped());
        assert!(folders[0].is_open() && !folders[1].is_open());
        assert_eq!(folders[4].opacity, 132);
        assert!(folders[1].draft);
        assert!(!find("Clipped").visible() && find("Clipped").clipped());
        // Glow Dodge and Add Glow keep their own numbers.
        assert_eq!(find("Blend 10").composite, 10);
        assert_eq!(find("Blend 12").composite, 12);
        assert_eq!(find("Blend 36").composite, 36);
        // Lock bits as they were.
        assert_eq!(
            (find("Masked").lock, folders[3].lock, paper.lock),
            (3, 3, 1)
        );
    }

    #[test]
    fn every_file_gets_ids_of_its_own() {
        let a = read(&write(&raster_subset(64, 48, 1)).unwrap()).unwrap();
        let b = read(&write(&raster_subset(64, 48, 2)).unwrap()).unwrap();
        let ids = |doc: &ClipDocument| -> Vec<String> {
            let mut ids: Vec<String> = doc
                .all_layers()
                .iter()
                .map(|layer| layer.uuid.clone())
                .collect();
            ids.extend(
                bitmaps(doc)
                    .iter()
                    .map(|(_, bitmap)| bitmap.external.clone()),
            );
            ids
        };
        let (ids_a, ids_b) = (ids(&a), ids(&b));
        let unique: std::collections::HashSet<&String> = ids_a.iter().collect();
        assert_eq!(unique.len(), ids_a.len(), "ids repeat inside one file");
        assert!(
            ids_a.iter().all(|id| !ids_b.contains(id)),
            "two pictures share ids"
        );
        let (ClipHead::Sue { id: head_a }, ClipHead::Sue { id: head_b }) = (&a.head, &b.head)
        else {
            panic!("the head is laid out as Auro Artistic Studio writes it");
        };
        assert_ne!(head_a, head_b);
        assert_ne!(*head_a, [0; 16]);
        // The same document written twice is the same file.
        assert_eq!(
            write(&raster_subset(64, 48, 1)).unwrap(),
            write(&raster_subset(64, 48, 1)).unwrap()
        );
        // Ids set twice by hand are made unique when written.
        let mut doc = raster_subset(20, 20, 4);
        let uuid = "0011223344-5566-7788-99aa-bbccddeeff".to_owned();
        doc.root.children[1].uuid.clone_from(&uuid);
        doc.root.children[2].uuid.clone_from(&uuid);
        doc.root.children[1].id = 77;
        doc.root.children[2].id = 77;
        let back = read(&write(&doc).unwrap()).unwrap();
        assert_eq!(back.root.children[1].uuid, uuid);
        assert_ne!(back.root.children[2].uuid, uuid);
        assert_eq!(back.root.children[1].id, 77);
        assert_ne!(back.root.children[2].id, 77);
    }

    #[test]
    fn foreign_tables_columns_rows_and_chunks_come_back_unchanged() {
        for seed in [11, 12, 13, 14] {
            let mut doc = raster_subset(40, 30, seed);
            add_foreign(&mut doc, seed);
            let back = read(&write(&doc).unwrap()).unwrap();
            // The tables Sue writes and does not read come back too.
            let kept: Vec<&ClipTable> = back
                .foreign
                .tables
                .iter()
                .filter(|table| !table.name.starts_with("Zz"))
                .collect();
            assert_eq!(kept.len(), 6, "seed {seed}");
            let foreign: Vec<&ClipTable> = back
                .foreign
                .tables
                .iter()
                .filter(|table| table.name.starts_with("Zz"))
                .collect();
            assert_eq!(
                foreign,
                doc.foreign.tables.iter().collect::<Vec<_>>(),
                "seed {seed}"
            );
            assert_eq!(back.foreign.chunks, doc.foreign.chunks, "seed {seed}");
            assert_eq!(back.foreign.rows, doc.foreign.rows, "seed {seed}");
            // The other chunks' rows read back with that column empty.
            for (id, columns) in &doc.foreign.external {
                let got = back.foreign.external.iter().find(|(known, _)| known == id);
                assert_eq!(
                    got.map(|(_, columns)| columns),
                    Some(columns),
                    "seed {seed}"
                );
            }
            assert_eq!(
                (
                    &back.foreign.preamble,
                    &back.foreign.foot,
                    &back.foreign.trailing
                ),
                (
                    &doc.foreign.preamble,
                    &doc.foreign.foot,
                    &doc.foreign.trailing
                ),
                "seed {seed}"
            );
            // Shapes come back with what they declared first, in order;
            // the writer adds what the model needs after (the paper's
            // color columns here).
            for shape in &doc.foreign.shapes {
                let got = back.foreign.shape(&shape.table).unwrap();
                let open = &shape.sql[..shape.sql.len() - 1];
                assert!(got.sql.starts_with(open), "seed {seed}: {}", got.sql);
                assert!(got.columns.starts_with(&shape.columns), "seed {seed}");
            }
            // The canvas column no shape declared was added to the shape.
            let canvas = back.foreign.shape("Canvas").unwrap();
            assert_eq!(canvas.columns.last(), Some(&doc.canvas_columns[0].0));
            assert!(holds(&back.canvas_columns, &doc.canvas_columns));
            for (want, got) in doc.all_layers().iter().zip(back.all_layers()) {
                assert!(holds(&got.columns, &want.columns), "seed {seed}");
                if let (Some(a), Some(b)) = (&want.pixels, &got.pixels) {
                    assert!(holds(&b.rows[2], &a.rows[2]), "seed {seed}");
                }
            }
        }
    }

    #[test]
    fn a_clip_from_0_0_75_reads_and_writes_without_loss() {
        let golden = include_bytes!("../../tests/golden/picture.clip");
        let doc = read(golden).unwrap();
        assert!(doc.sue.is_some());
        let again = write(&doc).unwrap();
        assert_eq!(read(&again).unwrap(), doc);
        assert_eq!(write(&read(&again).unwrap()).unwrap(), again);
        assert_eq!(decode_clip(&again).unwrap(), decode_clip(golden).unwrap());
        // Nothing was unknown in a file Sue wrote.
        assert!(doc.foreign.rows.is_empty() && doc.foreign.chunks.is_empty());
        assert!(doc.foreign.external.is_empty());
        let kept: Vec<&str> = doc.foreign.tables.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(
            kept,
            [
                "Project",
                "CanvasItemBank",
                "AnimationCutBank",
                "LayerCompManager",
                "LayerThumbnail",
                "ExternalTableAndColumnName"
            ]
        );
    }

    /// Reads `bytes`, and when that answers a document, writes it and
    /// decodes every bitmap of small size: none of it may panic.
    fn survives(bytes: &[u8]) {
        if let Ok(doc) = read(bytes) {
            let _ = write(&doc);
            for (_, bitmap) in bitmaps(&doc) {
                let small = bitmap
                    .size()
                    .is_some_and(|[w, h]| u64::from(w) * u64::from(h) <= 1 << 20);
                if small {
                    let _ = bitmap.decode();
                }
            }
            let _ = decode_clip(bytes);
        }
    }

    #[test]
    fn cut_or_flipped_files_never_panic() {
        let mut doc = raster_subset(40, 30, 5);
        add_foreign(&mut doc, 5);
        let bytes = write(&doc).unwrap();
        let layout = crate::clip::layout(&bytes).unwrap();
        for chunk in &layout.chunks {
            for cut in [
                chunk.offset,
                chunk.offset + 8,
                chunk.offset + 16,
                chunk.offset + 17,
            ] {
                survives(&bytes[..cut.min(bytes.len())]);
            }
        }
        for cut in (0..bytes.len()).step_by(211) {
            survives(&bytes[..cut]);
        }
        let mut random = Seeded::new(0x5eed);
        for _ in 0..600 {
            let mut flipped = bytes.clone();
            for _ in 0..1 + random.below(3) {
                let at = random.below(flipped.len());
                flipped[at] ^= 1 << random.below(8);
            }
            survives(&flipped);
        }
        // A broken attribute stays, and says why it cannot be decoded.
        let mut odd = raster_subset(8, 8, 1);
        if let Some(bitmap) = &mut odd.root.children[1].pixels {
            bitmap.attribute = ClipAttribute::Raw(b"no parts".to_vec());
        }
        let back = read(&write(&odd).unwrap()).unwrap();
        let bitmap = back.root.children[1].pixels.as_ref().unwrap();
        assert_eq!(bitmap.attribute, ClipAttribute::Raw(b"no parts".to_vec()));
        assert!(bitmap.decode().is_err());
    }

    #[test]
    fn a_sue_layer_table_with_more_columns_reads_and_writes_again() {
        // A newer Sue may give its own layer table a column: the marks
        // still read, the rows that use the column come back as they
        // were, and the file can be written again.
        let mut doc = raster_subset(20, 20, 6);
        doc.foreign.shapes.push(ClipShape {
            table: "SueLayer".to_owned(),
            sql: "CREATE TABLE SueLayer(LayerId INTEGER, Draft INTEGER, Reference INTEGER, \
                  ZzLater TEXT)"
                .to_owned(),
            columns: ["LayerId", "Draft", "Reference", "ZzLater"]
                .map(str::to_owned)
                .to_vec(),
        });
        let later: Columns = vec![
            ("LayerId".to_owned(), Value::Integer(4)),
            ("Draft".to_owned(), Value::Integer(1)),
            ("Reference".to_owned(), Value::Integer(0)),
            ("ZzLater".to_owned(), Value::Text("newer".to_owned())),
        ];
        doc.foreign.rows.push(ClipRow {
            table: "SueLayer".to_owned(),
            columns: later.clone(),
        });
        let first = write(&doc).unwrap();
        let back = read(&first).unwrap();
        let marked: Vec<(&str, bool, bool)> = back
            .all_layers()
            .into_iter()
            .filter(|layer| layer.draft || layer.reference)
            .map(|layer| (layer.name.as_str(), layer.draft, layer.reference))
            .collect();
        let want: Vec<(&str, bool, bool)> = doc
            .all_layers()
            .into_iter()
            .filter(|layer| layer.draft || layer.reference)
            .map(|layer| (layer.name.as_str(), layer.draft, layer.reference))
            .collect();
        assert_eq!(marked, want);
        assert_eq!(back.foreign.rows.len(), 1);
        assert!(holds(&back.foreign.rows[0].columns, &later));
        assert_eq!(write(&back).unwrap(), first);
    }

    #[test]
    fn a_bitmap_chunk_whose_length_does_not_match_keeps_its_pixels() {
        let doc = raster_subset(40, 30, 7);
        let mut bytes = write(&doc).unwrap();
        let want = decode_clip(&bytes).unwrap();
        let layout = crate::clip::layout(&bytes).unwrap();
        let exta: Vec<usize> = layout
            .chunks
            .iter()
            .filter(|chunk| &chunk.kind == b"Exta")
            .map(|chunk| chunk.offset)
            .collect();
        assert!(!exta.is_empty());
        for offset in exta {
            // The payload's length sits after the 16 bytes of the chunk's
            // mark, the id's length and the id.
            let id_len = u64::from_be_bytes(bytes[offset + 16..offset + 24].try_into().unwrap());
            let at = offset + 24 + usize::try_from(id_len).unwrap();
            let len = u64::from_be_bytes(bytes[at..at + 8].try_into().unwrap());
            bytes[at..at + 8].copy_from_slice(&(len - 1).to_be_bytes());
        }
        assert_eq!(decode_clip(&bytes).unwrap(), want);
    }

    #[test]
    fn documents_that_cannot_be_written_say_why() {
        assert!(write(&ClipDocument::new(0, 5, 72.0)).is_err());
        assert!(write(&ClipDocument::new(300_001, 5, 72.0)).is_err());
        let mut clash = ClipDocument::new(5, 5, 72.0);
        clash.foreign.tables.push(ClipTable {
            name: "Layer".to_owned(),
            sql: "CREATE TABLE Layer(a)".to_owned(),
            columns: vec!["a".to_owned()],
            rows: Vec::new(),
        });
        assert!(write(&clash).is_err());
        let mut lost = ClipDocument::new(5, 5, 72.0);
        lost.foreign.rows.push(ClipRow {
            table: "Project".to_owned(),
            columns: Vec::new(),
        });
        assert!(write(&lost).is_err());
    }

    /// The typed parts of every layer, by path.
    #[expect(
        clippy::type_complexity,
        reason = "the tuple is what one test compares of two documents, layer by layer; it is named nowhere else"
    )]
    fn typed(
        doc: &ClipDocument,
    ) -> Vec<(
        super::super::kinds::ClipLayerPath,
        String,
        Option<ClipContent>,
        Option<ClipEffects>,
        Option<[u8; 3]>,
        Vec<ClipRuler>,
        Option<ClipPicture>,
    )> {
        doc.paths()
            .into_iter()
            .map(|(path, layer)| {
                (
                    path,
                    layer.name.clone(),
                    layer.content.clone(),
                    layer.effects.clone(),
                    layer.palette_color,
                    layer.rulers.clone(),
                    layer.thumbnail.clone(),
                )
            })
            .collect()
    }

    #[test]
    fn every_kind_comes_back_typed() {
        for (name, doc) in documents() {
            let bytes = write(&doc).unwrap();
            let back = read(&bytes).unwrap();
            assert_eq!(typed(&back), typed(&doc), "{name}");
            assert_eq!(back.comps, doc.comps, "{name}");
            assert_eq!(back.timeline, doc.timeline, "{name}");
            assert_eq!(back.preview, doc.preview, "{name}");
            assert!(
                !back
                    .foreign
                    .rows
                    .iter()
                    .any(|row| row.table.starts_with("SueLayerPart")
                        || row.table.starts_with("SueDocumentPart")),
                "{name}: every part was taken"
            );
        }
        // Every kind is there, and Clip Studio still sees each layer's
        // pixels where it was told they are.
        let doc = every_kind(90, 70, 4);
        let kinds: std::collections::BTreeSet<&str> = doc
            .all_layers()
            .iter()
            .filter_map(|layer| layer.content.as_ref().map(ClipContent::kind))
            .collect();
        assert_eq!(kinds.len(), super::super::parts::CONTENT_KINDS.len());
        let back = read(&write(&doc).unwrap()).unwrap();
        let doc = as_clip_studio_stores(&doc);
        for (want, got) in doc.all_layers().iter().zip(back.all_layers()) {
            assert_eq!(
                want.pixels.as_ref().map(decoded),
                got.pixels.as_ref().map(decoded),
                "{}",
                want.name
            );
            assert_eq!((want.layer_type, want.folder), (got.layer_type, got.folder));
        }
        // A frame, an animation folder and the camera are folders.
        for name in ["Frame 1", "Animation 1", "Camera 1"] {
            let layer = back.layers().iter().find(|l| l.name == name).unwrap();
            assert!(layer.is_folder(), "{name}");
        }
        assert_eq!(
            back.layer_at(&doc.comps[1].states[0].layer).unwrap().name,
            "Text"
        );
    }

    /// A row of a part table with `columns`.
    fn part(table: &str, columns: Vec<(&str, Value)>) -> ClipRow {
        ClipRow {
            table: table.to_owned(),
            columns: columns
                .into_iter()
                .map(|(name, value)| (name.to_owned(), value))
                .collect(),
        }
    }

    #[test]
    fn parts_a_newer_sue_wrote_or_that_are_broken_are_kept_as_they_were() {
        let doc = every_kind(30, 20, 1);
        let bytes = write(&doc).unwrap();
        let mut read_doc = read(&bytes).unwrap();
        let id = read_doc.layers()[0].id;
        let fill = super::super::parts::encode_content(&ClipContent::Fill(ClipFill {
            color: [1, 2, 3, 4],
        }));
        let int = Value::Integer;
        let kept = vec![
            // A kind from the future.
            part(
                "SueLayerPart",
                vec![
                    ("LayerId", int(id)),
                    ("Kind", Value::Text("zz-hologram".to_owned())),
                    ("Version", int(1)),
                    ("Data", Value::Blob(vec![9, 9])),
                ],
            ),
            // A known kind in a newer version.
            part(
                "SueLayerPart",
                vec![
                    ("LayerId", int(id)),
                    ("Kind", Value::Text("fill".to_owned())),
                    ("Version", int(2)),
                    ("Data", Value::Blob(fill.clone())),
                ],
            ),
            // A second content for a layer that has one.
            part(
                "SueLayerPart",
                vec![
                    ("LayerId", int(id)),
                    ("Kind", Value::Text("fill".to_owned())),
                    ("Version", int(1)),
                    ("Data", Value::Blob(fill)),
                ],
            ),
            // Broken bytes.
            part(
                "SueLayerPart",
                vec![
                    ("LayerId", int(id)),
                    ("Kind", Value::Text("text".to_owned())),
                    ("Version", int(1)),
                    ("Data", Value::Blob(vec![200, 1, 2])),
                ],
            ),
            // A layer no one has.
            part(
                "SueLayerPart",
                vec![
                    ("LayerId", int(999_999)),
                    ("Kind", Value::Text("palette-color".to_owned())),
                    ("Version", int(1)),
                    ("Data", Value::Blob(vec![1, 2, 3])),
                ],
            ),
            part(
                "SueDocumentPart",
                vec![
                    ("Kind", Value::Text("zz-storyboard".to_owned())),
                    ("Version", int(1)),
                    ("Data", Value::Blob(b"panels".to_vec())),
                ],
            ),
            // A second timeline.
            part(
                "SueDocumentPart",
                vec![
                    ("Kind", Value::Text("timeline".to_owned())),
                    ("Version", int(1)),
                    (
                        "Data",
                        Value::Blob(super::super::parts::encode_timeline(
                            doc.timeline.as_ref().unwrap(),
                        )),
                    ),
                ],
            ),
        ];
        read_doc.foreign.rows.extend(kept.iter().cloned());
        let first = write(&read_doc).unwrap();
        let again = read(&first).unwrap();
        assert_eq!(typed(&again), typed(&doc));
        assert_eq!(again.timeline, doc.timeline);
        for row in &kept {
            assert!(
                again
                    .foreign
                    .rows
                    .iter()
                    .any(|got| got.table == row.table && holds(&got.columns, &row.columns)),
                "{row:?} is kept"
            );
        }
        assert_eq!(write(&again).unwrap(), first);
    }

    #[test]
    fn a_kept_part_never_lands_on_a_layer_made_after_its_own_went() {
        let doc = every_kind(30, 20, 2);
        let mut edited = read(&write(&doc).unwrap()).unwrap();
        // The top layer is deleted and new ones are made in its place.
        let gone_layer = edited.root.children.pop().unwrap();
        for index in 0..4 {
            let pixels = ClipBitmap::color(2, 2, &[9; 16]);
            edited
                .root
                .children
                .push(ClipLayer::raster(&format!("New {index}"), 0, 0, pixels));
        }
        // The id the first new layer gets when nothing else names it.
        let plain = read(&write(&edited).unwrap()).unwrap();
        let gone = plain
            .layers()
            .iter()
            .find(|l| l.name == "New 0")
            .unwrap()
            .id;
        assert_ne!(gone, gone_layer.id);
        // A part of a kind from the future that rode on a deleted layer
        // with that id is kept: no new layer may take its id.
        edited.foreign.rows.push(part(
            "SueLayerPart",
            vec![
                ("LayerId", Value::Integer(gone)),
                ("Kind", Value::Text("zz-hologram".to_owned())),
                ("Version", Value::Integer(1)),
                ("Data", Value::Blob(vec![7])),
            ],
        ));
        let back = read(&write(&edited).unwrap()).unwrap();
        assert!(
            back.foreign
                .rows
                .iter()
                .any(|row| row.table == "SueLayerPart"
                    && crate::clip::column(&row.columns, "LayerId") == Some(&Value::Integer(gone))),
            "the part is kept"
        );
        assert!(
            back.all_layers().iter().all(|layer| layer.id != gone),
            "no new layer takes the id the kept part names"
        );
    }

    #[test]
    fn cut_or_flipped_parts_never_panic() {
        use super::super::parts as p;
        let doc = every_kind(20, 10, 3);
        let mut encoded: Vec<(String, Vec<u8>)> = Vec::new();
        for layer in doc.all_layers() {
            if let Some(content) = &layer.content {
                encoded.push((content.kind().to_owned(), p::encode_content(content)));
            }
            if let Some(effects) = &layer.effects {
                encoded.push(("effects".to_owned(), p::encode_effects(effects)));
            }
            if !layer.rulers.is_empty() {
                encoded.push(("rulers".to_owned(), p::encode_rulers(&layer.rulers)));
            }
            if let Some(picture) = &layer.thumbnail {
                encoded.push(("thumbnail".to_owned(), p::encode_picture(picture)));
            }
        }
        encoded.push(("comps".to_owned(), p::encode_comps(&doc.comps)));
        encoded.push((
            "timeline".to_owned(),
            p::encode_timeline(doc.timeline.as_ref().unwrap()),
        ));
        let decode = |kind: &str, bytes: &[u8]| -> bool {
            match kind {
                "effects" => p::decode_effects(bytes).is_ok(),
                "rulers" => p::decode_rulers(bytes).is_ok(),
                "thumbnail" => p::decode_picture(bytes).is_ok(),
                "comps" => p::decode_comps(bytes).is_ok(),
                "timeline" => p::decode_timeline(bytes).is_ok(),
                kind => p::decode_content(kind, bytes).is_ok(),
            }
        };
        let mut random = Seeded::new(77);
        for (kind, bytes) in &encoded {
            assert!(decode(kind, bytes), "{kind} decodes whole");
            for cut in 0..bytes.len() {
                // A part cut short never decodes as if it were whole,
                // except where the cut drops only an empty tail.
                let _ = decode(kind, &bytes[..cut]);
            }
            let mut longer = bytes.clone();
            longer.push(0);
            assert!(!decode(kind, &longer), "{kind} with a byte too many");
            for _ in 0..200 {
                let mut flipped = bytes.clone();
                if flipped.is_empty() {
                    break;
                }
                let at = random.below(flipped.len());
                flipped[at] ^= 1 << random.below(8);
                let _ = decode(kind, &flipped);
            }
        }
        // A whole file of every kind, cut and flipped.
        let bytes = write(&doc).unwrap();
        for cut in (0..bytes.len()).step_by(97) {
            survives(&bytes[..cut]);
        }
        for _ in 0..300 {
            let mut flipped = bytes.clone();
            let at = random.below(flipped.len());
            flipped[at] ^= 1 << random.below(8);
            survives(&flipped);
        }
    }

    #[test]
    fn a_huge_count_in_a_part_is_refused_before_anything_is_made() {
        use super::super::parts as p;
        // A vector part claiming a billion lines in four bytes.
        assert!(p::decode_content("vector", &[0x80, 0x94, 0xeb, 0xdc, 0x03]).is_err());
        // A picture claiming more than its side may be.
        let mut huge = Vec::new();
        huge.extend([0x80, 0x80, 0x04, 1, 0]);
        assert!(p::decode_picture(&huge).is_err());
        assert!(p::decode_content("nothing", &[]).is_err());
        assert!(p::decode_color(&[1, 2]).is_err());
    }

    /// A flag this build does not know is never dropped by reading the
    /// part: the part is refused, so its row is kept as it was.
    #[test]
    fn a_part_with_a_flag_this_build_does_not_know_is_refused() {
        use super::super::parts as p;
        let text = ClipContent::Text(crate::clip::ClipText {
            runs: vec![crate::clip::ClipTextRun {
                text: String::new(),
                font: String::new(),
                size: 12.0,
                color: [0, 0, 0, 255],
                bold: true,
                italic: true,
            }],
            at: [0.0, 0.0],
            frame: None,
            vertical: false,
            align: crate::clip::ClipAlign::Start,
            line_spacing: 1.0,
        });
        let mut bytes = p::encode_content(&text);
        // One run, two empty strings, the size and the color: the style
        // byte is the twelfth.
        assert_eq!(bytes[11], 3);
        assert_eq!(p::decode_content("text", &bytes).unwrap(), text);
        bytes[11] = 7;
        assert!(p::decode_content("text", &bytes).is_err());
        let rulers = every_kind(20, 10, 3)
            .all_layers()
            .into_iter()
            .find(|layer| !layer.rulers.is_empty())
            .map(|layer| layer.rulers.clone())
            .unwrap();
        let mut bytes = p::encode_rulers(&rulers[..1]);
        let last = bytes.len() - 1;
        assert!(bytes[last] <= 3);
        bytes[last] |= 4;
        assert!(p::decode_rulers(&bytes).is_err());
    }

    /// Every `.clip` in the folder `SUE_CLIP_CORPUS` names (the owner's
    /// own files, never in the repository) is read, written and read
    /// again: the second read must equal the first, and what the model
    /// does not type yet (tables, columns of `Layer`, chunk kinds) is
    /// printed so the survey can be kept honest. Without the variable the
    /// test does nothing. The files are only read.
    #[test]
    fn the_local_corpus_reads_and_writes_without_loss() {
        let Some(folder) = std::env::var_os("SUE_CLIP_CORPUS") else {
            return;
        };
        let mut files = Vec::new();
        let mut stack = vec![std::path::PathBuf::from(folder)];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("clip"))
                {
                    files.push(path);
                }
            }
        }
        files.sort();
        let mut failures = Vec::new();
        for path in &files {
            let Ok(bytes) = std::fs::read(path) else {
                continue;
            };
            let shown = path.display();
            let doc = match read(&bytes) {
                Ok(doc) => doc,
                Err(error) => {
                    failures.push(format!("{shown}: does not read: {error}"));
                    continue;
                }
            };
            match write(&doc).map(|again| read(&again)) {
                Ok(Ok(again)) if again == doc => {}
                Ok(Ok(_)) => failures.push(format!("{shown}: differs after a write")),
                Ok(Err(error)) => failures.push(format!("{shown}: written, not read: {error}")),
                Err(error) => failures.push(format!("{shown}: does not write: {error}")),
            }
            let tables: Vec<&str> = doc.foreign.tables.iter().map(|t| t.name.as_str()).collect();
            let mut columns: Vec<&str> = doc
                .all_layers()
                .iter()
                .flat_map(|layer| layer.columns.iter().map(|(name, _)| name.as_str()))
                .collect();
            columns.sort_unstable();
            columns.dedup();
            let chunks: Vec<String> = doc
                .foreign
                .chunks
                .iter()
                .map(|chunk| String::from_utf8_lossy(&chunk.kind).into_owned())
                .collect();
            let types: std::collections::BTreeSet<i64> =
                doc.all_layers().iter().map(|l| l.layer_type).collect();
            println!(
                "{shown}\n  layer types {types:?}\n  tables kept whole {tables:?}\n  \
                 Layer columns not typed {columns:?}\n  chunks kept {chunks:?}"
            );
        }
        println!("{} files", files.len());
        assert!(failures.is_empty(), "{failures:#?}");
    }

    /// Clip Studio draws a paper layer as its bitmap seen through the
    /// paper color, so the bitmap must be opaque black everywhere, an
    /// odd sized canvas's edge tiles included.
    #[test]
    fn a_paper_layer_is_opaque_black_under_its_color() {
        let mut doc = ClipDocument::new(300, 130, 72.0);
        doc.root.children = vec![ClipLayer::paper("Paper", [250, 240, 200], 300, 130)];
        let back = read(&write(&doc).unwrap()).unwrap();
        let paper = &back.layers()[0];
        assert_eq!(paper.draw_color.color(), [250, 240, 200]);
        let pixels = decoded(paper.pixels.as_ref().unwrap());
        assert_eq!(
            (pixels.width, pixels.height, pixels.channels),
            (300, 130, 4)
        );
        assert!(
            pixels.data.chunks(4).all(|px| px == [0, 0, 0, 255]),
            "a paper pixel is not opaque black"
        );
    }

    /// Clip Studio closes when a folder has no bitmap: a folder built
    /// without one is written with an empty one, like the root.
    #[test]
    fn a_folder_built_without_a_bitmap_is_written_with_an_empty_one() {
        let mut doc = ClipDocument::new(64, 48, 72.0);
        let mut folder = ClipLayer::folder("Folder");
        assert!(folder.pixels.is_none());
        folder.children = vec![ClipLayer::raster(
            "Inside",
            0,
            0,
            ClipBitmap::color(64, 48, &[]),
        )];
        doc.root.children = vec![folder];
        let bytes = write(&doc).unwrap();
        let back = read(&bytes).unwrap();
        let folder = &back.layers()[0];
        let pixels = decoded(folder.pixels.as_ref().expect("the folder has a bitmap"));
        assert_eq!((pixels.width, pixels.height), (64, 48));
        assert!(pixels.data.iter().all(|byte| *byte == 0));
        assert_eq!(
            write(&back).unwrap(),
            bytes,
            "writing it again changes nothing"
        );
    }
