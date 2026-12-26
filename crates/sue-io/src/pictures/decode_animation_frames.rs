//! Reads the frames of an animated picture.

use sue_core::RasterTile2D;

/// The most frames [`decode_frames`] reads from one file.
pub const MAX_FRAMES: usize = 3_000;

/// The frames of an animated picture, each a straight RGBA8
/// tile, and its frames per second: animated GIF, PNG or
/// WebP. At most [`MAX_FRAMES`].
///
/// # Errors
/// If the file is none of these or cannot be read.
pub fn decode_frames(bytes: &[u8]) -> Result<(Vec<RasterTile2D>, f64), String> {
    use image::AnimationDecoder;
    use std::io::Cursor;
    let collect = |frames: image::Frames<'_>| -> Result<(Vec<RasterTile2D>, f64), String> {
        let mut tiles = Vec::new();
        let mut total_ms = 0.0;
        for frame in frames.take(MAX_FRAMES) {
            let frame = frame.map_err(|error| error.to_string())?;
            let (numer, denom) = frame.delay().numer_denom_ms();
            total_ms += f64::from(numer) / f64::from(denom.max(1));
            let buffer = frame.into_buffer();
            let (width, height) = buffer.dimensions();
            tiles.push(
                RasterTile2D::from_bytes(
                    width,
                    height,
                    sue_core::PixelFormat::Rgba8,
                    buffer.into_raw(),
                )
                .map_err(|error| error.to_string())?,
            );
        }
        if tiles.is_empty() {
            return Err("the file has no frames".to_owned());
        }
        let each = total_ms / tiles.len() as f64;
        let fps = if each > 0.0 {
            (1000.0 / each).clamp(1.0, 120.0)
        } else {
            12.0
        };
        Ok((tiles, fps))
    };
    if bytes.starts_with(b"GIF8") {
        let decoder = image::codecs::gif::GifDecoder::new(Cursor::new(bytes))
            .map_err(|error| error.to_string())?;
        return collect(decoder.into_frames());
    }
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        let decoder = image::codecs::png::PngDecoder::new(Cursor::new(bytes))
            .map_err(|error| error.to_string())?;
        if decoder.is_apng().map_err(|error| error.to_string())? {
            let frames = decoder
                .apng()
                .map_err(|error| error.to_string())?
                .into_frames();
            return collect(frames);
        }
        let tile = crate::decode_png(bytes)?.tile;
        return Ok((vec![tile], 12.0));
    }
    if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        let decoder = image::codecs::webp::WebPDecoder::new(Cursor::new(bytes))
            .map_err(|error| error.to_string())?;
        return collect(decoder.into_frames());
    }
    Err("Auro Artistic Studio reads animations as GIF, PNG or WebP".to_owned())
}
