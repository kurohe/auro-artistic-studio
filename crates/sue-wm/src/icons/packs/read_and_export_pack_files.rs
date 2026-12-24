//! Reading pack folders and archives, and exporting them.

use super::*;

/// Files by name, with their bytes.
pub(super) type Files = Vec<(String, Vec<u8>)>;

/// Files a pack may carry beside its icons, copied along: its licence
/// and a note from its maker.
pub(super) fn kept_beside(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let stem = lower
        .strip_suffix(".txt")
        .or_else(|| lower.strip_suffix(".md"))
        .unwrap_or(&lower);
    matches!(stem, "licence" | "license" | "readme" | "copying")
}

/// The files at the top of `folder` (no links, no folders), with notes
/// for what was left out.
pub(super) fn folder_files(folder: &Path) -> Result<(Files, Vec<Note>), PackError> {
    let mut files = Vec::new();
    let mut notes = Vec::new();
    let mut total = 0_u64;
    let mut entries: Vec<_> = std::fs::read_dir(folder)
        .map_err(|error| io(&error))?
        .filter_map(Result::ok)
        .collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(kind) = std::fs::symlink_metadata(entry.path()) else {
            continue;
        };
        if !kind.is_file() {
            notes.push(Note {
                file: name,
                problem: Problem::Skipped,
            });
            continue;
        }
        let wanted =
            name.eq_ignore_ascii_case(MANIFEST) || kept_beside(&name) || file_icon(&name).is_some();
        if !wanted {
            notes.push(Note {
                file: name,
                problem: Problem::Skipped,
            });
            continue;
        }
        if files.len() >= MOST_FILES {
            notes.push(Note {
                file: name,
                problem: Problem::TooManyFiles,
            });
            break;
        }
        if kind.len() > LARGEST_FILE {
            notes.push(Note {
                file: name,
                problem: Problem::Svg(svg::Problem::TooLarge { bytes: kind.len() }),
            });
            continue;
        }
        total += kind.len();
        if total > LARGEST_PACK {
            return Err(PackError::TooLarge);
        }
        let bytes = std::fs::read(entry.path()).map_err(|error| io(&error))?;
        files.push((name, bytes));
    }
    Ok((files, notes))
}

/// The sizes a zip archive says its files have, from its central
/// directory, before anything is inflated.
pub(super) fn declared_sizes(bytes: &[u8]) -> Option<Vec<u64>> {
    let u16_at = |at: usize| Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?));
    let u32_at = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    let floor = bytes.len().saturating_sub(65_557);
    let end = (floor..bytes.len().saturating_sub(21))
        .rev()
        .find(|at| u32_at(*at) == Some(0x0605_4b50))?;
    let count = usize::from(u16_at(end + 10)?);
    let mut at = u32_at(end + 16)? as usize;
    let mut sizes = Vec::with_capacity(count.min(MOST_FILES));
    for _ in 0..count {
        if u32_at(at)? != 0x0201_4b50 {
            return None;
        }
        sizes.push(u64::from(u32_at(at + 24)?));
        let skip = 46
            + usize::from(u16_at(at + 28)?)
            + usize::from(u16_at(at + 30)?)
            + usize::from(u16_at(at + 32)?);
        at += skip;
    }
    Some(sizes)
}

/// The files of a pack archive: those at its top, or in its one top
/// folder when everything is in one.
pub(super) fn archive_files(bytes: &[u8]) -> Result<(Files, Vec<Note>), PackError> {
    if bytes.len() as u64 > LARGEST_PACK {
        return Err(PackError::TooLarge);
    }
    let sizes = declared_sizes(bytes).ok_or_else(|| PackError::Archive(String::new()))?;
    if sizes.len() > 4 * MOST_FILES || sizes.iter().sum::<u64>() > LARGEST_PACK {
        return Err(PackError::TooLarge);
    }
    let entries = read_zip(bytes).map_err(PackError::Archive)?;
    let entries: Vec<(String, Vec<u8>)> = entries
        .into_iter()
        .map(|(name, data)| (name.replace('\\', "/"), data))
        .filter(|(name, _)| !name.starts_with("__MACOSX/") && !name.ends_with('/'))
        .collect();
    let top = |name: &str| name.split_once('/').map(|(first, _)| first.to_owned());
    let common = entries
        .first()
        .and_then(|(name, _)| top(name))
        .filter(|first| {
            entries
                .iter()
                .all(|(name, _)| top(name).as_deref() == Some(first.as_str()))
        });
    let mut files = Vec::new();
    let mut notes = Vec::new();
    for (name, data) in entries {
        let inner = match &common {
            Some(first) => name[first.len() + 1..].to_owned(),
            None => name,
        };
        let plain = !inner.contains('/') && !inner.is_empty() && inner != "." && inner != "..";
        let wanted = plain
            && (inner.eq_ignore_ascii_case(MANIFEST)
                || kept_beside(&inner)
                || file_icon(&inner).is_some());
        if !wanted {
            notes.push(Note {
                file: inner,
                problem: Problem::Skipped,
            });
        } else if data.len() as u64 > LARGEST_FILE {
            notes.push(Note {
                file: inner,
                problem: Problem::Svg(svg::Problem::TooLarge {
                    bytes: data.len() as u64,
                }),
            });
        } else if files.len() >= MOST_FILES {
            notes.push(Note {
                file: inner,
                problem: Problem::TooManyFiles,
            });
            break;
        } else {
            files.push((inner, data));
        }
    }
    Ok((files, notes))
}

// ----- Sue's own set as a pack --------------------------------------------------

/// The manifest of Sue's own set, the start of a new pack.
#[must_use]
pub fn sue_manifest() -> Manifest {
    Manifest {
        name: "Auro Artistic Studio".to_owned(),
        author: "The Auro Artistic Studio authors".to_owned(),
        licence: "the licence of Auro Artistic Studio".to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
        format: FORMAT,
        description: "Auro Artistic Studio's own icons, as a template for a new pack.".to_owned(),
    }
}

/// The files of Sue's own set as a pack, by name: `manifest` and an SVG
/// for every icon and every solid twin.
#[must_use]
pub fn sue_files(manifest: &Manifest) -> Vec<(String, String)> {
    let mut files = vec![(MANIFEST.to_owned(), manifest.write())];
    for icon in Icon::ALL {
        for style in IconStyle::ALL {
            if style == IconStyle::Solid && !icon.has_solid() {
                continue;
            }
            files.push((file_name(*icon, style), super::super::svg(*icon, style)));
        }
    }
    files
}

/// Writes Sue's own set into `folder` as a pack, so that a maker starts
/// from a template.
///
/// # Errors
/// A file cannot be written.
pub fn export(folder: &Path, manifest: &Manifest) -> Result<(), PackError> {
    std::fs::create_dir_all(folder).map_err(|error| io(&error))?;
    for (name, text) in sue_files(manifest) {
        std::fs::write(folder.join(name), text).map_err(|error| io(&error))?;
    }
    Ok(())
}

/// Sue's own set as a pack archive (`.zip`).
#[must_use]
pub fn export_archive(manifest: &Manifest) -> Vec<u8> {
    let mut zip = ZipWriter::new();
    for (name, text) in sue_files(manifest) {
        zip.add_text(&name, &text);
    }
    zip.finish()
}
