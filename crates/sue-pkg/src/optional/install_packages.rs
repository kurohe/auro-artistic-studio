//! Optional packages: files Sue can use but does not ship (the hand
//! tracking models, and whatever comes later), installed and removed by
//! the person in Settings, Packages.
//!
//! A [`PackageHome`] is the folder they are installed in, one folder per
//! package. Installing is all or nothing: every file is fetched into a
//! staging folder next to the home (as a `.part` file that a later try
//! carries on from), checked against its size and SHA-256, and only when
//! all of them are whole is the staging folder moved into place.
//! Cancelling removes the staging folder, so nothing half installed is
//! ever left; a failure (no network) keeps the parts for the next try.

use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use sha2::{Digest, Sha256};

use crate::optional_manifest::valid_id;
use crate::{
    Chunk, ContentHash, Fetch, FetchError, MANIFEST, OptionalPackage, PackageFile, PkgError,
};

/// The staging folder's name inside a package home.
const STAGING: &str = ".staging";

/// How far an install is, shared between the thread that installs and
/// the interface that shows it and may cancel it.
#[derive(Debug, Default)]
pub struct Progress {
    done: AtomicU64,
    total: AtomicU64,
    cancelled: AtomicBool,
}

impl Progress {
    /// Bytes had so far, and of how many.
    #[must_use]
    pub fn bytes(&self) -> (u64, u64) {
        (
            self.done.load(Ordering::Relaxed),
            self.total.load(Ordering::Relaxed),
        )
    }

    /// Asks the install to stop; it does at its next piece.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    /// `true` once [`Self::cancel`] was called.
    #[must_use]
    pub fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }
}

fn io(path: &Path) -> impl Fn(std::io::Error) -> PkgError + '_ {
    move |error| PkgError::Io(format!("{}: {error}", path.display()))
}

/// The folder optional packages are installed in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageHome {
    root: PathBuf,
}

impl PackageHome {
    /// The home at `root` (made when something is first installed).
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The home's folder.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The folder package `id` is, or would be, installed in.
    #[must_use]
    pub fn folder(&self, id: &str) -> PathBuf {
        self.root.join(id)
    }

    fn staging(&self, id: &str) -> PathBuf {
        self.root.join(STAGING).join(id)
    }

    /// The installed package `id`, as its own manifest describes it;
    /// `None` when it is not installed, or a file of it is missing or of
    /// the wrong size.
    #[must_use]
    pub fn installed(&self, id: &str) -> Option<OptionalPackage> {
        if !valid_id(id) {
            return None;
        }
        let folder = self.folder(id);
        let package =
            OptionalPackage::parse(&fs::read_to_string(folder.join(MANIFEST)).ok()?).ok()?;
        let whole = package.id == id
            && package.files.iter().all(|file| {
                fs::metadata(folder.join(&file.name)).is_ok_and(|found| found.len() == file.size)
            });
        whole.then_some(package)
    }

    /// Every installed package, by id.
    #[must_use]
    pub fn all_installed(&self) -> Vec<OptionalPackage> {
        let Ok(entries) = fs::read_dir(&self.root) else {
            return Vec::new();
        };
        let mut found: Vec<OptionalPackage> = entries
            .filter_map(Result::ok)
            .filter_map(|entry| self.installed(entry.file_name().to_str()?))
            .collect();
        found.sort_by(|a, b| a.id.cmp(&b.id));
        found
    }

