//! PARTDOC

use super::*;

/// Samples of `depth` bits as 8-bit ones (16-bit samples rounded).
pub(super) fn eight_bits(raw: &[u8], depth: u16) -> Vec<u8> {
    if depth == 16 {
        raw.as_chunks::<2>()
            .0
            .iter()
            .map(|pair| {
                let value = u32::from(u16::from_be_bytes(*pair));
                ((value * 255 + 32_767) / 65_535) as u8
            })
            .collect()
    } else {
        raw.to_vec()
    }
}

/// Undoes zip prediction: each sample of a row of `row` bytes was stored
/// as its difference from the one before (samples of `bytes` bytes).
pub(super) fn unpredict(plane: &mut [u8], row: usize, bytes: usize) {
    if row == 0 {
        return;
    }
    for line in plane.chunks_mut(row) {
        if bytes == 2 {
            let mut last = 0_u16;
            for pair in line.as_chunks_mut::<2>().0 {
                last = last.wrapping_add(u16::from_be_bytes(*pair));
                *pair = last.to_be_bytes();
            }
        } else {
            for i in 1..line.len() {
                line[i] = line[i].wrapping_add(line[i - 1]);
            }
        }
    }
}

/// One channel's data (its compression, then its pixels) as an 8-bit
/// plane.
pub(super) fn channel_plane(
    data: &[u8],
    width: u32,
    height: u32,
    big: bool,
    depth: u16,
) -> Result<Vec<u8>, String> {
    let compression = u16::from_be_bytes([data[0], data[1]]);
    let body = &data[2..];
    let bytes = usize::from(depth / 8);
    let row = width as usize * bytes;
    let area = width as usize * height as usize * bytes;
    match compression {
        0 => Ok(eight_bits(
            body.get(..area).ok_or("a channel is cut short")?,
            depth,
        )),
        2 | 3 => {
            let mut plane =
                miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(body, area.max(1))
                    .map_err(|_| "a channel does not inflate")?;
            if plane.len() < area {
                return Err("a channel is cut short".into());
            }
            if compression == 3 {
                unpredict(&mut plane, row, bytes);
            }
            Ok(eight_bits(&plane, depth))
        }
        1 => {
            let size = if big { 4 } else { 2 };
            let table = height as usize * size;
            let counts = body.get(..table).ok_or("a channel is cut short")?;
            let mut at = table;
            let mut plane = Vec::with_capacity(area);
            for count in counts.chunks_exact(size) {
                let count = if big {
                    u32::from_be_bytes([count[0], count[1], count[2], count[3]]) as usize
                } else {
                    u16::from_be_bytes([count[0], count[1]]) as usize
                };
                let packed = body.get(at..at + count).ok_or("a channel is cut short")?;
                plane.extend(unpackbits(packed, row)?);
                at += count;
            }
            Ok(eight_bits(&plane, depth))
        }
        other => Err(format!("Photoshop compression {other} is not read yet")),
    }
}

/// A layer's alpha, red, green and blue planes.
pub(super) fn layer_planes(layer: &PsdLayer) -> Result<[Vec<u8>; 4], String> {
    if layer.pixels.len() != layer.width as usize * layer.height as usize * 4 {
        return Err(format!("the pixels of {} do not fit its size", layer.name));
    }
    let [r, g, b, a] = planar(&layer.pixels, layer.width, layer.height);
    Ok([a, r, g, b])
}

/// RGBA8 split into red, green, blue and alpha planes.
pub(super) fn planar(pixels: &[u8], width: u32, height: u32) -> [Vec<u8>; 4] {
    let area = width as usize * height as usize;
    let mut planes: [Vec<u8>; 4] = std::array::from_fn(|_| Vec::with_capacity(area));
    for pixel in pixels.as_chunks::<4>().0 {
        for (plane, value) in planes.iter_mut().zip(pixel) {
            plane.push(*value);
        }
    }
    planes
}

/// A channel as Photoshop stores it: RLE with a table of row lengths.
pub(super) fn rle_channel(plane: &[u8], width: u32, height: u32, big: bool) -> Vec<u8> {
    let mut out = vec![0, 1];
    if width == 0 || height == 0 {
        return vec![0, 0];
    }
    let rows: Vec<Vec<u8>> = plane.chunks(width as usize).map(packbits).collect();
    for row in &rows {
        if big {
            out.extend_from_slice(&(row.len() as u32).to_be_bytes());
        } else {
            out.extend_from_slice(&(row.len() as u16).to_be_bytes());
        }
    }
    for row in rows {
        out.extend_from_slice(&row);
    }
    out
}

