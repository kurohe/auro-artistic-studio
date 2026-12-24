//! Opening, importing, saving, exporting and printing pictures.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use sue_core::txn::{Batch, SpawnEntity};
use sue_core::{CHILD, ComponentKind, Entity, EntityId, Properties, RasterTile2D, Relation, Value};
use sue_model::class;
use sue_model::picture;
use sue_platform::write_atomic;
use sue_wm::export::{ExportDialog, ExportPage, PictureSettings, SoundSettings};
use sue_wm::job_list::{JobList, JobListRequest};
use sue_wm::ui::Answer;
use sue_wm::{AppletContext, AppletId, FilePick, FileType, ShellRequest};

use super::{BRUSHES, ID, OPENS, SOUNDS, SuePaint, has_extension, me_id, opens, to_rgba};
use crate::composite::{self, RenderOptions};
use crate::doc;

#[path = "import_and_export.rs"]
mod import_and_export;
pub(super) use import_and_export::read_pixels;
pub(super) use import_and_export::jpeg_quality;
pub(super) use import_and_export::jxl_effort;
pub(crate) use import_and_export::export_dir;
pub(super) use import_and_export::free_path;
use import_and_export::save_as_types;
use import_and_export::reveal_file;
use import_and_export::file_name;

/// What File's exports keep between one export and the next, and the
/// dialogs they show: the export settings dialog, Batch Convert
/// Pictures, and the file each canvas was last written to (File, Show
/// in Folder).
#[derive(Debug, Default)]
pub(crate) struct Files {
    /// The export settings dialog while it is open.
    pub(crate) export: Option<ExportDialog>,
    /// The picture page as the last export left it, so the next one
    /// starts there (this run).
    picture: Option<PictureSettings>,
    /// The sound page as the last audio export left it.
    sound: Option<SoundSettings>,
    /// Batch Convert Pictures' list, kept while a run goes on after its
    /// dialog closed.
    pub(crate) batch: Option<JobList>,
    /// Batch Convert Pictures' dialog shows.
    pub(crate) batch_open: bool,
    /// The file each canvas was last opened from or written to.
    written: HashMap<EntityId, PathBuf>,
}

impl Files {
    /// `true` while one of these dialogs is open, so it owns the keys.
    pub(crate) fn dialog_open(&self) -> bool {
        self.export.is_some() || self.batch_open
    }

    /// Closes the dialogs (a run of the batch list goes on).
    pub(crate) fn close(&mut self) {
        self.export = None;
        self.batch_open = false;
    }
}

/// The extensions Batch Convert Pictures takes: the pictures Sue Paint
/// opens that are flat.
fn batch_extensions() -> Vec<&'static str> {
    OPENS
        .iter()
        .copied()
        .filter(|extension| sue_io::picture_ops::reads(Path::new(&format!("a.{extension}"))))
        .collect()
}

impl SuePaint {
    /// File, Save Duplicate and Export (Single Layer) as `ext`: the
    /// export settings dialog, for the canvas flattened, with `ext`
    /// chosen and the rest as the last export left it. Export writes it.
    pub(crate) fn export(&mut self, cx: &mut AppletContext<'_>, ext: &str) {
        let Some(picture) = self.picture() else {
            return;
        };
        let size = cx
            .world
            .arena
            .get_by_id(picture)
            .ok()
            .and_then(picture::size)
            .map(|[width, height]| (width, height));
        let mut settings = self
            .files
            .picture
            .clone()
            .unwrap_or_else(|| PictureSettings::from_rice(cx.rice()));
        if !settings.choose_format(ext) {
            cx.fail(tr!("export-failed", error = ext));
            return;
        }
        self.files.export = Some(ExportDialog::for_picture(
            tr!("export-settings"),
            settings,
            size,
        ));
    }

    /// File, Export Animation, Audio: the sound page of the export
    /// settings dialog, for the timeline's sound mixed.
    pub(crate) fn export_audio(&mut self, cx: &mut AppletContext<'_>) {
        if !self.has_sound(&cx.world.arena) {
            cx.fail(tr!("no-sound-on-the-timeline"));
            return;
        }
        let settings = self.files.sound.clone().unwrap_or_default();
        self.files.export = Some(ExportDialog::for_sound(tr!("export-audio"), settings));
    }

