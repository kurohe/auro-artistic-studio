use super::*;

#[test]
fn blurs_distortions_and_generators_change_the_picture_as_meant() {
    let (w, h) = (40_u32, 40_u32);
    // A black dot in the middle of white.
    let dot = || {
        let mut pixels = vec![255_u8; (w * h * 4) as usize];
        for y in 18..22 {
            for x in 18..22 {
                pixels[((y * w + x) * 4) as usize..][..3].copy_from_slice(&[0, 0, 0]);
            }
        }
        pixels
    };
    let gray = |pixels: &[u8], x: u32, y: u32| pixels[((y * w + x) * 4) as usize];
    let run = |filter: Filter| {
        let mut pixels = dot();
        filter.apply(&mut pixels, w, h, None, [0, 0]);
        pixels
    };
    // Motion blur smears the dot sideways, not up.
    let smeared = run(Filter::MotionBlur {
        angle: 0.0,
        distance: 12.0,
    });
    assert!(gray(&smeared, 24, 20) < 230 && gray(&smeared, 20, 26) > 250);
    assert!(
        gray(
            &run(Filter::RadialBlur {
                angle: 30.0,
                center: [0.5, 0.5]
            }),
            20,
            20
        ) < 255
    );
    assert!(
        gray(
            &run(Filter::ZoomBlur {
                amount: 0.5,
                center: [0.5, 0.5]
            }),
            20,
            20
        ) < 255
    );
    assert_ne!(run(Filter::Smooth), dot());
    // Distortions move the dot; Polar there and back is close.
    assert_ne!(
        run(Filter::Wave {
            amplitude: 3.0,
            wavelength: 10.0
        }),
        dot()
    );
    assert_ne!(
        run(Filter::Ripple {
            amplitude: 2.0,
            wavelength: 6.0
        }),
        dot()
    );
    assert!(
        gray(&run(Filter::Pinch { amount: -0.8 }), 23, 20) < 128,
        "swelled out"
    );
    assert!(
        gray(&run(Filter::Fisheye { amount: 1.0 }), 23, 20) < 128,
        "bulged"
    );
    assert_ne!(run(Filter::Polar { inverse: false }), dot());
    assert_ne!(run(Filter::Twirl { angle: 180.0 }), dot());
    assert_ne!(
        run(Filter::ZigZag {
            amplitude: 4.0,
            folds: 3.0
        }),
        dot()
    );
    assert_ne!(run(Filter::Crystallize { size: 6 }), dot());
    // Smart Smoothing: a jagged staircase line gets soft edge steps,
    // and a one pixel line stays as dark.
    let (sw, sh) = (40_u32, 40_u32);
    let mut stairs = vec![0_u8; (sw * sh * 4) as usize];
    for y in 0..sh {
        // Steps four pixels wide, two pixels thick.
        let x0 = (y / 4) * 4;
        for x in x0..(x0 + 6).min(sw) {
            let at = ((y * sw + x) * 4) as usize;
            stairs[at..at + 4].copy_from_slice(&[0, 0, 0, 255]);
        }
    }
    let before_ink: u32 = stairs
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| u32::from(p[3]))
        .sum();
    Filter::SmartSmooth {
        strength: 0.5,
        remove_noise: false,
    }
    .apply(&mut stairs, sw, sh, None, [0, 0]);
    // Where each row's line starts: four pixel jumps before, at most
    // two after (a smooth diagonal).
    let start =
        |pixels: &[u8], y: u32| (0..sw).find(|x| pixels[((y * sw + x) * 4 + 3) as usize] > 127);
    let jumps: Vec<u32> = (5..sh - 5)
        .filter_map(|y| Some(start(&stairs, y)?.abs_diff(start(&stairs, y - 1)?)))
        .collect();
    assert!(
        jumps.iter().all(|jump| *jump <= 2),
        "smooth steps: {jumps:?}"
    );
    let after_ink: u32 = stairs
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| u32::from(p[3]))
        .sum();
    let ratio = after_ink as f32 / before_ink as f32;
    assert!((0.75..1.25).contains(&ratio), "as much ink: {ratio}");
    let mut thin = vec![0_u8; (sw * sh * 4) as usize];
    for x in 0..sw {
        let at = ((20 * sw + x) * 4) as usize;
        thin[at..at + 4].copy_from_slice(&[0, 0, 0, 255]);
    }
    Filter::SmartSmooth {
        strength: 1.0,
        remove_noise: false,
    }
    .apply(&mut thin, sw, sh, None, [0, 0]);
    let darkest = thin
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| p[3])
        .max()
        .unwrap_or(0);
    assert!(darkest > 200, "a thin line survives: {darkest}");
    assert!(
        gray(&run(Filter::LensBlur { radius: 4 }), 20, 20) < 255,
        "the dot spreads"
    );
    // A faint speck smooths away; the dot's hard edge stays.
    let mut speck = dot();
    speck[0] = speck[0].saturating_sub(10);
    let before = speck[0];
    Filter::JpegNoise { strength: 1.0 }.apply(&mut speck, w, h, None, [0, 0]);
    assert!(speck[0] > before, "the speck fades into its neighbours");
    assert_eq!(gray(&speck, 20, 20), gray(&dot(), 20, 20), "edges stay");
    let aberrated = run(Filter::Aberration { shift: 3.0 });
    assert_ne!(aberrated, dot());
    let retro = run(Filter::Retro { amount: 1.0 });
    assert!(retro[0] != retro[2], "warm, not gray");
    // Generators fill the layer.
    let noise = run(Filter::PerlinNoise {
        scale: 8.0,
        amplitude: 1.0,
        attenuation: 0.5,
        repetition: 4,
        offset: [0.0, 0.0],
    });
    let values: std::collections::HashSet<u8> = noise.chunks(4).map(|p| p[0]).collect();
    assert!(values.len() > 20, "varied");
    let clouds = run(Filter::Clouds {
        from: [0, 0, 255],
        to: [255, 255, 255],
    });
    assert!(
        clouds.chunks(4).all(|p| p[2] == 255 && p[3] == 255),
        "between the two colors"
    );
    // Unsharp mask brightens the gray beside a darker dot.
    let mut sharp: Vec<u8> = dot()
        .iter()
        .map(|v| if *v == 255 { 160 } else { 80 })
        .collect();
    for p in sharp.chunks_mut(4) {
        p[3] = 255;
    }
    Filter::Unsharp {
        radius: 2.0,
        amount: 1.5,
        threshold: 0.0,
    }
    .apply(&mut sharp, w, h, None, [0, 0]);
    assert!(gray(&sharp, 23, 20) > 160 && gray(&sharp, 19, 20) < 80);
    // Line width: an ink line on clear grows and thins.
    let mut line = vec![0_u8; (w * h * 4) as usize];
    for x in 5..35 {
        line[((20 * w + x) * 4) as usize..][..4].copy_from_slice(&[0, 0, 0, 255]);
    }
    let mut thick = line.clone();
    Filter::LineWidth { by: 2.0 }.apply(&mut thick, w, h, None, [0, 0]);
    let cover = |pixels: &[u8], y: u32| pixels[((y * w + 20) * 4 + 3) as usize];
    assert_eq!(cover(&thick, 21), 255, "thicker");
    assert!(
        cover(&thick, 22) > 0 && cover(&thick, 24) == 0,
        "by two pixels"
    );
    let mut thin = thick.clone();
    Filter::LineWidth { by: -2.0 }.apply(&mut thin, w, h, None, [0, 0]);
    assert_eq!(thin[((22 * w + 20) * 4 + 3) as usize], 0, "thin again");
    // Remove Dust: a lone speck goes.
    let mut specks = vec![0_u8; (w * h * 4) as usize];
    specks[((5 * w + 5) * 4 + 3) as usize] = 255;
    Filter::Dust { size: 3 }.apply(&mut specks, w, h, None, [0, 0]);
    assert!(specks.chunks(4).all(|p| p[3] == 0));
}

