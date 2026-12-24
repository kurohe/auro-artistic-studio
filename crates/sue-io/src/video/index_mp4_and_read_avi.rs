//! PARTDOC

use super::*;

/// Moves every chunk offset (`stco`, `co64`) found under the container
/// boxes of `body` through `moved`.
pub(super) fn mp4_shift_offsets(
    body: &mut [u8],
    moved: &dyn Fn(u64) -> Option<u64>,
) -> Result<(), MovieError> {
    let broken = || MovieError::Encoder("the MP4 index cannot be read".to_owned());
    let children = mp4_boxes(body).ok_or_else(broken)?;
    for child in children {
        let inner = child.start + 8..child.start + child.len;
        match &child.kind {
            b"trak" | b"mdia" | b"minf" | b"stbl" => {
                mp4_shift_offsets(&mut body[inner], moved)?;
            }
            b"stco" | b"co64" => {
                let wide = &child.kind == b"co64";
                let table = &mut body[inner];
                let count = table
                    .get(4..8)
                    .map(|count| u32::from_be_bytes([count[0], count[1], count[2], count[3]]))
                    .ok_or_else(broken)? as usize;
                let size = if wide { 8 } else { 4 };
                let entries = table.get_mut(8..8 + count * size).ok_or_else(broken)?;
                for entry in entries.chunks_exact_mut(size) {
                    let old = if wide {
                        u64::from_be_bytes(entry.try_into().map_err(|_| broken())?)
                    } else {
                        u64::from(u32::from_be_bytes(entry.try_into().map_err(|_| broken())?))
                    };
                    let new = moved(old).ok_or_else(broken)?;
                    if wide {
                        entry.copy_from_slice(&new.to_be_bytes());
                    } else {
                        let new = u32::try_from(new).map_err(|_| {
                            MovieError::Encoder(
                                "the MP4 is too large to put its index first".to_owned(),
                            )
                        })?;
                        entry.copy_from_slice(&new.to_be_bytes());
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// A box of `kind` around `body`, with a 64-bit size only when needed.
pub(super) fn mp4_wrap(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len() + 16);
    match u32::try_from(body.len() + 8) {
        Ok(size) => {
            out.extend_from_slice(&size.to_be_bytes());
            out.extend_from_slice(kind);
        }
        Err(_) => {
            out.extend_from_slice(&1_u32.to_be_bytes());
            out.extend_from_slice(kind);
            out.extend_from_slice(&((body.len() + 16) as u64).to_be_bytes());
        }
    }
    out.extend_from_slice(body);
    out
}

/// The header length of the box at the start of `bytes`: 8, or 16 with
/// a 64-bit size.
pub(super) fn mp4_header(bytes: &[u8]) -> usize {
    if bytes.get(..4) == Some(&[0, 0, 0, 1]) {
        16
    } else {
        8
    }
}

/// The body of the first child of `kind` among the boxes of `body`.
pub(super) fn mp4_child<'a>(body: &'a [u8], kind: &[u8; 4]) -> Option<&'a [u8]> {
    let found = mp4_boxes(body)?
        .into_iter()
        .find(|found| &found.kind == kind)?;
    let whole = &body[found.start..found.start + found.len];
    whole.get(mp4_header(whole)..)
}

/// A big-endian u32 at `at` of `bytes`.
pub(super) fn mp4_u32(bytes: &[u8], at: usize) -> Option<u32> {
    let four = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_be_bytes([four[0], four[1], four[2], four[3]]))
}

impl DecodeTimes<'_> {
    /// Makes sure the current run has a sample left; `None` past the end.
    pub(super) fn ready(&mut self) -> Option<()> {
        while self.left == 0 {
            if self.run >= self.runs {
                return None;
            }
            self.left = u64::from(mp4_u32(self.stts, 8 + self.run * 8)?);
            self.delta = i64::from(mp4_u32(self.stts, 12 + self.run * 8)?);
            self.run += 1;
        }
        Some(())
    }

    /// Steps past `count` samples.
    pub(super) fn skip(&mut self, mut count: u64) -> Option<()> {
        while count > 0 {
            self.ready()?;
            let take = count.min(self.left);
            let step = self.delta.saturating_mul(i64::try_from(take).ok()?);
            self.time = self.time.saturating_add(step);
            self.left -= take;
            count -= take;
        }
        Some(())
    }

}

/// The earliest presentation time of a track's samples, in its media
/// time scale, from its `stbl` body: the decode times of `stts` plus the
/// offsets of `ctts`. `None` when the track has no `ctts` (each sample is
/// shown when it is decoded) or the tables cannot be read.
pub(super) fn mp4_first_presentation(stbl: &[u8]) -> Option<i64> {
    let ctts = mp4_child(stbl, b"ctts")?;
    let stts = mp4_child(stbl, b"stts")?;
    let signed = ctts.first() == Some(&1);
    let mut times = DecodeTimes {
        stts,
        runs: mp4_u32(stts, 4)? as usize,
        run: 0,
        left: 0,
        delta: 0,
        time: 0,
    };
    let mut earliest: Option<i64> = None;
    for entry in 0..mp4_u32(ctts, 4)? as usize {
        let count = u64::from(mp4_u32(ctts, 8 + entry * 8)?);
        let raw = mp4_u32(ctts, 12 + entry * 8)?;
        let offset = if signed {
            i64::from(raw.cast_signed())
        } else {
            i64::from(raw)
        };
        if count == 0 {
            continue;
        }
        if times.ready().is_none() {
            break;
        }
        // In a run of one offset the first sample decodes, and so shows,
        // earliest.
        let shown = times.time.saturating_add(offset);
        earliest = Some(earliest.map_or(shown, |seen| seen.min(shown)));
        if times.skip(count).is_none() {
            break;
        }
    }
    earliest
}

/// A `trak` box (whole, header included) with an edit list added when its
/// first picture is shown later than zero, or `None` when it needs none.
///
/// Windows' H.264 encoder writes B frames, so the first picture is shown
/// one frame after it is decoded (`ctts`), and Media Foundation's MPEG-4
/// sink writes no edit list. Without one, players (Windows' own and
/// ffmpeg alike) start the pictures one frame after the sound, and the
/// movie runs one frame long. The edit list (`edts` holding `elst`) starts
/// the track at its first shown picture, as other MP4 writers do.
pub(super) fn mp4_track_with_edit(trak: &[u8]) -> Option<Vec<u8>> {
    let body = trak.get(mp4_header(trak)..)?;
    let children = mp4_boxes(body)?;
    if children.iter().any(|child| &child.kind == b"edts") {
        return None;
    }
    let tkhd = mp4_child(body, b"tkhd")?;
    let stbl = mp4_child(mp4_child(mp4_child(body, b"mdia")?, b"minf")?, b"stbl")?;
    let start = mp4_first_presentation(stbl)?;
    if start <= 0 {
        return None;
    }
    // The track's length on the movie's time scale.
    let duration = if tkhd.first() == Some(&1) {
        u64::from_be_bytes(tkhd.get(28..36)?.try_into().ok()?)
    } else {
        u64::from(mp4_u32(tkhd, 20)?)
    };
    let mut elst = Vec::with_capacity(28);
    if let (Ok(duration), Ok(start)) = (u32::try_from(duration), i32::try_from(start)) {
        elst.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 1]);
        elst.extend_from_slice(&duration.to_be_bytes());
        elst.extend_from_slice(&start.to_be_bytes());
    } else {
        elst.extend_from_slice(&[1, 0, 0, 0, 0, 0, 0, 1]);
        elst.extend_from_slice(&duration.to_be_bytes());
        elst.extend_from_slice(&start.to_be_bytes());
    }
    // Played at normal speed: 1.0 in 16.16 fixed point.
    elst.extend_from_slice(&[0, 1, 0, 0]);
    let edts = mp4_wrap(b"edts", &mp4_wrap(b"elst", &elst));
    let mut inner = Vec::with_capacity(body.len() + edts.len());
    for child in &children {
        inner.extend_from_slice(&body[child.start..child.start + child.len]);
        if &child.kind == b"tkhd" {
            inner.extend_from_slice(&edts);
        }
    }
    Some(mp4_wrap(b"trak", &inner))
}

