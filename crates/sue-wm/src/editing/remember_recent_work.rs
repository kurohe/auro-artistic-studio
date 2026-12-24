//! The work Sue remembers between runs, shared by every studio and tool and
//! listed on the Hub: the files and projects opened and saved lately, and
//! the work Sue kept by itself while it was not saved (autosaves).
//!
//! It lives in a folder of Sue's own. `recent.txt` lists the files, one per
//! line; `autosave/` holds each kept project as `<id>.sue` with a note
//! about it in `<id>.txt`. Both start with a format line, so a later Sue
//! reads them. A list without a folder (tests, the self-check) remembers
//! nothing on disk.
//!
//! Work kept again after a small change costs only that change: the
//! change goes as a record onto `<id>.journal` beside the whole `<id>.sue`
//! ([`sue_core::journal`], described in `docs/autosave-journal.md`), and
//! once the journal outgrows the whole file the work is written whole
//! again and the journal starts over ([`Autosave::write`]). Sue 0.0.75
//! wrote no journal; its kept work is the `.sue` file alone.

use std::path::{Path, PathBuf};
use sue_core::SueFile;
use sue_core::file::Chunk;
use sue_platform::time::{SystemTime, UNIX_EPOCH};

use crate::AppletId;

/// The first line of `recent.txt`.
const RECENT_HEADER: &str = "# Sue recent files, format 1";
/// The first line of an autosave's note.
const NOTE_HEADER: &str = "# Sue autosave, format 1";
/// A journal is compacted once it holds more bytes than this, or than
/// the whole kept file if that is larger.
const COMPACT_BYTES: u64 = 4 << 20;
/// A journal is compacted once it holds this many records.
const COMPACT_RECORDS: usize = 256;
/// How many files the list remembers at most.
const KEEP: usize = 100;
/// The first line of `labels.txt`.
const LABELS_HEADER: &str = "# Sue labels, format 1";

/// Seconds since 1970, as the list keeps times.
#[must_use]
pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// How long ago `then` was, as people say it: `just now`, `5 minutes ago`,
/// `yesterday`, or a date such as `2026-10-12` after a week.
#[must_use]
pub fn ago(then: u64, now: u64) -> String {
    let seconds = now.saturating_sub(then);
    match seconds {
        0..60 => tr!("ago-just-now"),
        60..3_600 => tr!("ago-minutes", count = seconds / 60),
        3_600..86_400 => tr!("ago-hours", count = seconds / 3_600),
        86_400..172_800 => tr!("ago-yesterday"),
        172_800..604_800 => tr!("ago-days", count = seconds / 86_400),
        _ => {
            let (year, month, day) = civil_date(then / 86_400);
            format!("{year}-{month:02}-{day:02}")
        }
    }
}

/// The calendar date of a day counted from 1970-01-01 (Howard Hinnant's
/// civil-from-days).
fn civil_date(days: u64) -> (i64, u32, u32) {
    let z = i64::try_from(days).unwrap_or(0) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = u32::try_from(doy - (153 * mp + 2) / 5 + 1).unwrap_or(1);
    let month = u32::try_from(if mp < 10 { mp + 3 } else { mp - 9 }).unwrap_or(1);
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// A file name as people read it: `story.sue` gives `story`.
fn title_of(path: &Path) -> String {
    path.file_stem().or_else(|| path.file_name()).map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// A file or project opened or saved lately.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecentFile {
    /// Where it is.
    pub path: PathBuf,
    /// When it was last opened, in seconds since 1970 (0: never).
    pub opened: u64,
    /// When it was last saved (0: never).
    pub saved: u64,
    /// The studio or tool it was last worked on in, if known.
    pub page: Option<AppletId>,
}

impl RecentFile {
    /// When it was last opened or saved.
    #[must_use]
    pub fn last(&self) -> u64 {
        self.opened.max(self.saved)
    }

    /// `true` for a Sue project (`.sue`).
    #[must_use]
    pub fn is_project(&self) -> bool {
        self.path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("sue"))
    }

    /// Its name without the extension, e.g. `story`.
    #[must_use]
    pub fn title(&self) -> String {
        title_of(&self.path)
    }
}

