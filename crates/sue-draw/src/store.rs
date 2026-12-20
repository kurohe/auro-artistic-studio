//! Saving and loading: the mode, the tolerances and the knots, as plain
//! text. Numbers are written with Rust's shortest exact form, so a loaded
//! line is bit-for-bit the saved one and renders to the same pixels. The
//! ghost stroke is never stored.

use crate::geom::Vec2;
use crate::line::{FittedLine, Knot, Mode};
use std::fmt::{self, Write as _};

const MAGIC: &str = "sue-draw 1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadError(pub String);

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "cannot load fitted line: {}", self.0)
    }
}
impl std::error::Error for LoadError {}

fn bad<T>(what: &str) -> Result<T, LoadError> {
    Err(LoadError(what.to_string()))
}

impl FittedLine {
    pub fn save(&self) -> String {
        let mut s = String::new();
        let mode = if self.mode == Mode::Pixel { "pixel" } else { "smooth" };
        let _ = writeln!(s, "{MAGIC}\nmode {mode}\npos_tol {}\nrad_tol {}\nknots {}", self.pos_tol, self.rad_tol, self.knots.len());
        for k in &self.knots {
            let _ = write!(s, "k {} {} {} {}", k.pos.x, k.pos.y, k.radius, u8::from(k.corner));
            for (name, t) in [("in", k.tan_in), ("out", k.tan_out)] {
                if let Some(t) = t {
                    let _ = write!(s, " {name} {} {}", t.x, t.y);
                }
            }
            s.push('\n');
        }
        s
    }

    pub fn load(text: &str) -> Result<FittedLine, LoadError> {
        let mut lines = text.lines();
        if lines.next() != Some(MAGIC) {
            return bad("not a sue-draw line");
        }
        let mut field = |name: &str| -> Result<String, LoadError> {
            let l = lines.next().unwrap_or("");
            match l.strip_prefix(name).and_then(|r| r.strip_prefix(' ')) {
                Some(v) => Ok(v.to_string()),
                None => bad(&format!("expected `{name}`")),
            }
        };
        let mode = match field("mode")?.as_str() {
            "pixel" => Mode::Pixel,
            "smooth" => Mode::Smooth,
            _ => return bad("unknown mode"),
        };
        let num = |s: &str| s.parse::<f32>().ok().filter(|v| v.is_finite());
        let pos_tol = num(&field("pos_tol")?).ok_or_else(|| LoadError("bad pos_tol".into()))?;
        let rad_tol = num(&field("rad_tol")?).ok_or_else(|| LoadError("bad rad_tol".into()))?;
        let count: usize = field("knots")?.parse().map_err(|_| LoadError("bad knot count".into()))?;
        let mut line = FittedLine::new(mode, pos_tol, rad_tol);
        for _ in 0..count {
            let l = lines.next().unwrap_or("");
            let mut w = l.split_whitespace();
            if w.next() != Some("k") {
                return bad("expected a knot");
            }
            let mut take = || w.next().and_then(num);
            let (Some(x), Some(y), Some(r)) = (take(), take(), take()) else {
                return bad("bad knot");
            };
            let corner = match w.next() {
                Some("1") => true,
                Some("0") => false,
                _ => return bad("bad corner flag"),
            };
            let mut k = Knot::new(Vec2::new(x, y), r);
            let _ = corner; // corners are no longer allowed
            k.corner = false;
            while let Some(name) = w.next() {
                let (Some(tx), Some(ty)) = (w.next().and_then(num), w.next().and_then(num)) else {
                    return bad("bad tangent");
                };
                match name {
                    "in" => k.tan_in = Some(Vec2::new(tx, ty)),
                    "out" => k.tan_out = Some(Vec2::new(tx, ty)),
                    _ => return bad("unknown knot field"),
                }
            }
            line.knots.push(k);
        }
        Ok(line)
    }
}
