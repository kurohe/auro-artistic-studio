use std::collections::HashMap;

use super::*;

/// The name an icon must have, from its name in Rust: `LayerNew`
/// gives `layer-new`.
fn kebab(icon: Icon) -> String {
    let mut name = String::new();
    for letter in format!("{icon:?}").chars() {
        if letter.is_ascii_uppercase() && !name.is_empty() {
            name.push('-');
        }
        name.push(letter.to_ascii_lowercase());
    }
    name
}

fn styles(icon: Icon) -> Vec<IconStyle> {
    if icon.has_solid() {
        IconStyle::ALL.to_vec()
    } else {
        vec![IconStyle::Line]
    }
}

#[test]
fn every_icon_has_its_own_name_and_is_found_by_it() {
    let mut seen = HashMap::new();
    for icon in Icon::ALL {
        assert_eq!(icon.name(), kebab(*icon));
        assert_eq!(Icon::from_name(icon.name()), Some(*icon));
        assert!(seen.insert(icon.name(), icon).is_none(), "{}", icon.name());
    }
    assert_eq!(Icon::from_name("no-such-icon"), None);
    assert_eq!(Icon::from_name(""), None);
}

#[test]
fn every_icon_parses_and_draws_something() {
    for icon in Icon::ALL {
        let art = icon.art();
        assert!(!art.line.is_empty(), "{} has no line", icon.name());
        for part in art.line.iter().chain(art.solid) {
            let paths = path::parse(part.data())
                .unwrap_or_else(|error| panic!("{}: {error:?}", icon.name()));
            assert!(!paths.is_empty(), "{} has an empty part", icon.name());
        }
        // A line begins with something drawn, never with a gap.
        assert!(!matches!(art.line[0], Part::Clear(_)), "{}", icon.name());
    }
}

/// The box of everything `parts` draw, the pen included.
fn ink(parts: &[Part]) -> [f32; 4] {
    let mut all = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for part in parts {
        let pen = match part {
            Part::Stroke(_) => WEIGHT,
            Part::Fill(_) => 0.0,
            Part::Clear(_) => continue,
        };
        let found = path::bounds(part.data(), pen).unwrap().unwrap();
        all = [
            all[0].min(found[0]),
            all[1].min(found[1]),
            all[2].max(found[2]),
            all[3].max(found[3]),
        ];
    }
    all
}

/// How far from the middle of the canvas `parts` draw, the pen
/// included.
fn reach(parts: &[Part]) -> f32 {
    let middle = fit::CANVAS / 2.0;
    let mut far = 0.0_f32;
    for part in parts {
        let pen = match part {
            Part::Stroke(_) => WEIGHT,
            Part::Fill(_) => 0.0,
            Part::Clear(_) => continue,
        };
        for path in path::parse(part.data()).unwrap() {
            for point in path.flatten(0.005).points {
                let away = (point[0] - middle).hypot(point[1] - middle);
                far = far.max(away + pen / 2.0);
            }
        }
    }
    far
}

/// Where the straight pieces of `data` that run along an axis lie:
/// `(axis, place)`, axis 0 for an upright stem (its x) and 1 for a
/// level one (its y). Pieces shorter than the pen is wide are no
/// stems.
fn stems(data: &str) -> Vec<(usize, f32)> {
    let mut found = Vec::new();
    for path in path::parse(data).unwrap() {
        let mut pen = path.start;
        let mut ends: Vec<path::Point> = path.segments.iter().map(path::Segment::end).collect();
        let lines: Vec<bool> = path
            .segments
            .iter()
            .map(|segment| matches!(segment, path::Segment::Line(_)))
            .collect();
        if path.closed {
            ends.push(path.start);
        }
        for (index, to) in ends.into_iter().enumerate() {
            let straight = lines.get(index).copied().unwrap_or(true);
            for axis in 0..2 {
                let along = (to[1 - axis] - pen[1 - axis]).abs();
                if straight && (to[axis] - pen[axis]).abs() < 1e-4 && along >= WEIGHT {
                    found.push((axis, pen[axis]));
                }
            }
            pen = to;
        }
    }
    found
}

#[test]
fn every_stem_has_its_outer_side_on_a_whole_unit() {
    let middle = fit::CANVAS / 2.0;
    for icon in Icon::ALL {
        let art = icon.art();
        for part in art.line.iter().chain(art.solid) {
            let Part::Stroke(data) = part else { continue };
            for (axis, place) in stems(data) {
                if (place - middle).abs() < 1e-3 {
                    continue;
                }
                let wanted = if place < middle { 0.75 } else { 0.25 };
                assert!(
                    (place - place.floor() - wanted).abs() < 1e-3,
                    "{}: the stem at {} {place} belongs on x{wanted}",
                    icon.name(),
                    if axis == 0 { "x" } else { "y" },
                );
            }
        }
    }
    // The helper sees stems, and only stems.
    assert_eq!(stems("M4 6.25 H20"), vec![(1, 6.25)]);
    assert_eq!(stems("M4 4 V8 H5 L9 9 Z"), vec![(0, 4.0)]);
    assert_eq!(stems("M4 4 H9 V9 H4 Z").len(), 4);
    assert!(stems("M4 4 L20 20 A3 3 0 0 1 20 4").is_empty());
}

