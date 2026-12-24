use super::*;

fn sample() -> Psd {
    let (width, height) = (6_u32, 4_u32);
    let mut merged = vec![0_u8; (width * height * 4) as usize];
    for (index, pixel) in merged.chunks_mut(4).enumerate() {
        pixel.copy_from_slice(&[index as u8 * 10, 200, 7, 255]);
    }
    // A gradient layer, offset, half transparent in places.
    let mut ink = Vec::new();
    for index in 0..(3 * 2) {
        ink.extend_from_slice(&[
            255,
            index as u8 * 40,
            0,
            if index % 2 == 0 { 255 } else { 128 },
        ]);
    }
    let mut inside = PsdLayer::pixels("Inked \u{3042}", 2, 1, 3, 2, ink);
    inside.blend = blend_key("Multiply");
    inside.opacity = 200;
    inside.clip = true;
    let mut hidden = PsdLayer::pixels("Hidden", 0, 0, 6, 4, vec![9; 6 * 4 * 4]);
    hidden.visible = false;
    Psd {
        width,
        height,
        layers: vec![
            PsdLayer::pixels("Paper", 0, 0, 6, 4, vec![255; 6 * 4 * 4]),
            PsdLayer::folder("</Layer group>", PsdKind::FolderEnd),
            hidden,
            inside,
            PsdLayer::folder("Folder", PsdKind::FolderOpen { open: false }),
        ],
        merged,
    }
}

#[test]
fn psd_and_psb_round_trip_layers_folders_and_styles() {
    for big in [false, true] {
        let psd = sample();
        let bytes = encode_psd(&psd, big).unwrap();
        assert_eq!(&bytes[..4], b"8BPS");
        assert_eq!(bytes[5], if big { 2 } else { 1 });
        let back = decode_psd(&bytes).unwrap();
        assert_eq!(back, psd, "big {big}");
    }
}

#[test]
fn packbits_round_trips_runs_and_literals() {
    let mut row: Vec<u8> = (0..300).map(|i| (i % 7) as u8).collect();
    row.extend(std::iter::repeat_n(42, 500));
    row.extend([1, 2, 1, 1, 3]);
    let packed = packbits(&row);
    assert!(packed.len() < row.len());
    assert_eq!(unpackbits(&packed, row.len()).unwrap(), row);
    assert_eq!(unpackbits(&packbits(&[]), 0).unwrap(), Vec::<u8>::new());
}

#[test]
fn blend_keys_go_both_ways() {
    for name in [
        "Normal",
        "Multiply",
        "Screen",
        "Overlay",
        "ColorDodge",
        "Luminosity",
        "PassThrough",
    ] {
        assert_eq!(blend_name(blend_key(name)), name);
    }
    assert_eq!(blend_name(*b"diss"), "Normal");
}

#[test]
fn damaged_or_unknown_documents_are_refused() {
    assert!(decode_psd(b"nope").is_err());
    let mut bytes = encode_psd(&sample(), false).unwrap();
    bytes.truncate(bytes.len() / 2);
    assert!(decode_psd(&bytes).is_err());
    let too_big = Psd {
        width: PSD_MAX_SIDE + 1,
        height: 1,
        layers: Vec::new(),
        merged: vec![0; (PSD_MAX_SIDE as usize + 1) * 4],
    };
    assert!(encode_psd(&too_big, false).is_err());
}

#[test]
fn layer_masks_round_trip_on_off_and_unlinked() {
    for big in [false, true] {
        let mut psd = sample();
        let ramp = |w: u32, h: u32| (0..w * h).map(|i| (i * 37 % 256) as u8).collect();
        psd.layers[2].mask = Some(PsdMask {
            left: -2,
            top: 1,
            width: 4,
            height: 3,
            pixels: ramp(4, 3),
            outside: 255,
            enabled: true,
            linked: true,
        });
        psd.layers[3].mask = Some(PsdMask {
            left: 3,
            top: 0,
            width: 2,
            height: 2,
            pixels: ramp(2, 2),
            outside: 0,
            enabled: false,
            linked: false,
        });
        // A folder carries a mask too.
        psd.layers[4].mask = Some(PsdMask {
            left: 0,
            top: 0,
            width: 0,
            height: 0,
            pixels: Vec::new(),
            outside: 0,
            enabled: true,
            linked: true,
        });
        let bytes = encode_psd(&psd, big).unwrap();
        assert_eq!(decode_psd(&bytes).unwrap(), psd, "big {big}");
    }
    let mut wrong = sample();
    wrong.layers[0].mask = Some(PsdMask {
        left: 0,
        top: 0,
        width: 2,
        height: 2,
        pixels: vec![1],
        outside: 0,
        enabled: true,
        linked: true,
    });
    assert!(encode_psd(&wrong, false).is_err());
}

