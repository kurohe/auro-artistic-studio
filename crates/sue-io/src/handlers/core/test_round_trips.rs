use super::*;
use sue_core::{InsertBundle, PCMFloat1D, RasterTile2D, UndoStack};

fn registry() -> FormatRegistry {
    formats(sue_model::registry())
}

fn import_one(formats: &FormatRegistry, bytes: &[u8], name: &str) -> (Arena, EntityId) {
    let bundle = formats.import(bytes, name, &Properties::new()).unwrap();
    let mut arena = Arena::new();
    let insert = InsertBundle::new("Import", bundle);
    let id = insert.ids()[0];
    UndoStack::new().apply(&mut arena, insert).unwrap();
    (arena, id)
}

#[test]
fn pictures_round_trip_through_every_image_format() {
    let formats = registry();
    let mut tile = RasterTile2D::new(3, 2, PixelFormat::Rgba8).unwrap();
    for (index, byte) in tile.bytes_mut().unwrap().iter_mut().enumerate() {
        *byte = if index % 4 == 3 {
            255
        } else {
            (index * 20) as u8
        };
    }
    let mut arena = Arena::new();
    let handle = arena.insert(Entity::new("pic", tile.clone()));
    let id = arena.get(handle).unwrap().id();
    for format in ["png", "jxl"] {
        let handler = formats.get(format).unwrap();
        assert!(handler.can_export(arena.get(handle).unwrap()));
        let bytes = handler.export(&arena, &[id], &Properties::new()).unwrap();
        let (back, back_id) = import_one(&formats, &bytes, &format!("pic.{format}"));
        let entity = back.get_by_id(back_id).unwrap();
        assert_eq!(entity.class(), class::IMAGE);
        let decoded = entity
            .component(ComponentKind::RasterTile2D)
            .unwrap()
            .as_raster()
            .unwrap();
        assert_eq!(decoded.bytes(), tile.bytes(), "{format} is lossless");
    }
    let jpeg = formats
        .get("jpeg")
        .unwrap()
        .export(&arena, &[id], &Properties::new().with("quality", 95))
        .unwrap();
    let (back, back_id) = import_one(&formats, &jpeg, "unnamed");
    assert_eq!(
        back.get_by_id(back_id).unwrap().meta(meta::FORMAT),
        Some("JPEG")
    );
}

#[test]
fn audio_text_tables_and_models_round_trip() {
    let formats = registry();
    let pcm = PCMFloat1D::new(8000, 1, vec![0.0, 0.5, -0.5, 0.25]).unwrap();
    let mut arena = Arena::new();
    let handle = arena.insert(Entity::new("tone", pcm));
    let id = arena.get(handle).unwrap().id();
    let wav = formats
        .get("wav")
        .unwrap()
        .export(&arena, &[id], &Properties::new())
        .unwrap();
    let (back, back_id) = import_one(&formats, &wav, "tone.wav");
    assert_eq!(back.get_by_id(back_id).unwrap().class(), class::AUDIO);

    let (doc, doc_id) = import_one(&formats, "\u{FEFF}# Title\nBody".as_bytes(), "notes.md");
    assert_eq!(
        doc.get_by_id(doc_id)
            .unwrap()
            .string_buffer()
            .unwrap()
            .as_str(),
        "# Title\nBody"
    );
    assert_eq!(
        doc.get_by_id(doc_id).unwrap().meta(meta::FORMAT),
        Some("Markdown")
    );

    let csv = "Item,Qty,Note\r\nBolt,40,\"M8, zinc\"\r\nDuct,2.5,\"say \"\"hi\"\"\"\r\n";
    let (sheet, sheet_id) = import_one(&formats, csv.as_bytes(), "parts.csv");
    let table = sheet.get_by_id(sheet_id).unwrap().ext::<Table>().unwrap();
    assert_eq!(table.value(1, 1), Some(&Value::Int(40)));
    assert_eq!(table.value(2, 1), Some(&Value::Float(2.5)));
    assert_eq!(table.value(1, 2).and_then(Value::as_str), Some("M8, zinc"));
    let out = formats
        .get("csv")
        .unwrap()
        .export(&sheet, &[sheet_id], &Properties::new())
        .unwrap();
    assert_eq!(String::from_utf8(out).unwrap(), csv);


}

