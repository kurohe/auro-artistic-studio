use super::*;

fn read(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

#[test]
fn movies_and_animations_read_back_frame_by_frame() {
    let frame = |shade: u8| {
        RasterTile2D::from_bytes(
            8,
            6,
            PixelFormat::Rgba8,
            [shade, shade, shade, 255].repeat(48),
        )
        .unwrap()
    };
    let mut video = MjpegAvi::new(8, 6, 10);
    for shade in [0_u8, 255] {
        video.push_frame(&frame(shade), 95).unwrap();
    }
    let (frames, fps) = decode_frames(&video.finish()).unwrap();
    assert_eq!(frames.len(), 2);
    assert!((fps - 10.0).abs() < 0.01);
    assert!(frames[1].bytes().unwrap()[0] > 200, "the white frame");
    let gif = crate::encode_gif_animation(&[frame(0), frame(255), frame(0)], 50).unwrap();
    let (frames, fps) = decode_frames(&gif).unwrap();
    assert_eq!(frames.len(), 3);
    assert!((fps - 20.0).abs() < 0.5);
    assert!(decode_frames(b"not a movie").is_err());
}

#[test]
fn frames_become_an_indexed_motion_jpeg_avi() {
    let mut video = MjpegAvi::new(32, 16, 12);
    for shade in [0_u8, 128, 255] {
        let tile = RasterTile2D::from_bytes(
            32,
            16,
            PixelFormat::Rgba8,
            [shade, shade, shade, 255].repeat(32 * 16),
        )
        .unwrap();
        video.push_frame(&tile, 80).unwrap();
    }
    let wrong = RasterTile2D::new(8, 8, PixelFormat::Rgba8).unwrap();
    assert!(
        video.push_frame(&wrong, 80).is_err(),
        "every frame the same size"
    );
    assert_eq!(video.frames(), 3);
    let bytes = video.finish();
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(read(&bytes, 4) as usize, bytes.len() - 8);
    assert_eq!(&bytes[8..12], b"AVI ");
    // The main header: frame time, frame count, size.
    let avih = bytes.windows(4).position(|tag| tag == b"avih").unwrap() + 8;
    assert_eq!(read(&bytes, avih), 1_000_000 / 12);
    assert_eq!(read(&bytes, avih + 16), 3);
    assert_eq!((read(&bytes, avih + 32), read(&bytes, avih + 36)), (32, 16));
    // The index points at each frame, a JPEG.
    let movi = bytes.windows(4).position(|tag| tag == b"movi").unwrap();
    let idx1 = bytes.windows(4).rposition(|tag| tag == b"idx1").unwrap();
    assert_eq!(read(&bytes, idx1 + 4), 3 * 16);
    for entry in 0..3 {
        let at = idx1 + 8 + entry * 16;
        assert_eq!(&bytes[at..at + 4], b"00dc");
        let frame = movi + read(&bytes, at + 8) as usize;
        assert_eq!(&bytes[frame..frame + 4], b"00dc");
        assert_eq!(
            &bytes[frame + 8..frame + 10],
            [0xFF, 0xD8],
            "a JPEG starts there"
        );
        let decoded =
            crate::decode_jpeg(&bytes[frame + 8..frame + 8 + read(&bytes, at + 12) as usize])
                .unwrap();
        assert_eq!((decoded.tile.width(), decoded.tile.height()), (32, 16));
    }
}

fn solid(width: u32, height: u32, rgba: [u8; 4]) -> RasterTile2D {
    RasterTile2D::from_bytes(
        width,
        height,
        PixelFormat::Rgba8,
        rgba.repeat((width * height) as usize),
    )
    .unwrap()
}

/// The luma, Cb and Cr of a solid picture.
fn yuv(rgba: [u8; 4]) -> (u8, u8, u8) {
    let nv12 = rgba_to_nv12(&solid(2, 2, rgba)).unwrap();
    assert_eq!(nv12.bytes.len(), 6);
    assert!(nv12.bytes[..4].iter().all(|luma| *luma == nv12.bytes[0]));
    (nv12.bytes[0], nv12.bytes[4], nv12.bytes[5])
}

#[test]
fn nv12_matches_bt709_limited_range_computed_by_hand() {
    // Y = 16 + 219 (0.2126 R + 0.7152 G + 0.0722 B) / 255,
    // Cb = 128 + 224 (B - Y') / (1.8556 * 255),
    // Cr = 128 + 224 (R - Y') / (1.5748 * 255), Y' the unscaled sum.
    assert_eq!(yuv([255, 255, 255, 255]), (235, 128, 128), "white");
    assert_eq!(yuv([0, 0, 0, 255]), (16, 128, 128), "black");
    // Red: 16 + 46.56; 128 - 25.66; 128 + 112.
    assert_eq!(yuv([255, 0, 0, 255]), (63, 102, 240), "red");
    // Green: 16 + 156.63; 128 - 86.34; 128 - 101.73.
    assert_eq!(yuv([0, 255, 0, 255]), (173, 42, 26), "green");
    // Blue: 16 + 15.81; 128 + 112; 128 - 10.27.
    assert_eq!(yuv([0, 0, 255, 255]), (32, 240, 118), "blue");
    // Mid grey 128: 16 + 109.93.
    assert_eq!(yuv([128, 128, 128, 255]), (126, 128, 128), "grey");
    // Half transparent black over white is grey 128 (127.5 rounds up).
    assert_eq!(yuv([0, 0, 0, 128]), yuv([127, 127, 127, 255]), "over white");
    assert_eq!(yuv([9, 99, 199, 0]), (235, 128, 128), "clear is white");
}

#[test]
fn nv12_planes_are_laid_out_and_odd_sizes_padded_with_the_edge() {
    // 3 by 3: a red column, a green column, a blue column; the padded
    // fourth column repeats the blue and the fourth row the third.
    let mut pixels = Vec::new();
    for _ in 0..3 {
        for color in [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]] {
            pixels.extend_from_slice(&color);
        }
    }
    let tile = RasterTile2D::from_bytes(3, 3, PixelFormat::Rgba8, pixels).unwrap();
    let nv12 = rgba_to_nv12(&tile).unwrap();
    assert_eq!((nv12.width, nv12.height), (4, 4));
    assert_eq!(nv12.bytes.len(), 16 + 8);
    for row in nv12.bytes[..16].chunks(4) {
        assert_eq!(row, [63, 173, 32, 32], "luma per column");
    }
    // The left block averages red and green (127.5, 127.5, 0); the
    // right block is all blue.
    let chroma = &nv12.bytes[16..];
    assert_eq!(chroma[..4], chroma[4..], "both chroma rows alike");
    assert_eq!(&chroma[2..4], [240, 118], "blue block");
    // (128,128,0) by hand: Cb 128 - 224 * 0.9278 * 128 / (1.8556 * 255)
    // = 71.8; Cr 128 + 224 * 0.0722 * 128 / (1.5748 * 255) = 133.2.
    let (cb, cr) = (chroma[0], chroma[1]);
    assert!((71..=72).contains(&cb), "{cb}");
    assert!((133..=134).contains(&cr), "{cr}");
    // Wrong lengths and sizes are refused, never a panic.
    let mut out = Vec::new();
    assert_eq!(
        rgba_to_nv12_into(&[0; 15], 2, 2, 2, 2, &mut out),
        Err(MovieError::NoPixels)
    );
    assert_eq!(
        rgba_to_nv12_into(&[0; 16], 2, 2, 3, 2, &mut out),
        Err(MovieError::BadSize)
    );
    assert_eq!(
        rgba_to_nv12_into(&[0; 16], 2, 2, 4, 2, &mut out),
        Err(MovieError::BadSize)
    );
    assert_eq!(
        rgba_to_nv12_into(&[], 0, 0, 0, 0, &mut out),
        Err(MovieError::BadSize)
    );
    let float = RasterTile2D::new(2, 2, PixelFormat::RgbaF32).unwrap();
    assert_eq!(rgba_to_nv12(&float), Err(MovieError::NoPixels));
}