    /// `true` when the timeline of the canvas in front has an audio clip
    /// on a track that plays.
    pub(crate) fn has_sound(&self, arena: &sue_core::Arena) -> bool {
        self.picture()
            .and_then(|picture| crate::anim::timeline(arena, picture))
            .is_some_and(|sequence| {
                crate::anim::audio_tracks(sequence)
                    .into_iter()
                    .any(|index| {
                        let track = &sequence.tracks[index];
                        !track.muted && !track.clips().is_empty()
                    })
            })
    }

    /// Writes what the export settings dialog was accepted with.
    fn exported(&mut self, cx: &mut AppletContext<'_>, dialog: &ExportDialog) {
        let written = match dialog.page {
            ExportPage::Picture => {
                self.files.picture = Some(dialog.picture.clone());
                let Some(picture) = self.picture() else {
                    return;
                };
                let options = RenderOptions {
                    paper: true,
                    drafts: false,
                };
                let Some(flat) = composite::flatten(&cx.world.arena, picture, options) else {
                    cx.fail(tr!("this-picture-has-no-size"));
                    return;
                };
                dialog.picture.export(&flat)
            }
            ExportPage::Sound => {
                self.files.sound = Some(dialog.sound.clone());
                let Some(pcm) = self
                    .timeline_here(&cx.world.arena)
                    .and_then(|(_, sequence, _)| crate::anim::mix(&cx.world.arena, &sequence))
                else {
                    cx.fail(tr!("no-sound-on-the-timeline"));
                    return;
                };
                dialog.sound.export(&pcm)
            }
        };
        match written {
            Ok(bytes) => self.export_bytes(cx, bytes, dialog.extension()),
            Err(error) => cx.fail(tr!(
                "export-failed",
                error = sue_lang::translate("io", &error)
            )),
        }
    }

    /// File, Batch Convert Pictures: its dialog, with the list as it was
    /// left (a run may still be going).
    pub(crate) fn batch_convert(&mut self, cx: &AppletContext<'_>) {
        if self.files.batch.is_none() {
            self.files.batch = Some(JobList::from_rice(cx.rice()));
        }
        self.files.batch_open = true;
    }

    /// Takes in the batch list's finished conversions; when a run ends,
    /// says how it went and shows the first result in the file manager
    /// if the list asks for that.
    pub(crate) fn poll_batch(&mut self, cx: &mut AppletContext<'_>) {
        let Some(list) = self.files.batch.as_mut() else {
            return;
        };
        let Some(summary) = list.poll() else {
            return;
        };
        let reveal = list.reveal_after;
        if summary.done.is_empty() {
            cx.fail(summary.message());
        } else {
            cx.notify(summary.message());
            if reveal {
                reveal_file(cx, &summary.done[0]);
            }
        }
    }

    /// File, Show in Folder: the file the canvas in front was last opened
    /// from or written to, shown in the file manager.
    pub(crate) fn show_in_folder(&mut self, cx: &mut AppletContext<'_>) {
        match self.file_of_canvas() {
            Some(path) => reveal_file(cx, &path),
            None => cx.fail(tr!("canvas-has-no-file-yet")),
        }
    }

    /// The file the canvas in front was last opened from or written to:
    /// what Show in Folder shows.
    pub(crate) fn file_of_canvas(&self) -> Option<PathBuf> {
        let picture = self.picture()?;
        self.files
            .written
            .get(&picture)
            .map(PathBuf::as_path)
            .or_else(|| {
                self.save_targets
                    .get(&picture)
                    .map(super::saving::SaveTarget::path)
            })
            .or_else(|| self.clip_paths.get(&picture).map(PathBuf::as_path))
            .map(Path::to_path_buf)
    }