/// PackBits: runs of 2 to 128 repeats as `257 - n` and the byte, the rest
/// as `n - 1` and up to 128 literal bytes.
pub(super) fn packbits(row: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(row.len() / 2 + 2);
    let mut at = 0;
    while at < row.len() {
        let mut run = 1;
        while at + run < row.len() && run < 128 && row[at + run] == row[at] {
            run += 1;
        }
        if run >= 2 {
            out.push((257 - run) as u8);
            out.push(row[at]);
            at += run;
            continue;
        }
        let start = at;
        while at < row.len() && at - start < 128 {
            if at + 1 < row.len() && row[at] == row[at + 1] {
                break;
            }
            at += 1;
        }
        out.push((at - start - 1) as u8);
        out.extend_from_slice(&row[start..at]);
    }
    out
}

/// PackBits undone, to `width` bytes.
pub(super) fn unpackbits(packed: &[u8], width: usize) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(width);
    let mut at = 0;
    while at < packed.len() && out.len() < width {
        let header = packed[at] as i8;
        at += 1;
        if header >= 0 {
            let count = header as usize + 1;
            out.extend_from_slice(packed.get(at..at + count).ok_or("a row is cut short")?);
            at += count;
        } else if header != -128 {
            let count = 1 - header as isize;
            let value = *packed.get(at).ok_or("a row is cut short")?;
            out.extend(std::iter::repeat_n(value, count as usize));
            at += 1;
        }
    }
    out.resize(width, 0);
    Ok(out)
}

/// The layer name as a Pascal string padded to four bytes (at most 255
/// bytes; the Unicode name keeps the rest).
pub(super) fn pascal_name(out: &mut Vec<u8>, name: &str) {
    let mut bytes: Vec<u8> = name
        .chars()
        .map(|c| if c.is_ascii() { c as u8 } else { b'?' })
        .collect();
    bytes.truncate(255);
    out.push(bytes.len() as u8);
    out.extend_from_slice(&bytes);
    let padded = (bytes.len() + 1).div_ceil(4) * 4;
    out.extend(std::iter::repeat_n(0, padded - bytes.len() - 1));
}

/// The layer name in full, as UTF-16 (`luni`).
pub(super) fn unicode_name(out: &mut Vec<u8>, name: &str) {
    let units: Vec<u16> = name.encode_utf16().collect();
    let mut data = Vec::with_capacity(4 + units.len() * 2);
    data.extend_from_slice(&(units.len() as u32).to_be_bytes());
    for unit in units {
        data.extend_from_slice(&unit.to_be_bytes());
    }
    while data.len() % 4 != 0 {
        data.push(0);
    }
    out.extend_from_slice(b"8BIMluni");
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(&data);
}

impl Writer {
    pub(super) fn u16(&mut self, value: u16) {
        self.bytes.extend_from_slice(&value.to_be_bytes());
    }

    pub(super) fn u32(&mut self, value: u32) {
        self.bytes.extend_from_slice(&value.to_be_bytes());
    }

    pub(super) fn i32(&mut self, value: i32) {
        self.bytes.extend_from_slice(&value.to_be_bytes());
    }

    /// A length that is 8 bytes in a `.psb`.
    pub(super) fn long(&mut self, value: u64) {
        if self.big {
            self.bytes.extend_from_slice(&value.to_be_bytes());
        } else {
            self.u32(value as u32);
        }
    }

    pub(super) fn reserve_u32(&mut self) -> usize {
        let at = self.bytes.len();
        self.u32(0);
        at
    }

    pub(super) fn reserve_long(&mut self) -> usize {
        let at = self.bytes.len();
        self.long(0);
        at
    }

    /// The length of everything after the 4-byte field at `at`.
    pub(super) fn fill_u32(&mut self, at: usize) {
        let length = (self.bytes.len() - at - 4) as u32;
        self.bytes[at..at + 4].copy_from_slice(&length.to_be_bytes());
    }

    pub(super) fn fill_long(&mut self, at: usize) {
        if self.big {
            let length = (self.bytes.len() - at - 8) as u64;
            self.bytes[at..at + 8].copy_from_slice(&length.to_be_bytes());
        } else {
            self.fill_u32(at);
        }
    }

}

impl<'a> Reader<'a> {
    pub(super) fn take(&mut self, count: usize) -> Result<&'a [u8], String> {
        let end = self
            .at
            .checked_add(count)
            .ok_or("the document is damaged")?;
        let slice = self
            .bytes
            .get(self.at..end)
            .ok_or("the document is cut short")?;
        self.at = end;
        Ok(slice)
    }

    pub(super) fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    pub(super) fn u16(&mut self) -> Result<u16, String> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    pub(super) fn u32(&mut self) -> Result<u32, String> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub(super) fn i32(&mut self) -> Result<i32, String> {
        Ok(self.u32()? as i32)
    }

    pub(super) fn u64(&mut self) -> Result<u64, String> {
        let b = self.take(8)?;
        let mut eight = [0; 8];
        eight.copy_from_slice(b);
        Ok(u64::from_be_bytes(eight))
    }

    pub(super) fn long(&mut self) -> Result<u64, String> {
        if self.big {
            self.u64()
        } else {
            Ok(u64::from(self.u32()?))
        }
    }
}
