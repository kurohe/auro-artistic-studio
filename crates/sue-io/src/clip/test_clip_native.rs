use super::*;

fn hex(text: &str) -> Vec<u8> {
    let text: String = text.split_whitespace().collect();
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}

/// The default gradient of the survey's `05-gradient.clip`: FF3264
/// to white, top to bottom of a 1600 by 1200 canvas.
const SURVEY_GRADIENT: &str = "0000012c 00000002 0000000d 0047007200610064006100740069006f006e0044006100740061 00000050 00000018 0000001c 00000002 00000010 00000001 00000003 ffffffff 32323232 64646464 ffffffff 00000001 00000000 00000000 ffffffff ffffffff ffffffff ffffffff 00000002 00008000 00000000 00000010 0047007200610064006100740069006f006e00530065007400740069006e0067 00000000 00000000 00000001 4059000000000000 4059000000000000 0000000000000000 4089000000000000 0000000000000000 4089000000000000 4092c00000000000 00000017 0047007200610064006100740069006f006e00530065007400740069006e006700410064006400300030003000310000 0014 00000000 00000000 00000000 00000000 00000001";

fn survey_gradient() -> ClipContent {
    ClipContent::Gradient(ClipGradient {
        shape: ClipGradientShape::Linear,
        start: [800.0, 0.0],
        end: [800.0, 1200.0],
        ratio: 1.0,
        repeat: ClipGradientRepeat::Clamp,
        stops: vec![
            ClipStop {
                at: 0.0,
                color: [255, 0x32, 0x64, 255],
            },
            ClipStop {
                at: 1.0,
                color: [255; 4],
            },
        ],
    })
}

#[test]
fn a_gradient_is_written_byte_for_byte_as_clip_studio_wrote_it() {
    let blob = gradation_info(&survey_gradient()).unwrap();
    assert_eq!(blob, hex(SURVEY_GRADIENT));
    assert_eq!(gradation_of(&blob), Some(survey_gradient()));
}

#[test]
fn a_fill_is_a_gradient_with_its_plain_color_on() {
    let fill = ClipContent::Fill(ClipFill {
        color: [255, 0x32, 0x64, 255],
    });
    let blob = gradation_info(&fill).unwrap();
    assert_eq!(blob.len(), 300);
    // The plain color part, as in the survey's `04-fill.clip`.
    assert!(blob.ends_with(&hex(
        "00000014 00000001 ffffffff 32323232 64646464 00000001"
    )));
    assert_eq!(gradation_of(&blob), Some(fill));
    // The survey's own blob reads as the gradient it is.
    let mut survey = hex(SURVEY_GRADIENT);
    let at = survey.len() - 20;
    survey[at..at + 4].copy_from_slice(&1_u32.to_be_bytes());
    survey[at + 4..at + 16].copy_from_slice(&hex("ffffffff 32323232 64646464"));
    assert_eq!(
        gradation_of(&survey),
        Some(ClipContent::Fill(ClipFill {
            color: [255, 0x32, 0x64, 255]
        }))
    );
}

#[test]
fn gradients_clip_studio_has_no_place_for_are_not_written() {
    let ClipContent::Gradient(mut gradient) = survey_gradient() else {
        unreachable!()
    };
    gradient.shape = ClipGradientShape::Circle;
    let circle = ClipContent::Gradient(gradient.clone());
    assert_eq!(clip_studio_fit(&circle), None);
    assert_eq!(gradation_info(&circle), None);
    gradient.shape = ClipGradientShape::Linear;
    gradient.repeat = ClipGradientRepeat::Repeat;
    assert_eq!(gradation_info(&ClipContent::Gradient(gradient)), None);
    // A blob with another shape switch, or broken, is not read.
    let mut other = hex(SURVEY_GRADIENT);
    let at = 4 + 4 + 30 + 4 + 80 + 4 + 32;
    other[at + 11] = 2;
    assert_eq!(gradation_of(&other), None);
    let blob = hex(SURVEY_GRADIENT);
    assert_eq!(gradation_of(&blob[..blob.len() - 1]), None);
    assert_eq!(gradation_of(&[]), None);
}

