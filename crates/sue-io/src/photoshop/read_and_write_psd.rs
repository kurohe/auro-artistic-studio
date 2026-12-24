//! Layered Photoshop documents: `.psd` (version 1) and `.psb` (version 2,
//! "large document"), RGB with transparency, written and read with their
//! layers, folders, blend modes, opacity, visibility, layer masks and
//! resolution.
//!
//! Channel data is written PackBits compressed (RLE), as Photoshop writes
//! it, 8 bits a channel. Reading takes 8 and 16 bits a channel (16-bit
//! channels come in rounded to 8 bits), raw, RLE and zip channels with or
//! without prediction; other depths and color modes are refused with a
//! reason.

#[path = "code_psd_channels.rs"]
mod code_psd_channels;
use code_psd_channels::eight_bits;
use code_psd_channels::unpredict;
use code_psd_channels::channel_plane;
use code_psd_channels::layer_planes;
use code_psd_channels::planar;
use code_psd_channels::rle_channel;
use code_psd_channels::packbits;
use code_psd_channels::unpackbits;
use code_psd_channels::pascal_name;
use code_psd_channels::unicode_name;

/// What a layer record is: pixels, or one end of a folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PsdKind {
    /// A layer of pixels.
    Pixels,
    /// The start (top) of a folder: the record with its name and style.
    FolderOpen {
        /// Shown open in the Layers panel.
        open: bool,
    },
    /// The end (bottom) of a folder, written before its layers.
    FolderEnd,
}

/// One layer record of a Photoshop document.
#[derive(Clone, Debug, PartialEq)]
pub struct PsdLayer {
    /// Its name.
    pub name: String,
    /// Pixels, or a folder end.
    pub kind: PsdKind,
    /// Where its pixels start in the document.
    pub left: i32,
    /// Where its pixels start in the document.
    pub top: i32,
    /// Its pixels' width.
    pub width: u32,
    /// Its pixels' height.
    pub height: u32,
    /// Straight RGBA8, `width * height * 4` bytes (empty for folders).
    pub pixels: Vec<u8>,
    /// 0 to 255.
    pub opacity: u8,
    /// Drawn at all.
    pub visible: bool,
    /// Clipped to the layer below.
    pub clip: bool,
    /// The blend mode key, such as `norm` or `mul ` (see [`blend_key`]).
    pub blend: [u8; 4],
    /// Its layer mask.
    pub mask: Option<PsdMask>,
}

/// A layer mask: one channel, 255 shows and 0 hides.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PsdMask {
    /// Where its pixels start in the document.
    pub left: i32,
    /// Where its pixels start in the document.
    pub top: i32,
    /// Its pixels' width.
    pub width: u32,
    /// Its pixels' height.
    pub height: u32,
    /// `width * height` bytes.
    pub pixels: Vec<u8>,
    /// What the mask is outside its pixels: 0 or 255.
    pub outside: u8,
    /// It is on.
    pub enabled: bool,
    /// It moves with the layer.
    pub linked: bool,
}

impl PsdLayer {
    /// A visible, opaque, normal layer of `pixels`.
    #[must_use]
    pub fn pixels(
        name: &str,
        left: i32,
        top: i32,
        width: u32,
        height: u32,
        pixels: Vec<u8>,
    ) -> Self {
        Self {
            name: name.to_owned(),
            kind: PsdKind::Pixels,
            left,
            top,
            width,
            height,
            pixels,
            opacity: 255,
            visible: true,
            clip: false,
            blend: *b"norm",
            mask: None,
        }
    }

    /// One end of a folder.
    #[must_use]
    pub fn folder(name: &str, kind: PsdKind) -> Self {
        Self {
            kind,
            blend: if kind == PsdKind::FolderEnd {
                *b"norm"
            } else {
                *b"pass"
            },
            ..Self::pixels(name, 0, 0, 0, 0, Vec::new())
        }
    }
}