    /// The export settings dialog and Batch Convert Pictures, over the
    /// studio, for one frame.
    pub(crate) fn files_ui(
        &mut self,
        ctx: &egui::Context,
        cx: &mut AppletContext<'_>,
        theme: &sue_wm::Theme,
    ) {
        // The tick polls too, while Sue Paint is not shown.
        self.poll_batch(cx);
        if let Some(mut dialog) = self.files.export.take() {
            match dialog.show(ctx, theme) {
                Some(Answer::Accept) => self.exported(cx, &dialog),
                Some(_) => match dialog.page {
                    // What was set is kept for the next export.
                    ExportPage::Picture => self.files.picture = Some(dialog.picture),
                    ExportPage::Sound => self.files.sound = Some(dialog.sound),
                },
                None => self.files.export = Some(dialog),
            }
        }
        if !self.files.batch_open {
            return;
        }
        let Some(list) = self.files.batch.as_mut() else {
            self.files.batch_open = false;
            return;
        };
        let (answer, requests) = list.show_dialog(ctx, theme, &tr!("batch-convert-pictures"));
        if answer == Some(Answer::Cancel) {
            self.files.batch_open = false;
        }
        let start = Some(self.last_dir.clone().unwrap_or_else(|| export_dir(cx)));
        for request in requests {
            match request {
                JobListRequest::AddFiles => cx.request(ShellRequest::PickFile(
                    FilePick::open(Some(me_id()), "batch-add", &tr!("batch-convert-pictures"))
                        .extensions(&batch_extensions())
                        .starting_in(start.clone()),
                )),
                JobListRequest::AddFolder => cx.request(ShellRequest::PickFile(
                    FilePick::open(Some(me_id()), "batch-add", &tr!("batch-convert-pictures"))
                        .folder()
                        .starting_in(start.clone()),
                )),
                JobListRequest::ChooseFolder => cx.request(ShellRequest::PickFile(
                    FilePick::open(
                        Some(me_id()),
                        "batch-output",
                        &tr!("batch-convert-pictures"),
                    )
                    .folder()
                    .starting_in(start.clone()),
                )),
                JobListRequest::Reveal(path) => reveal_file(cx, &path),
            }
        }
    }

    /// A file or folder the system's dialog chose for Batch Convert
    /// Pictures: `batch-add` puts it on the list, `batch-output` makes
    /// it where results go. Returns `false` for other picks.
    pub(super) fn batch_picked(
        &mut self,
        cx: &mut AppletContext<'_>,
        purpose: &str,
        path: &Path,
    ) -> bool {
        let Some(list) = self.files.batch.as_mut() else {
            return false;
        };
        match purpose {
            "batch-add" => {
                if list.add_path(path) == 0 {
                    cx.notify(tr!("no-pictures-in-folder"));
                }
            }
            "batch-output" => list.set_folder(path),
            _ => return false,
        }
        if let Some(dir) = path.parent() {
            self.last_dir = Some(dir.to_path_buf());
        }
        true
    }

    /// Layered Photoshop document export (`.psd`, or `.psb` when `big`).
    pub(crate) fn export_psd(&mut self, cx: &mut AppletContext<'_>, big: bool) {
        let Some(picture) = self.picture() else {
            return;
        };
        let Some(psd) = crate::psd_io::to_psd(&cx.world.arena, picture) else {
            cx.fail(tr!("this-picture-has-no-size"));
            return;
        };
        match sue_io::psd::encode_psd(&psd, big) {
            Ok(bytes) => self.export_bytes(cx, bytes, if big { "psb" } else { "psd" }),
            Err(error) => cx.fail(tr!("export-failed", error = error)),
        }
    }

    /// Asks where to write the exported `bytes` (`ext` files), or writes
    /// them to the exports folder when nobody is there to ask.
    pub(crate) fn export_bytes(&mut self, cx: &mut AppletContext<'_>, bytes: Vec<u8>, ext: &str) {
        let Some(picture) = self.picture() else {
            return;
        };
        let name = cx
            .world
            .arena
            .get_by_id(picture)
            .map_or_else(|_| tr!("picture"), |entity| entity.name().to_owned());
        let file = format!("{name}.{ext}");
        if cx.view.interactive {
            // The save dialog asks where; `picked` writes it.
            let start = self.last_dir.clone().unwrap_or_else(|| export_dir(cx));
            self.pending_export = Some(bytes);
            cx.request(ShellRequest::PickFile(
                FilePick::save(
                    Some(AppletId::new(ID).expect("a valid id")),
                    "export",
                    &tr!("export"),
                    &file,
                )
                .extensions(&[ext])
                .starting_in(Some(start)),
            ));
        } else {
            let path = free_path(&export_dir(cx).join(&file));
            self.write_export(cx, &path, &bytes);
        }
    }