#[test]
fn movie_settings_pad_time_and_check() {
    let mut settings = MovieSettings::new(1921, 1081, 24);
    assert_eq!(settings.encoded_size(MovieFormat::Mp4H264), (1922, 1082));
    assert_eq!(settings.encoded_size(MovieFormat::MjpegAvi), (1921, 1081));
    assert!(settings.is_padded(MovieFormat::Mp4H264));
    assert!(!settings.is_padded(MovieFormat::MjpegAvi));
    assert_eq!(settings.frame_time(24), TICKS_PER_SECOND);
    assert_eq!(settings.frame_time(1), 416_666);
    settings.rate = (30_000, 1001);
    assert_eq!(settings.frame_time(1), 333_666);
    assert_eq!(settings.frame_time(30_000), 1001 * TICKS_PER_SECOND);
    assert!(settings.check(MovieFormat::Mp4H264).is_ok());
    settings.rate = (0, 1);
    assert_eq!(
        settings.check(MovieFormat::Mp4H264),
        Err(MovieError::BadRate)
    );
    settings.rate = (24, 1);
    settings.sound = Some(MovieSound {
        rate: 48_000,
        channels: 2,
    });
    assert!(settings.check(MovieFormat::Mp4H264).is_ok());
    assert_eq!(
        settings.check(MovieFormat::MjpegAvi),
        Err(MovieError::NoSoundTrack)
    );
    settings.sound = Some(MovieSound {
        rate: 48_000,
        channels: 6,
    });
    assert_eq!(
        settings.check(MovieFormat::Mp4H264),
        Err(MovieError::BadSound)
    );
    settings.sound = Some(MovieSound {
        rate: 22_050,
        channels: 2,
    });
    assert_eq!(
        settings.check(MovieFormat::Mp4H264),
        Err(MovieError::BadSound)
    );
    for (width, height) in [(4096, 4096), (7680, 4320), (4098, 1000)] {
        let huge = MovieSettings::new(width, height, 24);
        assert_eq!(huge.check(MovieFormat::Mp4H264), Err(MovieError::BadSize));
    }
    for (width, height) in [(3840, 2160), (4096, 2304), (2304, 4096), (34, 34)] {
        let fits = MovieSettings::new(width, height, 24);
        assert!(
            fits.check(MovieFormat::Mp4H264).is_ok(),
            "{width} by {height}"
        );
    }
    let tiny = MovieSettings::new(16, 16, 24);
    assert_eq!(tiny.check(MovieFormat::Mp4H264), Err(MovieError::BadSize));
    assert!(tiny.check(MovieFormat::MjpegAvi).is_ok());
}