#[test]
fn icons_and_pixmaps_round_trip_and_fit_their_format() {
    let formats = registry();
    let mut tile = RasterTile2D::new(3, 2, PixelFormat::Rgba8).unwrap();
    for (index, byte) in tile.bytes_mut().unwrap().iter_mut().enumerate() {
        *byte = if index % 4 == 3 {
            255
        } else {
            (index * 20) as u8
        };
    }
    let mut arena = Arena::new();
    let handle = arena.insert(Entity::new("pic", tile.clone()));
    let id = arena.get(handle).unwrap().id();
    for (format, name) in [("ico", "ICO"), ("ppm", "PPM")] {
        let handler = formats.get(format).unwrap();
        assert!(handler.can_export(arena.get(handle).unwrap()));
        let bytes = handler.export(&arena, &[id], &Properties::new()).unwrap();
        let (back, back_id) = import_one(&formats, &bytes, &format!("pic.{format}"));
        let entity = back.get_by_id(back_id).unwrap();
        assert_eq!(entity.class(), class::IMAGE);
        assert_eq!(entity.meta(meta::FORMAT), Some(name));
        let decoded = entity
            .component(ComponentKind::RasterTile2D)
            .unwrap()
            .as_raster()
            .unwrap();
        assert_eq!(decoded.bytes(), tile.bytes(), "{format} is lossless");
    }
    // An icon is known by its bytes, whatever the file is called.
    let ico = formats
        .get("ico")
        .unwrap()
        .export(&arena, &[id], &Properties::new())
        .unwrap();
    assert_eq!(
        formats.importer_for(&ico, "unnamed").unwrap().info().id,
        "ico"
    );
    // A pixmap only by its name: its first bytes are plain text.
    assert_eq!(formats.for_name("scan.pgm").unwrap().info().id, "ppm");
    assert!(
        formats
            .importer_for(b"P3 is a room", "notes.txt")
            .unwrap()
            .info()
            .id
            != "ppm"
    );

    // A picture too large for an icon is fitted into 256 pixels, and
    // a pixmap, which has no transparency, is laid over white.
    let mut large = RasterTile2D::new(512, 128, PixelFormat::Rgba8).unwrap();
    large.bytes_mut().unwrap().fill(0);
    let handle = arena.insert(Entity::new("large", large));
    let id = arena.get(handle).unwrap().id();
    let ico = formats
        .get("ico")
        .unwrap()
        .export(&arena, &[id], &Properties::new())
        .unwrap();
    let (back, back_id) = import_one(&formats, &ico, "large.ico");
    let icon = back
        .get_by_id(back_id)
        .unwrap()
        .component(ComponentKind::RasterTile2D)
        .unwrap()
        .as_raster()
        .unwrap();
    assert_eq!((icon.width(), icon.height()), (256, 64));
    assert!(icon.bytes().unwrap().iter().all(|&byte| byte == 0));
    let ppm = formats
        .get("ppm")
        .unwrap()
        .export(&arena, &[id], &Properties::new())
        .unwrap();
    let (back, back_id) = import_one(&formats, &ppm, "large.ppm");
    let pixmap = back
        .get_by_id(back_id)
        .unwrap()
        .component(ComponentKind::RasterTile2D)
        .unwrap()
        .as_raster()
        .unwrap();
    assert_eq!((pixmap.width(), pixmap.height()), (512, 128));
    assert!(pixmap.bytes().unwrap().iter().all(|&byte| byte == 255));

    // Float pixels and things that are no picture are not offered.
    let float = arena.insert(Entity::new(
        "float",
        RasterTile2D::new(1, 1, PixelFormat::RgbaF32).unwrap(),
    ));
    let sound = arena.insert(Entity::new(
        "tone",
        PCMFloat1D::new(8000, 1, vec![0.0]).unwrap(),
    ));
    for format in ["ico", "ppm"] {
        let handler = formats.get(format).unwrap();
        assert!(!handler.can_export(arena.get(float).unwrap()));
        assert!(!handler.can_export(arena.get(sound).unwrap()));
    }
    assert!(
        formats
            .get("ico")
            .unwrap()
            .import(b"not an icon", "bad.ico", &Properties::new())
            .is_err()
    );
}

