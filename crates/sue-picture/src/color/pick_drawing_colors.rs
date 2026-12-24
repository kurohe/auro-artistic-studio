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
#[path = "pick_drawing_colors_check_behavior.rs"]
mod tests;
