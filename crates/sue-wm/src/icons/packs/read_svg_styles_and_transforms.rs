//! Matrices, lengths, colors and styles of SVG.

use super::*;

/// An affine map: `x' = a x + c y + e`, `y' = b x + d y + f`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Matrix(pub(super) [f32; 6]);

impl Matrix {
    pub(super) const IDENTITY: Self = Self([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    /// `self` after `inner`: a point is mapped by `inner` first.
    pub(super) fn then(self, inner: Self) -> Self {
        let [a, b, c, d, e, f] = self.0;
        let [p, q, r, s, t, u] = inner.0;
        Self([
            a * p + c * q,
            b * p + d * q,
            a * r + c * s,
            b * r + d * s,
            a * t + c * u + e,
            b * t + d * u + f,
        ])
    }

    pub(super) fn map(self, [x, y]: Point) -> Point {
        let [a, b, c, d, e, f] = self.0;
        [a * x + c * y + e, b * x + d * y + f]
    }

    /// How much it scales a length, on average.
    pub(super) fn scale(self) -> f32 {
        let [a, b, c, d, ..] = self.0;
        (a * d - b * c).abs().sqrt()
    }

    /// Its scale and turn in degrees when it only turns, scales evenly
    /// and moves.
    pub(super) fn similarity(self) -> Option<(f32, f32)> {
        let [a, b, c, d, ..] = self.0;
        let near = 1e-5 * (a.abs() + b.abs()).max(1e-6);
        ((a - d).abs() <= near && (b + c).abs() <= near && a * d - b * c > 0.0)
            .then(|| (a.hypot(b), b.atan2(a).to_degrees()))
    }

    pub(super) fn is_finite(self) -> bool {
        self.0.iter().all(|number| number.is_finite())
    }
}

/// Reads a `transform` attribute.
pub(super) fn transform(text: &str) -> Option<Matrix> {
    let mut matrix = Matrix::IDENTITY;
    let mut rest = text.trim();
    while !rest.is_empty() {
        let open = rest.find('(')?;
        let close = rest.find(')')?;
        if close < open {
            return None;
        }
        let name = rest[..open].trim().trim_start_matches(',').trim();
        let numbers = numbers(&rest[open + 1..close])?;
        let step = match (name, numbers.as_slice()) {
            ("matrix", [a, b, c, d, e, f]) => Matrix([*a, *b, *c, *d, *e, *f]),
            ("translate", [x]) => Matrix([1.0, 0.0, 0.0, 1.0, *x, 0.0]),
            ("translate", [x, y]) => Matrix([1.0, 0.0, 0.0, 1.0, *x, *y]),
            ("scale", [s]) => Matrix([*s, 0.0, 0.0, *s, 0.0, 0.0]),
            ("scale", [x, y]) => Matrix([*x, 0.0, 0.0, *y, 0.0, 0.0]),
            ("rotate", [angle, around @ ..]) if around.is_empty() || around.len() == 2 => {
                let (sin, cos) = angle.to_radians().sin_cos();
                let turn = Matrix([cos, sin, -sin, cos, 0.0, 0.0]);
                if let [x, y] = around {
                    Matrix([1.0, 0.0, 0.0, 1.0, *x, *y])
                        .then(turn)
                        .then(Matrix([1.0, 0.0, 0.0, 1.0, -x, -y]))
                } else {
                    turn
                }
            }
            ("skewX", [angle]) => Matrix([1.0, 0.0, angle.to_radians().tan(), 1.0, 0.0, 0.0]),
            ("skewY", [angle]) => Matrix([1.0, angle.to_radians().tan(), 0.0, 1.0, 0.0, 0.0]),
            _ => return None,
        };
        matrix = matrix.then(step);
        rest = rest[close + 1..].trim_start();
    }
    matrix.is_finite().then_some(matrix)
}

/// Numbers apart by spaces or commas, as attributes write them.
pub(super) fn numbers(text: &str) -> Option<Vec<f32>> {
    // Path data reads numbers the way SVG writes them (`1-2` is two).
    let (paths, fault) = data::parse(&format!("M0 0 L{text}"));
    let list: Vec<f32> = text
        .split(|ch: char| ch.is_whitespace() || ch == ',')
        .filter(|piece| !piece.is_empty())
        .map(str::parse::<f32>)
        .collect::<Result<_, _>>()
        .ok()
        .or_else(|| {
            // Written close together: read pairs from the path reader.
            if fault.is_some() {
                return None;
            }
            Some(
                paths
                    .first()?
                    .segments
                    .iter()
                    .flat_map(|segment| segment.end())
                    .collect(),
            )
        })?;
    list.iter().all(|number| number.is_finite()).then_some(list)
}

/// A length: a number, or a number of `px`.
pub(super) fn length(text: &str) -> Option<f32> {
    let text = text.trim();
    let text = text.strip_suffix("px").unwrap_or(text).trim_end();
    text.parse::<f32>().ok().filter(|number| number.is_finite())
}

/// What a fill or a stroke is painted with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ink {
    None,
    /// Ink of a color: light or dark, which only a mask asks.
    Color {
        light: bool,
    },
}

/// Reads a paint. `None` when it cannot be read.
pub(super) fn ink(text: &str, problems: &mut Vec<Problem>) -> Option<Ink> {
    let text = text.trim();
    let lower = text.to_ascii_lowercase();
    let light = |r: f32, g: f32, b: f32| Ink::Color {
        light: 0.2126 * r + 0.7152 * g + 0.0722 * b >= 0.5,
    };
    Some(match lower.as_str() {
        "none" | "transparent" => Ink::None,
        "currentcolor" | "inherit" | "context-fill" | "context-stroke" => {
            Ink::Color { light: true }
        }
        "black" => Ink::Color { light: false },
        "white" => Ink::Color { light: true },
        _ if lower.starts_with("url(") => {
            if !problems.contains(&Problem::PlainInk) {
                problems.push(Problem::PlainInk);
            }
            Ink::Color { light: true }
        }
        _ if lower.starts_with('#') => {
            let hex = &lower[1..];
            let digit = |at: usize, wide: usize| {
                u8::from_str_radix(hex.get(at..at + wide)?, 16)
                    .ok()
                    .map(|value| {
                        if wide == 1 {
                            f32::from(value) / 15.0
                        } else {
                            f32::from(value) / 255.0
                        }
                    })
            };
            let (r, g, b) = match hex.len() {
                3 | 4 => (digit(0, 1)?, digit(1, 1)?, digit(2, 1)?),
                6 | 8 => (digit(0, 2)?, digit(2, 2)?, digit(4, 2)?),
                _ => return None,
            };
            light(r, g, b)
        }
        _ if lower.starts_with("rgb") => {
            let inner = lower.split_once('(')?.1.trim_end_matches(')');
            let mut channels = inner
                .split(|ch: char| ch == ',' || ch == '/' || ch.is_whitespace())
                .filter(|piece| !piece.is_empty())
                .map(|piece| {
                    piece.strip_suffix('%').map_or_else(
                        || piece.parse::<f32>().ok().map(|value| value / 255.0),
                        |percent| percent.parse::<f32>().ok().map(|value| value / 100.0),
                    )
                });
            let (r, g, b) = (channels.next()??, channels.next()??, channels.next()??);
            light(r, g, b)
        }
        // Any other color name: ink, light or dark by a guess that only a
        // mask would ask for.
        _ if lower.chars().all(|ch| ch.is_ascii_alphabetic()) && !lower.is_empty() => Ink::Color {
            light: !matches!(
                lower.as_str(),
                "navy" | "darkblue" | "maroon" | "darkgreen" | "indigo" | "purple"
            ),
        },
        _ => return None,
    })
}

/// What an element inherits and what it says itself.
#[derive(Clone, Copy, Debug)]
pub(super) struct Style {
    pub(super) fill: Ink,
    pub(super) stroke: Ink,
    /// In the element's own units.
    pub(super) width: f32,
    pub(super) even_odd: bool,
    pub(super) hidden: bool,
    pub(super) matrix: Matrix,
}

impl Style {
    /// SVG's starting point: filled in black, no stroke, a pen of 1.
    pub(super) const ROOT: Self = Self {
        fill: Ink::Color { light: false },
        stroke: Ink::None,
        width: 1.0,
        even_odd: false,
        hidden: false,
        matrix: Matrix::IDENTITY,
    };
}

/// The attributes that change the picture and are not read.
pub(super) const IGNORED: [&str; 11] = [
    "opacity",
    "fill-opacity",
    "stroke-opacity",
    "stroke-linecap",
    "stroke-linejoin",
    "clip-path",
    "filter",
    "stroke-dasharray",
    "marker-start",
    "marker-mid",
    "marker-end",
];

/// Elements that hold no drawing of their own, or only one used by name.
pub(super) const SILENT: [&str; 12] = [
    "title",
    "desc",
    "metadata",
    "defs",
    "mask",
    "clipPath",
    "symbol",
    "linearGradient",
    "radialGradient",
    "pattern",
    "marker",
    "filter",
];

/// How deep elements may nest; anything deeper is left out (and noted),
/// so that no file can exhaust the stack.
pub const DEEPEST: usize = 64;
