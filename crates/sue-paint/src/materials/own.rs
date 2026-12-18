//! Sue Paint's own materials: screentones, patterns, effect lines,
//! balloons and frame templates.
//!
//! Every one is made here, by a formula or by building its shape: none
//! is drawn from or traced over another program's materials (rule 10 of
//! the 0.0.8 plan). Tones and patterns are ink a pixel, repeated over any
//! size; effect lines and balloons are drawn whole into a box, smooth at
//! every size, with their outline in the drawing color over white paper.

/// How one of Sue Paint's own materials is made.
#[derive(Clone, Copy)]
pub(crate) enum Art {
    /// How much ink a pixel at `(x, y)` has, repeated over any size.
    Tiled(fn(f32, f32) -> f32),
    /// Drawn whole into a box `aspect` times as wide as it is high (a
    /// material that covers the canvas takes the canvas's shape). The
    /// function answers the ink and the white paper at `(x, y)`, where
    /// the box runs from -1 to 1 down and from `-aspect` to `aspect`
    /// across, and a pixel is `px` wide.
    Framed {
        aspect: f32,
        ink: fn(f32, f32, f32, f32) -> [f32; 2],
    },
    /// A tile written as an SVG file, repeated over any size. The file is
    /// drawn in black; its alpha is the ink.
    Svg(&'static str),
    /// A frame border layer of this layout of [`crate::manga::LAYOUTS`].
    Frames(usize),
}

/// One of Sue Paint's own materials: its name (English, `localize` shows
/// it), its kind's id and how it is made.
pub(crate) type Own = (&'static str, &'static str, Art);

use super::{BALLOON, EFFECT, PATTERN, TEMPLATE, TONE};

/// Every one of Sue Paint's own materials. A name is saved data (the
/// library keeps favorites by it), so it is never changed.
pub(crate) static OWN: &[Own] = &[
    // Screentones and patterns. The ones with a tile are SVG files in
    // assets/tones/; the ones made of per-pixel randomness or a canvas-wide
    // gradient stay formulas, because a tile cannot say them.
    ("Dot 10%", TONE, Art::Svg(include_str!("../../assets/tones/tone-dot-10.svg"))),
    ("Dot 20%", TONE, Art::Svg(include_str!("../../assets/tones/tone-dot-20.svg"))),
    ("Dot 30%", TONE, Art::Svg(include_str!("../../assets/tones/tone-dot-30.svg"))),
    ("Dot 50%", TONE, Art::Svg(include_str!("../../assets/tones/tone-dot-50.svg"))),
    ("Lines 20%", TONE, Art::Svg(include_str!("../../assets/tones/tone-lines-20.svg"))),
    ("Sand", TONE, Art::Tiled(|x, y| step(noise(x, y), 0.82))),
    ("Dot 5%", TONE, Art::Svg(include_str!("../../assets/tones/tone-dot-05.svg"))),
    ("Dot 40%", TONE, Art::Svg(include_str!("../../assets/tones/tone-dot-40.svg"))),
    ("Dot 60%", TONE, Art::Svg(include_str!("../../assets/tones/tone-dot-60.svg"))),
    ("Dot 70%", TONE, Art::Svg(include_str!("../../assets/tones/tone-dot-70.svg"))),
    ("Fine dot 20%", TONE, Art::Svg(include_str!("../../assets/tones/tone-dot-fine-20.svg"))),
    ("Coarse dot 20%", TONE, Art::Svg(include_str!("../../assets/tones/tone-dot-coarse-20.svg"))),
    ("Lines 10%", TONE, Art::Svg(include_str!("../../assets/tones/tone-lines-10.svg"))),
    ("Lines 40%", TONE, Art::Svg(include_str!("../../assets/tones/tone-lines-40.svg"))),
    ("Diagonal lines 20%", TONE, Art::Svg(include_str!("../../assets/tones/tone-lines-diagonal-20.svg"))),
    ("Upright lines 20%", TONE, Art::Svg(include_str!("../../assets/tones/tone-lines-upright-20.svg"))),
    ("Noise 30%", TONE, Art::Tiled(|x, y| step(noise(x, y), 0.7))),
    (
        "Dot gradation",
        TONE,
        Art::Framed {
            aspect: 1.0,
            ink: |x, y, aspect, px| {
                let _ = (aspect, px);
                // Full at the top, empty at the bottom.
                let share = ((1.0 - y) / 2.0).clamp(0.0, 1.0) * 0.85;
                [dots(x / px, y / px, share, 8.0), 0.0]
            },
        },
    ),
    (
        "Line gradation",
        TONE,
        Art::Framed {
            aspect: 1.0,
            ink: |_, y, _, px| {
                let width = ((1.0 - y) / 2.0).clamp(0.0, 1.0) * 5.0;
                [bar(y / px, 6.0, width), 0.0]
            },
        },
    ),
    ("Crosshatch", PATTERN, Art::Svg(include_str!("../../assets/tones/pattern-crosshatch.svg"))),
    ("Grid", PATTERN, Art::Svg(include_str!("../../assets/tones/pattern-grid.svg"))),
    ("Checker", PATTERN, Art::Svg(include_str!("../../assets/tones/pattern-checker.svg"))),
    ("Bricks", PATTERN, Art::Svg(include_str!("../../assets/tones/pattern-bricks.svg"))),
    ("Stripes", PATTERN, Art::Svg(include_str!("../../assets/tones/pattern-stripes.svg"))),
    ("Speckles", PATTERN, Art::Tiled(|x, y| noise(x, y) * 0.6)),
    ("Fine crosshatch", PATTERN, Art::Svg(include_str!("../../assets/tones/pattern-fine-crosshatch.svg"))),
    ("Waves", PATTERN, Art::Svg(include_str!("../../assets/tones/pattern-waves.svg"))),
    ("Scales", PATTERN, Art::Svg(include_str!("../../assets/tones/pattern-scales.svg"))),
    ("Herringbone", PATTERN, Art::Svg(include_str!("../../assets/tones/pattern-herringbone.svg"))),
    ("Diamonds", PATTERN, Art::Svg(include_str!("../../assets/tones/pattern-diamonds.svg"))),
    ("Polka dots", PATTERN, Art::Svg(include_str!("../../assets/tones/pattern-polka-dots.svg"))),
    ("Wood grain", PATTERN, Art::Tiled(wood)),
    ("Tiles", PATTERN, Art::Svg(include_str!("../../assets/tones/pattern-tiles.svg"))),
    ("Basket weave", PATTERN, Art::Svg(include_str!("../../assets/tones/pattern-basket-weave.svg"))),
    // Effect lines: they cover the canvas.
    (
        "Focus lines",
        EFFECT,
        Art::Framed {
            aspect: 1.0,
            ink: |x, y, aspect, px| [focus(x, y, aspect, px, 180, 0.45), 0.0],
        },
    ),
    (
        "Dense focus lines",
        EFFECT,
        Art::Framed {
            aspect: 1.0,
            ink: |x, y, aspect, px| [focus(x, y, aspect, px, 420, 0.35), 0.0],
        },
    ),
    (
        "Speed lines",
        EFFECT,
        Art::Framed {
            aspect: 1.0,
            ink: |x, y, aspect, px| [speed(x, y, aspect, px), 0.0],
        },
    ),
    (
        "Falling speed lines",
        EFFECT,
        Art::Framed {
            aspect: 1.0,
            ink: |x, y, aspect, px| [speed(y, x, 1.0 / aspect.max(0.01), px), 0.0],
        },
    ),
    (
        "Flash",
        EFFECT,
        Art::Framed {
            aspect: 1.0,
            ink: |x, y, aspect, px| [flash(x, y, aspect, px), 0.0],
        },
    ),
    (
        "Gloom lines",
        EFFECT,
        Art::Framed {
            aspect: 1.0,
            ink: |x, y, aspect, px| [gloom(x, y, aspect, px), 0.0],
        },
    ),
    // Balloons: an outline in the drawing color round white paper.
    (
        "Round balloon",
        BALLOON,
        Art::Framed {
            aspect: 1.4,
            ink: |x, y, _, px| round_balloon(x, y, px),
        },
    ),
    (
        "Thought balloon",
        BALLOON,
        Art::Framed {
            aspect: 1.4,
            ink: |x, y, _, px| thought_balloon(x, y, px),
        },
    ),
    (
        "Shout balloon",
        BALLOON,
        Art::Framed {
            aspect: 1.4,
            ink: |x, y, _, px| shout_balloon(x, y, px),
        },
    ),
    (
        "Whisper balloon",
        BALLOON,
        Art::Framed {
            aspect: 1.4,
            ink: |x, y, _, px| whisper_balloon(x, y, px),
        },
    ),
    (
        "Wavy balloon",
        BALLOON,
        Art::Framed {
            aspect: 1.4,
            ink: |x, y, _, px| wavy_balloon(x, y, px),
        },
    ),
    (
        "Caption box",
        BALLOON,
        Art::Framed {
            aspect: 1.8,
            ink: |x, y, _, px| caption_box(x, y, px),
        },
    ),
    // Frame templates: a frame border layer of each layout.
    ("One panel", TEMPLATE, Art::Frames(0)),
    ("Two rows", TEMPLATE, Art::Frames(1)),
    ("Three rows", TEMPLATE, Art::Frames(2)),
    ("Four rows (4-koma)", TEMPLATE, Art::Frames(3)),
    ("Two by two", TEMPLATE, Art::Frames(4)),
    ("Manga page (2, 1, 2)", TEMPLATE, Art::Frames(5)),
    ("Two by three", TEMPLATE, Art::Frames(6)),
];

// Ink a pixel.

/// 1 at or past `edge`, else 0.
fn step(value: f32, edge: f32) -> f32 {
    if value > edge { 1.0 } else { 0.0 }
}

/// A line `width` pixels thick every `period` pixels along `t`, its edges
/// smoothed over a pixel.
fn bar(t: f32, period: f32, width: f32) -> f32 {
    let at = t.rem_euclid(period);
    let away = at.min(period - at);
    (width / 2.0 - away + 0.5).clamp(0.0, 1.0)
}

/// Halftone dots on a 45 degree grid of `cell` pixel cells covering
/// `share`.
fn dots(x: f32, y: f32, share: f32, cell: f32) -> f32 {
    let (s, c) = std::f32::consts::FRAC_PI_4.sin_cos();
    let (u, v) = ((x * c + y * s) / cell, (-x * s + y * c) / cell);
    let (du, dv) = (u - u.round(), v - v.round());
    let away = du.hypot(dv) * cell;
    let radius = cell * (share / std::f32::consts::PI).sqrt();
    (radius - away + 0.5).clamp(0.0, 1.0)
}

/// A pixel's own random value, 0 to 1, the same every time.
fn noise(x: f32, y: f32) -> f32 {
    hash2(x as i64 as u32, y as i64 as u32)
}

/// A random value 0 to 1 for the pair `(a, b)`.
fn hash2(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xFF) as f32 / 255.0
}

