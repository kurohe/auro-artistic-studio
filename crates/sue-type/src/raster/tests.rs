use super::*;

fn spec(text: &str, vertical: bool) -> TextSpec<'_> {
    TextSpec {
        text,
        font: "",
        size: 32.0,
        rgb: [0, 0, 0],
        at: [10.0, 10.0],
        center: false,
        vertical,
        tracking: 0.0,
        leading: 0.0,
        justify: Justify::Start,
        path: &[],
        ruby: &[],
        style: TextStyle::default(),
    }
}

/// The ink a spec lays on a 400 by 120 page: its coverage, and the
/// rows and columns that hold any.
fn inked(spec: &TextSpec<'_>) -> (u64, Vec<u32>, Vec<u32>) {
    let (width, height) = (400, 120);
    let mut pixels = vec![0; (width * height * 4) as usize];
    draw_text(&mut pixels, width, height, spec);
    let mut rows = Vec::new();
    let mut columns = Vec::new();
    let mut total = 0;
    for y in 0..height {
        for x in 0..width {
            let alpha = pixels[((y * width + x) * 4 + 3) as usize];
            if alpha > 0 {
                total += u64::from(alpha);
                rows.push(y);
                columns.push(x);
            }
        }
    }
    rows.sort_unstable();
    rows.dedup();
    columns.sort_unstable();
    columns.dedup();
    (total, rows, columns)
}

#[test]
fn styles_make_words_heavier_slanted_underlined_and_struck() {
    let plain = spec("Hello", false);
    let (ink, rows, _) = inked(&plain);
    assert!(ink > 0);
    let styled = |style: TextStyle| TextSpec { style, ..plain };
    // Bold: more ink.
    let (bold, bold_rows, _) = inked(&styled(TextStyle {
        bold: true,
        ..TextStyle::default()
    }));
    assert!(bold > ink * 11 / 10, "heavier: {bold} against {ink}");
    // Grown by a few pixels at most, up as well as across.
    let (top, bold_top) = (*rows.first().unwrap(), *bold_rows.first().unwrap());
    assert!(bold_top <= top && top - bold_top <= 2, "{bold_top} {top}");
    // Italic: the tops lean right, so the ink reaches further right.
    let (_, _, upright) = inked(&plain);
    let (_, _, leaning) = inked(&styled(TextStyle {
        italic: true,
        ..TextStyle::default()
    }));
    assert!(leaning.last() > upright.last(), "slanted");
    // Underline: ink below the lowest row the letters reach.
    let (_, under_rows, _) = inked(&styled(TextStyle {
        underline: true,
        ..TextStyle::default()
    }));
    assert!(under_rows.last() > rows.last(), "a line under the words");
    // Strike through: more ink, within the letters' rows.
    let (struck, struck_rows, _) = inked(&styled(TextStyle {
        strike: true,
        ..TextStyle::default()
    }));
    assert!(struck > ink, "a line through the words");
    assert_eq!(struck_rows.last(), rows.last());
    // Columns take them too.
    let column = spec("Hi", true);
    let (column_ink, _, _) = inked(&column);
    let (column_lined, _, _) = inked(&TextSpec {
        style: TextStyle {
            underline: true,
            ..TextStyle::default()
        },
        ..column
    });
    assert!(column_lined > column_ink);
}