#[test]
fn line_extraction_finds_the_lines_of_a_picture() {
    // A gray photo-like ground with a dark stripe and a black blot.
    let (w, h) = (60_u32, 40_u32);
    let mut pixels = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let value = if (28..31).contains(&x) {
                40
            } else if x < 8 && y < 8 {
                0
            } else {
                200
            };
            pixels.extend_from_slice(&[value, value, value, 255]);
        }
    }
    Filter::LineExtraction {
        sensitivity: 0.6,
        black: 0.1,
        smooth: 1.0,
    }
    .apply(&mut pixels, w, h, None, [0, 0]);
    let alpha = |x: u32, y: u32| pixels[((y * w + x) * 4 + 3) as usize];
    assert!(alpha(29, 20) > 200, "the stripe is a line");
    assert!(alpha(45, 20) < 20, "the plain ground is clear");
    assert!(alpha(2, 2) > 200, "dark areas fill in");
    assert_eq!(&pixels[..3], &[0, 0, 0], "black line art");
}
use crate::select::Op;

fn image() -> Vec<u8> {
    let mut pixels = Vec::new();
    for y in 0..8_u8 {
        for x in 0..8_u8 {
            pixels.extend([x * 30, y * 30, 128, 255]);
        }
    }
    pixels
}

#[test]
fn corrections_read_back_from_their_text() {
    let curve = sue_model::Response::new(&[[0.0, 0.1], [0.5, 0.3], [1.0, 1.0]]);
    let mut shifts = [[0.0; 3]; 3];
    shifts[2][1] = -0.5;
    for filter in [
        Filter::BrightnessContrast {
            brightness: 0.2,
            contrast: -0.1,
        },
        Filter::HueSaturation {
            hue: 30.0,
            saturation: 0.5,
            luminosity: 0.0,
        },
        Filter::Levels {
            black: 0.1,
            white: 0.9,
            gamma: 1.5,
            out_black: 0.0,
            out_white: 1.0,
        },
        Filter::ToneCurve {
            rgb: curve,
            red: sue_model::Response::LINEAR,
            green: curve,
            blue: sue_model::Response::LINEAR,
            channel: 0,
        },
        Filter::ColorBalance { shifts, range: 1 },
        Filter::Invert,
        Filter::Posterize { levels: 4 },
        Filter::Binarize { threshold: 0.4 },
        Filter::GradientMap {
            from: [1, 2, 3],
            to: [250, 128, 0],
        },
    ] {
        let text = filter.to_text().unwrap();
        assert_eq!(Filter::from_text(&text), Some(filter), "{text}");
    }
    assert_eq!(
        Filter::GaussianBlur { radius: 2.0 }.to_text(),
        None,
        "not a correction"
    );
    assert_eq!(Filter::from_text("nonsense:1"), None);
}

