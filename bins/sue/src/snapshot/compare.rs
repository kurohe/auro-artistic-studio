//! Compares two folders of snapshots, scene by scene: how many pixels
//! differ and where. A restyle shows up in the scenes it was meant to
//! change and in no other; a move shows up nowhere.

use std::collections::BTreeSet;
use std::fmt;
use std::path::Path;

use sue_io::decode_png;

/// How one scene's picture in the second folder stands against the first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Every pixel is the same.
    Same,
    /// Some pixels differ.
    Differs {
        /// How many pixels differ.
        pixels: u64,
        /// How many pixels the picture has.
        of: u64,
        /// The smallest box holding every differing pixel: left, top,
        /// right and bottom, the last two exclusive.
        bounds: [u32; 4],
    },
    /// The two pictures are not the same size.
    Resized {
        /// Width and height in the first folder.
        before: [u32; 2],
        /// Width and height in the second folder.
        after: [u32; 2],
    },
    /// Only the first folder has the scene.
    OnlyBefore,
    /// Only the second folder has the scene.
    OnlyAfter,
}

impl fmt::Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Same => write!(f, "0"),
            Self::Differs {
                pixels,
                of,
                bounds: [left, top, right, bottom],
            } => write!(
                f,
                "{pixels} of {of} pixels differ, inside x {left} to {right}, y {top} to {bottom}"
            ),
            Self::Resized { before, after } => write!(
                f,
                "size changed from {} x {} to {} x {}",
                before[0], before[1], after[0], after[1]
            ),
            Self::OnlyBefore => write!(f, "only in the first folder"),
            Self::OnlyAfter => write!(f, "only in the second folder"),
        }
    }
}

/// One scene of a comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scene {
    /// The scene's name: its file name without `.png`.
    pub name: String,
    /// How its two pictures compare.
    pub verdict: Verdict,
    /// Whether the scene was said to change (see [`expected`]).
    pub expected: bool,
}

impl Scene {
    /// Whether the scene differs although nobody said it would.
    #[must_use]
    pub fn unexpected(&self) -> bool {
        self.verdict != Verdict::Same && !self.expected
    }
}

/// Whether `name` is one of the scenes said to change. A pattern is a
/// scene's name, or the start of one followed by `*`.
#[must_use]
pub fn expected(name: &str, changed: &[String]) -> bool {
    changed
        .iter()
        .any(|pattern| match pattern.strip_suffix('*') {
            Some(start) => name.starts_with(start),
            None => name == pattern,
        })
}

/// The comparison as text: one line per scene, then the totals.
#[must_use]
pub fn report(scenes: &[Scene]) -> String {
    let width = scenes
        .iter()
        .map(|scene| scene.name.len())
        .max()
        .unwrap_or(0);
    let mut text = String::new();
    for scene in scenes {
        let note = match (&scene.verdict, scene.expected) {
            (Verdict::Same, true) => " (said to change, did not)",
            (Verdict::Same, false) => "",
            (_, true) => " (said to change)",
            (_, false) => " (UNEXPECTED)",
        };
        text.push_str(&format!(
            "{:<width$}  {}{note}\n",
            scene.name, scene.verdict
        ));
    }
    let differing = scenes
        .iter()
        .filter(|scene| scene.verdict != Verdict::Same)
        .count();
    let unexpected = scenes.iter().filter(|scene| scene.unexpected()).count();
    text.push_str(&format!(
        "{} scenes compared: {} the same, {differing} differ, {unexpected} of them unexpected.\n",
        scenes.len(),
        scenes.len() - differing
    ));
    text
}