/// Work Sue kept by itself while it was not saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Autosave {
    /// Its id, unique to the run that kept it.
    pub id: String,
    /// The kept project.
    pub file: PathBuf,
    /// The project file it belongs to, once saved somewhere.
    pub project: Option<PathBuf>,
    /// When it was kept, in seconds since 1970.
    pub at: u64,
    /// What it holds, as people read it, e.g. `Illustration`.
    pub name: String,
    /// The studio or tool it was worked on in.
    pub page: Option<AppletId>,
}

/// The work as an [`Autosave`]'s files last kept it, so the next keep can
/// add only what changed.
#[derive(Debug)]
pub struct Kept {
    /// The work as kept. Saving into it again is incremental.
    pub file: SueFile,
    /// The whole kept file it belongs to.
    base: PathBuf,
    /// Bytes of the whole kept file.
    base_len: u64,
    /// Bytes of the journal (0: none yet).
    journal_len: u64,
    records: usize,
}

impl Kept {
    /// The work that becomes the first kept copy: `file`, with whatever
    /// it holds (chunks this build does not know included), not yet
    /// written anywhere.
    #[must_use]
    pub fn starting_from(file: SueFile) -> Self {
        Self {
            file,
            base: PathBuf::new(),
            base_len: 0,
            journal_len: 0,
            records: 0,
        }
    }

    /// How many records the journal holds (0 after a whole write).
    #[must_use]
    pub fn records(&self) -> usize {
        self.records
    }
}

impl Autosave {
    /// The journal of changes beside the kept file.
    #[must_use]
    pub fn journal(&self) -> PathBuf {
        self.file.with_extension("journal")
    }

    /// The work as kept: the whole file, with the records of its journal
    /// that are whole (a journal cut short by a crash loses at most its
    /// last record).
    ///
    /// # Errors
    /// If the kept file cannot be read.
    pub fn load(&self) -> Result<SueFile, String> {
        let base = sue_platform::fs::read(&self.file).map_err(|error| error.to_string())?;
        let journal = sue_platform::fs::read(self.journal()).unwrap_or_default();
        sue_core::journal::replay(&base, &journal)
            .map(|replay| replay.file)
            .map_err(|error| error.to_string())
    }