#[test]
fn format_and_quality_names_are_stable() {
    // Saved in settings and presets: never renamed (rule 4).
    let ids: Vec<_> = MovieFormat::ALL.iter().map(|format| format.id()).collect();
    assert_eq!(ids, ["mp4-h264", "avi-mjpeg"]);
    let ids: Vec<_> = MovieQuality::ALL
        .iter()
        .map(|quality| quality.id())
        .collect();
    assert_eq!(ids, ["small", "normal", "high"]);
    for format in MovieFormat::ALL {
        assert_eq!(MovieFormat::from_id(format.id()), Some(format));
    }
    for quality in MovieQuality::ALL {
        assert_eq!(MovieQuality::from_id(quality.id()), Some(quality));
    }
    assert_eq!(MovieFormat::from_id("mov"), None);
    assert_eq!(MovieFormat::Mp4H264.extension(), "mp4");
    assert!(MovieFormat::Mp4H264.carries_sound());
    assert!(!MovieFormat::MjpegAvi.carries_sound());
    // Higher quality never squeezes harder.
    for pair in MovieQuality::ALL.windows(2) {
        assert!(pair[0].h264_quality() < pair[1].h264_quality());
        assert!(pair[0].jpeg_quality() < pair[1].jpeg_quality());
    }
}

