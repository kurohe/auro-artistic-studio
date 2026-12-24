use super::*;

#[test]
fn watercolor_edges_darken_inside_and_lines_trace_shapes() {
    // A filled square from 10 to 30.
    let inside = |x: i64, y: i64| (10..30).contains(&x) && (10..30).contains(&y);
    // The watercolor edge fades in from the outside.
    let rim = Edge::fading(
        |x, y| if inside(x, y) { 0.0 } else { 1.0 },
        [0, 0, 40, 40],
        4.0,
    );
    assert!(rim.at(10, 20) > 0.5, "the edge itself");
    assert!(
        rim.at(12, 20) > 0.0 && rim.at(12, 20) < rim.at(10, 20),
        "fading in"
    );
    assert_eq!(rim.at(20, 20), 0.0, "the middle keeps its color");
    // Extracted lines follow the square's outline, not its middle.
    let lines = Lines::build(
        |x, y| {
            if inside(x, y) {
                [0.8, 0.2, 0.2, 1.0]
            } else {
                [0.0, 0.0, 0.0, 0.0]
            }
        },
        [0, 0, 40, 40],
        0.1,
        1.0,
    );
    assert!(
        lines.at(10, 20) > 0.5 || lines.at(9, 20) > 0.5,
        "the outline"
    );
    assert_eq!(lines.at(20, 20), 0.0, "no line in the middle");
    assert_eq!(lines.at(2, 2), 0.0, "none outside");
    let effects = Effects {
        watercolor: Some((4.0, 0.5)),
        ..Effects::default()
    };
    assert!(!effects.is_plain() && effects.needs_area());
}

#[test]
fn borders_grow_round_the_layer_and_effects_recolor_it() {
    // A 4 by 4 square at (10, 10): a 3 pixel border round it.
    let alpha = |x: i64, y: i64| {
        if (10..14).contains(&x) && (10..14).contains(&y) {
            1.0
        } else {
            0.0
        }
    };
    let edge = Edge::build(alpha, [0, 0, 30, 30], 3.0);
    assert_eq!(edge.at(12, 12), 1.0, "under the layer");
    assert_eq!(edge.at(8, 12), 1.0, "two pixels out");
    assert!(edge.at(7, 12) < 1.0 && edge.at(7, 12) > 0.0, "the soft rim");
    assert_eq!(edge.at(6, 12), 0.0);
    assert_eq!(edge.at(3, 12), 0.0, "past the border");
    assert_eq!(edge.at(40, 40), 0.0);
    // Diagonal: round, not square.
    assert!(edge.at(7, 7) < edge.at(8, 12));
    // A part of a picture sees the layer outside it too.
    let part = Edge::build(alpha, [15, 10, 20, 14], 3.0);
    assert_eq!(part.at(15, 12), 1.0);
    assert_eq!(part.at(19, 12), 0.0);

    let mut effects = Effects::default();
    assert!(effects.is_plain());
    effects.expression = 1;
    let gray = effects.apply([1.0, 0.0, 0.0, 1.0], 0, 0);
    assert!((gray[0] - 0.2126).abs() < 1e-4 && gray[0] == gray[2]);
    effects.expression = 2;
    assert_eq!(
        effects.apply([0.3, 0.3, 0.3, 0.5], 0, 0),
        [0.0, 0.0, 0.0, 0.5]
    );
    assert_eq!(
        effects.apply([0.8, 0.8, 0.8, 1.0], 0, 0),
        [1.0, 1.0, 1.0, 1.0]
    );
    effects.expression = 0;
    effects.color = Some([0.0, 0.0, 1.0]);
    assert_eq!(
        effects.apply([1.0, 1.0, 0.0, 0.7], 0, 0),
        [0.0, 0.0, 1.0, 0.7]
    );
    // Tone: a 50% gray becomes dots covering about half.
    let tone = Effects {
        tone: Some((8.0, std::f32::consts::FRAC_PI_4)),
        ..Effects::default()
    };
    let mut sum = 0.0;
    for y in 0..64 {
        for x in 0..64 {
            sum += tone.apply([0.5, 0.5, 0.5, 1.0], x, y)[3];
        }
    }
    let share = sum / 4096.0;
    assert!((share - 0.5).abs() < 0.06, "{share}");
}

