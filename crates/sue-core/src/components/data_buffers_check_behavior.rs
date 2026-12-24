use super::*;

/// A raster there is no memory for is an error, not the end of the
/// program.
#[test]
fn a_raster_too_large_for_memory_is_an_error() {
    for make in [RasterTile2D::new, RasterTile2D::blank] {
        for format in [PixelFormat::Rgba8, PixelFormat::RgbaF32] {
            assert!(matches!(
                make(u32::MAX, u32::MAX, format),
                Err(CoreError::InvalidBuffer(_))
            ));
        }
    }
}

#[test]
fn string_buffer_respects_char_boundaries() {
    let mut text = StringBuffer::from("héllo");
    assert_eq!(
        text.insert(2, "x"),
        Err(CoreError::NotCharBoundary { offset: 2 })
    );
    text.insert(0, "¡").unwrap();
    assert_eq!(text.as_str(), "¡héllo");
    assert_eq!(text.remove(0.."¡".len()).unwrap(), "¡");
    assert_eq!(
        text.remove(4..99),
        Err(CoreError::OutOfBounds { offset: 99, len: 6 })
    );
}

#[test]
fn a_raster_is_written_as_size_format_and_samples() {
    // The bytes 0.0.75 wrote, by hand: two little-endian u32, the
    // format code, a varint count, then the samples.
    let encode = |tile: RasterTile2D| {
        let mut out = Writer::new();
        ComponentData::from(tile).encode(&mut out);
        out.into_bytes()
    };
    let rgba = RasterTile2D::from_bytes(2, 1, PixelFormat::Rgba8, (1..=8).collect()).unwrap();
    assert_eq!(
        encode(rgba),
        [2, 0, 0, 0, 1, 0, 0, 0, 1, 8, 1, 2, 3, 4, 5, 6, 7, 8]
    );
    let gray = RasterTile2D::from_bytes(3, 1, PixelFormat::Gray8, vec![9, 8, 7]).unwrap();
    assert_eq!(encode(gray), [3, 0, 0, 0, 1, 0, 0, 0, 0, 3, 9, 8, 7]);
    let float = RasterTile2D::from_f32(1, 1, vec![0.0, 1.0, -2.0, 0.5]).unwrap();
    assert_eq!(
        encode(float),
        [
            1, 0, 0, 0, 1, 0, 0, 0, 2, 4, 0, 0, 0, 0, 0, 0, 0x80, 0x3F, 0, 0, 0, 0xC0, 0, 0, 0,
            0x3F
        ]
    );
    // A count above 127 takes two varint bytes.
    let wide = RasterTile2D::from_bytes(6, 6, PixelFormat::Rgba8, vec![7; 144]).unwrap();
    let bytes = encode(wide);
    assert_eq!(bytes[..11], [6, 0, 0, 0, 6, 0, 0, 0, 1, 0x90, 0x01]);
    assert_eq!(bytes[11..], [7; 144]);
}

#[test]
fn flicks_divide_common_rates() {
    for rate in [24, 25, 30, 48, 50, 60, 90, 100, 120] {
        assert_eq!(FLICKS_PER_SECOND % rate, 0, "{rate} fps");
    }
    for rate in [
        8_000, 16_000, 22_050, 32_000, 44_100, 48_000, 88_200, 96_000, 192_000,
    ] {
        assert_eq!(FLICKS_PER_SECOND % rate, 0, "{rate} Hz");
    }
}

#[test]
fn time_span_bounds() {
    let span = TimeSpan::from_seconds(1.0, 0.5).unwrap();
    assert_eq!(span.start(), FLICKS_PER_SECOND);
    assert!(span.contains(span.start()));
    assert!(!span.contains(span.end()));
    assert!(TimeSpan::new(0, -1).is_err());
    assert!(TimeSpan::new(i64::MAX, 1).is_err());
}

#[test]
fn every_built_in_component_round_trips() {
    let components: Vec<ComponentData> = vec![
        StringBuffer::from("héllo").into(),
        PCMFloat1D::new(44_100, 2, vec![0.5, -0.5, 0.25, 1.0])
            .unwrap()
            .into(),
        VectorSpline2D::new(vec![[0.0, 0.0], [1.0, 2.0], [3.0, 2.0], [4.0, 0.0]], true)
            .unwrap()
            .into(),
        RasterTile2D::from_bytes(2, 1, PixelFormat::Rgba8, vec![1, 2, 3, 4, 5, 6, 7, 8])
            .unwrap()
            .into(),
        RasterTile2D::from_f32(1, 1, vec![0.1, 0.2, 0.3, 1.0])
            .unwrap()
            .into(),
        MeshBuffer3D::quad(2.0, 1.0).into(),
        TimeSpan::new(-5, 10).unwrap().into(),
        ASTNode::new("fn_item", 2..9)
            .unwrap()
            .with_children([EntityId::new()])
            .into(),
    ];
    for component in components {
        let mut out = Writer::new();
        component.encode(&mut out);
        let bytes = out.into_bytes();
        let mut input = Reader::new(&bytes);
        assert_eq!(
            ComponentData::decode(component.kind(), &mut input).unwrap(),
            component
        );
        assert!(input.is_empty());
    }
    let mut out = Writer::new();
    out.u32(0);
    out.varint(1);
    out.f32s(&[]);
    let bytes = out.into_bytes();
    assert!(
        ComponentData::decode(ComponentKind::PCMFloat1D, &mut Reader::new(&bytes)).is_err()
    );
    assert_eq!(
        ComponentKind::from_name("RasterTile2D"),
        Some(ComponentKind::RasterTile2D)
    );
}

