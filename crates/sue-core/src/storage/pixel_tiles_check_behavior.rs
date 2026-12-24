use super::*;

pub(crate) fn raster(
    width: u32,
    height: u32,
    format: PixelFormat,
    pixel: impl Fn(u32, u32) -> Vec<u8>,
) -> RasterTile2D {
    let mut data = Vec::new();
    for y in 0..height {
        for x in 0..width {
            data.extend(pixel(x, y));
        }
    }
    RasterTile2D::from_bytes(width, height, format, data).unwrap()
}

fn round_trip(rasters: &[RasterTile2D], options: &PixelOptions) -> (Vec<RasterTile2D>, usize) {
    let mut writer = PixelWriter::new(options);
    let mut out = Writer::new();
    for raster in rasters {
        writer.write_raster(raster, &mut out);
    }
    let store = writer.finish().unwrap();
    let reader = PixelReader::parse(&store).unwrap();
    let bytes = out.into_bytes();
    let mut input = Reader::new(&bytes);
    let back = rasters
        .iter()
        .map(|_| reader.read_raster(&mut input).unwrap().unwrap())
        .collect();
    assert!(input.is_empty());
    (back, reader.len())
}

#[test]
fn the_median_predictor_inverts() {
    let plane: Vec<u8> = (0..37 * 11).map(|i: u32| (i * 7919 % 251) as u8).collect();
    let mut residues = Vec::new();
    med_forward(&plane, 37, &mut residues);
    assert_ne!(residues, plane);
    med_inverse(&mut residues, 37);
    assert_eq!(residues, plane);
}

#[test]
fn every_format_and_codec_round_trips() {
    let noise = |x: u32, y: u32| (x.wrapping_mul(2_654_435_761) ^ y.wrapping_mul(40_503)) as u8;
    let gray = raster(300, 270, PixelFormat::Gray8, |x, y| vec![(x / 3 + y) as u8]);
    let rgba = raster(300, 270, PixelFormat::Rgba8, |x, y| {
        vec![noise(x, y), x as u8, y as u8, 255]
    });
    let samples: Vec<f32> = (0..90 * 70 * 4).map(|i| i as f32 * 0.25 - 3.0).collect();
    let float = RasterTile2D::from_f32(90, 70, samples).unwrap();
    let (back, _) = round_trip(
        &[gray.clone(), rgba.clone(), float.clone()],
        &PixelOptions::SAVE,
    );
    assert_eq!(back, vec![gray, rgba, float]);
}

#[test]
fn a_noisy_tile_is_stored_raw_and_a_smooth_one_deflated() {
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    let noise: Vec<u8> = (0..64 * 64 * 4)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 24) as u8
        })
        .collect();
    assert_eq!(encode_tile(&noise, PixelFormat::Rgba8, 64, 3).0, CODEC_RAW);
    let smooth: Vec<u8> = (0..64 * 64 * 4).map(|i: u32| (i / 256) as u8).collect();
    let (codec, blob) = encode_tile(&smooth, PixelFormat::Rgba8, 64, 3);
    assert_eq!(codec, CODEC_PLANES);
    assert!(blob.len() * 20 < smooth.len());
}

/// Every key is the same unless the salt moves it: a collision of the
/// hash on demand.
fn colliding(salt: u64, description: &[u8], pixels: &[u8]) -> Key {
    if salt == 0 {
        [7; MAX_KEY_WIDTH]
    } else {
        sha256_key(salt, description, pixels)
    }
}

#[test]
fn a_forced_key_collision_stores_two_blobs() {
    let a = raster(40, 30, PixelFormat::Rgba8, |x, y| {
        vec![x as u8, y as u8, 0, 255]
    });
    let b = raster(40, 30, PixelFormat::Rgba8, |x, y| {
        vec![y as u8, x as u8, 9, 255]
    });
    let mut writer = PixelWriter::new(&PixelOptions::SAVE).with_hasher(colliding);
    let mut out = Writer::new();
    for raster in [&a, &b, &a] {
        writer.write_raster(raster, &mut out);
    }
    let store = writer.finish().unwrap();
    let reader = PixelReader::parse(&store).unwrap();
    assert_eq!(reader.len(), 2, "two different tiles, one shared key");
    assert!(reader.blobs.contains_key(&key_of(&[7; 16])));
    let bytes = out.into_bytes();
    let mut input = Reader::new(&bytes);
    for expected in [&a, &b, &a] {
        assert_eq!(&reader.read_raster(&mut input).unwrap().unwrap(), expected);
    }
}

#[test]
fn a_key_of_an_old_blob_with_other_pixels_is_salted_too() {
    let a = raster(16, 16, PixelFormat::Gray8, |x, y| vec![(x * y) as u8]);
    let b = raster(16, 16, PixelFormat::Gray8, |x, y| vec![(x + y) as u8]);
    let mut writer = PixelWriter::new(&PixelOptions::SAVE).with_hasher(colliding);
    writer.write_raster(&a, &mut Writer::new());
    let old = writer.finish().unwrap();
    let old = PixelReader::parse(&old).unwrap();
    let mut writer =
        PixelWriter::keeping(&old, None, &PixelOptions::SAVE).with_hasher(colliding);
    let mut out = Writer::new();
    writer.write_raster(&b, &mut out);
    writer.write_raster(&a, &mut out);
    let store = writer.finish().unwrap();
    let reader = PixelReader::parse(&store).unwrap();
    assert_eq!(reader.len(), 2, "the old blob and the new one");
    let bytes = out.into_bytes();
    let mut input = Reader::new(&bytes);
    assert_eq!(reader.read_raster(&mut input).unwrap().unwrap(), b);
    assert_eq!(reader.read_raster(&mut input).unwrap().unwrap(), a);
}

#[test]
fn tiles_of_one_value_cost_no_blob() {
    let empty = RasterTile2D::new(600, 300, PixelFormat::Rgba8).unwrap();
    let solid = raster(600, 300, PixelFormat::Rgba8, |_, _| vec![10, 20, 30, 40]);
    let negative_zero = RasterTile2D::from_f32(30, 20, vec![-0.0; 30 * 20 * 4]).unwrap();
    let (back, blobs) = round_trip(
        &[empty.clone(), solid.clone(), negative_zero.clone()],
        &PixelOptions::SAVE,
    );
    assert_eq!(blobs, 0);
    assert_eq!(back[..2], [empty, solid]);
    // Bit for bit: minus zero is a value, not an empty tile.
    let samples = back[2].f32_samples().unwrap();
    assert!(
        samples
            .iter()
            .all(|sample| sample.to_bits() == (-0.0_f32).to_bits())
    );
    assert_eq!(back[2], negative_zero);
}
