//! Opening, importing, printing and exporting.

use super::*;

impl SuePaint {
    /// Opens layered `psd` as a new canvas at `dpi`, or into the current
    /// one above the current layer. Answers the new canvas.
    pub(in super::super) fn open_layers(
        &mut self,
        cx: &mut AppletContext<'_>,
        name: &str,
        _file: &str,
        psd: &sue_io::psd::Psd,
        dpi: f64,
        as_layer: bool,
    ) -> Result<Option<EntityId>, String> {
        if let Some(_picture) = self.picture().filter(|_| as_layer) {
            let below = self.doc().and_then(|doc| doc.layer);
            let edit = crate::psd_io::import(cx.world.current(), below, psd)?;
            Self::apply(cx, edit);
            return Ok(None);
        }
        // A new canvas is a new document, so there is no edit to undo.
        let mut document = sue_core::Document {
            properties: Properties::default()
                .with(picture::NAME, name.to_owned())
                .with(picture::WIDTH, i64::from(psd.width))
                .with(picture::HEIGHT, i64::from(psd.height))
                .with(picture::DPI, dpi),
            layers: Vec::new(),
        };
        let mut layers = crate::psd_io::import(&document, None, psd)?;
        sue_core::ReversibleTransaction::apply(&mut layers, &mut document)
            .map_err(|error| error.to_string())?;
        let picture = cx.world.open(document);
        cx.world.current = Some(picture);
        self.activate(&cx.world, picture);
        self.saved_at.insert(picture, cx.history.cursor());
        if let Some(top) = doc::layers(cx.world.current())
            .iter()
            .rev()
            .find(|info| !doc::is_folder(cx.world.current(), info.id))
            .map(|info| info.id)
            && let Some(doc) = self.doc_mut()
        {
            doc.layer = Some(top);
        }
        Ok(Some(picture))
    }