#[test]
fn every_icon_stays_inside_the_canvas_the_live_area_and_its_keyline() {
    let slack = 0.01;
    for icon in Icon::ALL {
        let art = icon.art();
        for style in styles(*icon) {
            let ink = ink(art.parts(style));
            let name = format!("{} ({})", icon.name(), style.name());
            assert!(
                ink[0] >= 0.0
                    && ink[1] >= 0.0
                    && ink[2] <= fit::CANVAS
                    && ink[3] <= fit::CANVAS,
                "{name} leaves the canvas: {ink:?}"
            );
            let far = fit::CANVAS - MARGIN;
            assert!(
                ink[0] >= MARGIN - slack
                    && ink[1] >= MARGIN - slack
                    && ink[2] <= far + slack
                    && ink[3] <= far + slack,
                "{name} leaves the live area: {ink:?}"
            );
            let key = art.keyline.bounds();
            assert!(
                ink[0] >= key[0] - slack
                    && ink[1] >= key[1] - slack
                    && ink[2] <= key[2] + slack
                    && ink[3] <= key[3] + slack,
                "{name} leaves its keyline {key:?}: {ink:?}"
            );
            // A circle is round: its corners are no room to draw in.
            if art.keyline == Keyline::Circle {
                let far = reach(art.parts(style));
                assert!(
                    far <= Keyline::Circle.size()[0] / 2.0 + slack,
                    "{name} leaves its keyline circle: it reaches {far} from the middle"
                );
            }
        }
    }
}

#[test]
fn every_icon_gives_a_tile_at_16_24_and_48() {
    for icon in Icon::ALL {
        for style in styles(*icon) {
            for points in [16.0_f32, 24.0, 48.0] {
                let tile = icon.tile(style, points as usize, weight(points));
                assert_eq!(tile.size, points as usize);
                assert_eq!(tile.alpha.len(), tile.size * tile.size);
                let covered = tile.alpha.iter().filter(|alpha| **alpha > 127).count();
                assert!(
                    covered >= tile.size,
                    "{} ({}) at {points} is all but empty",
                    icon.name(),
                    style.name()
                );
                // Nothing touches the edge of the tile: the margin
                // is kept in pixels too.
                let size = tile.size;
                let edge = (0..size).any(|i| {
                    tile.alpha[i] > 0
                        || tile.alpha[(size - 1) * size + i] > 0
                        || tile.alpha[i * size] > 0
                        || tile.alpha[i * size + size - 1] > 0
                });
                assert!(
                    !edge,
                    "{} ({}) at {points} touches the edge",
                    icon.name(),
                    style.name()
                );
            }
        }
    }
}

#[test]
fn no_two_icons_give_the_same_tile_at_24() {
    let mut seen: HashMap<Vec<u8>, String> = HashMap::new();
    for icon in Icon::ALL {
        for style in styles(*icon) {
            let name = format!("{} ({})", icon.name(), style.name());
            let tile = icon.tile(style, 24, weight(24.0));
            if let Some(other) = seen.insert(tile.alpha, name.clone()) {
                panic!("{name} and {other} are the same picture at 24");
            }
        }
    }
}

#[test]
fn a_solid_twin_covers_its_line_and_more() {
    for icon in Icon::ALL.iter().filter(|icon| icon.has_solid()) {
        let line = icon.tile(IconStyle::Line, 48, weight(48.0));
        let solid = icon.tile(IconStyle::Solid, 48, weight(48.0));
        let sum = |tile: &raster::Tile| tile.alpha.iter().map(|a| u32::from(*a)).sum::<u32>();
        assert!(
            sum(&solid) > sum(&line) * 5 / 4,
            "{} is hardly more solid than its line",
            icon.name()
        );
    }
    // An icon without a twin is its line in both styles.
    let plain = Icon::ALL.iter().find(|icon| !icon.has_solid()).unwrap();
    assert_eq!(
        plain.tile(IconStyle::Solid, 24, 1.5),
        plain.tile(IconStyle::Line, 24, 1.5)
    );
}

#[test]
fn the_reference_icons_are_one_per_keyline_and_kind() {
    let mut seen = HashMap::new();
    for icon in REFERENCE {
        let art = icon.art();
        let kind = if icon.has_solid() {
            "solid twin"
        } else if art.line.iter().any(|part| matches!(part, Part::Fill(_))) {
            "accent"
        } else {
            "line"
        };
        assert!(
            seen.insert((art.keyline, kind), icon).is_none(),
            "{} doubles a {} {kind}",
            icon.name(),
            art.keyline.name()
        );
    }
    assert_eq!(seen.len(), 12);
}

#[test]
fn the_pen_follows_the_size() {
    assert_eq!(weight(16.0), 1.25);
    assert_eq!(weight(18.0), 1.375);
    assert_eq!(weight(20.0), 1.5);
    assert_eq!(weight(24.0), 1.5);
    assert_eq!(weight(32.0), 2.0);
    assert_eq!(weight(48.0), 3.0);
    assert_eq!(weight(8.0), 1.0);
    let mut last = 0.0;
    for tenth in 40..=960 {
        let now = weight(tenth as f32 / 10.0);
        assert!(now >= last);
        last = now;
    }
}

#[test]
fn keylines_are_centered_and_inside_the_live_area() {
    for keyline in Keyline::ALL {
        let [left, top, right, bottom] = keyline.bounds();
        assert_eq!(left + right, fit::CANVAS);
        assert_eq!(top + bottom, fit::CANVAS);
        assert!(left >= MARGIN && top >= MARGIN);
        assert!(!keyline.name().is_empty());
    }
}