/// A random value 0 to 1 for `n`.
fn hash1(n: i64) -> f32 {
    hash2(n as u32, (n >> 32) as u32 ^ 0x5bd1_e995)
}

/// Wavy rings round a far centre, like the grain of a plank.
fn wood(x: f32, y: f32) -> f32 {
    let wobble = (y / 37.0).sin() * 6.0 + (y / 11.0).sin() * 1.5;
    let ring = (x + wobble + (y * 0.02).sin() * 20.0) / 9.0;
    let at = ring - ring.floor();
    let width = 0.12 + 0.1 * hash1(ring.floor() as i64);
    if at < width { 1.0 } else { 0.0 }
}

// Drawn whole: shapes by their signed distance (inside below zero).

/// How much of a pixel `px` wide a shape covers at signed distance `d`.
fn cover(d: f32, px: f32) -> f32 {
    (0.5 - d / px.max(1e-4)).clamp(0.0, 1.0)
}

/// A line `width` thick along the edge of a shape at signed distance `d`.
fn outline(d: f32, width: f32, px: f32) -> f32 {
    cover(d.abs() - width / 2.0, px)
}

/// The signed distance to an ellipse of half axes `a` and `b` round the
/// middle (close to the true distance, enough for an outline).
fn ellipse(x: f32, y: f32, a: f32, b: f32) -> f32 {
    let k = (x / a).hypot(y / b);
    if k < 1e-6 {
        return -a.min(b);
    }
    // Scaled by how fast k grows there, so the line stays even round it.
    let grad = ((x / (a * a)).hypot(y / (b * b))) / k;
    (k - 1.0) / grad.max(1e-6)
}