/// The `moov` box (whole) with an edit list in every track that needs one
/// ([`mp4_track_with_edit`]); as it was when none does.
pub(super) fn mp4_index_with_edits(moov: &[u8]) -> Vec<u8> {
    let Some(children) = moov
        .get(mp4_header(moov)..)
        .and_then(|body| mp4_boxes(body).map(|children| (body, children)))
    else {
        return moov.to_vec();
    };
    let (body, children) = children;
    let mut changed = false;
    let mut inner = Vec::with_capacity(body.len() + 72);
    for child in &children {
        let whole = &body[child.start..child.start + child.len];
        let edited = if &child.kind == b"trak" {
            mp4_track_with_edit(whole)
        } else {
            None
        };
        if let Some(trak) = edited {
            inner.extend_from_slice(&trak);
            changed = true;
        } else {
            inner.extend_from_slice(whole);
        }
    }
    if changed {
        mp4_wrap(b"moov", &inner)
    } else {
        moov.to_vec()
    }
}

/// The MP4 `bytes` with its index (`moov`) moved in front of the picture
/// and sound data (`mdat`), so the file starts playing while it loads and
/// sites take it as it is ("fast start"). Every chunk offset is moved
/// with the data it points at. A track whose first picture is shown later
/// than zero (B frames) gains an edit list, so pictures and sound start
/// together ([`mp4_track_with_edit`]). A file whose index is already first
/// and needs no edit list comes back unchanged.
///
/// # Errors
/// When the boxes cannot be read, an offset points outside every box, or
/// a 32-bit offset table would overflow (a file of nearly 4 GB); the file
/// as given is still a valid MP4 then.
pub fn mp4_index_first(bytes: &[u8]) -> Result<Vec<u8>, MovieError> {
    let broken = || MovieError::Encoder("the MP4 boxes cannot be read".to_owned());
    let boxes = mp4_boxes(bytes).ok_or_else(broken)?;
    let moov = boxes
        .iter()
        .position(|found| &found.kind == b"moov")
        .ok_or_else(broken)?;
    let Some(first_data) = boxes.iter().position(|found| &found.kind == b"mdat") else {
        return Ok(bytes.to_vec());
    };
    let index = &boxes[moov];
    let old_index = &bytes[index.start..index.start + index.len];
    let mut index_bytes = mp4_index_with_edits(old_index);
    if moov < first_data && index_bytes.len() == old_index.len() {
        return Ok(bytes.to_vec());
    }
    // The new order: what came before the data, the index, then the rest.
    let mut order: Vec<usize> = (0..first_data).filter(|at| *at != moov).collect();
    order.push(moov);
    order.extend((first_data..boxes.len()).filter(|at| *at != moov));
    // Where each box lands; the index may have grown by its edit lists.
    let mut landing = vec![0_u64; boxes.len()];
    let mut at = 0_u64;
    for position in &order {
        landing[*position] = at;
        at += if *position == moov {
            index_bytes.len() as u64
        } else {
            boxes[*position].len as u64
        };
    }
    // Chunks live in the data boxes, never in the index.
    let moved = |offset: u64| -> Option<u64> {
        let (position, found) = boxes.iter().enumerate().find(|(position, found)| {
            *position != moov
                && (found.start as u64..(found.start + found.len) as u64).contains(&offset)
        })?;
        Some(landing[position] + (offset - found.start as u64))
    };
    let header = mp4_header(&index_bytes);
    mp4_shift_offsets(&mut index_bytes[header..], &moved)?;
    let mut out = Vec::with_capacity(bytes.len() + index_bytes.len());
    for position in order {
        if position == moov {
            out.extend_from_slice(&index_bytes);
        } else {
            let found = &boxes[position];
            out.extend_from_slice(&bytes[found.start..found.start + found.len]);
        }
    }
    Ok(out)
}