#[test]
fn motion_jpeg_avi_is_one_movie_sink() {
    let mut settings = MovieSettings::new(16, 8, 12);
    settings.rate = (25, 2);
    let mut sink: Box<dyn MovieSink> = Box::new(MjpegAvi::sink(settings).unwrap());
    assert_eq!(sink.format(), MovieFormat::MjpegAvi);
    assert_eq!(sink.settings(), &settings);
    assert_eq!(
        sink.push_frame(&solid(8, 8, [0, 0, 0, 255])),
        Err(MovieError::WrongSize)
    );
    assert_eq!(sink.push_sound(&[0.0; 4]), Err(MovieError::NoSoundTrack));
    for shade in [0_u8, 255] {
        sink.push_frame(&solid(16, 8, [shade, shade, shade, 255]))
            .unwrap();
    }
    assert_eq!(sink.frames(), 2);
    let bytes = sink.finish().unwrap();
    let (frames, fps) = decode_frames(&bytes).unwrap();
    assert_eq!(frames.len(), 2);
    assert!((fps - 12.5).abs() < 0.01, "{fps}");
    let empty: Box<dyn MovieSink> = Box::new(MjpegAvi::sink(settings).unwrap());
    assert_eq!(empty.finish(), Err(MovieError::NoFrames));
    settings.sound = Some(MovieSound {
        rate: 48_000,
        channels: 2,
    });
    assert_eq!(
        MjpegAvi::sink(settings).err(),
        Some(MovieError::NoSoundTrack)
    );
    // The sink writes what the plain writer writes.
    let mut plain = MjpegAvi::new(16, 8, 12);
    plain
        .push_frame(
            &solid(16, 8, [9, 9, 9, 255]),
            MovieQuality::Normal.jpeg_quality(),
        )
        .unwrap();
    let mut sink: Box<dyn MovieSink> =
        Box::new(MjpegAvi::sink(MovieSettings::new(16, 8, 12)).unwrap());
    sink.push_frame(&solid(16, 8, [9, 9, 9, 255])).unwrap();
    assert_eq!(sink.finish().unwrap(), plain.finish());
}

fn mp4_box(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = ((body.len() + 8) as u32).to_be_bytes().to_vec();
    out.extend_from_slice(kind);
    out.extend_from_slice(body);
    out
}