/// The signed distance to the polygon of `points` (any shape, in order).
fn polygon(x: f32, y: f32, points: &[[f32; 2]]) -> f32 {
    let mut d = f32::MAX;
    let mut inside = false;
    let n = points.len();
    for i in 0..n {
        let a = points[i];
        let b = points[(i + n - 1) % n];
        let (ex, ey) = (b[0] - a[0], b[1] - a[1]);
        let (wx, wy) = (x - a[0], y - a[1]);
        let t = ((wx * ex + wy * ey) / (ex * ex + ey * ey).max(1e-9)).clamp(0.0, 1.0);
        d = d.min((wx - ex * t).hypot(wy - ey * t));
        let crosses = (a[1] > y) != (b[1] > y);
        if crosses && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
    }
    if inside { -d } else { d }
}

/// The ink and paper of a shape at signed distance `d`, outlined `width`
/// thick.
fn outlined(d: f32, width: f32, px: f32) -> [f32; 2] {
    [outline(d, width, px), cover(d, px)]
}

/// The usual line of a balloon.
const LINE: f32 = 0.035;

/// An oval with a tail down to the lower left.
fn round_balloon(x: f32, y: f32, px: f32) -> [f32; 2] {
    let body = ellipse(x, y + 0.12, 1.25, 0.78);
    let tail = polygon(x, y, &[[-0.55, 0.35], [-0.2, 0.45], [-0.85, 0.98]]);
    outlined(body.min(tail), LINE, px)
}