    /// Save As: the save dialog asks where and as what, a Sue project or
    /// any picture format (the picture flattened, as Export does).
    pub(crate) fn save_as(&mut self, cx: &mut AppletContext<'_>) {
        let Some(picture) = self.picture() else {
            cx.request(ShellRequest::Command("file.save_as".to_owned()));
            return;
        };
        if !cx.view.interactive {
            cx.request(ShellRequest::Command("file.save_as".to_owned()));
            return;
        }
        let name = cx
            .world
            .arena
            .get_by_id(picture)
            .map_or_else(|_| tr!("picture"), |entity| entity.name().to_owned());
        let saves_clip = crate::clip_io::saves_clip(cx);
        let types = save_as_types(saves_clip);
        let start = self.last_dir.clone().unwrap_or_else(|| export_dir(cx));
        cx.request(ShellRequest::PickFile(
            FilePick::save(
                Some(me_id()),
                "save-as",
                &tr!("save-as"),
                &format!("{name}.{}", if saves_clip { "clip" } else { "sue" }),
            )
            .types(types)
            .starting_in(Some(start)),
        ));
    }

    /// Writes what Save As picked: the project, or the flattened picture in
    /// the format of `path`'s extension.
    pub(super) fn save_as_to(&mut self, cx: &mut AppletContext<'_>, path: &Path) {
        let extension = path
            .extension()
            .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if let Some(dir) = path.parent() {
            self.last_dir = Some(dir.to_path_buf());
        }
        if extension == "clip" {
            if let Some(picture) = self.picture() {
                // Chosen here: Save exports to it from now on.
                self.save_targets
                    .insert(picture, super::saving::SaveTarget::Clip(path.to_path_buf()));
                self.write_clip(cx, picture, path);
            }
            return;
        }
        if extension == "sue" || extension.is_empty() {
            let path = if extension.is_empty() {
                path.with_extension("sue")
            } else {
                path.to_path_buf()
            };
            // The project is the shell's to write.
            cx.request(ShellRequest::Picked {
                pick: FilePick::save(None, "save-project", &tr!("save-project"), ""),
                path,
            });
            return;
        }
        let Some(picture) = self.picture() else {
            return;
        };
        if matches!(extension.as_str(), "psd" | "psb") {
            // A Photoshop document keeps the layers.
            let written = crate::psd_io::to_psd(&cx.world.arena, picture)
                .ok_or_else(|| tr!("this-picture-has-no-size"))
                .and_then(|psd| sue_io::psd::encode_psd(&psd, extension == "psb"));
            match written {
                Ok(bytes) => {
                    if self.write_export(cx, path, &bytes) {
                        cx.request(ShellRequest::Remember {
                            path: path.to_path_buf(),
                            saved: true,
                        });
                    }
                }
                Err(error) => cx.fail(tr!("cannot-save-as", extension = extension, error = error)),
            }
            return;
        }
        let options = RenderOptions {
            paper: true,
            drafts: false,
        };
        let Some(flat) = composite::flatten(&cx.world.arena, picture, options) else {
            cx.fail(tr!("this-picture-has-no-size"));
            return;
        };
        match sue_io::encode_as(&flat, &extension, jpeg_quality(cx), jxl_effort(cx)) {
            Ok(bytes) => {
                if self.write_export(cx, path, &bytes) {
                    cx.request(ShellRequest::Remember {
                        path: path.to_path_buf(),
                        saved: true,
                    });
                }
            }
            Err(error) => cx.fail(tr!("cannot-save-as", extension = extension, error = error)),
        }
    }

