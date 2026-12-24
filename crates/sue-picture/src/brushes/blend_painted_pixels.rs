//! The Blend tool (Clip Studio Paint's J): brushes that rework the pixels
//! already there instead of adding paint. Finger Tip drags color along the
//! stroke, and Liquify moves the picture itself: Push
//! carries it along, Expand swells it, Pinch draws it in and Twirl turns it
//! either way
//! ([`LiquifyMode`]).
//!
//! Each dab reads a copy of the pixels it covers from before the dab, so a
//! dab never reads its own result, and falls off smoothly to the rim.

/// What a Blend dab does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlendKind {
    /// Drags color along the stroke (Finger Tip).
    Smudge,
    /// Moves the picture along the stroke (Liquify, Push).
    Push,
    /// Swells the picture from the middle (Liquify, Expand).
    Expand,
    /// Draws the picture into the middle (Liquify, Pinch).
    Pinch,
    /// Turns the picture around the middle counterclockwise on the
    /// screen (Liquify, Twirl).
    Twirl,
    /// Turns it clockwise.
    TwirlBack,
}

impl BlendKind {
    /// The dab a Blend sub tool's mode names; `None` for [`BLUR`], which is
    /// not dabbed (Sue Paint strokes it with `sue-draw`).
    #[must_use]
    pub const fn of_mode(mode: u8) -> Option<Self> {
        Some(match mode {
            BLUR => return None,
            1 => Self::Smudge,
            2 => Self::Push,
            3 => Self::Expand,
            4 => Self::Pinch,
            7 => Self::TwirlBack,
            _ => Self::Twirl,
        })
    }
}

/// The Liquify sub tool's modes (in Clip Studio
/// Paint's order). A mode is the sub tool's `mode`, so [`BlendKind::of_mode`]
/// reads it like any Blend sub tool's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LiquifyMode {
    /// Carries the picture along the stroke.
    Push,
    /// Swells it from the middle.
    Expand,
    /// Draws it into the middle.
    Pinch,
    /// Turns it clockwise.
    TwirlClockwise,
    /// Turns it counterclockwise.
    TwirlCounterclockwise,
}

impl LiquifyMode {
    /// Every mode, in Tool Property's order.
    pub const ALL: [Self; 5] = [
        Self::Push,
        Self::Expand,
        Self::Pinch,
        Self::TwirlClockwise,
        Self::TwirlCounterclockwise,
    ];

    /// The sub tool mode that means it. The first four are the modes the
    /// four Liquify sub tools of Sue 0.0.75 had (its Twirl turned
    /// counterclockwise on the screen).
    #[must_use]
    pub const fn mode(self) -> u8 {
        match self {
            Self::Push => 2,
            Self::Expand => 3,
            Self::Pinch => 4,
            Self::TwirlClockwise => 7,
            Self::TwirlCounterclockwise => 5,
        }
    }

    /// The mode sub tool mode `mode` means, if it is a Liquify one.
    #[must_use]
    pub fn of_mode(mode: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|found| found.mode() == mode)
    }

    /// Its stable name in saved settings.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Push => "push",
            Self::Expand => "expand",
            Self::Pinch => "pinch",
            Self::TwirlClockwise => "twirl_clockwise",
            Self::TwirlCounterclockwise => "twirl_counterclockwise",
        }
    }

    /// What people read.
    #[must_use]
    pub fn label(self) -> String {
        match self {
            Self::Push => tr!("liquify-push"),
            Self::Expand => tr!("liquify-expand"),
            Self::Pinch => tr!("liquify-pinch"),
            Self::TwirlClockwise => tr!("liquify-twirl-clockwise"),
            Self::TwirlCounterclockwise => tr!("liquify-twirl-counterclockwise"),
        }
    }
}

/// `true` if a Blend sub tool of mode `mode` liquifies.
#[must_use]
pub fn is_liquify(mode: u8) -> bool {
    LiquifyMode::of_mode(mode).is_some()
}

/// The Blend tool's Blur sub tool's mode.
pub const BLUR: u8 = 0;