/// Bumps round an oval, and three bubbles trailing off.
fn thought_balloon(x: f32, y: f32, px: f32) -> [f32; 2] {
    let (a, b) = (1.05, 0.6);
    let mut d = ellipse(x, y + 0.15, a, b);
    let bumps = 14;
    for i in 0..bumps {
        let angle = i as f32 / bumps as f32 * std::f32::consts::TAU;
        let (cx, cy) = (angle.cos() * a, angle.sin() * b - 0.15);
        d = d.min((x - cx).hypot(y - cy) - 0.2);
    }
    let mut ink = outline(d, LINE, px);
    let mut paper = cover(d, px);
    for (cx, cy, r) in [(-0.75, 0.62, 0.11), (-0.95, 0.8, 0.075), (-1.1, 0.93, 0.05)] {
        let bubble = (x - cx).hypot(y - cy) - r;
        ink = ink.max(outline(bubble, LINE * 0.8, px));
        paper = paper.max(cover(bubble, px));
    }
    [ink, paper]
}

/// A star of uneven spikes round an oval: a shout.
fn shout_balloon(x: f32, y: f32, px: f32) -> [f32; 2] {
    let spikes = 18;
    let mut points = Vec::with_capacity(spikes * 2);
    for i in 0..spikes * 2 {
        let angle = i as f32 / (spikes * 2) as f32 * std::f32::consts::TAU;
        let out = if i % 2 == 0 {
            0.98 + 0.25 * hash1(i as i64 * 7 + 3)
        } else {
            0.72
        };
        points.push([angle.cos() * out * 1.22, angle.sin() * out * 0.8]);
    }
    outlined(polygon(x, y, &points), LINE, px)
}