#[test]
fn tonal_corrections_follow_their_settings() {
    let run = |filter: Filter, pixel: [u8; 4]| {
        let mut pixels = pixel.to_vec();
        filter.apply(&mut pixels, 1, 1, None, [0, 0]);
        [pixels[0], pixels[1], pixels[2], pixels[3]]
    };
    let linear = sue_model::Response::LINEAR;
    // A tone curve that darkens red only.
    let dark = sue_model::Response::new(&[[0.0, 0.0], [1.0, 0.5]]);
    let curve = Filter::ToneCurve {
        rgb: linear,
        red: dark,
        green: linear,
        blue: linear,
        channel: 1,
    };
    assert_eq!(run(curve, [200, 100, 50, 255]), [100, 100, 50, 255]);
    // Levels: the input white at 50% makes the middle white.
    let levels = Filter::Levels {
        black: 0.0,
        white: 0.5,
        gamma: 1.0,
        out_black: 0.0,
        out_white: 1.0,
    };
    assert_eq!(run(levels, [128, 64, 0, 200]), [255, 128, 0, 200]);
    // Color balance toward red in the midtones warms a gray.
    let mut shifts = [[0.0; 3]; 3];
    shifts[1][0] = 1.0;
    let balanced = run(
        Filter::ColorBalance { shifts, range: 1 },
        [128, 128, 128, 255],
    );
    assert!(balanced[0] > 128 && balanced[1] == 128, "{balanced:?}");
    // A gradient map from navy to yellow.
    let map = Filter::GradientMap {
        from: [0, 0, 80],
        to: [255, 255, 0],
    };
    assert_eq!(run(map, [0, 0, 0, 255]), [0, 0, 80, 255]);
    assert_eq!(run(map, [255, 255, 255, 255]), [255, 255, 0, 255]);
}