/// A Photoshop document: its size, layers (bottom first, folders as
/// [`PsdKind::FolderEnd`] then their layers then [`PsdKind::FolderOpen`])
/// and the merged picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Psd {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The layers, bottom first.
    pub layers: Vec<PsdLayer>,
    /// The whole picture merged, straight RGBA8.
    pub merged: Vec<u8>,
}

/// What a Photoshop document says about itself beyond its layers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PsdInfo {
    /// Bits a channel: 8 or 16 are read.
    pub depth: u16,
    /// Pixels per inch across, when the document says.
    pub dpi: Option<f64>,
}

/// The depth and resolution of a Photoshop document, from its header and
/// image resources alone.
///
/// # Errors
/// If the bytes are not a Photoshop document or end early.
pub fn psd_info(bytes: &[u8]) -> Result<PsdInfo, String> {
    let mut r = Reader {
        bytes,
        at: 0,
        big: false,
    };
    if r.take(4)? != b"8BPS" {
        return Err("not a Photoshop document".into());
    }
    r.take(2 + 6 + 2 + 4 + 4)?;
    let depth = r.u16()?;
    r.u16()?;
    let skip = r.u32()? as usize;
    r.take(skip)?;
    let resources = r.u32()? as usize;
    let dpi = resolution(r.take(resources)?);
    Ok(PsdInfo { depth, dpi })
}

/// The horizontal resolution in pixels per inch from the image resources
/// (`ResolutionInfo`, id 1005), when they hold it.
fn resolution(mut data: &[u8]) -> Option<f64> {
    while data.len() >= 12 && &data[..4] == b"8BIM" {
        let id = u16::from_be_bytes([data[4], data[5]]);
        let name = usize::from(data[6]);
        let name_size = (name + 1).next_multiple_of(2);
        let at = 6 + name_size;
        let size = u32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?) as usize;
        let body = data.get(at + 4..at + 4 + size)?;
        if id == 1005 && size >= 16 {
            let fixed = u32::from_be_bytes([body[0], body[1], body[2], body[3]]);
            let unit = u16::from_be_bytes([body[4], body[5]]);
            let value = f64::from(fixed) / 65536.0;
            // Unit 2 is pixels per centimeter.
            let dpi = if unit == 2 { value * 2.54 } else { value };
            return (dpi > 0.0 && dpi.is_finite()).then_some(dpi);
        }
        data = data.get(at + 4 + size.next_multiple_of(2)..)?;
    }
    None
}

/// The image resource block that says the resolution is `dpi`.
fn resolution_block(dpi: f64) -> Vec<u8> {
    let fixed = (dpi.clamp(1.0, 65_535.0) * 65536.0).round() as u32;
    let mut out = Vec::with_capacity(28);
    out.extend_from_slice(b"8BIM");
    out.extend_from_slice(&1005_u16.to_be_bytes());
    out.extend_from_slice(&[0, 0]);
    out.extend_from_slice(&16_u32.to_be_bytes());
    for _ in 0..2 {
        out.extend_from_slice(&fixed.to_be_bytes());
        // Pixels per inch, shown in inches.
        out.extend_from_slice(&1_u16.to_be_bytes());
        out.extend_from_slice(&1_u16.to_be_bytes());
    }
    out
}

/// The largest side of a `.psd`; `.psb` goes to 300,000.
pub const PSD_MAX_SIDE: u32 = 30_000;
/// The largest side of a `.psb`.
pub const PSB_MAX_SIDE: u32 = 300_000;