    /// File, Export Back to the Same .clip: the canvas into the `.clip`
    /// it was opened from or last exported to, in one step; the save
    /// dialog asks where for a canvas that has none.
    pub(crate) fn export_clip_back(&mut self, cx: &mut AppletContext<'_>) {
        let Some(picture) = self.picture() else {
            return;
        };
        match self.clip_paths.get(&picture).cloned() {
            Some(path) => self.write_clip(cx, picture, &path),
            None => match crate::clip_io::encode(&cx.world.arena, picture) {
                Ok(bytes) => self.export_bytes(cx, bytes, "clip"),
                Err(error) => cx.fail(tr!("export-failed", error = error)),
            },
        }
    }

    /// Writes `picture` as a `.clip` at `path`, remembers it there, and
    /// says what became of layers that did not convert exactly.
    pub(super) fn write_clip(
        &mut self,
        cx: &mut AppletContext<'_>,
        picture: EntityId,
        path: &Path,
    ) {
        let (bytes, report) = match crate::clip_io::encode_with_report(&cx.world.arena, picture) {
            Ok(written) => written,
            Err(error) => {
                cx.fail(tr!("cannot-save-as", extension = "clip", error = error));
                return;
            }
        };
        if self.write_export(cx, path, &bytes) {
            if !report.exact() {
                cx.notify(tr!(
                    "clip-report-wrote",
                    file = file_name(path),
                    summary = report.summary()
                ));
            }
            self.clip_paths.insert(picture, path.to_path_buf());
            if matches!(
                self.save_targets.get(&picture),
                Some(super::saving::SaveTarget::Clip(_))
            ) {
                self.saved_now(cx, picture);
            }
            cx.request(ShellRequest::Remember {
                path: path.to_path_buf(),
                saved: true,
            });
        }
    }

    /// Writes an encoded export to `path` and says where it went. Returns
    /// `true` once written.
    pub(super) fn write_export(
        &mut self,
        cx: &mut AppletContext<'_>,
        path: &Path,
        bytes: &[u8],
    ) -> bool {
        if let Some(dir) = path.parent() {
            self.last_dir = Some(dir.to_path_buf());
        }
        match write_atomic(path, bytes) {
            Ok(()) => {
                if let Some(picture) = self.picture() {
                    self.files.written.insert(picture, path.to_path_buf());
                }
                cx.saved(path, tr!("kib", value = bytes.len().div_ceil(1024)));
                true
            }
            Err(error) => {
                cx.fail(tr!("cannot-write", path = path.display(), error = error));
                false
            }
        }
    }

    /// Remembers every open picture as saved, for the tabs' modified dot.
    pub(crate) fn mark_clean(&mut self) {
        for doc in &self.docs {
            let (_, _, version) = doc.compositor.display();
            self.clean.insert(doc.picture, version);
        }
    }

    /// Asks for a picture file and opens it as a new canvas, or as a new
    /// layer of the current one.
    pub(crate) fn pick_image(&mut self, cx: &mut AppletContext<'_>, as_layer: bool) {
        let start = self
            .last_dir
            .clone()
            .or_else(|| cx.catalog.folders.get("home").cloned());
        let (purpose, title) = if as_layer {
            ("layer", tr!("import-picture-as-a-layer"))
        } else {
            ("open", tr!("open-picture"))
        };
        cx.request(ShellRequest::PickFile(
            FilePick::open(
                Some(AppletId::new(ID).expect("a valid id")),
                purpose,
                &title,
            )
            .extensions(OPENS)
            .starting_in(start)
            // Several pictures can be chosen at once.
            .many(),
        ));
    }

    /// Opens the picture file at `path` as a new canvas, or as a new layer.
    /// Batch import: each picture in `dir`, by name, as a layer on a page
    /// of its own, the first on the page open now and the rest on new
    /// pages after it.
    pub(super) fn batch_import(&mut self, cx: &mut AppletContext<'_>, dir: &Path) {
        if self.picture().is_none() {
            cx.notify(tr!("open-a-page-first"));
            return;
        }
        let mut files: Vec<PathBuf> = sue_platform::fs::list_dir(dir, false)
            .map(|entries| {
                entries
                    .into_iter()
                    .filter(|entry| !entry.is_dir && opens(&entry.path))
                    .map(|entry| entry.path)
                    .collect()
            })
            .unwrap_or_default();
        files.sort_by_key(|path| path.file_name().map(|name| name.to_ascii_lowercase()));
        if files.is_empty() {
            cx.notify(tr!("no-pictures-in-folder"));
            return;
        }
        let count = files.len();
        for file in &files {
            self.open_picked(cx, file, false);
        }
        self.last_dir = Some(dir.to_path_buf());
        cx.notify(tr!("batch-imported", count = count));
    }