#[test]
fn point_filters_follow_their_definitions() {
    let mut pixels = vec![10, 20, 30, 200];
    Filter::Invert.apply(&mut pixels, 1, 1, None, [0, 0]);
    assert_eq!(pixels, [245, 235, 225, 200]);
    let mut gray = vec![100, 100, 100, 255];
    Filter::Binarize { threshold: 0.5 }.apply(&mut gray, 1, 1, None, [0, 0]);
    assert_eq!(gray, [0, 0, 0, 255]);
    let mut poster = vec![100, 200, 0, 255];
    Filter::Posterize { levels: 2 }.apply(&mut poster, 1, 1, None, [0, 0]);
    assert_eq!(poster, [0, 255, 0, 255]);
    let mut red = vec![255, 0, 0, 255];
    Filter::HueSaturation {
        hue: 120.0,
        saturation: 0.0,
        luminosity: 0.0,
    }
    .apply(&mut red, 1, 1, None, [0, 0]);
    assert_eq!(red, [0, 255, 0, 255]);
    let mut white = vec![255, 255, 255, 255, 0, 0, 0, 255];
    Filter::BrightnessToOpacity { rgb: [9, 9, 9] }.apply(&mut white, 2, 1, None, [0, 0]);
    assert_eq!(white, [9, 9, 9, 0, 9, 9, 9, 255]);
    let mut same = vec![1, 2, 3, 4];
    Filter::BrightnessContrast {
        brightness: 0.0,
        contrast: 0.0,
    }
    .apply(&mut same, 1, 1, None, [0, 0]);
    assert_eq!(same, [1, 2, 3, 4]);
}

#[test]
fn blurs_keep_flat_areas_and_soften_edges() {
    let mut flat = [50, 60, 70, 255].repeat(16 * 16);
    Filter::GaussianBlur { radius: 3.0 }.apply(&mut flat, 16, 16, None, [0, 0]);
    assert!(
        flat.as_chunks::<4>()
            .0
            .iter()
            .all(|p| *p == [50, 60, 70, 255])
    );
    let mut edge = Vec::new();
    for x in 0..16 {
        edge.extend(if x < 8 {
            [0, 0, 0, 255]
        } else {
            [255, 255, 255, 255]
        });
    }
    Filter::GaussianBlur { radius: 2.0 }.apply(&mut edge, 16, 1, None, [0, 0]);
    assert!(edge[7 * 4] > 0 && edge[8 * 4] < 255);
    // A clear neighbor does not darken a white pixel.
    let mut halo = vec![255, 255, 255, 255, 0, 0, 0, 0];
    Filter::GaussianBlur { radius: 1.0 }.apply(&mut halo, 2, 1, None, [0, 0]);
    assert_eq!(&halo[..3], &[255, 255, 255]);
    let mut blocks = image();
    Filter::Mosaic { size: 4 }.apply(&mut blocks, 8, 8, None, [0, 0]);
    assert_eq!(&blocks[..4], &blocks[3 * 4..4 * 4]);
}

#[test]
fn selections_keep_the_rest_untouched() {
    let mut pixels = image();
    let before = pixels.clone();
    let mut selection = Selection::new(8, 8);
    selection.rect([0, 0, 4, 8], Op::Replace);
    Filter::Invert.apply(&mut pixels, 8, 8, Some(&selection), [0, 0]);
    assert_ne!(&pixels[..4], &before[..4]);
    assert_eq!(&pixels[6 * 4..7 * 4], &before[6 * 4..7 * 4]);
}