    /// Keeps `next` (the work now, saved into `kept.file` or a clone of
    /// it, so its pixels went incrementally) in this autosave's files,
    /// and its note. When `kept` is what these files hold and the journal
    /// is still small, only a record of the change is appended; otherwise
    /// the work is written whole, with the picture `preview` makes as its
    /// `THMB`, and the journal starts over. Runs on any thread.
    ///
    /// # Errors
    /// If a file cannot be written. The kept files then still hold the
    /// work as last kept, or a whole older record of it; the next keep
    /// writes it whole.
    pub fn write(
        &self,
        kept: Option<Kept>,
        next: SueFile,
        preview: impl FnOnce() -> Option<Chunk>,
    ) -> std::io::Result<Kept> {
        if let Some(dir) = self.file.parent() {
            sue_platform::fs::create_dir_all(dir)?;
        }
        let journal = self.journal();
        let appended = kept
            .filter(|kept| {
                kept.base == self.file
                    && kept.base_len > 0
                    && kept.journal_len <= COMPACT_BYTES.max(kept.base_len)
                    && kept.records < COMPACT_RECORDS
                    && sue_platform::fs::exists(&self.file)
            })
            .and_then(|kept| {
                let record = sue_core::journal::record(&kept.file, &next)?;
                Some((kept, record))
            });
        let state = if let Some((kept, record)) = appended {
            if kept.journal_len == 0 {
                let base = sue_platform::fs::read(&self.file)?;
                let mut whole = sue_core::journal::header(&base);
                whole.extend_from_slice(&record);
                sue_platform::write_atomic(&journal, &whole)?;
                Kept {
                    journal_len: whole.len() as u64,
                    records: 1,
                    file: next,
                    ..kept
                }
            } else {
                sue_platform::fs::append(&journal, &record)?;
                Kept {
                    journal_len: kept.journal_len + record.len() as u64,
                    records: kept.records + 1,
                    file: next,
                    ..kept
                }
            }
        } else {
            let mut whole = next;
            match preview() {
                Some(chunk) => whole.set(chunk),
                None => {
                    whole.remove(sue_core::file::THUMBNAIL);
                }
            }
            let mut written = 0_u64;
            sue_platform::write_atomic_with(&self.file, |out| {
                let mut counting = Counting {
                    out,
                    count: &mut written,
                };
                whole.write_to(&mut counting)
            })?;
            // The old journal no longer names this file; it goes.
            match sue_platform::fs::remove_file(&journal) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
                _ => {}
            }
            Kept {
                file: whole,
                base: self.file.clone(),
                base_len: written,
                journal_len: 0,
                records: 0,
            }
        };
        let note = self.file.with_extension("txt");
        sue_platform::write_atomic(&note, self.note().as_bytes())?;
        Ok(state)
    }

    /// Its title: the project's file name, or what it holds.
    #[must_use]
    pub fn title(&self) -> String {
        match &self.project {
            Some(project) => title_of(project),
            None if self.name.is_empty() => tr!("untitled"),
            None => self.name.clone(),
        }
    }

    fn note(&self) -> String {
        let mut note = format!("{NOTE_HEADER}\nat={}\n", self.at);
        if let Some(project) = &self.project {
            note.push_str(&format!("project={}\n", project.display()));
        }
        if !self.name.is_empty() {
            note.push_str(&format!("name={}\n", one_line(&self.name)));
        }
        if let Some(page) = &self.page {
            note.push_str(&format!("page={page}\n"));
        }
        note
    }

    fn parse(id: &str, file: PathBuf, note: &str) -> Option<Self> {
        let mut lines = note.lines();
        if lines.next()?.trim() != NOTE_HEADER {
            return None;
        }
        let mut autosave = Self {
            id: id.to_owned(),
            file,
            project: None,
            at: 0,
            name: String::new(),
            page: None,
        };
        for line in lines {
            match line.split_once('=') {
                Some(("at", value)) => autosave.at = value.trim().parse().unwrap_or(0),
                Some(("project", value)) if !value.is_empty() => {
                    autosave.project = Some(PathBuf::from(value));
                }
                Some(("name", value)) => autosave.name = value.to_owned(),
                Some(("page", value)) => autosave.page = AppletId::new(value.trim()).ok(),
                _ => {}
            }
        }
        Some(autosave)
    }
}

/// A writer that counts the bytes it passes on.
struct Counting<'a> {
    out: &'a mut dyn std::io::Write,
    count: &'a mut u64,
}

impl std::io::Write for Counting<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let written = self.out.write(bytes)?;
        *self.count += written as u64;
        Ok(written)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.out.flush()
    }
}

/// `text` on one line.
fn one_line(text: &str) -> String {
    text.replace(['\n', '\r'], " ")
}

/// The files and projects of late and the kept work, newest first.
#[derive(Debug, Default)]
pub struct WorkList {
    /// Where the list lives; `None` keeps it in memory only.
    dir: Option<PathBuf>,
    files: Vec<RecentFile>,
    autosaves: Vec<Autosave>,
    /// The autosave this run keeps, left out of [`Self::unsaved`].
    own: Option<String>,
    /// How many ids this run made, so each is new.
    made: u32,
    /// The labels people sort their work into, and what wears them.
    labels: Labels,
    revision: u64,
}

/// The labels people sort their work into (Work, and any they add), the
/// files each one is on, and the files marked as favorites.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Labels {
    names: Vec<String>,
    /// A label and a file it is on.
    marks: Vec<(String, PathBuf)>,
    favorites: Vec<PathBuf>,
}

impl Default for Labels {
    fn default() -> Self {
        Self {
            names: vec![tr!("label-work")],
            marks: Vec::new(),
            favorites: Vec::new(),
        }
    }
}