/// The frames of a movie or an animated picture, each a straight RGBA8
/// tile, and its frames per second: animated GIF, animated PNG, animated
/// WebP and Motion JPEG AVI (as Sue writes it). At most [`MAX_FRAMES`].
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
    if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"AVI ") {
        return avi_frames(bytes);
    }
    Err("Auro Artistic Studio reads movies as animated GIF, PNG or WebP, or Motion JPEG AVI".to_owned())
}

/// The JPEG frames of a Motion JPEG AVI and its frame rate.
pub(super) fn avi_frames(bytes: &[u8]) -> Result<(Vec<RasterTile2D>, f64), String> {
    let read = |at: usize| -> Option<u32> {
        Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
    };
    let mut fps = 12.0;
    if let Some(avih) = bytes.windows(4).position(|tag| tag == b"avih")
        && let Some(micros) = read(avih + 8).filter(|micros| *micros > 0)
    {
        fps = (1_000_000.0 / f64::from(micros)).clamp(1.0, 120.0);
    }
    let movi = bytes
        .windows(4)
        .position(|tag| tag == b"movi")
        .ok_or("the AVI has no frames")?;
    let mut at = movi + 4;
    let mut tiles = Vec::new();
    while at + 8 <= bytes.len() && tiles.len() < MAX_FRAMES {
        let tag = &bytes[at..at + 4];
        if tag == b"idx1" {
            break;
        }
        let size = read(at + 4).ok_or("the AVI is cut short")? as usize;
        let body = bytes
            .get(at + 8..at + 8 + size)
            .ok_or("the AVI is cut short")?;
        if tag == b"LIST" {
            // A list of chunks: step inside it.
            at += 12;
            continue;
        }
        if tag[2..] == *b"dc" || tag[2..] == *b"db" {
            if body.starts_with(&[0xFF, 0xD8]) {
                tiles.push(crate::decode_jpeg(body)?.tile);
            } else {
                return Err("only Motion JPEG AVI movies are read".to_owned());
            }
        }
        at += 8 + size + size % 2;
    }
    if tiles.is_empty() {
        return Err("the AVI has no frames".to_owned());
    }
    Ok((tiles, fps))
}
