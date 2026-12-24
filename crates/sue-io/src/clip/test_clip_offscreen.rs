use super::*;

/// A 600 by 300 picture with one dot in the first tile and one in the
/// last.
fn dots() -> ClipBitmap {
    let (width, height) = (600_u32, 300_u32);
    let mut pixels = vec![0_u8; (width * height * 4) as usize];
    for at in [0, pixels.len() - 4] {
        pixels[at..at + 4].copy_from_slice(&[10, 20, 30, 255]);
    }
    ClipBitmap::color(width, height, &pixels)
}

fn sizes(bitmap: &ClipBitmap) -> Vec<u32> {
    bitmap
        .blocks
        .as_ref()
        .unwrap()
        .blocks
        .iter()
        .map(|block| {
            block
                .data
                .as_ref()
                .map_or(EMPTY_SIZE, |data| data.len() as u32)
        })
        .collect()
}

#[test]
fn an_attribute_reads_as_its_named_parts() {
    let bitmap = dots();
    let blob = attribute_of(&bitmap);
    let parts = attribute_parts(&blob).unwrap();
    let names: Vec<&str> = parts.iter().map(|part| part.name.as_str()).collect();
    assert_eq!(names, ["Parameter", "InitColor", "BlockSize"]);
    assert_eq!(parts[0].values[..4], [600, 300, 3, 2]);
    assert_eq!(parts[0].values.len(), 20);
    assert_eq!(parts[1].values, [20, 0, 0, 0, 4]);
    assert_eq!(parts[2].values[..3], [12, 6, 4]);
    assert_eq!(parts[2].values[3..], sizes(&bitmap));
    assert!(parts.iter().all(|part| part.rest.is_empty()));
    assert_eq!(parse_attribute(&blob), bitmap.attribute);
    assert_eq!(
        (bitmap.size(), bitmap.channels()),
        (Some([600, 300]), Some(4))
    );
    assert!(!bitmap.white());

    // Anything else is not taken for one, whatever its bytes, and is
    // kept as it is.
    assert_eq!(attribute_parts(b""), None);
    assert_eq!(attribute_parts(b"extrnlid0123456789"), None);
    assert_eq!(attribute_parts(&blob[..blob.len() - 1]), None);
    assert_eq!(attribute_parts(&[0xff; 64]), None);
    let mut unnamed = blob.clone();
    unnamed[16..20].copy_from_slice(&0_u32.to_be_bytes());
    assert_eq!(attribute_parts(&unnamed), None);
    assert_eq!(
        parse_attribute(&unnamed),
        ClipAttribute::Raw(unnamed.clone())
    );
}

