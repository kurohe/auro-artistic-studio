//! Drawing colors: HSV for the color wheel and the recent-color history.

pub use sue_io::picture_ops::Hsv;

/// sRGB bytes as 0 to 1.
#[must_use]
pub fn unit(rgb: [u8; 3]) -> [f32; 3] {
    rgb.map(|value| f32::from(value) / 255.0)
}

/// 0 to 1 as sRGB bytes.
#[must_use]
pub fn bytes(rgb: [f32; 3]) -> [u8; 3] {
    rgb.map(|value| (value.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// `#rrggbb`.
#[must_use]
pub fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Reads `#rrggbb` or `rrggbb`.
#[must_use]
pub fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let digits = text.trim().trim_start_matches('#');
    if digits.len() != 6 || !digits.is_ascii() {
        return None;
    }
    let part = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).ok();
    Some([part(0)?, part(2)?, part(4)?])
}

/// Recently used colors, newest first, without repeats.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct History {
    colors: Vec<[u8; 3]>,
}

impl History {
    /// How many colors it keeps.
    pub const LIMIT: usize = 48;

    /// Remembers `color` as the newest.
    pub fn push(&mut self, color: [u8; 3]) {
        self.colors.retain(|old| *old != color);
        self.colors.insert(0, color);
        self.colors.truncate(Self::LIMIT);
    }

    /// The colors, newest first.
    #[must_use]
    pub fn colors(&self) -> &[[u8; 3]] {
        &self.colors
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_round_trips_through_rgb() {
        for rgb in [
            [255, 0, 0],
            [0, 128, 255],
            [12, 200, 90],
            [255, 255, 255],
            [0, 0, 0],
        ] {
            let back = bytes(Hsv::from_rgb(unit(rgb)).to_rgb());
            assert_eq!(back, rgb);
        }
        let red = Hsv::from_rgb([1.0, 0.0, 0.0]);
        assert_eq!((red.h, red.s, red.v), (0.0, 1.0, 1.0));
        let blue = Hsv::from_rgb([0.0, 0.0, 1.0]);
        assert!((blue.h - 240.0).abs() < 1e-3);
    }

    #[test]
    fn hex_text_reads_and_writes() {
        assert_eq!(hex([255, 16, 0]), "#ff1000");
        assert_eq!(parse_hex("#FF1000"), Some([255, 16, 0]));
        assert_eq!(parse_hex("ff1000"), Some([255, 16, 0]));
        assert_eq!(parse_hex("#ff10"), None);
        assert_eq!(parse_hex("#gg0000"), None);
    }

    #[test]
    fn history_keeps_the_newest_once() {
        let mut history = History::default();
        history.push([1, 1, 1]);
        history.push([2, 2, 2]);
        history.push([1, 1, 1]);
        assert_eq!(history.colors(), &[[1, 1, 1], [2, 2, 2]]);
        for value in 0..100 {
            history.push([value, 0, 0]);
        }
        assert_eq!(history.colors().len(), History::LIMIT);
    }
}