/// Compares every scene in two folders, by the name of its PNG. `changed`
/// says which scenes were meant to change (see [`expected`]).
///
/// # Errors
/// If a folder cannot be read or a picture in it does not decode.
pub fn compare_folders(
    before: &Path,
    after: &Path,
    changed: &[String],
) -> Result<Vec<Scene>, String> {
    let before_names = scene_names(before)?;
    let after_names = scene_names(after)?;
    let names: BTreeSet<String> = before_names.union(&after_names).cloned().collect();
    let mut scenes = Vec::with_capacity(names.len());
    for name in names {
        let verdict = match (before_names.contains(&name), after_names.contains(&name)) {
            (true, false) => Verdict::OnlyBefore,
            (false, true) => Verdict::OnlyAfter,
            _ => compare_pictures(
                &read_picture(before, &name)?,
                &read_picture(after, &name)?,
            )?,
        };
        scenes.push(Scene {
            expected: expected(&name, changed),
            name,
            verdict,
        });
    }
    Ok(scenes)
}

/// The names of the PNG files in `dir`, without `.png`.
fn scene_names(dir: &Path) -> Result<BTreeSet<String>, String> {
    let entries = std::fs::read_dir(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let mut names = BTreeSet::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("{}: {error}", dir.display()))?;
        let file = entry.file_name().to_string_lossy().into_owned();
        if let Some(name) = file.strip_suffix(".png") {
            names.insert(name.to_owned());
        }
    }
    Ok(names)
}

fn read_picture(dir: &Path, name: &str) -> Result<sue_core::RasterTile2D, String> {
    let path = dir.join(format!("{name}.png"));
    let bytes = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    decode_png(&bytes)
        .map(|decoded| decoded.tile)
        .map_err(|error| format!("{}: {error}", path.display()))
}

/// How two decoded pictures of one scene compare, pixel by pixel.
fn compare_pictures(
    before: &sue_core::RasterTile2D,
    after: &sue_core::RasterTile2D,
) -> Result<Verdict, String> {
    let size_before = [before.width(), before.height()];
    let size_after = [after.width(), after.height()];
    if size_before != size_after {
        return Ok(Verdict::Resized {
            before: size_before,
            after: size_after,
        });
    }
    let (Some(a), Some(b)) = (before.bytes(), after.bytes()) else {
        return Err("a picture has no pixels".to_owned());
    };
    let width = size_before[0].max(1);
    let mut pixels = 0_u64;
    let mut bounds = [u32::MAX, u32::MAX, 0, 0];
    for (index, (p, q)) in a.chunks_exact(4).zip(b.chunks_exact(4)).enumerate() {
        if p != q {
            pixels += 1;
            let x = index as u32 % width;
            let y = index as u32 / width;
            bounds = [
                bounds[0].min(x),
                bounds[1].min(y),
                bounds[2].max(x + 1),
                bounds[3].max(y + 1),
            ];
        }
    }
    Ok(if pixels == 0 {
        Verdict::Same
    } else {
        Verdict::Differs {
            pixels,
            of: u64::from(size_before[0]) * u64::from(size_before[1]),
            bounds,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sue_io::encode_png_rgba;

    /// A `width` by `height` picture, gray all over.
    fn gray(width: u32, height: u32) -> Vec<u8> {
        [90, 90, 90, 255].repeat((width * height) as usize)
    }

    fn set(pixels: &mut [u8], width: u32, x: u32, y: u32) {
        let at = ((y * width + x) * 4) as usize;
        pixels[at] = 200;
    }

    /// A fresh, empty folder for one test.
    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "sue-snapshot-compare-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(dir: &Path, name: &str, width: u32, height: u32, pixels: &[u8]) {
        let png = encode_png_rgba(width, height, pixels).unwrap();
        std::fs::write(dir.join(format!("{name}.png")), png).unwrap();
    }

    #[test]
    fn patterns_name_a_scene_or_the_start_of_several() {
        let changed = ["04-settings-appearance".to_owned(), "20-phone*".to_owned()];
        assert!(expected("04-settings-appearance", &changed));
        assert!(!expected("04b-color-wheel", &changed));
        assert!(expected("20-phone-hub", &changed));
        assert!(!expected("22-tablet-hub", &changed));
        assert!(!expected("00-hub", &[]));
    }

}
