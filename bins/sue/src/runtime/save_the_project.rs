//! Writing the `.sue` project: a zip holding one `.suepaint` per open
//! document, encoded from a snapshot on a background job, so people go on
//! working while the file is written. A save that fails at any point leaves
//! the old file whole.

use std::collections::{BTreeMap, HashSet};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use sue_core::{Document, EntityId, JobContext};

/// The open documents, as a save takes them: cloned rasters share pixels.
pub(crate) type Documents = BTreeMap<EntityId, Document>;

/// The bytes of a `.sue` project holding `documents`, each under its name
/// (numbered where two names meet).
pub(crate) fn encode(documents: &Documents) -> Vec<u8> {
    let mut used = HashSet::new();
    let named: Vec<(String, &Document)> = documents
        .values()
        .map(|document| {
            let base = sue_model::picture::name(document)
                .unwrap_or("untitled")
                .replace(['/', '\\'], " ");
            let mut name = base.clone();
            let mut number = 2;
            while !used.insert(name.clone()) {
                name = format!("{base} {number}");
                number += 1;
            }
            (name, document)
        })
        .collect();
    let entries: Vec<(&str, &Document)> = named
        .iter()
        .map(|(name, document)| (name.as_str(), *document))
        .collect();
    sue_paint::sue_project::write(&entries)
}

/// What a project save takes to its job.
pub(crate) struct SaveInput {
    /// A snapshot of the documents.
    pub documents: Documents,
    /// Where it goes.
    pub path: PathBuf,
    /// A test makes the write fail after this many bytes.
    pub fail_after: Option<u64>,
}

/// Saves `input` to its path, with the error as people read it on failure.
pub(crate) fn save(input: SaveInput, job: Option<&JobContext>) -> Result<(), String> {
    let SaveInput {
        documents,
        path,
        fail_after,
    } = input;
    let bytes = encode(&documents);
    drop(documents);
    if let Some(job) = job {
        job.set_progress(0.7);
    }
    let result = write_sue(&path, &bytes, fail_after).map_err(|error| error.to_string());
    if let Some(job) = job {
        job.set_progress(1.0);
    }
    result
}

/// Writes `bytes` to `path` atomically.
fn write_sue(path: &Path, bytes: &[u8], fail_after: Option<u64>) -> io::Result<()> {
    sue_platform::write_atomic_with(path, |out| match fail_after {
        Some(left) => FailAfter { out, left }.write_all(bytes),
        None => out.write_all(bytes),
    })
}

/// A writer that fails once it passed `left` bytes on: a full disk or a
/// pulled drive, for the tests.
struct FailAfter<'a> {
    out: &'a mut dyn Write,
    left: u64,
}

impl Write for FailAfter<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.left == 0 {
            return Err(io::Error::other("the disk is full"));
        }
        let take = bytes
            .len()
            .min(usize::try_from(self.left).unwrap_or(usize::MAX));
        let written = self.out.write(&bytes[..take])?;
        self.left -= written as u64;
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}

/// A job's result, waiting to be taken on the interface thread.
pub(crate) struct Running<T> {
    slot: Arc<Mutex<Option<T>>>,
    /// Its entry in the transfers list.
    pub transfer: u64,
    /// The world's revision of the snapshot it works on.
    pub revision: u64,
}

impl<T: Send + 'static> Running<T> {
    /// Starts `work` as a transfer of `kind` named `label`.
    pub fn spawn(
        transfers: &mut sue_wm::Transfers,
        kind: sue_wm::TransferKind,
        label: &str,
        path: Option<PathBuf>,
        revision: u64,
        work: impl FnOnce(&JobContext) -> (T, Result<(), String>) + Send + 'static,
    ) -> Self {
        let slot = Arc::new(Mutex::new(None));
        let out = Arc::clone(&slot);
        let transfer = transfers.spawn(kind, label, path, move |job| {
            let (value, result) = work(job);
            *out.lock().unwrap_or_else(PoisonError::into_inner) = Some(value);
            result
        });
        Self {
            slot,
            transfer,
            revision,
        }
    }

    /// The result, once the job finished.
    pub fn take(&self) -> Option<T> {
        self.slot
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    /// `true` once the job ended without a result (it crashed).
    pub fn lost(&self, transfers: &sue_wm::Transfers) -> bool {
        transfers
            .get(self.transfer)
            .is_none_or(sue_wm::Transfer::finished)
            && self
                .slot
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .is_none()
    }
}