    /// Installs `package`: fetches every file (through `fetch`, or from
    /// `folder`, the manifest's own, for files named by a path), checks
    /// each against its size and SHA-256, and moves them into place
    /// together. `progress` hears how far it is and may cancel it.
    ///
    /// A cancelled install leaves nothing behind. A failed one keeps
    /// what it had, and the next try carries on from there; a file that
    /// turns out wrong is thrown away so the next try starts it anew.
    ///
    /// # Errors
    ///
    /// [`PkgError::Cancelled`], [`PkgError::Offline`] when the network
    /// cannot be reached, [`PkgError::Fetch`] when a source does not
    /// give the file, [`PkgError::HashMismatch`] and
    /// [`PkgError::SizeMismatch`] for a file that is not the one the
    /// manifest names, [`PkgError::Io`] when a file cannot be written.
    pub fn install(
        &self,
        package: &OptionalPackage,
        folder: Option<&Path>,
        fetch: &dyn Fetch,
        progress: &Progress,
    ) -> Result<(), PkgError> {
        if !valid_id(&package.id) {
            return Err(PkgError::InvalidId(package.id.clone()));
        }
        progress.total.store(package.size(), Ordering::Relaxed);
        progress.done.store(0, Ordering::Relaxed);
        let staging = self.staging(&package.id);
        let result = self.stage(package, folder, fetch, progress, &staging);
        if matches!(result, Err(PkgError::Cancelled)) {
            let _ = fs::remove_dir_all(&staging);
            let _ = fs::remove_dir(self.root.join(STAGING));
        }
        result
    }

    fn stage(
        &self,
        package: &OptionalPackage,
        folder: Option<&Path>,
        fetch: &dyn Fetch,
        progress: &Progress,
        staging: &Path,
    ) -> Result<(), PkgError> {
        fs::create_dir_all(staging).map_err(io(staging))?;
        let mut before = 0_u64;
        for file in &package.files {
            if progress.cancelled() {
                return Err(PkgError::Cancelled);
            }
            let whole = staging.join(&file.name);
            let had = fs::metadata(&whole).is_ok_and(|found| found.len() == file.size);
            if !had {
                self.bring(package, file, folder, fetch, progress, staging, before)?;
            }
            before += file.size;
            progress.done.store(before, Ordering::Relaxed);
        }
        if progress.cancelled() {
            return Err(PkgError::Cancelled);
        }
        let manifest = staging.join(MANIFEST);
        fs::write(&manifest, package.to_text()).map_err(io(&manifest))?;
        // Into place: the old version (if any) out, the new one in.
        let target = self.folder(&package.id);
        if target.exists() {
            fs::remove_dir_all(&target).map_err(io(&target))?;
        }
        fs::rename(staging, &target).map_err(io(&target))?;
        let _ = fs::remove_dir(self.root.join(STAGING));
        Ok(())
    }