#[test]
fn glow_shadow_and_inflate_work_round_what_is_drawn() {
    let (w, h) = (60_u32, 60_u32);
    // A gray square on clear.
    let square = || {
        let mut pixels = vec![0_u8; (w * h * 4) as usize];
        for y in 20..40 {
            for x in 20..40 {
                pixels[((y * w + x) * 4) as usize..][..4]
                    .copy_from_slice(&[128, 128, 128, 255]);
            }
        }
        pixels
    };
    let at = |pixels: &[u8], x: u32, y: u32| {
        let index = ((y * w + x) * 4) as usize;
        [
            pixels[index],
            pixels[index + 1],
            pixels[index + 2],
            pixels[index + 3],
        ]
    };
    let run = |filter: Filter| {
        let mut pixels = square();
        filter.apply(&mut pixels, w, h, None, [0, 0]);
        pixels
    };
    // Glow: red light just outside, nothing far away.
    let glowing = run(Filter::Glow {
        radius: 6.0,
        strength: 1.0,
        rgb: [255, 0, 0],
    });
    let near = at(&glowing, 17, 30);
    assert!(near[3] > 20 && near[0] == 255 && near[1] == 0, "{near:?}");
    assert_eq!(at(&glowing, 2, 2)[3], 0);
    // Drop shadow: dark below and right, clear above and left.
    let shadowed = run(Filter::DropShadow {
        dx: 8.0,
        dy: 8.0,
        blur: 0.0,
        opacity: 1.0,
        rgb: [0, 0, 0],
    });
    assert_eq!(at(&shadowed, 44, 44), [0, 0, 0, 255]);
    assert_eq!(at(&shadowed, 18, 18)[3], 0);
    assert_eq!(at(&shadowed, 30, 30), [128, 128, 128, 255], "drawn over it");
    // Inflate: lit at the top left edge, shaded at the bottom right.
    let puffed = run(Filter::Inflate {
        size: 6.0,
        depth: 1.0,
    });
    assert!(at(&puffed, 21, 21)[0] > 140, "{:?}", at(&puffed, 21, 21));
    assert!(at(&puffed, 38, 38)[0] < 116, "{:?}", at(&puffed, 38, 38));
    assert_eq!(at(&puffed, 2, 2)[3], 0);
}

#[test]
fn level_correction_has_its_channels_and_old_text_still_reads() {
    let old = Filter::from_text("levels:0.1,0.9,1.2,0,1").unwrap();
    let upgraded = old.upgraded();
    let Filter::ChannelLevels { sets, .. } = upgraded else {
        panic!("{upgraded:?}");
    };
    assert_eq!(sets[0], [0.1, 0.9, 1.2, 0.0, 1.0]);
    // Only RGB changed: the old text, which older Sue reads.
    assert_eq!(
        upgraded.to_text().as_deref(),
        Some("levels:0.1,0.9,1.2,0,1")
    );
    // Red alone pulled down: the grown text, read back.
    let mut red = [super::LEVELS_SAME; 4];
    red[1] = [0.0, 1.0, 1.0, 0.0, 0.5];
    let filter = Filter::ChannelLevels {
        sets: red,
        channel: 1,
    };
    let text = filter.to_text().unwrap();
    assert!(text.contains('|'), "{text}");
    assert_eq!(
        Filter::from_text(&text),
        Some(Filter::ChannelLevels {
            sets: red,
            channel: 0
        })
    );
    let mut pixel = vec![200, 200, 200, 255];
    filter.apply(&mut pixel, 1, 1, None, [0, 0]);
    assert_eq!(&pixel[..3], &[100, 200, 200], "only red changes");
    assert!(filter.per_channel());
    assert_eq!(Filter::from_text("levels:1,2|3"), None);
}