/// The Photoshop blend key for a blend mode name as `sue_model` spells it
/// (`Normal`, `Multiply`, `ColorDodge` and so on); `norm` for unknown names.
#[must_use]
pub fn blend_key(name: &str) -> [u8; 4] {
    let key: &[u8; 4] = match name {
        "Darken" => b"dark",
        "Multiply" => b"mul ",
        "ColorBurn" => b"idiv",
        "LinearBurn" => b"lbrn",
        "Subtract" => b"fsub",
        "DarkerColor" => b"dkCl",
        "Lighten" => b"lite",
        "Screen" => b"scrn",
        // Photoshop has no glow modes: Clip Studio's Glow Dodge and Add
        // (Glow) go out as the dodge and add they glow beside.
        "ColorDodge" | "GlowDodge" => b"div ",
        "Add" | "AddGlow" => b"lddg",
        "LighterColor" => b"lgCl",
        "Overlay" => b"over",
        "SoftLight" => b"sLit",
        "HardLight" => b"hLit",
        "VividLight" => b"vLit",
        "LinearLight" => b"lLit",
        "PinLight" => b"pLit",
        "HardMix" => b"hMix",
        "Difference" => b"diff",
        "Exclusion" => b"smud",
        "Divide" => b"fdiv",
        "Hue" => b"hue ",
        "Saturation" => b"sat ",
        "Color" => b"colr",
        "Luminosity" => b"lum ",
        "PassThrough" => b"pass",
        _ => b"norm",
    };
    *key
}

/// The blend mode name for a Photoshop blend key; `Normal` for keys Sue
/// has no mode for (Dissolve among them).
#[must_use]
pub fn blend_name(key: [u8; 4]) -> &'static str {
    match &key {
        b"dark" => "Darken",
        b"mul " => "Multiply",
        b"idiv" => "ColorBurn",
        b"lbrn" => "LinearBurn",
        b"fsub" => "Subtract",
        b"dkCl" => "DarkerColor",
        b"lite" => "Lighten",
        b"scrn" => "Screen",
        b"div " => "ColorDodge",
        b"lddg" => "Add",
        b"lgCl" => "LighterColor",
        b"over" => "Overlay",
        b"sLit" => "SoftLight",
        b"hLit" => "HardLight",
        b"vLit" => "VividLight",
        b"lLit" => "LinearLight",
        b"pLit" => "PinLight",
        b"hMix" => "HardMix",
        b"diff" => "Difference",
        b"smud" => "Exclusion",
        b"fdiv" => "Divide",
        b"hue " => "Hue",
        b"sat " => "Saturation",
        b"colr" => "Color",
        b"lum " => "Luminosity",
        b"pass" => "PassThrough",
        _ => "Normal",
    }
}

/// Writes `psd` as a `.psd`, or a `.psb` when `big`.
///
/// # Errors
/// If the document is larger than the version allows, or a layer's pixels
/// do not fit its size.
pub fn encode_psd(psd: &Psd, big: bool) -> Result<Vec<u8>, String> {
    encode_psd_at(psd, big, None)
}