#[test]
fn the_resolution_is_written_and_read() {
    let psd = sample();
    let plain = encode_psd(&psd, false).unwrap();
    assert_eq!(
        psd_info(&plain).unwrap(),
        PsdInfo {
            depth: 8,
            dpi: None
        }
    );
    for dpi in [72.0, 350.0, 600.5] {
        let bytes = encode_psd_at(&psd, false, Some(dpi)).unwrap();
        let info = psd_info(&bytes).unwrap();
        assert!((info.dpi.unwrap() - dpi).abs() < 1e-3, "{dpi}");
        assert_eq!(decode_psd(&bytes).unwrap(), psd);
    }
    // Pixels per centimeter read as per inch.
    let mut block = resolution_block(100.0);
    block[16..18].copy_from_slice(&2_u16.to_be_bytes());
    assert!((resolution(&block).unwrap() - 254.0).abs() < 1e-3);
    // A resource before it, with a name of odd length, is stepped over.
    let mut both = b"8BIM\x03\xed\x03abc\x00\x00\x00\x03xyz\x00".to_vec();
    both.extend(resolution_block(300.0));
    assert!((resolution(&both).unwrap() - 300.0).abs() < 1e-3);
    assert_eq!(resolution(b"8BIM\x03\xed\x00\x00\xff\xff\xff\xff"), None);
}

/// A 16-bit document of `width` by `height` with one layer whose four
/// channels are stored raw, RLE, zip and zip with prediction, and a
/// raw merged picture; each sample is `value(x, y, channel)`.
fn sixteen_bit(width: u32, height: u32, value: impl Fn(u32, u32, usize) -> u16) -> Vec<u8> {
    let plane = |channel: usize| -> Vec<u8> {
        let mut out = Vec::new();
        for y in 0..height {
            for x in 0..width {
                out.extend_from_slice(&value(x, y, channel).to_be_bytes());
            }
        }
        out
    };
    let row = width as usize * 2;
    let channel_data = |channel: usize, compression: u16| -> Vec<u8> {
        let raw = plane(channel);
        let mut out = compression.to_be_bytes().to_vec();
        match compression {
            0 => out.extend(raw),
            1 => {
                let rows: Vec<Vec<u8>> = raw.chunks(row).map(packbits).collect();
                for packed in &rows {
                    out.extend_from_slice(&(packed.len() as u16).to_be_bytes());
                }
                for packed in rows {
                    out.extend(packed);
                }
            }
            2 => out.extend(miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6)),
            _ => {
                let mut predicted = raw.clone();
                for line in predicted.chunks_mut(row) {
                    let samples: Vec<u16> = line
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|pair| u16::from_be_bytes(*pair))
                        .collect();
                    for (i, pair) in line.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                        let before = if i == 0 { 0 } else { samples[i - 1] };
                        *pair = samples[i].wrapping_sub(before).to_be_bytes();
                    }
                }
                out.extend(miniz_oxide::deflate::compress_to_vec_zlib(&predicted, 6));
            }
        }
        out
    };
    let mut w = Writer {
        bytes: Vec::new(),
        big: false,
    };
    w.bytes.extend_from_slice(b"8BPS");
    w.u16(1);
    w.bytes.extend_from_slice(&[0; 6]);
    w.u16(4);
    w.u32(height);
    w.u32(width);
    w.u16(16);
    w.u16(3);
    w.u32(0);
    w.u32(0);
    let section = w.reserve_long();
    let info = w.reserve_long();
    w.u16((-1_i16) as u16);
    // Alpha raw, red RLE, green zip, blue zip with prediction.
    let channels: Vec<(i16, Vec<u8>)> = vec![
        (-1, channel_data(3, 0)),
        (0, channel_data(0, 1)),
        (1, channel_data(1, 2)),
        (2, channel_data(2, 3)),
    ];
    w.i32(0);
    w.i32(0);
    w.i32(height as i32);
    w.i32(width as i32);
    w.u16(4);
    for (id, data) in &channels {
        w.u16(*id as u16);
        w.u32(data.len() as u32);
    }
    w.bytes.extend_from_slice(b"8BIMnorm");
    w.bytes.extend_from_slice(&[255, 0, 8, 0]);
    let extra = w.reserve_u32();
    w.u32(0);
    w.u32(0);
    pascal_name(&mut w.bytes, "Deep");
    w.fill_u32(extra);
    for (_, data) in channels {
        w.bytes.extend(data);
    }
    if (w.bytes.len() - info - 4) % 2 == 1 {
        w.bytes.push(0);
    }
    w.fill_long(info);
    w.u32(0);
    w.fill_long(section);
    w.u16(0);
    for channel in [0, 1, 2, 3] {
        w.bytes.extend(plane(channel));
    }
    w.bytes
}

