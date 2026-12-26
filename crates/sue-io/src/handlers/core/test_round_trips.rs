use super::*;

fn registry() -> FormatRegistry {
    formats(sue_model::registry())
}

fn gradient() -> RasterTile2D {
    let mut tile = RasterTile2D::new(3, 2, PixelFormat::Rgba8).unwrap();
    for (index, byte) in tile.bytes_mut().unwrap().iter_mut().enumerate() {
        *byte = if index % 4 == 3 {
            255
        } else {
            (index * 20) as u8
        };
    }
    tile
}

fn document(tile: RasterTile2D) -> (Document, EntityId) {
    let layers = picture_bundle("pic", tile).layers;
    let id = layers[0].id;
    let document = Document {
        layers,
        ..Document::default()
    };
    (document, id)
}

fn open(formats: &FormatRegistry, bytes: &[u8], name: &str) -> RasterTile2D {
    let bundle = formats.import(bytes, name, &Properties::new()).unwrap();
    pixels(&bundle.layers[0]).unwrap().clone()
}

#[test]
fn pictures_round_trip_through_the_lossless_formats() {
    let formats = registry();
    let tile = gradient();
    let (document, id) = document(tile.clone());
    for format in ["png", "jxl", "ico", "ppm"] {
        let handler = formats.get(format).unwrap();
        assert!(handler.can_export(document.layer(id).unwrap()), "{format}");
        let bytes = handler
            .export(&document, &[id], &Properties::new())
            .unwrap();
        let back = open(&formats, &bytes, &format!("pic.{format}"));
        assert_eq!(back.bytes(), tile.bytes(), "{format} is lossless");
    }
}

#[test]
fn open_only_formats_read_and_refuse_to_write() {
    let formats = registry();
    let (document, id) = document(gradient());
    for (format, kind) in [
        ("bmp", PictureFormat::Bmp),
        ("gif", PictureFormat::Gif),
        ("tiff", PictureFormat::Tiff),
        ("webp", PictureFormat::WebP),
    ] {
        let bytes = crate::encode_picture(&gradient(), kind).unwrap();
        assert_eq!(
            formats.importer_for(&bytes, "unnamed").unwrap().info().id,
            format
        );
        assert_eq!(open(&formats, &bytes, "unnamed").width(), 3, "{format}");
        let handler = formats.get(format).unwrap();
        assert!(!handler.can_export(document.layer(id).unwrap()), "{format}");
        assert!(
            handler
                .export(&document, &[id], &Properties::new())
                .is_err(),
            "{format}"
        );
    }
}