/// Writes `psd` as a `.psd`, or a `.psb` when `big`, saying its
/// resolution is `dpi` when given.
///
/// # Errors
/// If the document is larger than the version allows, or a layer's or
/// mask's pixels do not fit its size.
#[expect(
    clippy::too_many_lines,
    reason = "one pass from top to bottom; split up, its steps would be read out of order"
)]
pub fn encode_psd_at(psd: &Psd, big: bool, dpi: Option<f64>) -> Result<Vec<u8>, String> {
    let max = if big { PSB_MAX_SIDE } else { PSD_MAX_SIDE };
    if psd.width == 0 || psd.height == 0 || psd.width.max(psd.height) > max {
        return Err(format!(
            "A .{} is 1 to {max} pixels a side",
            if big { "psb" } else { "psd" }
        ));
    }
    if psd.merged.len() != (psd.width * psd.height * 4) as usize {
        return Err("the merged picture does not fit the size".into());
    }
    let mut out = Writer {
        bytes: Vec::new(),
        big,
    };
    out.bytes.extend_from_slice(b"8BPS");
    out.u16(if big { 2 } else { 1 });
    out.bytes.extend_from_slice(&[0; 6]);
    out.u16(4);
    out.u32(psd.height);
    out.u32(psd.width);
    out.u16(8);
    out.u16(3);
    // No color mode data; the resolution when known.
    out.u32(0);
    let resources = dpi.map(resolution_block).unwrap_or_default();
    out.u32(resources.len() as u32);
    out.bytes.extend_from_slice(&resources);

    // Layer and mask information.
    let section = out.reserve_long();
    let info = out.reserve_long();
    let count = i16::try_from(psd.layers.len()).map_err(|_| "too many layers")?;
    // Negative: the merged picture's first extra channel is its alpha.
    out.u16((-count) as u16);
    let mut channels = Vec::with_capacity(psd.layers.len());
    for layer in &psd.layers {
        let planes = layer_planes(layer)?;
        let mut encoded: Vec<Vec<u8>> = planes
            .iter()
            .map(|plane| rle_channel(plane, layer.width, layer.height, big))
            .collect();
        let mut ids = vec![-1_i16, 0, 1, 2];
        if let Some(mask) = &layer.mask {
            if mask.pixels.len() != mask.width as usize * mask.height as usize {
                return Err(format!("the mask of {} does not fit its size", layer.name));
            }
            encoded.push(rle_channel(&mask.pixels, mask.width, mask.height, big));
            ids.push(-2);
        }
        out.i32(layer.top);
        out.i32(layer.left);
        out.i32(layer.top + layer.height as i32);
        out.i32(layer.left + layer.width as i32);
        out.u16(ids.len() as u16);
        for (id, data) in ids.iter().zip(&encoded) {
            out.u16(*id as u16);
            out.long(data.len() as u64);
        }
        out.bytes.extend_from_slice(b"8BIM");
        out.bytes.extend_from_slice(&layer.blend);
        out.bytes.push(layer.opacity);
        out.bytes.push(u8::from(layer.clip));
        // Bit 1 hides; bit 3 says bit 4 is meaningful (as Photoshop writes).
        out.bytes.push(if layer.visible { 0x08 } else { 0x0A });
        out.bytes.push(0);
        let extra = out.reserve_u32();
        match &layer.mask {
            Some(mask) => {
                out.u32(20);
                out.i32(mask.top);
                out.i32(mask.left);
                out.i32(mask.top + mask.height as i32);
                out.i32(mask.left + mask.width as i32);
                out.bytes.push(mask.outside);
                // Bit 1 turns the mask off; bit 0 says its place does not
                // follow the layer (unlinked).
                out.bytes
                    .push(u8::from(!mask.linked) | u8::from(!mask.enabled) << 1);
                out.bytes.extend_from_slice(&[0, 0]);
            }
            None => out.u32(0),
        }
        out.u32(0); // No blending ranges.
        pascal_name(&mut out.bytes, &layer.name);
        unicode_name(&mut out.bytes, &layer.name);
        if layer.kind != PsdKind::Pixels {
            let divider = match layer.kind {
                PsdKind::FolderOpen { open: true } => 1,
                PsdKind::FolderOpen { open: false } => 2,
                PsdKind::FolderEnd | PsdKind::Pixels => 3,
            };
            out.bytes.extend_from_slice(b"8BIMlsct");
            out.u32(12);
            out.u32(divider);
            out.bytes.extend_from_slice(b"8BIM");
            out.bytes.extend_from_slice(&layer.blend);
        }
        out.fill_u32(extra);
        channels.push(encoded);
    }
    for encoded in channels {
        for data in encoded {
            out.bytes.extend_from_slice(&data);
        }
    }
    // The layer info's length is even.
    if (out.bytes.len() - info - if big { 8 } else { 4 }) % 2 == 1 {
        out.bytes.push(0);
    }
    out.fill_long(info);
    out.u32(0); // No global layer mask.
    out.fill_long(section);

    // The merged picture, RLE, planar: red, green, blue, alpha.
    let planes = planar(&psd.merged, psd.width, psd.height);
    out.u16(1);
    let mut counts = Vec::new();
    let mut rows = Vec::new();
    for plane in &planes {
        for row in plane.chunks(psd.width as usize) {
            let packed = packbits(row);
            counts.push(packed.len());
            rows.push(packed);
        }
    }
    for count in counts {
        if big {
            out.u32(count as u32);
        } else {
            out.u16(count as u16);
        }
    }
    for row in rows {
        out.bytes.extend_from_slice(&row);
    }
    Ok(out.bytes)
}