#[test]
fn gradient_map_stops_map_brightness_and_mix_by_opacity() {
    use crate::gradient_map::{GradientMap, Stop};
    let old = Filter::from_text("gradient:102030,f0e0d0")
        .unwrap()
        .upgraded();
    assert_eq!(old.to_text().as_deref(), Some("gradient:102030,f0e0d0"));
    let mut map = GradientMap::of(&[
        Stop::new(0.0, [0, 0, 255]),
        Stop::new(0.5, [255, 0, 0]),
        Stop::new(1.0, [255, 255, 0]),
    ])
    .unwrap();
    let filter = Filter::Gradient { map };
    let text = filter.to_text().unwrap();
    assert_eq!(Filter::from_text(&text), Some(filter), "{text}");
    let gray = |value: u8| {
        let mut pixel = vec![value, value, value, 255];
        filter.apply(&mut pixel, 1, 1, None, [0, 0]);
        [pixel[0], pixel[1], pixel[2]]
    };
    assert_eq!(gray(0), [0, 0, 255]);
    assert_eq!(gray(255), [255, 255, 0]);
    assert_eq!(gray(128)[0], 255, "the middle stop");
    // A half opaque stop mixes its color over the original.
    map.stop_mut(0).unwrap().alpha = 128;
    let half = Filter::Gradient { map };
    let mut pixel = vec![0, 0, 0, 255];
    half.apply(&mut pixel, 1, 1, None, [0, 0]);
    assert_eq!(&pixel[..3], &[0, 0, 128]);
}

#[test]
fn radial_and_zoom_blur_turn_round_their_centre() {
    let (w, h) = (40_u32, 40_u32);
    let mut dot = vec![0_u8; (w * h * 4) as usize];
    for y in 4..8 {
        for x in 18..22 {
            let at = ((y * w + x) * 4) as usize;
            dot[at..at + 4].copy_from_slice(&[0, 0, 0, 255]);
        }
    }
    let run = |filter: Filter| {
        let mut pixels = dot.clone();
        filter.apply(&mut pixels, w, h, None, [0, 0]);
        pixels
    };
    // A dot at the centre stays a dot; far from it, it smears.
    let at_dot = run(Filter::RadialBlur {
        angle: 60.0,
        center: [0.5, 6.0 / 40.0],
    });
    let off = run(Filter::RadialBlur {
        angle: 60.0,
        center: [0.5, 0.5],
    });
    let alpha = |pixels: &[u8], x: u32, y: u32| pixels[((y * w + x) * 4 + 3) as usize];
    assert!(alpha(&at_dot, 20, 6) > 200, "{}", alpha(&at_dot, 20, 6));
    assert!(alpha(&off, 20, 6) < alpha(&at_dot, 20, 6));
    let zoomed = run(Filter::ZoomBlur {
        amount: 0.6,
        center: [0.5, 6.0 / 40.0],
    });
    assert!(alpha(&zoomed, 20, 6) > 200);
}

#[test]
fn perlin_noise_follows_its_settings() {
    let (w, h) = (32_u32, 32_u32);
    let run = |filter: Filter| {
        let mut pixels = vec![0_u8; (w * h * 4) as usize];
        filter.apply(&mut pixels, w, h, None, [0, 0]);
        pixels
    };
    let noise = |offset: [f32; 2], repetition: u32, amplitude: f32| Filter::PerlinNoise {
        scale: 10.0,
        amplitude,
        attenuation: 0.5,
        repetition,
        offset,
    };
    let base = run(noise([0.0, 0.0], 4, 1.0));
    // An offset of 5 across shows the same pattern 5 pixels on.
    let moved = run(noise([5.0, 0.0], 4, 1.0));
    for y in 0..h {
        for x in 0..w - 5 {
            let at = |x: u32| ((y * w + x) * 4) as usize;
            assert_eq!(moved[at(x)], base[at(x + 5)], "{x},{y}");
        }
    }
    // More layers, a rougher pattern; no amplitude, flat gray.
    assert_ne!(run(noise([0.0, 0.0], 1, 1.0)), base);
    assert!(
        run(noise([0.0, 0.0], 4, 0.0))
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| pixel[0] == 128)
    );
}