/// An MP4 shaped like Media Foundation's: ftyp, mdat, then moov whose
/// one track's chunk offsets point at the two chunks in mdat.
fn index_last() -> (Vec<u8>, [&'static [u8]; 2]) {
    let chunks: [&[u8]; 2] = [b"FIRST-CHUNK", b"SECOND"];
    let ftyp = mp4_box(b"ftyp", b"isom\0\0\0\0isomavc1");
    let mdat_start = ftyp.len() + 8;
    let offsets = [mdat_start, mdat_start + chunks[0].len()];
    let mut stco = vec![0, 0, 0, 0, 0, 0, 0, 2];
    for offset in offsets {
        stco.extend_from_slice(&(offset as u32).to_be_bytes());
    }
    let stbl = mp4_box(b"stbl", &mp4_box(b"stco", &stco));
    let trak = mp4_box(b"trak", &mp4_box(b"mdia", &mp4_box(b"minf", &stbl)));
    let moov = mp4_box(b"moov", &[mp4_box(b"mvhd", &[0; 12]), trak].concat());
    let mdat = mp4_box(b"mdat", &chunks.concat());
    ([ftyp, mdat, moov].concat(), chunks)
}

#[test]
fn the_mp4_index_moves_first_with_its_offsets() {
    let (file, chunks) = index_last();
    let moved = mp4_index_first(&file).unwrap();
    assert_eq!(moved.len(), file.len());
    let tags: Vec<_> = mp4_boxes(&moved)
        .unwrap()
        .iter()
        .map(|found| found.kind)
        .collect();
    assert_eq!(tags, [*b"ftyp", *b"moov", *b"mdat"]);
    // Each offset still points at its chunk.
    let stco = moved.windows(4).position(|tag| tag == b"stco").unwrap() + 4;
    for (entry, chunk) in chunks.iter().enumerate() {
        let at = stco + 8 + entry * 4;
        let offset = u32::from_be_bytes(moved[at..at + 4].try_into().unwrap()) as usize;
        assert_eq!(&moved[offset..offset + chunk.len()], *chunk);
    }
    // Already first: unchanged. Moving twice changes nothing more.
    assert_eq!(mp4_index_first(&moved).unwrap(), moved);
    // Not an MP4, or cut short: an error, never a panic.
    assert!(mp4_index_first(b"not an mp4 file").is_err());
    assert!(mp4_index_first(&file[..file.len() - 3]).is_err());
    let no_index = [mp4_box(b"ftyp", b"isom"), mp4_box(b"mdat", b"x")].concat();
    assert!(mp4_index_first(&no_index).is_err());
}

/// A track as Media Foundation writes one: `tkhd` (version 0, length
/// `duration`), then `mdia`, `minf`, `stbl` with `stts` (three samples
/// 1000 apart), `ctts` (`offsets`) and `stco` (`chunk`).
fn track(duration: u32, offsets: [u32; 3], chunk: u32) -> Vec<u8> {
    let mut tkhd = vec![0_u8; 20];
    tkhd.extend_from_slice(&duration.to_be_bytes());
    tkhd.extend_from_slice(&[0; 60]);
    let stts = [0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 3, 0, 0, 0x03, 0xE8];
    let mut ctts = vec![0, 0, 0, 0, 0, 0, 0, 3];
    for offset in offsets {
        ctts.extend_from_slice(&1_u32.to_be_bytes());
        ctts.extend_from_slice(&offset.to_be_bytes());
    }
    let mut stco = vec![0, 0, 0, 0, 0, 0, 0, 1];
    stco.extend_from_slice(&chunk.to_be_bytes());
    let stbl = mp4_box(
        b"stbl",
        &[
            mp4_box(b"stts", &stts),
            mp4_box(b"ctts", &ctts),
            mp4_box(b"stco", &stco),
        ]
        .concat(),
    );
    let mdia = mp4_box(b"mdia", &mp4_box(b"minf", &stbl));
    mp4_box(b"trak", &[mp4_box(b"tkhd", &tkhd), mdia].concat())
}

#[test]
fn b_frames_get_an_edit_list_so_pictures_start_with_the_sound() {
    // Pictures shown at 1000, 4000 and 2000 (B frames): the first
    // shown is at 1000, one frame late without an edit list. Sound
    // shown as decoded (offsets of zero) needs none.
    let chunks: [&[u8]; 2] = [b"PICTURES", b"SOUND"];
    let ftyp = mp4_box(b"ftyp", b"isom\0\0\0\0isomavc1");
    let mdat_start = (ftyp.len() + 8) as u32;
    let video = track(3000, [1000, 3000, 0], mdat_start);
    let sound = track(3000, [0, 0, 0], mdat_start + chunks[0].len() as u32);
    let moov = mp4_box(
        b"moov",
        &[mp4_box(b"mvhd", &[0; 12]), video, sound].concat(),
    );
    let mdat = mp4_box(b"mdat", &chunks.concat());
    let file = [ftyp, mdat, moov].concat();
    let moved = mp4_index_first(&file).unwrap();
    assert_eq!(moved.len(), file.len() + 36, "one edts of 36 bytes");
    let tags: Vec<_> = mp4_boxes(&moved).unwrap().iter().map(|b| b.kind).collect();
    assert_eq!(tags, [*b"ftyp", *b"moov", *b"mdat"]);
    // One edit list: the whole length, starting at the first shown
    // picture, at normal speed.
    let elsts: Vec<_> = moved
        .windows(4)
        .enumerate()
        .filter(|(_, tag)| *tag == b"elst")
        .map(|(at, _)| at + 4)
        .collect();
    assert_eq!(elsts.len(), 1, "only the picture track needs one");
    let elst = &moved[elsts[0]..elsts[0] + 20];
    assert_eq!(elst[..8], [0, 0, 0, 0, 0, 0, 0, 1]);
    assert_eq!(read_be(elst, 8), 3000, "the track's length");
    assert_eq!(read_be(elst, 12), 1000, "starts at the first shown");
    assert_eq!(read_be(elst, 16), 0x0001_0000, "normal speed");
    // It sits right after tkhd, and each offset still finds its chunk.
    let edts = moved.windows(4).position(|tag| tag == b"edts").unwrap();
    let tkhd = moved.windows(4).position(|tag| tag == b"tkhd").unwrap();
    assert_eq!(tkhd + 4 + 84, edts - 4);
    let stcos: Vec<_> = moved
        .windows(4)
        .enumerate()
        .filter(|(_, tag)| *tag == b"stco")
        .map(|(at, _)| at + 4)
        .collect();
    for (stco, chunk) in stcos.iter().zip(chunks) {
        let offset = read_be(&moved, stco + 8) as usize;
        assert_eq!(&moved[offset..offset + chunk.len()], chunk);
    }
    // A second pass changes nothing.
    assert_eq!(mp4_index_first(&moved).unwrap(), moved);
}

fn read_be(bytes: &[u8], at: usize) -> u32 {
    u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap())
}