fn hello() -> ClipText {
    ClipText {
        runs: vec![ClipTextRun {
            text: "Hello".to_owned(),
            font: "Tahoma".to_owned(),
            size: 30.0,
            color: [255, 0x32, 0x64, 255],
            bold: false,
            italic: false,
        }],
        at: [1057.0, 354.0],
        frame: Some([66.0, 36.0]),
        vertical: false,
        align: ClipAlign::Start,
        line_spacing: 1.0,
    }
}

#[test]
fn a_text_is_written_record_for_record_as_clip_studio_wrote_it() {
    let blobs = text_blobs(&hello(), 72.0);
    assert_eq!(blobs.string, b"Hello");
    // The survey's text layer: 990 bytes of records, 882 of the short
    // list; the records Sue fills in from the text are the ones
    // checked here, the rest are Clip Studio's own defaults.
    assert_eq!((blobs.attributes.len(), blobs.add.len()), (990, 882));
    let records = records_of(&blobs.attributes).unwrap();
    let find = |id: u32| records.iter().find(|(found, _)| *found == id).unwrap().1;
    assert_eq!(
        find(11),
        hex("01000000 00000000 05000000 1a000000")
            .iter()
            .copied()
            .chain([0; 18])
            .collect::<Vec<u8>>()
    );
    assert_eq!(
        find(26),
        hex("01000000 00000000 05000000 10000000 0000000000005940 0000000000005940")
    );
    assert_eq!(
        find(13),
        hex("01000000 00000000 05000000 12000000 01000000 000000000000 0000000000005e40")
    );
    assert_eq!(find(31), b"Tahoma Regular");
    assert_eq!(find(32), hex("b80b0000"));
    assert_eq!(find(34), hex("ffffffff 32323232 64646464"));
    assert_eq!(find(39), hex("05000000 00000000"));
    assert_eq!(find(42), hex("21040000 62010000 63040000 86010000"));
    assert_eq!(
        find(47),
        hex("0400 3200 000000000000 0e00")
            .iter()
            .copied()
            .chain(*b"Tahoma Regular")
            .collect::<Vec<u8>>()
    );
    assert_eq!(
        find(57),
        hex("0100 0e00")
            .iter()
            .copied()
            .chain(*b"Tahoma Regular")
            .chain(hex("0600"))
            .chain(*b"Tahoma")
            .collect::<Vec<u8>>()
    );
    assert_eq!(find(63), hex("42000000 24000000"));
    assert_eq!(
        find(64),
        hex("00000000 00000000 c8190000 00000000 c8190000 100e0000 00000000 100e0000")
    );
    assert_eq!(find(71), hex("4076800000000000"));
    let add = records_of(&blobs.add[4..]).unwrap();
    assert_eq!(u32::from_le_bytes(blobs.add[..4].try_into().unwrap()), 878);
    let short = |id: u32| add.iter().find(|(found, _)| *found == id).unwrap().1;
    assert_eq!(
        short(11),
        hex("01000000 0e000000 0000000000000000000000000000")
    );
    assert_eq!(short(26), hex("01000000 04000000 00000000"));
    assert!(short(57).is_empty());
    assert_eq!(short(42), find(42));
}