#[test]
fn an_underline_is_one_even_line_and_a_made_bold_thickens_bars_too() {
    // The underline's middle row is solid from end to end: no faint
    // seams where one letter's piece of it met the next one's.
    let (width, height) = (400_u32, 120_u32);
    let words = TextSpec {
        style: TextStyle {
            underline: true,
            ..TextStyle::default()
        },
        ..spec("Bold words", false)
    };
    let mut lined = vec![0; (width * height * 4) as usize];
    draw_text(&mut lined, width, height, &words);
    let mut plain = vec![0; (width * height * 4) as usize];
    draw_text(&mut plain, width, height, &spec("Bold words", false));
    let alpha = |pixels: &[u8], x: u32, y: u32| pixels[((y * width + x) * 4 + 3) as usize];
    // The row with the most ink the plain words do not have.
    let row = (0..height)
        .max_by_key(|&y| {
            (0..width)
                .filter(|&x| alpha(&lined, x, y) > 0 && alpha(&plain, x, y) == 0)
                .count()
        })
        .unwrap();
    let inked: Vec<u32> = (0..width).filter(|&x| alpha(&lined, x, row) > 0).collect();
    let (first, last) = (inked[0], *inked.last().unwrap());
    let even = alpha(&lined, (first + last) / 2, row);
    assert!(even > 100, "{even}");
    for x in first + 2..last - 1 {
        let at = alpha(&lined, x, row);
        assert!(
            at.abs_diff(even) <= 2,
            "a seam at {x} of {first}..{last}: {at} against {even}"
        );
    }
    // A made bold grows level strokes as well as upright ones: the
    // letters reach higher than plain ones.
    let top = |pixels: &[u8]| {
        (0..height)
            .find(|&y| (0..width).any(|x| alpha(pixels, x, y) > 64))
            .unwrap()
    };
    let mut bold = vec![0; (width * height * 4) as usize];
    draw_text(
        &mut bold,
        width,
        height,
        &TextSpec {
            style: TextStyle {
                bold: true,
                ..TextStyle::default()
            },
            ..spec("Bold words", false)
        },
    );
    assert!(top(&bold) < top(&plain), "{} {}", top(&bold), top(&plain));
}

#[test]
fn ruby_sits_over_its_words_across_and_beside_them_in_columns() {
    let ruby = [Ruby {
        range: 0..2,
        text: "abc".to_owned(),
    }];
    for vertical in [false, true] {
        let words = TextSpec {
            at: [120.0, 60.0],
            ..spec("MMMM", vertical)
        };
        let (mut plain, mut read) = (vec![0u8; 240 * 240 * 4], vec![0u8; 240 * 240 * 4]);
        let Some(alone) = draw_text(&mut plain, 240, 240, &words) else {
            return;
        };
        let with = draw_text(
            &mut read,
            240,
            240,
            &TextSpec {
                ruby: &ruby,
                ..words
            },
        )
        .unwrap();
        if vertical {
            assert!(
                with[2] > alone[2] + 4.0,
                "beside the column: {alone:?} {with:?}"
            );
        } else {
            assert!(
                with[1] < alone[1] - 4.0,
                "over the line: {alone:?} {with:?}"
            );
        }
        // A reading over characters that are not there draws nothing.
        let mut none = vec![0u8; 240 * 240 * 4];
        let far = [Ruby {
            range: 10..12,
            text: "x".to_owned(),
        }];
        assert_eq!(
            draw_text(
                &mut none,
                240,
                240,
                &TextSpec {
                    ruby: &far,
                    ..words
                }
            ),
            Some(alone)
        );
    }
}

#[test]
fn text_fills_its_glyphs_smoothly_across_and_down() {
    let (width, height) = (200, 200);
    let mut pixels = vec![0; (width * height * 4) as usize];
    let [x0, y0, x1, y1] =
        draw_text(&mut pixels, width, height, &spec("Hello", false)).expect("drawn");
    assert!(x1 - x0 > y1 - y0, "a line is wider than tall");
    assert!(x0 >= 9.0 && y0 >= 10.0 && y1 < 60.0);
    let alphas: Vec<u8> = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .map(|pixel| pixel[3])
        .collect();
    assert!(
        alphas.iter().filter(|alpha| **alpha == 255).count() > 100,
        "solid strokes"
    );
    assert!(
        alphas.iter().any(|alpha| (1..255).contains(alpha)),
        "smooth edges"
    );
    // The H's left stem is solid in its middle, and its middle is open above the bar.
    // Columns down: the same letters stand taller than wide.
    let mut column = vec![0; (width * height * 4) as usize];
    let [x0, y0, x1, y1] = draw_text(
        &mut column,
        width,
        height,
        &TextSpec {
            at: [190.0, 10.0],
            ..spec("Hey", true)
        },
    )
    .expect("drawn");
    assert!(y1 - y0 > x1 - x0);
    assert!(x1 <= 190.5, "from the right");
    // Centered text sits around its point.
    let mut centered = vec![0; (width * height * 4) as usize];
    let [x0, _, x1, _] = draw_text(
        &mut centered,
        width,
        height,
        &TextSpec {
            at: [100.0, 100.0],
            center: true,
            ..spec("Hi", false)
        },
    )
    .expect("drawn");
    assert!(((x0 + x1) / 2.0 - 100.0).abs() < 6.0);
}