#[test]
fn ellipse_heart_and_flower_tones_cover_their_density_in_their_own_shapes() {
    // Full guide 00:10:49: the other dot shapes. Each covers about as
    // much as its gray asks, and each looks unlike every other.
    let look = |shape: u8, gray: f32| -> Vec<f32> {
        let effects = Effects {
            tone: Some((16.0, 0.0)),
            tone_shape: shape,
            ..Effects::default()
        };
        (0..64)
            .flat_map(|y| (0..64).map(move |x| (x, y)))
            .map(|(x, y)| effects.apply([gray, gray, gray, 1.0], x, y)[3])
            .collect()
    };
    for shape in [TONE_ELLIPSE, TONE_HEART, TONE_FLOWER] {
        for gray in [0.8_f32, 0.6, 0.3] {
            let share = look(shape, gray).iter().sum::<f32>() / 4096.0;
            assert!(
                (share - (1.0 - gray)).abs() < 0.08,
                "{shape} at {gray}: {share}"
            );
        }
        for other in 0..TONE_SHAPES.len() as u8 {
            if other != shape && other != TONE_NOISE {
                assert_ne!(look(shape, 0.7), look(other, 0.7), "{shape} and {other}");
            }
        }
    }
    // A heart's notch is up: its top row is thinner than its bottom.
    let heart = Effects {
        tone: Some((40.0, 0.0)),
        tone_shape: TONE_HEART,
        ..Effects::default()
    };
    let row = |heart: &Effects, y: u32| -> f32 {
        (0..40)
            .map(|x| heart.apply([0.75, 0.75, 0.75, 1.0], x, y)[3])
            .sum()
    };
    // Its point reaches farther down than its lobes reach up.
    let heart = Effects {
        tone_dot: [20.0, 20.0],
        ..heart
    };
    let inked: Vec<u32> = (0..40).filter(|y| row(&heart, *y) > 0.5).collect();
    let (top, bottom) = (inked[0], inked[inked.len() - 1]);
    assert!(bottom - 20 > 20 - top + 2, "{top} {bottom}");
    // And its notch: the middle of its top row is clear.
    assert!(heart.apply([0.75, 0.75, 0.75, 1.0], 20, top + 1)[3] < 0.5);
}

#[test]
fn noise_size_makes_grains_and_the_factor_softens_them() {
    // Full guide 00:13:54: Noise with its size and factor.
    let look = |size: f32, factor: f32| -> Vec<f32> {
        let effects = Effects {
            tone: Some((8.0, 0.0)),
            tone_shape: TONE_NOISE,
            noise: [size, factor],
            ..Effects::default()
        };
        (0..64)
            .flat_map(|y| (0..64).map(move |x| (x, y)))
            .map(|(x, y)| effects.apply([0.5, 0.5, 0.5, 1.0], x, y)[3])
            .collect()
    };
    // Neighbours agree more often in big grains than in single pixels.
    let same = |cover: &[f32]| {
        (0..64 * 64 - 1)
            .filter(|i| i % 64 != 63 && cover[*i] == cover[i + 1])
            .count()
    };
    let fine = look(1.0, 1.0);
    let coarse = look(6.0, 1.0);
    assert!(
        same(&coarse) > same(&fine) + 800,
        "{} {}",
        same(&coarse),
        same(&fine)
    );
    for cover in [&fine, &coarse] {
        let share = cover.iter().sum::<f32>() / 4096.0;
        assert!((share - 0.5).abs() < 0.1, "{share}");
    }
    // No factor: an even veil of the density.
    assert!(look(6.0, 0.0).iter().all(|c| (c - 0.5).abs() < 1e-4));
    let half = look(6.0, 0.5);
    assert!(
        half.iter()
            .all(|c| (c - 0.25).abs() < 1e-4 || (c - 0.75).abs() < 1e-4)
    );
}