    /// File, Import, Vector, Movie or Pattern from Image: the file at
    /// `path` as a vector layer, as cels of a new animation folder, or
    /// tiled over a new layer.
    pub(crate) fn import_file(&mut self, cx: &mut AppletContext<'_>, purpose: &str, path: &Path) {
        if self.picture().is_none() {
            return;
        }
        if let Some(dir) = path.parent() {
            self.last_dir = Some(dir.to_path_buf());
        }
        let name = path.file_stem().map_or_else(
            || tr!("imported"),
            |stem| stem.to_string_lossy().into_owned(),
        );
        let bytes = match sue_platform::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => {
                cx.fail(tr!("cannot-read", path = path.display(), error = error));
                return;
            }
        };
        let arena = cx.world.current();
        let below = self.doc().and_then(|doc| doc.layer);
        let size = picture::size(arena)
            .unwrap_or([1, 1]);
        let made: Result<(doc::Edit, Option<EntityId>), String> = match purpose {
            "import-vector" => Err("Vector layers are not available yet.".to_owned()),
            "import-movie" => Err("Animation import is not available.".to_owned()),
            _ => sue_io::decode_picture(&bytes, None)
                .map(|tile| to_rgba(&tile))
                .and_then(|tile| {
                    crate::materials::tiled(&tile, size)
                        .ok_or_else(|| tr!("the-picture-has-no-pixels"))
                })
                .and_then(|raster| {
                    let (spawn, id) =
                        doc::add_layer_pixels(arena, below, name.clone(), raster)?;
                    Ok((
                        doc::Edit::new(tr!("pattern-from", name = name)).then(spawn),
                        Some(id),
                    ))
                }),
        };
        match made {
            Ok((edit, layer)) => {
                if Self::apply(cx, edit) {
                    if let Some(layer) = layer
                        && let Some(doc) = self.doc_mut()
                    {
                        doc.layer = Some(layer);
                    }
                }
            }
            Err(error) => cx.fail(tr!("cannot-import", name = name, error = error)),
        }
    }

    /// Imports the glTF, GLB or OBJ model at `path` as a new layer above
    /// the current one, drawn from the default camera, as one undo step.
    pub(crate) fn import_model(&mut self, cx: &mut AppletContext<'_>, path: &Path) {
        if self.picture().is_none() {
            return;
        }
        if let Some(dir) = path.parent() {
            self.last_dir = Some(dir.to_path_buf());
        }
        let name = path.file_stem().map_or_else(
            || tr!("model"),
            |stem| stem.to_string_lossy().into_owned(),
        );
        let bytes = match sue_platform::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => {
                cx.fail(tr!("cannot-read", path = path.display(), error = error));
                return;
            }
        };
        let extension = path
            .extension()
            .map_or_else(String::new, |ext| ext.to_string_lossy().into_owned());
        // Buffers and pictures a .gltf file keeps next to it.
        let beside = |file: &str| {
            path.parent()
                .and_then(|dir| sue_platform::fs::read(&dir.join(file)).ok())
        };
        let arena = cx.world.current();
        let below = self.doc().and_then(|doc| doc.layer);
        let size = picture::size(arena).unwrap_or([1, 1]);
        let made = crate::three::import(bytes, &name, &extension, &beside).and_then(|model| {
            // Shaded only: no outline.
            let view = crate::three::View3D {
                style: 0,
                ..crate::three::View3D::default()
            };
            let raster = crate::three::surface_of(&model, &crate::three::Placement::default())
                .and_then(|(surface, frame)| {
                    let buffers = crate::three::render_surface(&surface, &view, size, frame);
                    crate::three::draw(&buffers, &view)
                })
                .ok_or_else(|| "The model could not be drawn.".to_owned())?;
            let file = crate::three::file_of(&model).map(|(bytes, _)| bytes.to_vec());
            doc::add_layer_pixels(arena, below, name.clone(), raster)
                .map(|(spawn, id)| (spawn, id, file.unwrap_or_default()))
        });
        match made {
            Ok((spawn, id, file)) => {
                // The file stays with the layer, so it can be posed.
                let keep = sue_core::txn::SetProperty::new(
                    id,
                    crate::posing::FILE,
                    Value::Bytes(file),
                );
                if Self::apply(cx, doc::Edit::new(name.as_str()).then(spawn).then(keep))
                    && let Some(doc) = self.doc_mut()
                {
                    doc.layer = Some(id);
                }
            }
            Err(error) => cx.fail(tr!("cannot-import", name = name, error = error)),
        }
    }

    /// File, Print: the canvas laid
    /// on paper as Print Settings says, written as a PDF and opened in the
    /// system's viewer to print.
    pub(crate) fn print_now(&mut self, cx: &mut AppletContext<'_>) {
        let Some(_picture) = self.picture() else {
            return;
        };
        let arena = cx.world.current();
        let options = RenderOptions {
            paper: true,
            drafts: false,
        };
        let pages: Vec<RasterTile2D> = composite::flatten(arena, options)
            .into_iter()
            .collect();
        let dpi = arena
            .properties
            .get(picture::DPI)
            .and_then(Value::as_f64)
            .unwrap_or(72.0) as f32;
        let name = sue_model::picture::name(arena).map_or_else(|| tr!("print"), str::to_owned);
        let folder = crate::colorsets::folder(cx)
            .map_or_else(std::env::temp_dir, |folder| folder.join("print"));
        let path = folder.join(format!("{}.pdf", name.replace(['/', '\\', ':'], "_")));
        let printed = crate::print::pdf(&self.print, &pages, dpi, &name).and_then(|bytes| {
            sue_platform::fs::create_dir_all(&folder)
                .and_then(|()| sue_platform::fs::write(&path, bytes))
                .map_err(|error| error.to_string())?;
            sue_platform::open_document(&path).map_err(|error| error.to_string())
        });
        match printed {
            Ok(()) => cx.notify(tr!(
                "pages-ready-print-your-pdf-viewer",
                count = pages.len()
            )),
            Err(error) => cx.fail(tr!("cannot-print", error = error)),
        }
    }

    /// Batch Export of canvases: every open canvas flattened to `path`'s
    /// format, each named after `path` and its canvas.
    pub(in super::super) fn export_canvases(&mut self, cx: &mut AppletContext<'_>, path: &Path) {
        let extension = path.extension().map_or_else(
            || "png".to_owned(),
            |ext| ext.to_string_lossy().to_ascii_lowercase(),
        );
        let stem = path
            .file_stem()
            .map_or_else(|| tr!("canvas"), |stem| stem.to_string_lossy().into_owned());
        let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
        self.last_dir = Some(dir.clone());
        let options = RenderOptions {
            paper: true,
            drafts: false,
        };
        let pictures: Vec<EntityId> = {
            let mut seen = Vec::new();
            for doc in &self.docs {
                if !seen.contains(&doc.picture) {
                    seen.push(doc.picture);
                }
            }
            seen
        };
        let mut written = 0;
        for _picture in pictures {
            let arena = cx.world.current();
            let Some(flat) = composite::flatten(arena, options) else {
                continue;
            };
            let name = sue_model::picture::name(arena)
                .map_or_else(|| tr!("picture"), str::to_owned);
            let target = free_path(&dir.join(format!("{stem}-{name}.{extension}")));
            match sue_io::encode_as(&flat, &extension, jpeg_quality(cx), jxl_effort(cx)).and_then(
                |bytes| sue_platform::fs::write(&target, bytes).map_err(|error| error.to_string()),
            ) {
                Ok(()) => written += 1,
                Err(error) => {
                    cx.fail(tr!("cannot-export-2", name = name, error = error));
                    return;
                }
            }
        }
        cx.notify(tr!(
            "exported-canvases-to",
            dir = dir.display(),
            written = written
        ));
    }

    /// Goes back to where the picture was last saved or opened (File,
    /// Revert), as undoing step by step would; Redo brings the changes
    /// back.
    pub(crate) fn revert(&mut self, cx: &mut AppletContext<'_>) {
        let Some(picture) = self.picture() else {
            return;
        };
        let Some(saved) = self.saved_at.get(&picture).copied() else {
            cx.fail(tr!("save-picture-first-revert-goes-back"));
            return;
        };
        let mut steps = 0;
        let mut at = cx.history.cursor();
        while at != saved {
            let Some(parent) = cx.history.parent(at) else {
                cx.fail(tr!("last-save-another-branch-history-pick"));
                return;
            };
            at = parent;
            steps += 1;
        }
        if steps == 0 {
            cx.notify(tr!("nothing-changed-since-last-save"));
            return;
        }
        for _ in 0..steps {
            if let Err(error) = cx.undo(false) {
                cx.fail(tr!("cannot-revert", error = error));
                return;
            }
        }
        self.sync_docs(&cx.world);
        cx.notify(tr!("reverted-changes-redo-brings-them-back", steps = steps));
    }

    /// Reads the recent pictures from the work Sue remembers (shared with
    /// the Hub and every studio) whenever it changed, into Open Recent.
    pub(crate) fn load_recent(&mut self, cx: &AppletContext<'_>) {
        let revision = cx.work.revision();
        if self.recent_seen == Some(revision) {
            return;
        }
        self.recent_seen = Some(revision);
        self.recent_files = cx
            .work
            .recent()
            .filter(|file| opens(&file.path))
            .take(10)
            .map(|file| file.path.clone())
            .collect();
        crate::menus::set_recent(
            &mut self.menus,
            crate::menus::recent_items(&self.recent_files),
        );
    }

    /// Puts `path` first among the files Sue remembers.
    pub(in super::super) fn remember_recent(cx: &mut AppletContext<'_>, path: &Path) {
        cx.request(ShellRequest::Remember {
            path: path.to_path_buf(),
            saved: false,
        });
    }

}