/// Reads a `.psd` or `.psb`; 16-bit channels come in rounded to 8 bits.
///
/// # Errors
/// If the bytes are not a Photoshop document Sue can read: 8 or 16-bit
/// RGB with raw, RLE or zip channels.
pub fn decode_psd(bytes: &[u8]) -> Result<Psd, String> {
    let mut r = Reader {
        bytes,
        at: 0,
        big: false,
    };
    if r.take(4)? != b"8BPS" {
        return Err("not a Photoshop document".into());
    }
    r.big = match r.u16()? {
        1 => false,
        2 => true,
        other => return Err(format!("Photoshop version {other} is not known")),
    };
    r.take(6)?;
    let channels = r.u16()?;
    let height = r.u32()?;
    let width = r.u32()?;
    let depth = r.u16()?;
    let mode = r.u16()?;
    if depth != 8 && depth != 16 {
        return Err(format!("{depth}-bit Photoshop documents are not read yet"));
    }
    if mode != 3 {
        return Err("only RGB Photoshop documents are read".into());
    }
    if width == 0 || height == 0 || width > PSB_MAX_SIDE || height > PSB_MAX_SIDE {
        return Err("the document has no size".into());
    }
    let skip = r.u32()? as usize;
    r.take(skip)?;
    let skip = r.u32()? as usize;
    r.take(skip)?;
    let section = r.long()? as usize;
    let section_end = r.at + section;
    let mut layers = Vec::new();
    if section > 0 {
        let info = r.long()? as usize;
        let info_end = r.at + info;
        if info > 0 {
            layers = read_layers(&mut r, depth)?;
        }
        r.at = info_end;
        if layers.is_empty() && depth == 16 {
            layers = tagged_layers(&mut r, section_end, depth)?;
        }
    }
    r.at = section_end;
    let merged = read_merged(&mut r, width, height, channels, depth)?;
    Ok(Psd {
        width,
        height,
        layers,
        merged,
    })
}