/// An oval whose outline is a dashed line: a whisper.
fn whisper_balloon(x: f32, y: f32, px: f32) -> [f32; 2] {
    let d = ellipse(x, y + 0.05, 1.25, 0.85);
    let angle = (y + 0.05).atan2(x / 1.25 * 0.85);
    let dash = (angle / std::f32::consts::TAU * 36.0).rem_euclid(1.0) < 0.55;
    let ink = if dash {
        outline(d, LINE * 0.8, px)
    } else {
        0.0
    };
    [ink, cover(d, px)]
}

/// An oval whose edge waves: a shaky voice.
fn wavy_balloon(x: f32, y: f32, px: f32) -> [f32; 2] {
    let angle = y.atan2(x);
    let wave = 1.0 + 0.045 * (angle * 16.0).sin();
    let d = ellipse(x / wave, y / wave, 1.2, 0.82);
    outlined(d, LINE, px)
}

/// A box for narration.
fn caption_box(x: f32, y: f32, px: f32) -> [f32; 2] {
    let d = polygon(x, y, &[[-1.6, -0.7], [1.6, -0.7], [1.6, 0.7], [-1.6, 0.7]]);
    outlined(d, LINE * 0.8, px)
}

/// Lines converging on the middle: `count` of them round, none inside
/// an oval `clear` of the box's height across. Each starts outside the
/// box and runs in to a point.
fn focus(x: f32, y: f32, aspect: f32, px: f32, count: i64, clear: f32) -> f32 {
    let r = x.hypot(y);
    let angle = y.atan2(x);
    let slice = std::f32::consts::TAU / count as f32;
    let index = (angle / slice).round() as i64;
    let mut ink = 0.0_f32;
    // This line and its two neighbours, whose taper may reach here.
    for k in index - 1..=index + 1 {
        let wrapped = k.rem_euclid(count);
        let jitter = (hash1(wrapped * 31 + 7) - 0.5) * slice * 0.8;
        let line_angle = k as f32 * slice + jitter;
        // Where it ends inside: the clear oval, pushed out a little more
        // for some lines.
        let (c, s) = (line_angle.cos(), line_angle.sin());
        let oval = 1.0 / ((c / (clear * aspect)).hypot(s / clear)).max(1e-3);
        let inner = oval * (1.0 + 0.5 * hash1(wrapped * 17 + 1));
        let outer = aspect.hypot(1.0) * 1.05;
        if r <= inner {
            continue;
        }
        let t = ((r - inner) / (outer - inner)).clamp(0.0, 1.0);
        let width = (0.004 + 0.012 * hash1(wrapped * 13 + 5)) * t.sqrt() * 2.0;
        let off = (angle - line_angle + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        let distance = r * off.abs();
        ink = ink.max(cover(distance - width / 2.0, px));
    }
    ink
}

/// Streaks across the box, each tapered at both ends, as speed shows.
fn speed(x: f32, y: f32, aspect: f32, px: f32) -> f32 {
    let spacing = 0.018;
    let row = (y / spacing).floor() as i64;
    let mut ink = 0.0_f32;
    for k in row - 1..=row + 1 {
        if hash1(k * 5 + 11) < 0.35 {
            continue;
        }
        let centre = (k as f32 + 0.5) * spacing + (hash1(k * 7 + 3) - 0.5) * spacing * 0.6;
        let length = (0.6 + 1.2 * hash1(k * 11 + 2)) * aspect;
        let start = -aspect - 0.1 + hash1(k * 13 + 9) * (2.0 * aspect + 0.2 - length * 0.5);
        let t = ((x - start) / length).clamp(0.0, 1.0);
        if x < start || x > start + length {
            continue;
        }
        let taper = (t * (1.0 - t) * 4.0).min(1.0);
        let width = (0.002 + 0.006 * hash1(k * 17 + 4)) * taper;
        ink = ink.max(cover((y - centre).abs() - width / 2.0, px));
    }
    ink
}

/// Black round the edges with white spikes bursting out of the middle.
fn flash(x: f32, y: f32, aspect: f32, px: f32) -> f32 {
    let r = x.hypot(y);
    let angle = y.atan2(x);
    let spikes = 64;
    let slice = std::f32::consts::TAU / spikes as f32;
    let index = (angle / slice).floor() as i64;
    let within = (angle / slice) - index as f32;
    let reach = |k: i64| 0.45 + 0.75 * hash1(k.rem_euclid(spikes) * 19 + 3);
    // Each spike rises to its tip in its middle.
    let tip = reach(index);
    let edge = 0.38 + (tip - 0.38) * (1.0 - (within - 0.5).abs() * 2.0);
    // The spikes keep to the box's shorter side.
    cover(edge * aspect.min(1.0) - r, px * 1.5)
}

/// Upright lines hanging from the top, each fading out lower down: gloom.
fn gloom(x: f32, y: f32, aspect: f32, px: f32) -> f32 {
    let _ = aspect;
    let spacing = 0.03;
    let column = (x / spacing).floor() as i64;
    let mut ink = 0.0_f32;
    for k in column - 1..=column + 1 {
        let centre = (k as f32 + 0.5) * spacing + (hash1(k * 3 + 1) - 0.5) * spacing * 0.5;
        let reach = -1.0 + 0.5 + 0.9 * hash1(k * 23 + 6);
        if y > reach {
            continue;
        }
        let t = ((reach - y) / (reach + 1.0)).clamp(0.0, 1.0);
        let width = (0.003 + 0.004 * hash1(k * 29 + 8)) * t;
        ink = ink.max(cover((x - centre).abs() - width / 2.0, px));
    }
    ink
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique_and_every_kind_has_some() {
        let mut names: Vec<&str> = OWN.iter().map(|(name, ..)| *name).collect();
        names.sort_unstable();
        let count = names.len();
        names.dedup();
        assert_eq!(names.len(), count, "no two share a name");
        for kind in [TONE, PATTERN, EFFECT, BALLOON, TEMPLATE] {
            assert!(
                OWN.iter().filter(|(_, of, _)| *of == kind).count() >= 5,
                "{kind} has a library"
            );
        }
    }

    #[test]
    fn a_balloon_is_white_inside_and_outlined() {
        let px = 0.01;
        // The middle is paper with no ink; the edge carries the line.
        let [ink, paper] = round_balloon(0.0, -0.1, px);
        assert!(ink < 0.01 && paper > 0.99);
        let [ink, _] = round_balloon(1.25, -0.12, px);
        assert!(ink > 0.5, "{ink}");
        // Far outside there is nothing.
        assert_eq!(round_balloon(1.39, -0.99, px), [0.0, 0.0]);
    }

    #[test]
    fn focus_lines_leave_the_middle_clear_and_fill_the_edge() {
        let px = 0.004;
        let mut middle = 0.0;
        let mut edge = 0.0;
        for i in 0..400 {
            let angle = i as f32 / 400.0 * std::f32::consts::TAU;
            middle += focus(angle.cos() * 0.2, angle.sin() * 0.2, 1.0, px, 180, 0.45);
            edge += focus(angle.cos() * 1.3, angle.sin() * 1.3, 1.0, px, 180, 0.45);
        }
        assert!(middle < 1.0, "{middle}");
        assert!(edge > 40.0, "{edge}");
    }

    #[test]
    fn frames_match_layouts() {
        for (name, _, art) in OWN {
            if let Art::Frames(index) = art {
                assert_eq!(crate::manga::LAYOUTS[*index].0, *name);
            }
        }
    }
}