/// The Blend tool's Copy stamp sub tool's mode.
pub const COPY_STAMP: u8 = 6;

/// One Copy stamp dab at `center` (layer pixels), `radius` wide, at
/// `strength`: paints in what `source` (the layer as it was when the
/// stroke began, as large as `pixels`) holds `offset` away. Returns the
/// rectangle it changed, `[x0, y0, x1, y1]`.
#[allow(clippy::too_many_arguments, reason = "a dab's whole description")]
pub fn stamp(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    source: &[u8],
    center: [f32; 2],
    radius: f32,
    strength: f32,
    offset: [f32; 2],
) -> Option<[u32; 4]> {
    let clamp = |value: f32, top: u32| (value.max(0.0) as u32).min(top);
    let (x0, y0) = (
        clamp(center[0] - radius - 1.0, width),
        clamp(center[1] - radius - 1.0, height),
    );
    let (x1, y1) = (
        clamp(center[0] + radius + 2.0, width),
        clamp(center[1] + radius + 2.0, height),
    );
    if x1 <= x0 || y1 <= y0 || source.len() != pixels.len() {
        return None;
    }
    let strength = strength.clamp(0.0, 1.0);
    let reach_sq = radius.max(0.5) * radius.max(0.5);
    for y in y0..y1 {
        let py = y as f32 + 0.5;
        for x in x0..x1 {
            let px = x as f32 + 0.5;
            let (dx, dy) = (px - center[0], py - center[1]);
            // Firmer than a blur: whole inside, softening at the rim.
            let t = ((dx * dx + dy * dy) / reach_sq).clamp(0.0, 1.0);
            let weight = (1.0 - t * t * t) * strength;
            if weight <= 0.0 {
                continue;
            }
            let (sx, sy) = (px + offset[0], py + offset[1]);
            if sx < 0.0 || sy < 0.0 || sx >= width as f32 || sy >= height as f32 {
                continue;
            }
            let from = crate::warp::sample(source, width, height, sx, sy);
            let at = ((y * width + x) * 4) as usize;
            let here = [pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]];
            pixels[at..at + 4].copy_from_slice(&mix(here, from, weight));
        }
    }
    Some([x0, y0, x1, y1])
}

/// How much a dab acts at a squared distance from its middle over its
/// squared radius: 1 in the middle to 0 at the rim. With `hardness` (0 to
/// 1) it stays whole that far out, then falls off over what is left.
fn falloff_sq(t_sq: f32, hardness: f32) -> f32 {
    let t_sq = t_sq.clamp(0.0, 1.0);
    let hard = hardness.clamp(0.0, 0.99);
    if hard <= 0.0 {
        let u = 1.0 - t_sq;
        return u * u;
    }
    let t = t_sq.sqrt();
    if t <= hard {
        return 1.0;
    }
    let s = (t - hard) / (1.0 - hard);
    let u = 1.0 - s * s;
    u * u
}

/// One dab of `kind` at `center` (layer pixels), `radius` wide, at
/// `strength` (0 to 1), the pen having just moved by `motion`. Works in
/// place on RGBA8 `pixels` of `width` by `height`; returns the rectangle
/// it changed, `[x0, y0, x1, y1]`.
#[allow(
    clippy::too_many_arguments,
    reason = "a dab and the pixels it lands on"
)]
pub fn dab(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    kind: BlendKind,
    center: [f32; 2],
    radius: f32,
    strength: f32,
    motion: [f32; 2],
) -> Option<[u32; 4]> {
    dab_hard(
        pixels, width, height, kind, center, radius, strength, motion, 0.0,
    )
}

