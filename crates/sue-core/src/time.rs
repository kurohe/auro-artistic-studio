//! Time. Video, audio, animation, slideshows, subtitles and screen recording
//! all share one clock: [`Time`] counts flicks (1/705 600 000 s), which
//! divide evenly by every common frame and sample rate, so frame and sample
//! positions convert without drift. [`Rate`] is an exact rational rate
//! (23.976 is 24000/1001, not a float) and [`Timecode`] reads and writes
//! SMPTE timecode, drop-frame included.

use std::fmt;
use std::ops::{Add, Neg, Sub};
use std::str::FromStr;

use crate::FLICKS_PER_SECOND;

/// A point or a duration on the global clock, in flicks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Time(pub i64);

impl Time {
    /// Zero.
    pub const ZERO: Self = Self(0);
    /// One second.
    pub const SECOND: Self = Self(FLICKS_PER_SECOND);

    /// From seconds, rounded to the nearest flick.
    #[must_use]
    pub fn from_seconds(seconds: f64) -> Self {
        Self((seconds * FLICKS_PER_SECOND as f64).round() as i64)
    }

    /// In seconds.
    #[must_use]
    pub fn seconds(self) -> f64 {
        self.0 as f64 / FLICKS_PER_SECOND as f64
    }

    /// The flick count.
    #[must_use]
    pub const fn flicks(self) -> i64 {
        self.0
    }

    /// The start of frame `frame` at `rate`.
    #[must_use]
    pub fn from_frames(frame: i64, rate: Rate) -> Self {
        Self(rate.flicks_for(frame))
    }

    /// The frame that contains this time at `rate` (floor).
    #[must_use]
    pub fn frame(self, rate: Rate) -> i64 {
        let numerator = i128::from(self.0) * i128::from(rate.numerator);
        let denominator = i128::from(FLICKS_PER_SECOND) * i128::from(rate.denominator);
        numerator.div_euclid(denominator) as i64
    }

    /// The start of sample `sample` at `sample_rate` Hz.
    #[must_use]
    pub fn from_samples(sample: i64, sample_rate: u32) -> Self {
        Self::from_frames(sample, Rate::new(sample_rate, 1))
    }

    /// The sample that contains this time at `sample_rate` Hz (floor).
    #[must_use]
    pub fn sample(self, sample_rate: u32) -> i64 {
        self.frame(Rate::new(sample_rate, 1))
    }

    /// Snapped down to the start of its frame at `rate`.
    #[must_use]
    pub fn snap(self, rate: Rate) -> Self {
        Self::from_frames(self.frame(rate), rate)
    }
}

impl Add for Time {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }
}

impl Sub for Time {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self(self.0.saturating_sub(other.0))
    }
}

impl Neg for Time {
    type Output = Self;
    fn neg(self) -> Self {
        Self(self.0.saturating_neg())
    }
}

/// An exact rational rate in events per second (frames, samples, ticks).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rate {
    numerator: u32,
    denominator: u32,
}

impl Rate {
    /// 23.976 fps (NTSC film).
    pub const FPS_23_976: Self = Self::new(24_000, 1001);
    /// 24 fps.
    pub const FPS_24: Self = Self::new(24, 1);
    /// 25 fps (PAL).
    pub const FPS_25: Self = Self::new(25, 1);
    /// 29.97 fps (NTSC).
    pub const FPS_29_97: Self = Self::new(30_000, 1001);
    /// 30 fps.
    pub const FPS_30: Self = Self::new(30, 1);
    /// `numerator / denominator` per second, reduced.
    ///
    /// # Panics
    /// If either part is zero.
    #[must_use]
    pub const fn new(numerator: u32, denominator: u32) -> Self {
        assert!(numerator > 0 && denominator > 0, "a rate must be positive");
        let (mut a, mut b) = (numerator, denominator);
        while b != 0 {
            let r = a % b;
            a = b;
            b = r;
        }
        Self {
            numerator: numerator / a,
            denominator: denominator / a,
        }
    }

    /// Numerator.
    #[must_use]
    pub const fn numerator(self) -> u32 {
        self.numerator
    }

    /// Denominator.
    #[must_use]
    pub const fn denominator(self) -> u32 {
        self.denominator
    }

    /// As a float, for display.
    #[must_use]
    pub fn as_f64(self) -> f64 {
        f64::from(self.numerator) / f64::from(self.denominator)
    }

    /// The flick position of event `index`, rounded to the nearest flick
    /// (exact for every common rate).
    #[must_use]
    pub fn flicks_for(self, index: i64) -> i64 {
        let numerator =
            i128::from(index) * i128::from(FLICKS_PER_SECOND) * i128::from(self.denominator);
        let denominator = i128::from(self.numerator);
        let half = denominator / 2;
        let rounded = if numerator >= 0 {
            (numerator + half) / denominator
        } else {
            (numerator - half) / denominator
        };
        rounded as i64
    }

}

impl fmt::Display for Rate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.denominator == 1 {
            write!(f, "{}", self.numerator)
        } else {
            write!(f, "{}/{}", self.numerator, self.denominator)
        }
    }
}

/// SMPTE timecode: hours, minutes, seconds and frames at a rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timecode {
    /// Hours.
    pub hours: u32,
    /// Minutes.
    pub minutes: u32,
    /// Seconds.
    pub seconds: u32,
    /// Frames.
    pub frames: u32,
    /// Drop-frame counting (written with `;` before the frames).
    pub drop_frame: bool,
}

impl Timecode {
}

impl fmt::Display for Timecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let separator = if self.drop_frame { ';' } else { ':' };
        write!(
            f,
            "{:02}:{:02}:{:02}{separator}{:02}",
            self.hours, self.minutes, self.seconds, self.frames
        )
    }
}

impl FromStr for Timecode {
    type Err = String;

    /// Parses `HH:MM:SS:FF` or drop-frame `HH:MM:SS;FF`.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let drop_frame = text.contains(';');
        let parts: Vec<u32> = text
            .split([':', ';'])
            .map(|part| part.trim().parse::<u32>())
            .collect::<Result<_, _>>()
            .map_err(|_| format!("`{text}` is not a timecode"))?;
        let [hours, minutes, seconds, frames] = parts[..] else {
            return Err(format!("`{text}` needs four fields"));
        };
        Ok(Self {
            hours,
            minutes,
            seconds,
            frames,
            drop_frame,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

}