#[test]
fn sixteen_bit_documents_read_rounded_to_eight_bits() {
    let (width, height) = (37_u32, 5_u32);
    let value = |x: u32, y: u32, channel: usize| -> u16 {
        ((x * 1777 + y * 9001 + channel as u32 * 12_345) % 65_536) as u16
    };
    let bytes = sixteen_bit(width, height, value);
    assert_eq!(psd_info(&bytes).unwrap().depth, 16);
    let psd = decode_psd(&bytes).unwrap();
    let eight = |v: u16| ((u32::from(v) * 255 + 32_767) / 65_535) as u8;
    let layer = &psd.layers[0];
    assert_eq!(
        (layer.name.as_str(), layer.width, layer.height),
        ("Deep", width, height)
    );
    for y in 0..height {
        for x in 0..width {
            let at = ((y * width + x) * 4) as usize;
            let want: Vec<u8> = (0..4).map(|c| eight(value(x, y, c))).collect();
            assert_eq!(&layer.pixels[at..at + 4], &want[..], "layer at {x},{y}");
            assert_eq!(&psd.merged[at..at + 4], &want[..], "merged at {x},{y}");
        }
    }
    // The ends of the range land on the ends.
    assert_eq!((eight(0), eight(65_535), eight(32_896)), (0, 255, 128));
    // Cut anywhere, it fails cleanly.
    for cut in (0..bytes.len()).step_by(13) {
        let _ = decode_psd(&bytes[..cut]);
    }
    let mut deeper = bytes.clone();
    deeper[22..24].copy_from_slice(&32_u16.to_be_bytes());
    assert!(decode_psd(&deeper).unwrap_err().contains("32-bit"));
}

/// Photoshop keeps the layers of a 16-bit document in an `Lr16`
/// block after the global mask info, with the layer info left empty.
#[test]
fn sixteen_bit_layers_kept_in_an_lr16_block_are_read() {
    let (width, height) = (9_u32, 4_u32);
    let value = |x: u32, y: u32, channel: usize| -> u16 {
        ((x * 7001 + y * 333 + channel as u32 * 20_000) % 65_536) as u16
    };
    let plain = sixteen_bit(width, height, value);
    let want = decode_psd(&plain).unwrap();
    // Header, color mode and resources take 34 bytes; then the
    // section's length, the layer info's length and the layer info.
    let length = |at: usize| u32::from_be_bytes(plain[at..at + 4].try_into().unwrap());
    let info = length(38) as usize;
    let body = &plain[42..42 + info];
    let rest = &plain[42 + info + 4..];
    for (signature, padding) in [(b"8BIM", 0), (b"8B64", 3)] {
        let mut block = Vec::new();
        // An unknown block first, which is stepped over.
        block.extend_from_slice(b"8BIMPatt");
        block.extend_from_slice(&3_u32.to_be_bytes());
        block.extend_from_slice(&[1, 2, 3]);
        block.extend(std::iter::repeat_n(0, padding));
        block.extend_from_slice(signature);
        block.extend_from_slice(b"Lr16");
        block.extend_from_slice(&(info as u32).to_be_bytes());
        block.extend_from_slice(body);
        let mut bytes = plain[..34].to_vec();
        bytes.extend_from_slice(&((4 + 4 + block.len()) as u32).to_be_bytes());
        bytes.extend_from_slice(&0_u32.to_be_bytes());
        bytes.extend_from_slice(&0_u32.to_be_bytes());
        bytes.extend(block);
        bytes.extend_from_slice(rest);
        assert_eq!(decode_psd(&bytes).unwrap(), want, "padding {padding}");
        for cut in 34..bytes.len() {
            let _ = decode_psd(&bytes[..cut]);
        }
    }
}

#[test]
fn eight_bit_zip_channels_with_prediction_are_read() {
    let mut row = vec![10_u8, 12, 15, 15, 200, 3];
    let original = row.clone();
    for i in (1..row.len()).rev() {
        row[i] = row[i].wrapping_sub(row[i - 1]);
    }
    unpredict(&mut row, 6, 1);
    assert_eq!(row, original);
}