/// The JPEG quality Settings has for exports.
/// The pixels of the picture file `bytes` (read from `path`, named
/// `file`) as straight RGBA, and the format they had in the file.
///
/// # Errors
/// If no format reads the file as pixels.
pub(in super::super) fn read_pixels(
    path: &Path,
    file: &str,
    bytes: &[u8],
) -> Result<(sue_core::PixelFormat, RasterTile2D), String> {
    let formats = sue_io::formats(sue_model::registry());
    let imported = formats.import(bytes, file, &Properties::new());
    // Some pictures (WebP, GIF, TIFF, ...) come in kept as their file,
    // and some (TGA, QOI, ...) no format handler reads; Sue Paint
    // decodes those itself.
    let read = imported.as_ref().ok().and_then(|bundle| {
        bundle
            .layers
            .iter()
            .find_map(|layer| match &layer.content {
                sue_core::LayerContent::Raster(raster) => Some(raster),
                _ => None,
            })
            .map(|raster| (raster.format(), to_rgba(raster)))
    });
    // Float pixels come in as an 8-bit copy: Save must not write that
    // over the file.
    let format = read
        .as_ref()
        .map_or(sue_core::PixelFormat::Rgba8, |(format, _)| *format);
    let read = read.map(|(_, rgba)| rgba);
    let rgba: RasterTile2D = match read {
        Some(rgba) => rgba,
        None => sue_io::decode_png(bytes)
            .map(|decoded| decoded.tile)
            .or_else(|_| sue_io::decode_jpeg(bytes).map(|decoded| decoded.tile))
            // The extension names the format where the bytes cannot
            // (TGA has no signature).
            .or_else(|_| {
                let hint = path
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .and_then(sue_io::PictureFormat::from_extension);
                sue_io::decode_picture(bytes, hint)
            })
            .map(|raster| to_rgba(&raster))
            .map_err(|_| match &imported {
                Ok(_) => tr!("has-no-pixels-sue-paint-can", file = file),
                Err(error) => tr!("cannot-open", file = file, error = error),
            })?,
    };
    Ok((format, rgba))
}