impl Labels {
    /// Reads `labels.txt`: `label`, `mark` and `favorite` lines, split by
    /// tabs, each path last.
    fn parse(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        if lines.next()?.trim() != LABELS_HEADER {
            return None;
        }
        let mut labels = Self {
            names: Vec::new(),
            marks: Vec::new(),
            favorites: Vec::new(),
        };
        for line in lines {
            let mut parts = line.splitn(3, '\t');
            match (parts.next(), parts.next(), parts.next()) {
                (Some("label"), Some(name), None) if !name.is_empty() => {
                    labels.names.push(name.to_owned());
                }
                (Some("mark"), Some(name), Some(path)) if !path.is_empty() => {
                    labels.marks.push((name.to_owned(), PathBuf::from(path)));
                }
                (Some("favorite"), Some(path), None) if !path.is_empty() => {
                    labels.favorites.push(PathBuf::from(path));
                }
                _ => {}
            }
        }
        Some(labels)
    }

    fn text(&self) -> String {
        let mut text = format!("{LABELS_HEADER}\n");
        for name in &self.names {
            text.push_str(&format!("label\t{name}\n"));
        }
        for (name, path) in &self.marks {
            text.push_str(&format!("mark\t{name}\t{}\n", path.display()));
        }
        for path in &self.favorites {
            text.push_str(&format!("favorite\t{}\n", path.display()));
        }
        text
    }
}

/// A label's name as kept: one line, no tabs, trimmed.
fn label_name(name: &str) -> String {
    one_line(name).replace('\t', " ").trim().to_owned()
}

/// A change to the labels of the work Sue remembers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LabelEdit {
    /// Adds a label.
    Add(String),
    /// Renames a label, keeping what it is on.
    Rename {
        /// Its name now.
        from: String,
        /// Its new name.
        to: String,
    },
    /// Removes a label from the list and from every file.
    Remove(String),
    /// Puts a label on a file (`on`) or takes it off. A label that no file
    /// wears any more is dropped from the list.
    Mark {
        /// The file.
        path: PathBuf,
        /// The label.
        label: String,
        /// On or off.
        on: bool,
    },
    /// Marks a file as a favorite (`on`) or not.
    Favorite {
        /// The file.
        path: PathBuf,
        /// On or off.
        on: bool,
    },
}

impl WorkList {
    /// The list kept in `dir`, read from it.
    #[must_use]
    pub fn open(dir: PathBuf) -> Self {
        // Sue's config and data folders keep nothing of its own: the list
        // and the autosaves live in the cache folder instead.
        let dir = if sue_platform::fs::in_sue_folders(&dir) {
            sue_platform::PlatformPaths::detect()
                .map_or(dir, |paths| paths.cache_dir.join("work"))
        } else {
            dir
        };
        let mut list = Self {
            dir: Some(dir),
            ..Self::default()
        };
        list.read();
        list
    }