#[test]
fn a_star_tone_draws_dots_of_its_own_shape() {
    // Full guide 00:13:41: a star among the dot shapes. Its dots are
    // none of the other shapes, a star with a point up is not the
    // same turned upside down, and its points are never cut off at
    // the cell's edge.
    let look = |shape: u8, gray: f32| -> Vec<f32> {
        let effects = Effects {
            tone: Some((16.0, 0.0)),
            tone_shape: shape,
            ..Effects::default()
        };
        (0..64)
            .flat_map(|y| (0..64).map(move |x| (x, y)))
            .map(|(x, y)| effects.apply([gray, gray, gray, 1.0], x, y)[3])
            .collect()
    };
    let star = look(TONE_STAR, 0.7);
    assert!(star.iter().any(|cover| *cover > 0.5), "the star draws");
    for other in 0..TONE_STAR {
        assert_ne!(
            look(other, 0.7),
            star,
            "{}",
            TONE_SHAPES[usize::from(other)]
        );
    }
    let at = |x: usize, y: usize| star[y * 64 + x];
    let flipped = (0..64).all(|y| (0..64).all(|x| (at(x, y) - at(x, 63 - y)).abs() < 1e-3));
    assert!(!flipped, "a point up is not a point down");
    let mirrored = (0..64).all(|y| (0..64).all(|x| (at(x, y) - at(63 - x, y)).abs() < 1e-3));
    assert!(mirrored, "the star stands upright");
    // Its area follows the density, light and dark alike.
    for gray in [0.85, 0.7, 0.3, 0.15] {
        let covered = look(TONE_STAR, gray).iter().sum::<f32>() / (64.0 * 64.0);
        assert!((covered - (1.0 - gray)).abs() < 0.04, "{gray}: {covered}");
    }
    // Near half the points reach past the cell, and the cell's edge
    // does not cut them: on the line between two cells the stars
    // still ink where their points cross it.
    let half = look(TONE_STAR, 0.55);
    let edge: f32 = (0..64).map(|y| half[y * 64 + 8]).sum();
    assert!(edge > 1.0, "{edge}");
}

#[test]
fn tones_take_shapes_steps_and_the_opacity_as_density() {
    let share = |effects: &Effects, rgba: [f32; 4]| {
        let mut sum = 0.0;
        for y in 0..96 {
            for x in 0..96 {
                sum += effects.apply(rgba, x, y)[3];
            }
        }
        sum / (96.0 * 96.0)
    };
    let gray = [0.5, 0.5, 0.5, 1.0];
    // Every shape covers about as much as the gray is dark.
    for shape in 0..TONE_SHAPES.len() as u8 {
        let effects = Effects {
            tone: Some((8.0, 0.4)),
            tone_shape: shape,
            ..Effects::default()
        };
        let covered = share(&effects, gray);
        assert!((covered - 0.5).abs() < 0.08, "{shape}: {covered}");
        // White takes no dot at all.
        assert_eq!(share(&effects, [1.0, 1.0, 1.0, 1.0]), 0.0, "{shape}");
    }
    // Two steps: light grays vanish and dark ones go solid.
    let steps = Effects {
        tone: Some((8.0, 0.4)),
        tone_levels: 2,
        ..Effects::default()
    };
    assert_eq!(share(&steps, [0.7, 0.7, 0.7, 1.0]), 0.0);
    assert!(share(&steps, [0.3, 0.3, 0.3, 1.0]) > 0.97);
    // By opacity: a half clear white layer is half covered.
    let by_alpha = Effects {
        tone: Some((8.0, 0.4)),
        tone_source: 1,
        ..Effects::default()
    };
    let covered = share(&by_alpha, [1.0, 1.0, 1.0, 0.5]);
    assert!((covered - 0.5).abs() < 0.08, "{covered}");
    // The settings read from a layer, out of range ones as defaults.
    let entity = Entity::empty("Tone", "sue.layer")
        .with_property(TONE, true)
        .with_property(TONE_SHAPE, 3_i64)
        .with_property(TONE_SOURCE, 7_i64)
        .with_property(TONE_LEVELS, 4_i64);
    let read = Effects::of(&entity, 72.0);
    assert_eq!(
        (read.tone_shape, read.tone_source, read.tone_levels),
        (3, 0, 4)
    );
}