pub(in super::super) fn jpeg_quality(cx: &AppletContext<'_>) -> u8 {
    cx.rice()
        .get_i64("io.jpeg_quality")
        .and_then(|quality| u8::try_from(quality).ok())
        .unwrap_or(90)
}

/// The JPEG XL effort Settings has for exports.
pub(in super::super) fn jxl_effort(cx: &AppletContext<'_>) -> u8 {
    cx.rice()
        .get_i64("io.jxl_effort")
        .and_then(|effort| u8::try_from(effort).ok())
        .unwrap_or(7)
}

/// Where exports go without a dialog: `io.convert_dir`, or the home folder.
pub(crate) fn export_dir(cx: &AppletContext<'_>) -> PathBuf {
    let riced = cx.rice().get_str("io.convert_dir").unwrap_or("").trim();
    if riced.is_empty() {
        cx.catalog.folders.get("home").cloned().unwrap_or_default()
    } else {
        PathBuf::from(riced)
    }
}

/// `path`, or `name (2).ext` and so on if it exists.
pub(in super::super) fn free_path(path: &Path) -> PathBuf {
    if !sue_platform::fs::exists(path) {
        return path.to_path_buf();
    }
    let stem = path
        .file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
    let ext = path
        .extension()
        .map(|ext| format!(".{}", ext.to_string_lossy()))
        .unwrap_or_default();
    (2..)
        .map(|n| path.with_file_name(format!("{stem} ({n}){ext}")))
        .find(|candidate| !sue_platform::fs::exists(candidate))
        .unwrap_or_else(|| path.to_path_buf())
}

/// What Save As offers to save as, the default first: a `.clip` or a
/// Sue project (whichever `saves_clip` puts first), every flat picture
/// format, then the layered Photoshop documents, last as Clip Studio
/// lists them.
pub(super) fn save_as_types(saves_clip: bool) -> Vec<FileType> {
    let clip = FileType::new(&tr!("clip-studio-paint-file"), &["clip"]);
    let sue = FileType::new(&tr!("sue-project"), &["auro"]);
    let mut types = if saves_clip {
        vec![clip, sue]
    } else {
        vec![sue, clip]
    };
    types.extend(
        sue_io::PICTURE_SAVE_TYPES
            .iter()
            .map(|(what, extensions)| FileType::new(what, extensions)),
    );
    types.extend([
        FileType::new(&tr!("photoshop-big-document"), &["psb"]),
        FileType::new(&tr!("photoshop-document"), &["psd"]),
    ]);
    types
}

/// Shows `path` selected in the system's file manager.
pub(super) fn reveal_file(cx: &mut AppletContext<'_>, path: &Path) {
    cx.request(ShellRequest::Command(format!(
        "reveal-file:{}",
        path.display()
    )));
}

/// The file name of `path`, for messages.
pub(super) fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}