#[test]
fn curved_surface_bulges_the_middle() {
    let (w, h) = (41_u32, 41_u32);
    let mut grid = vec![255_u8; (w * h * 4) as usize];
    // A dark column a little right of the middle.
    for y in 0..h {
        let at = ((y * w + 24) * 4) as usize;
        grid[at..at + 3].fill(0);
    }
    let column = |pixels: &[u8]| {
        (0..w)
            .min_by_key(|x| pixels[((20 * w + x) * 4) as usize])
            .unwrap()
    };
    for axis in [0, 1] {
        let mut pixels = grid.clone();
        Filter::CurvedSurface { amount: 1.0, axis }.apply(&mut pixels, w, h, None, [0, 0]);
        assert!(column(&pixels) > 24, "bulged out: {}", column(&pixels));
        let mut pixels = grid.clone();
        Filter::CurvedSurface { amount: -1.0, axis }.apply(&mut pixels, w, h, None, [0, 0]);
        assert!(column(&pixels) < 24, "pressed in: {}", column(&pixels));
    }
    // Up and down only: a column stays where it is.
    let mut pixels = grid.clone();
    Filter::CurvedSurface {
        amount: 1.0,
        axis: 2,
    }
    .apply(&mut pixels, w, h, None, [0, 0]);
    assert_eq!(column(&pixels), 24);
}

#[test]
fn artistic_flattens_colors_and_draws_lines() {
    let (w, h) = (48_u32, 48_u32);
    let mut picture = Vec::new();
    for y in 0..h {
        for x in 0..w {
            // A smooth ramp with a dark square on it.
            let inside = (16..32).contains(&x) && (16..32).contains(&y);
            let value = if inside { 30 } else { (x * 5) as u8 };
            picture.extend([value, value / 2 + 60, 200, 255]);
        }
    }
    let artistic = |process: u8, colors: u32| Filter::Artistic {
        process,
        line_width: 2.0,
        simplicity: 0.2,
        density: 0.8,
        line_opacity: 1.0,
        antialias: false,
        blending: 0.0,
        color_blur: 0.0,
        colors,
    };
    let run = |filter: Filter| {
        let mut pixels = picture.clone();
        filter.apply(&mut pixels, w, h, None, [0, 0]);
        pixels
    };
    let tones = |pixels: &[u8]| {
        let mut seen: Vec<u8> = pixels.as_chunks::<4>().0.iter().map(|p| p[0]).collect();
        seen.sort_unstable();
        seen.dedup();
        seen.len()
    };
    // Colors only: few tones, no line.
    let flat = run(artistic(2, 3));
    assert!(tones(&flat) <= 3, "{}", tones(&flat));
    // Lines only: black on clear, round the square.
    let lines = run(artistic(1, 3));
    let edge = (12..21)
        .map(|x| ((24 * w + x) * 4) as usize)
        .max_by_key(|at| lines[at + 3])
        .unwrap();
    assert_eq!(
        &lines[edge..edge + 4],
        &[0, 0, 0, 255],
        "a line at the edge"
    );
    let far = ((4 * w + 4) * 4 + 3) as usize;
    assert_eq!(lines[far], 0, "clear away from it");
    // Both: lines drawn over the flat colors.
    let both = run(artistic(0, 3));
    assert_eq!(&both[edge..edge + 3], &[0, 0, 0]);
    assert_eq!(both[far], 255);
}

#[test]
fn smart_smoothing_can_remove_noise_first() {
    let (w, h) = (20_u32, 20_u32);
    let mut specks = vec![0_u8; (w * h * 4) as usize];
    let at = ((10 * w + 10) * 4) as usize;
    specks[at..at + 4].copy_from_slice(&[0, 0, 0, 255]);
    let mut kept = specks.clone();
    Filter::SmartSmooth {
        strength: super::SMART_LEVELS[0],
        remove_noise: true,
    }
    .apply(&mut specks, w, h, None, [0, 0]);
    assert!(specks.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 0));
    Filter::SmartSmooth {
        strength: super::SMART_LEVELS[0],
        remove_noise: false,
    }
    .apply(&mut kept, w, h, None, [0, 0]);
    assert!(kept.as_chunks::<4>().0.iter().any(|pixel| pixel[3] > 0));
    let _english = sue_lang::scope(sue_lang::ENGLISH);
    assert_eq!(Filter::Smooth.label(), "Smoothing");
}