    /// Brings one file into the staging folder, whole and checked.
    #[allow(clippy::too_many_arguments, reason = "one private step of install")]
    fn bring(
        &self,
        package: &OptionalPackage,
        file: &PackageFile,
        folder: Option<&Path>,
        fetch: &dyn Fetch,
        progress: &Progress,
        staging: &Path,
        before: u64,
    ) -> Result<(), PkgError> {
        let part = staging.join(format!("{}.part", file.name));
        // What an earlier try left, if it is not more than the file.
        let mut hasher = Sha256::new();
        let mut have = 0_u64;
        if let Ok(mut old) = fs::File::open(&part) {
            let mut buffer = vec![0_u8; 64 * 1024];
            loop {
                let read = old.read(&mut buffer).map_err(io(&part))?;
                if read == 0 {
                    break;
                }
                hasher.update(&buffer[..read]);
                have += read as u64;
            }
            if have > file.size {
                hasher = Sha256::new();
                have = 0;
            }
        }
        // Opened to write, not to append: a file opened to append cannot
        // be emptied when the source starts anew.
        let mut out = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(have == 0)
            .open(&part)
            .map_err(io(&part))?;
        out.seek(SeekFrom::Start(have)).map_err(io(&part))?;
        progress.done.store(before + have, Ordering::Relaxed);

        let complete = have == file.size;
        let start = have;
        let mut failed: Option<PkgError> = None;
        let mut sink = |chunk: Chunk<'_>| -> bool {
            if progress.cancelled() {
                failed = Some(PkgError::Cancelled);
                return false;
            }
            let wrote = match chunk {
                Chunk::Restart => {
                    hasher = Sha256::new();
                    have = 0;
                    out.set_len(0)
                        .and_then(|()| out.seek(SeekFrom::Start(0)).map(|_| ()))
                        .map_err(io(&part))
                }
                Chunk::Data(bytes) => {
                    have += bytes.len() as u64;
                    if have > file.size {
                        Err(PkgError::SizeMismatch {
                            id: package.id.clone(),
                            expected: file.size,
                            actual: have,
                        })
                    } else {
                        hasher.update(bytes);
                        out.write_all(bytes).map_err(io(&part))
                    }
                }
            };
            progress
                .done
                .store(before + have.min(file.size), Ordering::Relaxed);
            match wrote {
                Ok(()) => true,
                Err(error) => {
                    failed = Some(error);
                    false
                }
            }
        };
        let fetched = if complete {
            Ok(())
        } else if file.remote() {
            fetch
                .fetch(&file.source, start, &mut sink)
                .map_err(|error| match error {
                    FetchError::Offline(why) => PkgError::Offline(why),
                    FetchError::Failed(why) => PkgError::Fetch(why),
                })
        } else {
            copy_local(file, folder, start, &mut sink)
        };
        let synced = out.sync_all().map_err(io(&part));
        drop(out);
        if let Some(error) = failed {
            // A file that grew past its size is not the one named: the
            // next try starts it anew.
            if matches!(error, PkgError::SizeMismatch { .. }) {
                let _ = fs::remove_file(&part);
            }
            return Err(error);
        }
        fetched?;
        synced?;
        if have != file.size {
            // The source stopped early: the part stays for the next try
            // unless it was the whole answer of a source that is wrong.
            return Err(PkgError::Fetch(format!(
                "{} ended after {have} of {} bytes",
                file.name, file.size
            )));
        }
        let digest: [u8; 32] = hasher.finalize().into();
        let actual = ContentHash::from_hex(
            &digest
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>(),
        )?;
        if actual != file.hash {
            let _ = fs::remove_file(&part);
            return Err(PkgError::HashMismatch {
                id: package.id.clone(),
                expected: file.hash,
                actual,
            });
        }
        let whole = staging.join(&file.name);
        fs::rename(&part, &whole).map_err(io(&whole))
    }

    /// Removes package `id` and anything a try at installing it left.
    /// `false` when there was nothing to remove.
    ///
    /// # Errors
    ///
    /// [`PkgError::InvalidId`], and [`PkgError::Io`] when its folder
    /// cannot be removed.
    pub fn uninstall(&self, id: &str) -> Result<bool, PkgError> {
        if !valid_id(id) {
            return Err(PkgError::InvalidId(id.to_owned()));
        }
        let mut removed = false;
        for folder in [self.folder(id), self.staging(id)] {
            if folder.is_dir() {
                fs::remove_dir_all(&folder).map_err(io(&folder))?;
                removed = true;
            }
        }
        let _ = fs::remove_dir(self.root.join(STAGING));
        Ok(removed)
    }
}

/// Copies a file named by a path, from the manifest's folder.
fn copy_local(
    file: &PackageFile,
    folder: Option<&Path>,
    from: u64,
    sink: &mut dyn FnMut(Chunk<'_>) -> bool,
) -> Result<(), PkgError> {
    let relative = Path::new(&file.source);
    let inside = relative
        .components()
        .all(|part| matches!(part, std::path::Component::Normal(_)));
    let Some(folder) = folder.filter(|_| inside) else {
        return Err(PkgError::Fetch(format!(
            "{} is not a file next to the manifest",
            file.source
        )));
    };
    let path = folder.join(relative);
    let mut source = fs::File::open(&path).map_err(io(&path))?;
    if from > 0 && !sink(Chunk::Restart) {
        return Ok(());
    }
    let mut buffer = vec![0_u8; 64 * 1024];
    loop {
        let read = source.read(&mut buffer).map_err(io(&path))?;
        if read == 0 || !sink(Chunk::Data(&buffer[..read])) {
            return Ok(());
        }
    }
}