    /// A file handed to Sue that Sue Paint takes (see `opens_file`): a
    /// brush file becomes sub tools, a sound file goes on the timeline,
    /// and a picture opens as a new canvas.
    pub(super) fn take_file(&mut self, cx: &mut AppletContext<'_>, path: &Path) {
        if has_extension(path, BRUSHES) {
            self.import_brushes(cx, path);
        } else if has_extension(path, SOUNDS) {
            let timeline = self
                .picture()
                .and_then(|picture| crate::anim::timeline(&cx.world.arena, picture))
                .is_some();
            if timeline {
                self.import_audio(cx, path);
            } else {
                cx.fail(tr!("make-timeline-first-animation-timeline-new"));
            }
        } else {
            self.open_picked(cx, path, false);
        }
    }

    pub(crate) fn open_picked(&mut self, cx: &mut AppletContext<'_>, path: &Path, as_layer: bool) {
        if let Some(dir) = path.parent() {
            self.last_dir = Some(dir.to_path_buf());
        }
        // A 3D model (dropped on the canvas, or opened) becomes a 3D
        // layer of the canvas that is open.
        if self.picture().is_some()
            && path.extension().is_some_and(|extension| {
                crate::model3d::EXTENSIONS
                    .iter()
                    .any(|known| extension.eq_ignore_ascii_case(known))
            })
        {
            self.import_3d(cx, path);
            return;
        }
        match sue_platform::fs::read(path) {
            Ok(bytes) => match self.open_bytes(cx, path, &bytes, as_layer) {
                Ok(()) => {
                    if !as_layer {
                        if let Some(picture) = self.picture() {
                            self.files.written.insert(picture, path.to_path_buf());
                        }
                        Self::remember_recent(cx, path);
                    }
                }
                Err(error) => cx.fail(error),
            },
            Err(error) => cx.fail(tr!("cannot-read", path = path.display(), error = error)),
        }
    }

    /// Opens picture file `bytes` (read from `path`) as a new canvas, or as
    /// a new layer of the current canvas.
    ///
    /// # Errors
    /// If no format reads the file as pixels.
    pub fn open_bytes(
        &mut self,
        cx: &mut AppletContext<'_>,
        path: &Path,
        bytes: &[u8],
        as_layer: bool,
    ) -> Result<(), String> {
        let name = path.file_stem().map_or_else(
            || tr!("picture"),
            |stem| stem.to_string_lossy().into_owned(),
        );
        let file = path
            .file_name()
            .map_or_else(String::new, |file| file.to_string_lossy().into_owned());
        if bytes.starts_with(b"8BPS") {
            return self.open_psd(cx, &name, &file, bytes, as_layer);
        }
        if sue_io::clip::sniff(bytes) {
            return self.open_clip(cx, path, &name, &file, bytes, as_layer);
        }
        let (format, rgba) = read_pixels(path, &file, bytes)?;
        let target = self.picture().filter(|_| as_layer);
        match target {
            Some(picture) => {
                let layer = Entity::new(name, rgba).with_class(class::LAYER);
                let id = layer.id();
                let spawn = doc::landed(&cx.world.arena, picture, self.layer(), layer);
                if Self::apply(cx, spawn)
                    && let Some(doc) = self.doc_mut()
                {
                    doc.layer = Some(id);
                }
            }
            None => {
                let (width, height) = (rgba.width(), rgba.height());
                // The canvas says which file it came from and how large
                // that was, as a picture read by ingest does. Nothing else
                // of the file is kept: the canvas holds its pixels.
                let image = Entity::empty(name.clone(), class::IMAGE)
                    .with_property(picture::WIDTH, i64::from(width))
                    .with_property(picture::HEIGHT, i64::from(height))
                    .with_property(picture::DPI, 72.0)
                    .with_meta(sue_io::meta::SOURCE, path.display().to_string())
                    .with_meta(sue_io::meta::BYTES, bytes.len().to_string());
                let picture_id = image.id();
                let layer = Entity::new(name.clone(), rgba).with_class(class::LAYER);
                let layer_id = layer.id();
                let edit = Batch::new(tr!("open-3", file = file))
                    .then(SpawnEntity::new(image))
                    .then(
                        SpawnEntity::new(layer).with_relation(
                            Relation::new(picture_id, CHILD, layer_id)
                                .ordered(sue_core::OrderKey::default()),
                        ),
                    );
                if Self::apply(cx, edit) {
                    self.activate(&cx.world.arena, picture_id);
                    self.saved_at.insert(picture_id, cx.history.cursor());
                    if super::saving::writes_back(path, bytes, format) {
                        self.opened_from(
                            picture_id,
                            super::saving::SaveTarget::Picture {
                                path: path.to_path_buf(),
                                merge_ok: false,
                            },
                        );
                    }
                }
            }
        }
        Ok(())
    }