    /// The folder the list lives in, if any.
    #[must_use]
    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    /// Goes up on every change, so a menu built from the list knows when to
    /// build itself again.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision
    }

    fn recent_path(&self) -> Option<PathBuf> {
        self.dir.as_ref().map(|dir| dir.join("recent.txt"))
    }

    fn labels_path(&self) -> Option<PathBuf> {
        self.dir.as_ref().map(|dir| dir.join("labels.txt"))
    }

    fn read_labels(&mut self) {
        if let Some(labels) = self
            .labels_path()
            .and_then(|path| sue_platform::fs::read_to_string(path).ok())
            .and_then(|text| Labels::parse(&text))
        {
            self.labels = labels;
        }
    }

    fn write_labels(&self) -> std::io::Result<()> {
        let Some(path) = self.labels_path() else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            sue_platform::fs::create_dir_all(dir)?;
        }
        sue_platform::write_atomic(&path, self.labels.text().as_bytes())
    }

    /// The labels people sort their work into, in their order.
    #[must_use]
    pub fn labels(&self) -> &[String] {
        &self.labels.names
    }

    /// `true` when `label` is on `path`.
    #[must_use]
    pub fn has_label(&self, path: &Path, label: &str) -> bool {
        self.labels
            .marks
            .iter()
            .any(|(name, marked)| name == label && marked == path)
    }

    /// `true` when `path` is a favorite.
    #[must_use]
    pub fn is_favorite(&self, path: &Path) -> bool {
        self.labels.favorites.iter().any(|marked| marked == path)
    }

    /// Changes the labels and writes them.
    ///
    /// # Errors
    /// If the labels cannot be written; the change still holds for this
    /// run.
    pub fn edit_labels(&mut self, edit: &LabelEdit) -> std::io::Result<()> {
        let labels = &mut self.labels;
        match edit {
            LabelEdit::Add(name) => {
                let name = label_name(name);
                if name.is_empty() || labels.names.contains(&name) {
                    return Ok(());
                }
                labels.names.push(name);
            }
            LabelEdit::Rename { from, to } => {
                let to = label_name(to);
                if to.is_empty() || labels.names.contains(&to) {
                    return Ok(());
                }
                for name in labels
                    .names
                    .iter_mut()
                    .chain(labels.marks.iter_mut().map(|(name, _)| name))
                {
                    if name == from {
                        name.clone_from(&to);
                    }
                }
            }
            LabelEdit::Remove(name) => {
                labels.names.retain(|known| known != name);
                labels.marks.retain(|(known, _)| known != name);
            }
            LabelEdit::Mark { path, label, on } => {
                labels
                    .marks
                    .retain(|(name, marked)| !(name == label && marked == path));
                if *on && labels.names.contains(label) {
                    labels.marks.push((label.clone(), path.clone()));
                }
                // A tag is only what the files wear: once the last file
                // lets go of it, it is gone from the list too.
                if !*on && !labels.marks.iter().any(|(name, _)| name == label) {
                    labels.names.retain(|known| known != label);
                }
            }
            LabelEdit::Favorite { path, on } => {
                labels.favorites.retain(|marked| marked != path);
                if *on {
                    labels.favorites.push(path.clone());
                }
            }
        }
        self.revision += 1;
        self.write_labels()
    }

    fn autosave_dir(&self) -> Option<PathBuf> {
        self.dir.as_ref().map(|dir| dir.join("autosave"))
    }

    fn read(&mut self) {
        self.files = self
            .recent_path()
            .and_then(|path| sue_platform::fs::read_to_string(path).ok())
            .map(|text| parse_recent(&text))
            .unwrap_or_default();
        self.read_autosaves();
        self.read_labels();
        self.revision += 1;
    }

    fn read_autosaves(&mut self) {
        let mut autosaves = Vec::new();
        if let Some(entries) = self
            .autosave_dir()
            .and_then(|dir| sue_platform::list_dir(&dir, true).ok())
        {
            for entry in entries {
                let note = entry.path;
                if note.extension().and_then(|ext| ext.to_str()) != Some("txt") {
                    continue;
                }
                let Some(id) = note.file_stem().and_then(|stem| stem.to_str()) else {
                    continue;
                };
                let file = note.with_extension("sue");
                if !sue_platform::fs::is_file(&file) {
                    continue;
                }
                if let Some(autosave) = sue_platform::fs::read_to_string(&note)
                    .ok()
                    .and_then(|text| Autosave::parse(id, file, &text))
                {
                    autosaves.push(autosave);
                }
            }
        }
        autosaves.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.id.cmp(&b.id)));
        self.autosaves = autosaves;
    }

    /// Reads the list again (another run may have changed it), forgets
    /// files that are gone, and lets go of kept work its project file has
    /// since caught up with.
    pub fn refresh(&mut self) {
        if self.dir.is_some() {
            self.files = self
                .recent_path()
                .and_then(|path| sue_platform::fs::read_to_string(path).ok())
                .map(|text| parse_recent(&text))
                .unwrap_or_default();
            self.read_autosaves();
            self.read_labels();
        }
        let before = self.files.len();
        self.files
            .retain(|file| sue_platform::fs::exists(&file.path));
        if self.files.len() != before {
            let _ = self.write_recent();
        }
        let stale: Vec<String> = self
            .autosaves
            .iter()
            .filter(|autosave| Some(&autosave.id) != self.own.as_ref())
            .filter(|autosave| {
                autosave
                    .project
                    .as_ref()
                    .and_then(|project| sue_platform::fs::metadata(project).ok())
                    .and_then(|metadata| metadata.modified())
                    .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
                    .is_some_and(|modified| modified.as_secs() > autosave.at)
            })
            .map(|autosave| autosave.id.clone())
            .collect();
        for id in stale {
            let _ = self.discard(&id);
        }
        self.revision += 1;
    }

    /// Puts `path` first: opened (or `saved`) at `now`, in `page`.
    ///
    /// # Errors
    /// If the list cannot be written; it is still remembered for this run.
    pub fn remember(
        &mut self,
        path: &Path,
        saved: bool,
        page: Option<AppletId>,
        now: u64,
    ) -> std::io::Result<()> {
        let text = path.to_string_lossy();
        if text.is_empty() || text.contains(['\n', '\r']) {
            return Ok(());
        }
        let mut file = match self.files.iter().position(|file| file.path == path) {
            Some(index) => self.files.remove(index),
            None => RecentFile {
                path: path.to_path_buf(),
                opened: 0,
                saved: 0,
                page: None,
            },
        };
        if saved {
            file.saved = now;
        } else {
            file.opened = now;
        }
        if page.is_some() {
            file.page = page;
        }
        self.files.insert(0, file);
        self.files.truncate(KEEP);
        self.revision += 1;
        self.write_recent()
    }

    /// Forgets `path`.
    ///
    /// # Errors
    /// If the list cannot be written.
    pub fn forget(&mut self, path: &Path) -> std::io::Result<()> {
        let before = self.files.len();
        self.files.retain(|file| file.path != path);
        if self.files.len() == before {
            return Ok(());
        }
        self.revision += 1;
        self.write_recent()
    }

    fn write_recent(&self) -> std::io::Result<()> {
        let Some(path) = self.recent_path() else {
            return Ok(());
        };
        let mut text = format!("{RECENT_HEADER}\n");
        for file in &self.files {
            let page = file.page.as_ref().map_or("", AppletId::as_str);
            text.push_str(&format!(
                "{}\t{}\t{page}\t{}\n",
                file.opened,
                file.saved,
                file.path.display()
            ));
        }
        if let Some(dir) = path.parent() {
            sue_platform::fs::create_dir_all(dir)?;
        }
        sue_platform::write_atomic(&path, text.as_bytes())
    }

    /// The files and projects of late, newest first.
    pub fn recent(&self) -> impl Iterator<Item = &RecentFile> {
        self.files.iter()
    }

    /// The Sue projects the list knows, by name.
    #[must_use]
    pub fn projects(&self) -> Vec<&RecentFile> {
        let mut projects: Vec<&RecentFile> =
            self.files.iter().filter(|file| file.is_project()).collect();
        projects.sort_by_cached_key(|file| (file.title().to_lowercase(), file.path.clone()));
        projects
    }

    /// The work other runs kept and nobody saved, newest first.
    pub fn unsaved(&self) -> impl Iterator<Item = &Autosave> {
        self.autosaves
            .iter()
            .filter(|autosave| Some(&autosave.id) != self.own.as_ref())
    }

    /// The kept work with `id`.
    #[must_use]
    pub fn autosave(&self, id: &str) -> Option<&Autosave> {
        self.autosaves.iter().find(|autosave| autosave.id == id)
    }

    /// The id this run keeps its work under, made on first use.
    pub fn own_id(&mut self, now: u64) -> String {
        if let Some(id) = &self.own {
            return id.clone();
        }
        self.made += 1;
        let id = format!("{now}-{}-{}", sue_platform::process_id(), self.made);
        self.own = Some(id.clone());
        id
    }

    /// Keeps whatever comes next apart from the work kept so far, which
    /// stays for the Hub to offer (another project replaced it).
    pub fn start_over(&mut self) {
        self.own = None;
        self.revision += 1;
    }

    /// This run keeps its work under `id` from now on (it took over that
    /// kept work).
    pub fn adopt(&mut self, id: &str) {
        self.own = Some(id.to_owned());
        self.revision += 1;
    }

    /// Keeps `bytes` (a `.sue` project) as this run's work, with what it
    /// holds; `project` is the file it belongs to, if saved somewhere.
    ///
    /// # Errors
    /// If the files cannot be written.
    pub fn keep(
        &mut self,
        bytes: &[u8],
        project: Option<&Path>,
        name: &str,
        page: Option<AppletId>,
        now: u64,
    ) -> std::io::Result<()> {
        let Some(autosave) = self.next_keep(project, name, page, now) else {
            return Ok(());
        };
        if let Some(dir) = autosave.file.parent() {
            sue_platform::fs::create_dir_all(dir)?;
        }
        sue_platform::write_atomic(&autosave.file, bytes)?;
        match sue_platform::fs::remove_file(autosave.journal()) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        sue_platform::write_atomic(
            &autosave.file.with_extension("txt"),
            autosave.note().as_bytes(),
        )?;
        self.kept(autosave);
        Ok(())
    }

    /// The autosave this run's work is kept as next: its id, files and
    /// note, with nothing written yet ([`Autosave::write`] writes it, on
    /// any thread, and [`Self::kept`] lists it). `None` for a list without
    /// a folder.
    pub fn next_keep(
        &mut self,
        project: Option<&Path>,
        name: &str,
        page: Option<AppletId>,
        now: u64,
    ) -> Option<Autosave> {
        let id = self.own_id(now);
        let dir = self.autosave_dir()?;
        Some(Autosave {
            file: dir.join(format!("{id}.sue")),
            id,
            project: project.map(Path::to_path_buf),
            at: now,
            name: name.to_owned(),
            page,
        })
    }

    /// Lists `autosave`, just written, as this run's kept work.
    pub fn kept(&mut self, autosave: Autosave) {
        self.autosaves.retain(|kept| kept.id != autosave.id);
        self.autosaves.insert(0, autosave);
        self.revision += 1;
    }

    /// Lets go of this run's kept work (it was saved, or there is none).
    ///
    /// # Errors
    /// If the files cannot be removed.
    pub fn release(&mut self) -> std::io::Result<()> {
        match self.own.clone() {
            Some(id) => self.discard(&id),
            None => Ok(()),
        }
    }

    /// Throws away the kept work with `id`.
    ///
    /// # Errors
    /// If its files cannot be removed.
    pub fn discard(&mut self, id: &str) -> std::io::Result<()> {
        let Some(index) = self.autosaves.iter().position(|kept| kept.id == id) else {
            return Ok(());
        };
        let autosave = self.autosaves.remove(index);
        self.revision += 1;
        for file in [
            autosave.file.clone(),
            autosave.journal(),
            autosave.file.with_extension("txt"),
        ] {
            match sue_platform::fs::remove_file(&file) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
}

/// Reads `recent.txt`: `opened`, `saved`, the page and the path, split by
/// tabs (the path last, so it may hold anything but a line break).
fn parse_recent(text: &str) -> Vec<RecentFile> {
    let mut lines = text.lines();
    if lines.next().map(str::trim) != Some(RECENT_HEADER) {
        return Vec::new();
    }
    lines
        .filter_map(|line| {
            let mut parts = line.splitn(4, '\t');
            let opened = parts.next()?.parse().ok()?;
            let saved = parts.next()?.parse().ok()?;
            let page = parts.next()?;
            let path = parts.next().filter(|path| !path.is_empty())?;
            Some(RecentFile {
                path: PathBuf::from(path),
                opened,
                saved,
                page: AppletId::new(page).ok(),
            })
        })
        .collect()
}

#[cfg(test)]
#[path = "test_remember_recent_work.rs"]
mod tests;