/// [`dab`] with a `hardness` (0 to 1): how far out from the middle the
/// dab acts in full before it falls off (Liquify's Hardness).
#[allow(
    clippy::too_many_arguments,
    reason = "a dab and the pixels it lands on"
)]
pub fn dab_hard(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    kind: BlendKind,
    center: [f32; 2],
    radius: f32,
    strength: f32,
    motion: [f32; 2],
    hardness: f32,
) -> Option<[u32; 4]> {
    let reach = radius + motion[0].abs().max(motion[1].abs()) + 3.0;
    let clamp = |value: f32, top: u32| (value.max(0.0) as u32).min(top);
    let (x0, y0) = (
        clamp(center[0] - reach, width),
        clamp(center[1] - reach, height),
    );
    let (x1, y1) = (
        clamp(center[0] + reach + 1.0, width),
        clamp(center[1] + reach + 1.0, height),
    );
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    // A copy of the patch from before this dab, to read from.
    let (pw, ph) = (x1 - x0, y1 - y0);
    let mut patch = vec![0; (pw * ph * 4) as usize];
    for y in 0..ph {
        let from = (((y0 + y) * width + x0) * 4) as usize;
        let to = (y * pw * 4) as usize;
        patch[to..to + (pw * 4) as usize].copy_from_slice(&pixels[from..from + (pw * 4) as usize]);
    }
    let read = |x: f32, y: f32| crate::warp::sample(&patch, pw, ph, x - x0 as f32, y - y0 as f32);
    let strength = strength.clamp(0.0, 1.0);
    // Only the disc changes: each row from where it meets the circle to
    // where it leaves, and the weight from the squared distance.
    let reach_sq = radius.max(0.5) * radius.max(0.5);
    let mut changed: Option<[u32; 4]> = None;
    for y in y0..y1 {
        let py = y as f32 + 0.5;
        let dy = py - center[1];
        let half_sq = reach_sq - dy * dy;
        if half_sq <= 0.0 {
            continue;
        }
        let half = half_sq.sqrt();
        let from = clamp((center[0] - half - 0.5).floor(), width).max(x0);
        let to = clamp((center[0] + half + 0.5).ceil() + 1.0, width).min(x1);
        for x in from..to {
            let px = x as f32 + 0.5;
            let dx = px - center[0];
            let weight = falloff_sq((dx * dx + dy * dy) / reach_sq, hardness) * strength;
            if weight <= 0.0 {
                continue;
            }
            let at = ((y * width + x) * 4) as usize;
            let here = [pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]];
            let new = match kind {
                BlendKind::Smudge => mix(here, read(px - motion[0], py - motion[1]), weight),
                BlendKind::Push => read(px - motion[0] * weight, py - motion[1] * weight),
                BlendKind::Expand | BlendKind::Pinch => {
                    let pull = if kind == BlendKind::Expand {
                        -0.12
                    } else {
                        0.12
                    } * weight;
                    read(center[0] + dx * (1.0 + pull), center[1] + dy * (1.0 + pull))
                }
                BlendKind::Twirl | BlendKind::TwirlBack => {
                    let turn = if kind == BlendKind::Twirl {
                        0.18
                    } else {
                        -0.18
                    };
                    let (sin, cos) = (turn * weight).sin_cos();
                    read(
                        center[0] + dx * cos - dy * sin,
                        center[1] + dx * sin + dy * cos,
                    )
                }
            };
            if new != here {
                pixels[at..at + 4].copy_from_slice(&new);
                changed = Some(changed.map_or([x, y, x + 1, y + 1], |[a, b, c, d]| {
                    [a.min(x), b.min(y), c.max(x + 1), d.max(y + 1)]
                }));
            }
        }
    }
    changed
}

/// `a` moved `t` (0 to 1) of the way to `b`, over premultiplied alpha.
fn mix(a: [u8; 4], b: [u8; 4], t: f32) -> [u8; 4] {
    let (aa, ba) = (f32::from(a[3]) / 255.0, f32::from(b[3]) / 255.0);
    let alpha = aa + (ba - aa) * t;
    if alpha <= 0.0 {
        return [0; 4];
    }
    let channel = |index: usize| {
        let value =
            f32::from(a[index]) * aa + (f32::from(b[index]) * ba - f32::from(a[index]) * aa) * t;
        (value / alpha + 0.5).clamp(0.0, 255.0) as u8
    };
    [
        channel(0),
        channel(1),
        channel(2),
        (alpha * 255.0 + 0.5) as u8,
    ]
}

#[cfg(test)]
#[path = "blend_painted_pixels_check_behavior.rs"]
mod tests;