/// The layers of a 16-bit document as Photoshop writes them: its layer
/// info is empty and the layers are in an `Lr16` block among the tagged
/// blocks after the global mask info, which end at `end`.
fn tagged_layers(r: &mut Reader<'_>, end: usize, depth: u16) -> Result<Vec<PsdLayer>, String> {
    // Blocks whose length is 8 bytes in a `.psb`.
    const LONG: [&[u8; 4]; 13] = [
        b"LMsk", b"Lr16", b"Lr32", b"Layr", b"Mt16", b"Mt32", b"Mtrn", b"Alph", b"FMsk", b"lnk2",
        b"FEid", b"FXid", b"PxSD",
    ];
    if r.at.saturating_add(4) > end {
        return Ok(Vec::new());
    }
    let global = r.u32()? as usize;
    r.take(global)?;
    loop {
        // Some writers pad a block to a multiple of four.
        while r.at < end && r.bytes.get(r.at) == Some(&0) {
            r.at += 1;
        }
        if r.at.saturating_add(12) > end {
            return Ok(Vec::new());
        }
        let signature = r.take(4)?;
        if signature != b"8BIM" && signature != b"8B64" {
            return Ok(Vec::new());
        }
        let key = r.take(4)?;
        let size = if r.big && LONG.iter().any(|long| long.as_slice() == key) {
            usize::try_from(r.u64()?).map_err(|_| "the document is damaged")?
        } else {
            r.u32()? as usize
        };
        let start = r.at;
        let block_end = start
            .checked_add(size)
            .filter(|block_end| *block_end <= end)
            .ok_or("the document is cut short")?;
        if key == b"Lr16" {
            return if size == 0 {
                Ok(Vec::new())
            } else {
                read_layers(r, depth)
            };
        }
        r.at = block_end;
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "one pass from top to bottom; split up, its steps would be read out of order"
)]
fn read_layers(r: &mut Reader<'_>, depth: u16) -> Result<Vec<PsdLayer>, String> {
    let count = (r.u16()? as i16).unsigned_abs() as usize;
    let mut records = Vec::with_capacity(count);
    for _ in 0..count {
        let top = r.i32()?;
        let left = r.i32()?;
        let bottom = r.i32()?;
        let right = r.i32()?;
        let channel_count = r.u16()? as usize;
        let mut channels = Vec::with_capacity(channel_count);
        for _ in 0..channel_count {
            let id = r.u16()? as i16;
            let length = r.long()? as usize;
            channels.push((id, length));
        }
        if r.take(4)? != b"8BIM" {
            return Err("a layer record is damaged".into());
        }
        let mut blend = [0; 4];
        blend.copy_from_slice(r.take(4)?);
        let opacity = r.u8()?;
        let clip = r.u8()? != 0;
        let flags = r.u8()?;
        r.u8()?;
        let extra = r.u32()? as usize;
        let extra_end = r.at + extra;
        let mask_size = r.u32()? as usize;
        let mask_data = r.take(mask_size)?;
        let mask = (mask_size >= 18).then(|| {
            let int = |at: usize| {
                i32::from_be_bytes([
                    mask_data[at],
                    mask_data[at + 1],
                    mask_data[at + 2],
                    mask_data[at + 3],
                ])
            };
            let (top, left, bottom, right) = (int(0), int(4), int(8), int(12));
            let flags = mask_data[17];
            PsdMask {
                left,
                top,
                width: u32::try_from(i64::from(right) - i64::from(left)).unwrap_or(0),
                height: u32::try_from(i64::from(bottom) - i64::from(top)).unwrap_or(0),
                pixels: Vec::new(),
                outside: if mask_data[16] >= 128 { 255 } else { 0 },
                enabled: flags & 2 == 0,
                linked: flags & 1 == 0,
            }
        });
        // A mask larger than any document is damage, not a mask.
        let mask = mask.filter(|mask| mask.width <= PSB_MAX_SIDE && mask.height <= PSB_MAX_SIDE);
        let ranges = r.u32()? as usize;
        r.take(ranges)?;
        let length = r.u8()? as usize;
        let mut name = String::from_utf8_lossy(r.take(length)?).into_owned();
        let padded = (length + 1).div_ceil(4) * 4;
        r.take(padded - 1 - length)?;
        let mut kind = PsdKind::Pixels;
        while r.at + 12 <= extra_end {
            let signature = r.take(4)?;
            if signature != b"8BIM" && signature != b"8B64" {
                break;
            }
            let mut key = [0; 4];
            key.copy_from_slice(r.take(4)?);
            let long_keys: [&[u8; 4]; 13] = [
                b"LMsk", b"Lr16", b"Lr32", b"Layr", b"Mt16", b"Mt32", b"Mtrn", b"Alph", b"FMsk",
                b"lnk2", b"FEid", b"FXid", b"PxSD",
            ];
            let size = if r.big && long_keys.contains(&&key) {
                r.u64()? as usize
            } else {
                r.u32()? as usize
            };
            let data = r.take(size)?;
            match &key {
                b"luni" if data.len() >= 4 => {
                    let chars = u32::from_be_bytes([data[0], data[1], data[2], data[3]]) as usize;
                    let units: Vec<u16> = data[4..]
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .take(chars)
                        .map(|pair| u16::from_be_bytes(*pair))
                        .collect();
                    name = String::from_utf16_lossy(&units)
                        .trim_end_matches('\0')
                        .to_owned();
                }
                b"lsct" | b"lsdk" if data.len() >= 4 => {
                    kind = match u32::from_be_bytes([data[0], data[1], data[2], data[3]]) {
                        1 => PsdKind::FolderOpen { open: true },
                        2 => PsdKind::FolderOpen { open: false },
                        3 => PsdKind::FolderEnd,
                        _ => kind,
                    };
                    if data.len() >= 12 && &data[4..8] == b"8BIM" {
                        blend.copy_from_slice(&data[8..12]);
                    }
                }
                _ => {}
            }
        }
        r.at = extra_end;
        let width = u32::try_from(right - left).unwrap_or(0);
        let height = u32::try_from(bottom - top).unwrap_or(0);
        records.push((
            PsdLayer {
                name,
                kind,
                left,
                top,
                width,
                height,
                pixels: Vec::new(),
                opacity,
                visible: flags & 0x02 == 0,
                clip,
                blend,
                mask,
            },
            channels,
        ));
    }
    let mut layers = Vec::with_capacity(count);
    for (mut layer, channels) in records {
        let area = layer.width as usize * layer.height as usize;
        let mut pixels = vec![0_u8; area * 4];
        if area > 0 {
            // Opaque unless an alpha channel says otherwise.
            for pixel in pixels.chunks_mut(4) {
                pixel[3] = 255;
            }
        }
        let mut mask_plane = None;
        for (id, length) in channels {
            let start = r.at;
            let data = r.take(length)?;
            r.at = start + length;
            if id == -2 {
                mask_plane = Some(data);
                continue;
            }
            let slot = match id {
                0..=2 => Some(id as usize),
                -1 => Some(3),
                _ => None,
            };
            let Some(slot) = slot else {
                continue;
            };
            if area == 0 || data.len() < 2 {
                continue;
            }
            let plane = channel_plane(data, layer.width, layer.height, r.big, depth)?;
            for (index, value) in plane.into_iter().enumerate().take(area) {
                pixels[index * 4 + slot] = value;
            }
        }
        layer.pixels = pixels;
        if let Some(mask) = &mut layer.mask {
            let area = mask.width as usize * mask.height as usize;
            mask.pixels = match mask_plane {
                Some(data) if area > 0 && data.len() >= 2 => {
                    let mut plane = channel_plane(data, mask.width, mask.height, r.big, depth)?;
                    plane.resize(area, mask.outside);
                    plane
                }
                _ => vec![mask.outside; area],
            };
        }
        layers.push(layer);
    }
    Ok(layers)
}