#[test]
fn a_text_reads_back_as_its_words_font_size_color_and_place() {
    let mut text = hello();
    text.frame = None;
    let blobs = text_blobs(&text, 72.0);
    assert_eq!(
        text_of(&blobs.string, &blobs.attributes),
        Some(text.clone())
    );
    assert_eq!(
        clip_studio_fit(&ClipContent::Text(text.clone())),
        Some(false)
    );
    // A box, other runs or bold have no place in Clip Studio's
    // storage as Sue writes it: the text goes, they are lost.
    text.runs[0].bold = true;
    assert_eq!(
        clip_studio_fit(&ClipContent::Text(text.clone())),
        Some(true)
    );
    text.runs[0].text.clear();
    assert_eq!(clip_studio_fit(&ClipContent::Text(text)), None);
    // A face name alone gives the family.
    let records = record_bytes(&[(31, b"Noto Sans Bold".to_vec())]);
    assert_eq!(text_of(b"x", &records).unwrap().runs[0].font, "Noto Sans");
    assert_eq!(text_of(b"x", &[1, 0, 0]), None);
    assert_eq!(text_of(&[0xff], &records), None);
}

fn pen_line() -> ClipLine {
    let widths = [0.0, 0.44, 0.56, 1.0, 1.0, 0.84, 0.0];
    ClipLine {
        points: widths
            .iter()
            .enumerate()
            .map(|(i, width)| ClipPoint {
                at: [270.5 + 20.0 * i as f32, 965.25 - 3.5 * i as f32],
                pressure: 1.0,
                width: *width,
                opacity: 1.0,
                corner: false,
            })
            .collect(),
        width: 1.5,
        color: [255, 0x32, 0x64, 255],
        brush: String::new(),
        closed: false,
    }
}

#[test]
fn a_vector_stroke_is_laid_out_as_clip_studio_lays_one_out() {
    let vector = ClipVector {
        lines: vec![pen_line()],
    };
    let bytes = vector_bytes(&vector, 1);
    assert_eq!(bytes.len(), 92 + 7 * 88);
    // The header as the survey's `02-vector.clip` has it, but for the
    // count of points and the box.
    assert_eq!(
        &bytes[..24],
        hex("0000005c 0000004c 00000058 00000058 00000007 00002081").as_slice()
    );
    assert_eq!(
        &bytes[40..92],
        hex("ffffffff 32323232 64646464 ffffffff ffffffff ffffffff 3ff0000000000000 00000000 00000001 3fe8000000000000 018009cc").as_slice()
    );
    // The first point: where it is, its box, and the width factor.
    assert_eq!(
        f64::from_be_bytes(bytes[92..100].try_into().unwrap()),
        270.5
    );
    assert_eq!(be32(&bytes, 92 + 16), Some(268));
    assert_eq!(be_f32_at(&bytes, 92 + 88 + 44), Some(0.44));
    assert_eq!(vector_of(&bytes), Some(vector.clone()));
    // Two lines one after the other.
    let mut second = pen_line();
    second.color = [0, 0, 0, 128];
    second.width = 6.0;
    let two = ClipVector {
        lines: vec![pen_line(), second],
    };
    let read = vector_of(&vector_bytes(&two, 3)).unwrap();
    assert_eq!(read.lines.len(), 2);
    assert_eq!(
        (read.lines[1].width, read.lines[1].color),
        (6.0, [0, 0, 0, 128])
    );
    assert_eq!(vector_of(&bytes[..bytes.len() - 1]), None);
    assert_eq!(vector_of(&[]), Some(ClipVector::default()));
}

#[test]
fn what_clip_studio_reads_back_is_what_sue_compares() {
    let fill = ClipContent::Fill(ClipFill {
        color: [1, 2, 3, 255],
    });
    assert_eq!(as_clip_studio_reads(&fill, 72.0), Some(fill));
    let mut line = pen_line();
    line.brush = "size=3".to_owned();
    line.points[2].pressure = 0.3;
    let read =
        as_clip_studio_reads(&ClipContent::Vector(ClipVector { lines: vec![line] }), 72.0);
    let Some(ClipContent::Vector(read)) = read else {
        panic!("a vector reads back")
    };
    assert_eq!(read.lines[0].brush, "");
    assert_eq!(read.lines[0].points[2].pressure, 1.0);
    assert_eq!(column_byte(quad_column(200)), 200);
    assert_eq!(column_byte(200), 200);
}