#[test]
fn the_compositor_draws_a_border_and_keeps_the_pixels() {
    use crate::doc;
    let mut arena = sue_core::Arena::new();
    let (mut edit, picture) = doc::create(&doc::NewPicture {
        width: 40,
        height: 20,
        ..doc::NewPicture::default()
    })
    .unwrap();
    sue_core::ReversibleTransaction::apply(&mut edit, &mut arena).unwrap();
    let layer = doc::layers(&arena, picture).last().unwrap().id;
    let raster = doc::raster_mut(&mut arena, layer).unwrap();
    let bytes = raster.bytes_mut().unwrap();
    for y in 8..12 {
        for x in 18..22 {
            bytes[((y * 40 + x) * 4) as usize..][..4].copy_from_slice(&[0, 0, 0, 255]);
        }
    }
    let before = doc::raster(&arena, layer)
        .unwrap()
        .bytes()
        .unwrap()
        .to_vec();
    for (key, value) in [
        (BORDER, Value::Bool(true)),
        (BORDER_WIDTH, Value::Float(3.0)),
        (BORDER_COLOR, Value::from(sue_core::Color::srgb8(255, 0, 0))),
    ] {
        let mut set = doc::set(layer, key, value);
        sue_core::ReversibleTransaction::apply(&mut set, &mut arena).unwrap();
    }
    let shown =
        crate::composite::flatten(&arena, picture, crate::composite::RenderOptions::default())
            .unwrap();
    let at = |x: u32, y: u32| {
        let i = ((y * 40 + x) * 4) as usize;
        [
            shown.bytes().unwrap()[i],
            shown.bytes().unwrap()[i + 1],
            shown.bytes().unwrap()[i + 2],
        ]
    };
    assert_eq!(at(20, 10), [0, 0, 0], "the dot");
    assert_eq!(at(16, 10), [255, 0, 0], "its border");
    assert_eq!(at(5, 10), [255, 255, 255], "the paper");
    assert_eq!(
        doc::raster(&arena, layer).unwrap().bytes().unwrap(),
        &before[..],
        "pixels as they were"
    );
}

#[test]
fn border_aliasing_monochrome_inks_and_tone_options() {
    let layer = |props: &[(&str, Value)]| {
        let mut entity = Entity::empty("Layer", "layer");
        for (key, value) in props {
            entity.properties_mut().set(*key, value.clone());
        }
        Effects::of(&entity, 72.0)
    };
    // Anti-aliasing on border effect: off, the border's edge is hard.
    let soft = layer(&[(BORDER, Value::from(true))]);
    assert!((soft.border_cover(0.3) - 0.3).abs() < 1e-6);
    let hard = layer(&[(BORDER, Value::from(true)), (BORDER_AA, Value::from(false))]);
    assert_eq!([hard.border_cover(0.3), hard.border_cover(0.7)], [0.0, 1.0]);
    // Monochrome with white turned off: white is see-through, black
    // stays.
    let mono = layer(&[
        (EXPRESSION, Value::from(2_i64)),
        (MONO_WHITE, Value::from(false)),
    ]);
    assert_eq!(mono.apply([1.0, 1.0, 1.0, 1.0], 0, 0)[3], 0.0);
    assert_eq!(mono.apply([0.0, 0.0, 0.0, 1.0], 0, 0), [0.0, 0.0, 0.0, 1.0]);
    let no_black = layer(&[
        (EXPRESSION, Value::from(2_i64)),
        (MONO_BLACK, Value::from(false)),
    ]);
    assert_eq!(no_black.apply([0.0, 0.0, 0.0, 1.0], 0, 0)[3], 0.0);
    // Reflect layer opacity: the layer lays on whole and its opacity
    // thins the dots instead.
    let tone = |reflect: bool| {
        layer(&[
            (TONE, Value::from(true)),
            (TONE_REFLECT_OPACITY, Value::from(reflect)),
            (TONE_SOURCE, Value::from(1_i64)),
            (sue_model::picture::OPACITY, Value::from(0.25)),
        ])
    };
    let covered = |effects: &Effects| {
        (0..64)
            .flat_map(|y| (0..64).map(move |x| (x, y)))
            .map(|(x, y)| effects.apply([0.0, 0.0, 0.0, 1.0], x, y)[3])
            .sum::<f32>()
    };
    assert!((tone(false).laid_opacity(0.25) - 0.25).abs() < 1e-6);
    assert!((tone(true).laid_opacity(0.25) - 1.0).abs() < 1e-6);
    assert!(covered(&tone(true)) < covered(&tone(false)) * 0.5);
    // Dot position moves the grid.
    let at = |dot: f64| {
        let effects = layer(&[
            (TONE, Value::from(true)),
            (TONE_SOURCE, Value::from(1_i64)),
            (TONE_DOT_X, Value::from(dot)),
        ]);
        (0..16)
            .map(|x| effects.apply([0.0, 0.0, 0.0, 0.3], x, 0)[3])
            .collect::<Vec<_>>()
    };
    assert_ne!(at(0.0), at(0.5));
}