fn read_merged(
    r: &mut Reader<'_>,
    width: u32,
    height: u32,
    channels: u16,
    depth: u16,
) -> Result<Vec<u8>, String> {
    let area = width as usize * height as usize;
    let mut merged = vec![255_u8; area * 4];
    let compression = r.u16()?;
    let used = usize::from(channels.min(4));
    let bytes = usize::from(depth / 8);
    let row = width as usize * bytes;
    let planes: Vec<Vec<u8>> = match compression {
        0 => (0..used)
            .map(|_| r.take(area * bytes).map(|raw| eight_bits(raw, depth)))
            .collect::<Result<_, _>>()?,
        2 | 3 => {
            let packed = &r.bytes[r.at..];
            let raw = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(
                packed,
                area * bytes * usize::from(channels),
            )
            .map_err(|_| "the merged picture does not inflate")?;
            (0..used)
                .map(|channel| {
                    let mut plane = raw
                        .get(channel * area * bytes..(channel + 1) * area * bytes)
                        .ok_or("the merged picture is cut short")?
                        .to_vec();
                    if compression == 3 {
                        unpredict(&mut plane, row, bytes);
                    }
                    Ok(eight_bits(&plane, depth))
                })
                .collect::<Result<_, String>>()?
        }
        1 => {
            let rows = height as usize * usize::from(channels);
            let mut counts = Vec::with_capacity(rows);
            for _ in 0..rows {
                counts.push(if r.big {
                    r.u32()? as usize
                } else {
                    r.u16()? as usize
                });
            }
            let mut planes = Vec::with_capacity(used);
            for channel in 0..used {
                let mut plane = Vec::with_capacity(area);
                for line in 0..height as usize {
                    let packed = r.take(counts[channel * height as usize + line])?;
                    plane.extend(unpackbits(packed, row)?);
                }
                planes.push(eight_bits(&plane, depth));
            }
            planes
        }
        other => return Err(format!("Photoshop compression {other} is not read yet")),
    };
    for (slot, plane) in planes.iter().enumerate() {
        for (index, value) in plane.iter().enumerate().take(area) {
            merged[index * 4 + slot] = *value;
        }
    }
    Ok(merged)
}

struct Writer {
    bytes: Vec<u8>,
    big: bool,
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    big: bool,
}

#[cfg(test)]
#[path = "test_psd.rs"]
mod tests;