/// Adler-32 the slow way, as its definition says.
fn adler(bytes: &[u8]) -> u32 {
    let (mut a, mut b) = (1_u64, 0_u64);
    for byte in bytes {
        a = (a + u64::from(*byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    u32::try_from((b << 16) | a).unwrap()
}

#[test]
fn a_block_checksum_is_adler_32_of_its_length_and_data() {
    // The sum is of the four length bytes (little-endian) and the data.
    assert_eq!(adler(b"Wikipedia"), 0x11e6_0398);
    for len in [0_usize, 1, 9, 1023, 1024, 5552, 70_000] {
        let data: Vec<u8> = (0..len).map(|i| (i * 7 + 255) as u8).collect();
        let mut whole = u32::try_from(len).unwrap().to_le_bytes().to_vec();
        whole.extend_from_slice(&data);
        assert_eq!(checksum(&data), adler(&whole), "{len} bytes");
    }
    let all_high = vec![0xff_u8; 300_000];
    let mut whole = 300_000_u32.to_le_bytes().to_vec();
    whole.extend_from_slice(&all_high);
    assert_eq!(checksum(&all_high), adler(&whole));
}

#[test]
fn a_bitmap_is_surveyed_block_by_block() {
    let bitmap = dots();
    let payload = payload_bytes(bitmap.blocks.as_ref().unwrap());
    let sizes = sizes(&bitmap);
    let survey = survey_bitmap(&payload, true);
    assert_eq!(survey.blocks.len(), 6);
    assert_eq!(survey.leftover, 0);
    for (i, block) in survey.blocks.iter().enumerate() {
        assert_eq!(block.index as usize, i);
        assert_eq!((block.raw_size, block.size), (327_680, [256, 256]));
        let has = i == 0 || i == 5;
        assert_eq!(block.compressed.is_some(), has, "block {i}");
        assert_eq!(block.inflated, has.then_some(327_680), "block {i}");
        if has {
            assert_eq!(block.compressed, Some(sizes[i] as usize));
        }
    }
    let lists: Vec<(&str, [u32; 3], &[u32])> = survey
        .lists
        .iter()
        .map(|list| (list.name.as_str(), list.head, list.values.as_slice()))
        .collect();
    // A block with data has its checksum, as Clip Studio writes it; an
    // empty one 0.
    let sums: Vec<u32> = bitmap
        .blocks
        .as_ref()
        .unwrap()
        .blocks
        .iter()
        .map(|block| block.data.as_deref().map_or(0, checksum))
        .collect();
    assert!(sums[0] != 0 && sums[5] != 0 && sums[1..5] == [0; 4]);
    assert_eq!(
        lists,
        [
            ("BlockStatus", [12, 6, 4], [1; 6].as_slice()),
            ("BlockCheckSum", [12, 6, 4], sums.as_slice()),
        ]
    );
    assert_eq!(survey_bitmap(&payload, false).blocks[0].inflated, None);

    // Cut anywhere, or not a bitmap at all: an answer, never a crash.
    for cut in (0..payload.len()).step_by(97) {
        let part = survey_bitmap(&payload[..cut], true);
        assert!(part.blocks.len() <= 6);
    }
    let junk = survey_bitmap(b"not a bitmap", true);
    assert_eq!((junk.blocks.len(), junk.leftover), (0, 12));
    let mut bad = payload.clone();
    let data = 8 + utf16(BEGIN).len() + 28;
    bad[data..data + 8].copy_from_slice(&[0xff; 8]);
    assert_eq!(survey_bitmap(&bad, true).blocks[0].inflated, None);
}

#[test]
fn a_payload_reads_back_to_the_same_bytes_whatever_it_holds() {
    let payload = payload_bytes(dots().blocks.as_ref().unwrap());
    let read = parse_payload(&payload);
    assert_eq!((read.blocks.len(), read.lists.len()), (6, 2));
    assert!(read.tail.is_empty());
    assert_eq!(payload_bytes(&read), payload);
    // Cut, flipped or junk: what does not read is kept as the tail.
    for cut in (0..payload.len()).step_by(53) {
        let part = parse_payload(&payload[..cut]);
        assert_eq!(payload_bytes(&part), &payload[..cut]);
    }
    for at in (0..payload.len()).step_by(31) {
        let mut flipped = payload.clone();
        flipped[at] ^= 0x10;
        assert_eq!(payload_bytes(&parse_payload(&flipped)), flipped);
    }
    assert_eq!(payload_bytes(&parse_payload(b"junk")), b"junk");
}

#[test]
fn pixels_pack_and_unpack_in_color_and_in_one_channel() {
    let (width, height) = (300_u32, 257_u32);
    let mut rgba = Vec::new();
    let mut values = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let alpha = if (x + y) % 3 == 0 {
                0
            } else {
                (x * 7 + y) as u8 | 1
            };
            rgba.extend_from_slice(&[x as u8, y as u8, (x ^ y) as u8, alpha]);
            values.push(if x > 280 { 255 } else { (x + 2 * y) as u8 });
        }
    }
    let color = ClipBitmap::color(width, height, &rgba);
    let back = color.decode().unwrap();
    assert_eq!((back.width, back.height, back.channels), (300, 257, 4));
    for (i, (want, got)) in rgba.chunks(4).zip(back.data.chunks(4)).enumerate() {
        if want[3] == 0 {
            assert_eq!(got, [0; 4], "pixel {i}");
        } else {
            assert_eq!(got, want, "pixel {i}");
        }
    }
    for white in [false, true] {
        let gray = ClipBitmap::gray(width, height, &values, white);
        assert_eq!((gray.channels(), gray.white()), (Some(1), white));
        let back = gray.decode().unwrap();
        assert_eq!((back.channels, back.data), (1, values.clone()));
    }
    // An all white mask has no block with data; an all clear picture
    // neither, and still has its blocks.
    let blank = ClipBitmap::gray(width, height, &vec![255; values.len()], true);
    let blocks = &blank.blocks.as_ref().unwrap().blocks;
    assert_eq!(blocks.len(), 4);
    assert!(blocks.iter().all(|block| block.data.is_none()));
    assert_eq!(blank.decode().unwrap().data, vec![255; values.len()]);
    let clear = ClipBitmap::color(4, 4, &[0; 64]);
    assert_eq!(clear.decode().unwrap().data, [0; 64]);
    // A folder's bitmap has no chunk and decodes clear.
    let empty = ClipBitmap::empty(3, 2);
    assert!(empty.blocks.is_none());
    assert_eq!(empty.decode().unwrap().data, [0; 24]);
}

#[test]
fn blocks_laid_out_a_little_differently_still_decode() {
    // Four more bytes before the end name of the first block: the
    // payload no longer parses block by block, but its pixels are read
    // as Sue's reader has always read them, and its bytes are kept.
    let bitmap = dots();
    let payload = payload_bytes(bitmap.blocks.as_ref().unwrap());
    let size = be32(&payload, 0).unwrap() as usize;
    let end_name = size - 4 - 2 * END.len();
    let mut odd = payload[..end_name].to_vec();
    odd.extend_from_slice(&[0; 4]);
    odd.extend_from_slice(&payload[end_name..]);
    odd[..4].copy_from_slice(&(size as u32 + 4).to_be_bytes());
    let blocks = parse_payload(&odd);
    assert!(blocks.blocks.is_empty());
    assert_eq!(payload_bytes(&blocks), odd);
    let read = ClipBitmap {
        blocks: Some(blocks),
        ..bitmap.clone()
    };
    assert_eq!(read.decode().unwrap(), bitmap.decode().unwrap());
    // A block that runs past the payload is refused.
    let cut = ClipBitmap {
        blocks: Some(parse_payload(&odd[..size])),
        ..bitmap
    };
    assert!(cut.decode().is_err());
}

#[test]
fn broken_blocks_are_refused_with_a_reason() {
    let mut bitmap = dots();
    let blocks = bitmap.blocks.as_mut().unwrap();
    blocks.blocks[0].data = Some(b"not zlib".to_vec());
    assert!(bitmap.decode().is_err());
    let mut short = dots();
    short.blocks.as_mut().unwrap().blocks[0].data =
        Some(miniz_oxide::deflate::compress_to_vec_zlib(&[1; 100], 3));
    assert!(short.decode().is_err());
    let raw = ClipBitmap {
        attribute: ClipAttribute::Raw(b"odd".to_vec()),
        ..dots()
    };
    assert!(raw.decode().is_err());
    let mut huge = ClipBitmap::empty(1, 1);
    if let ClipAttribute::Parts(parts) = &mut huge.attribute {
        parts[0].values[..2].copy_from_slice(&[u32::MAX, u32::MAX]);
    }
    assert!(huge.decode().is_err());
}