#[test]
fn flac_and_aiff_round_trip_at_16_and_24_bits() {
    let formats = registry();
    let samples: Vec<f32> = (0..800)
        .flat_map(|frame| {
            let left = (frame as f32 * 0.05).sin() * 0.5;
            [left, -left]
        })
        .collect();
    let pcm = PCMFloat1D::new(8000, 2, samples).unwrap();
    let mut arena = Arena::new();
    let handle = arena.insert(Entity::new("tone", pcm.clone()));
    let id = arena.get(handle).unwrap().id();
    let picture = arena.insert(Entity::new(
        "pic",
        RasterTile2D::new(1, 1, PixelFormat::Rgba8).unwrap(),
    ));
    for (format, name) in [("flac", "FLAC"), ("aiff", "AIFF")] {
        let handler = formats.get(format).unwrap();
        assert!(handler.can_export(arena.get(handle).unwrap()), "{format}");
        assert!(!handler.can_export(arena.get(picture).unwrap()), "{format}");
        assert_eq!(handler.options()[0].key, "bits", "{format}");
        let mut sizes = Vec::new();
        for (bits, tolerance) in [(16, 1e-4_f32), (24, 1e-5)] {
            let bytes = handler
                .export(&arena, &[id], &Properties::new().with("bits", bits))
                .unwrap();
            sizes.push(bytes.len());
            // The bytes tell the format, not the name.
            let (back, back_id) = import_one(&formats, &bytes, "unnamed");
            let entity = back.get_by_id(back_id).unwrap();
            assert_eq!(entity.class(), class::AUDIO);
            assert_eq!(entity.meta(meta::FORMAT), Some(name));
            let decoded = entity
                .component(ComponentKind::PCMFloat1D)
                .unwrap()
                .as_pcm()
                .unwrap();
            assert_eq!(
                (decoded.sample_rate(), decoded.channels(), decoded.frames()),
                (8000, 2, 800),
                "{format} {bits}"
            );
            let worst = decoded
                .samples()
                .iter()
                .zip(pcm.samples())
                .map(|(a, b)| (a - b).abs())
                .fold(0.0_f32, f32::max);
            assert!(worst <= tolerance, "{format} {bits} drifted by {worst}");
        }
        assert!(sizes[1] > sizes[0], "{format}: 24 bits take more room");
        // Without the option the file has 16 bits.
        let plain = handler.export(&arena, &[id], &Properties::new()).unwrap();
        assert_eq!(plain.len(), sizes[0], "{format}");
    }
    // The other compressed formats are still read only.
    for format in ["mp3", "ogg", "m4a"] {
        let handler = formats.get(format).unwrap();
        assert!(!handler.can_export(arena.get(handle).unwrap()), "{format}");
        assert!(handler.options().is_empty(), "{format}");
        assert!(
            handler.export(&arena, &[id], &Properties::new()).is_err(),
            "{format}"
        );
    }
}

/// The Converter had its own table writer. What it quoted, this
/// format quotes too, and where it gave up (a tab or a line end in a
/// tab-separated cell became a space) this one keeps the cell whole.
#[test]
fn delimited_tables_quote_every_cell_that_needs_it() {
    let formats = registry();
    let cells = [
        "plain",
        "Lee, Ada",
        "say \"hi\"",
        "two\nlines",
        "two\r\nlines",
        "a\tb",
        " spaced ",
        "\"",
    ];
    let mut table = Table::new();
    for (column, cell) in cells.iter().enumerate() {
        table.set(0, column as u32, Some(sue_model::Cell::value(*cell)));
        table.set(1, column as u32, Some(sue_model::Cell::value(*cell)));
    }
    let mut arena = Arena::new();
    let handle = arena.insert(Entity::empty("cells", class::SHEET).with_ext(table));
    let id = arena.get(handle).unwrap().id();
    for format in ["csv", "tsv"] {
        let bytes = formats
            .get(format)
            .unwrap()
            .export(&arena, &[id], &Properties::new())
            .unwrap();
        let (back, back_id) = import_one(&formats, &bytes, &format!("cells.{format}"));
        let read = back.get_by_id(back_id).unwrap().ext::<Table>().unwrap();
        assert_eq!(read.size(), (2, cells.len() as u32), "{format}");
        for row in 0..2 {
            for (column, cell) in cells.iter().enumerate() {
                assert_eq!(
                    read.value(row, column as u32).and_then(Value::as_str),
                    Some(*cell),
                    "{format} row {row} column {column}"
                );
            }
        }
    }
    let csv = formats
        .get("csv")
        .unwrap()
        .export(&arena, &[id], &Properties::new())
        .unwrap();
    let text = String::from_utf8(csv).unwrap();
    assert!(text.starts_with("plain,\"Lee, Ada\",\"say \"\"hi\"\"\",\"two\nlines\","));
    // In a tab-separated file a comma needs no quotes, a tab does.
    let tsv = formats
        .get("tsv")
        .unwrap()
        .export(&arena, &[id], &Properties::new())
        .unwrap();
    let text = String::from_utf8(tsv).unwrap();
    assert!(text.starts_with("plain\tLee, Ada\t\"say \"\"hi\"\"\"\t"));
    assert!(text.contains("\t\"a\tb\"\t"));
}