    /// Opens a Photoshop document with its layers and folders kept: as a
    /// new canvas, or into the current one above the current layer.
    pub(super) fn open_psd(
        &mut self,
        cx: &mut AppletContext<'_>,
        name: &str,
        file: &str,
        bytes: &[u8],
        as_layer: bool,
    ) -> Result<(), String> {
        let psd = sue_io::psd::decode_psd(bytes)
            .map_err(|error| tr!("cannot-open", file = file, error = error))?;
        self.open_layers(cx, name, file, &psd, 72.0, as_layer)
            .map(|_| ())
    }

    /// Opens a Clip Studio file as a new canvas with its layers, or into
    /// the current canvas. A file Sue 0.0.75 wrote comes back whole from
    /// the Sue project it carries, while its layers still match it. Save
    /// on the new canvas asks once where to go; the status bar says what
    /// became of layers that did not convert exactly.
    pub(super) fn open_clip(
        &mut self,
        cx: &mut AppletContext<'_>,
        path: &Path,
        name: &str,
        file: &str,
        bytes: &[u8],
        as_layer: bool,
    ) -> Result<(), String> {
        let label = tr!("open-3", file = file);
        let failed = |error: String| tr!("cannot-open", file = file, error = error);
        if let Some(picture) = self.picture().filter(|_| as_layer) {
            let doc = sue_io::clip::read(bytes).map_err(failed)?;
            let current = self.doc().and_then(|doc| doc.layer);
            let (edit, report) =
                crate::clip_io::into_picture(&cx.world.arena, picture, current, &doc, &label)
                    .map_err(failed)?;
            if Self::apply(cx, edit) && !report.exact() {
                cx.notify(tr!(
                    "clip-report-opened",
                    file = file,
                    summary = report.summary()
                ));
            }
            return Ok(());
        }
        let (opened, report) =
            crate::clip_io::open(&cx.world.arena, bytes, name, &label).map_err(failed)?;
        let (edit, picture) = match opened {
            crate::clip_io::Opened::Copy(edit, picture) => (edit, picture),
            crate::clip_io::Opened::Layers(edit, picture) => (Some(edit), picture),
        };
        if edit.is_none_or(|edit| Self::apply(cx, edit)) {
            self.activate(&cx.world.arena, picture);
            self.saved_at.insert(picture, cx.history.cursor());
            self.opened_from(
                picture,
                super::saving::SaveTarget::ClipAsk(path.to_path_buf()),
            );
            if let Some(top) = doc::layers(&cx.world.arena, picture)
                .iter()
                .rev()
                .find(|info| !doc::is_folder(&cx.world.arena, info.id))
                .map(|info| info.id)
                && let Some(doc) = self.doc_mut()
                && doc.layer.is_none()
            {
                doc.layer = Some(top);
            }
            if !report.exact() {
                cx.notify(tr!(
                    "clip-report-opened",
                    file = file,
                    summary = report.summary()
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "test_files.rs"]
mod tests;