#[test]
fn carets_stand_between_the_letters_and_on_each_line() {
    let slots = caret_slots(&spec(
        "Hi
yo", false,
    ));
    // Three places on each line, the break counted once.
    assert_eq!(slots.len(), 6);
    assert_eq!(slots[0].top, [10.0, 10.0]);
    assert!(slots[1].top[0] > slots[0].top[0]);
    assert!(
        slots[3].top[1] > slots[0].top[1],
        "the second line is lower"
    );
    assert_eq!(slots[3].top[0], 10.0, "and starts at the left again");
    assert!(slots.iter().enumerate().all(|(n, slot)| slot.index == n));
    let down = caret_slots(&spec("ab", true));
    assert!(down[1].top[1] > down[0].top[1], "columns go down");
}

#[test]
fn spacing_and_justification_move_letters_and_lines() {
    let plain = spec(
        "ab
abcd", false,
    );
    let slots = caret_slots(&plain);
    let wider = caret_slots(&TextSpec {
        tracking: 0.5,
        ..plain
    });
    // Letters further apart: "b" starts 16 pixels later.
    assert!((wider[1].top[0] - slots[1].top[0] - 16.0).abs() < 0.01);
    let taller = caret_slots(&TextSpec {
        leading: 2.0,
        ..plain
    });
    assert!(taller[3].top[1] - plain.at[1] > (slots[3].top[1] - plain.at[1]) * 1.9);
    // Ends together: the short line moves right, the long one stays.
    let right = caret_slots(&TextSpec {
        justify: Justify::End,
        ..plain
    });
    assert!(right[0].top[0] > slots[0].top[0]);
    assert_eq!(right[3].top[0], slots[3].top[0]);
    assert!(
        (right[2].top[0] - right[7].top[0]).abs() < 0.01,
        "the ends line up"
    );
    let mut pixels = vec![0; 200 * 200 * 4];
    assert!(
        draw_text(
            &mut pixels,
            200,
            200,
            &TextSpec {
                tracking: 0.5,
                ..plain
            }
        )
        .is_some()
    );
}

#[test]
fn words_follow_a_curve_turned_with_it() {
    // Down the page: the words go down, so their carets lie across.
    let down = [[50.0, 10.0], [50.0, 190.0]];
    let on_path = TextSpec {
        path: &down,
        ..spec("Hey", false)
    };
    let slots = caret_slots(&on_path);
    assert_eq!(slots.len(), 4);
    assert!(slots[1].top[1] > slots[0].top[1], "along the path");
    assert!(
        (slots[1].top[0] - slots[1].bottom[0]).abs() > 20.0,
        "turned across it"
    );
    let mut pixels = vec![0; 200 * 200 * 4];
    let [x0, y0, x1, y1] = draw_text(&mut pixels, 200, 200, &on_path).expect("drawn");
    assert!(y1 - y0 > x1 - x0, "the line runs down the page");
    // An arc: the middle letter sits on the arc's top.
    let arc: Vec<[f32; 2]> = (0..=40)
        .map(|step| {
            let angle = std::f32::consts::PI * (1.0 + step as f32 / 40.0);
            [100.0 + 80.0 * angle.cos(), 150.0 + 80.0 * angle.sin()]
        })
        .collect();
    let centered = TextSpec {
        path: &arc,
        justify: Justify::Middle,
        ..spec("abc", false)
    };
    let middle = caret_slots(&centered)[1];
    assert!(middle.bottom[1] < 90.0, "up on the arc: {middle:?}");
}
