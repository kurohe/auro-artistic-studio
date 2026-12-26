impl Runtime {
    /// Reads a file into a document and opens it in the first studio or tool
    /// that works on it. A `.sue` project replaces the document. A file an
    /// applet takes itself (a Word document or a text file, for Sue Writer)
    /// goes to that applet instead.
    pub fn open_path(&mut self, path: &Path, textures: &mut dyn TextureUpload, now: Instant) {
        let taker = self
            .applets
            .iter()
            .find(|(_, applet)| applet.opens_file(path))
            .map(|(manifest, _)| manifest.id.clone());
        if let Some(to) = taker {
            self.remember(path, false, Some(to.clone()));
            self.request(
                ShellRequest::SendFile {
                    to,
                    purpose: "import".to_owned(),
                    path: path.to_path_buf(),
                },
                textures,
                now,
            );
            return;
        }
        let name = file_name(path);
        let limit_mib = self
            .engine
            .world
            .rice
            .get_i64("io.max_ingest_mib")
            .unwrap_or(512)
            .max(1);
        let limit = u64::try_from(limit_mib)
            .unwrap_or(u64::MAX)
            .saturating_mul(1024 * 1024);
        let bytes = match sue_platform::fs::metadata(path) {
            Ok(metadata) if metadata.is_dir() => Err(tr!("it-is-a-folder")),
            Ok(metadata) if metadata.len() > limit => Err(tr!(
                "over-mib-limit-io-max-ingest",
                value = human_bytes(metadata.len()),
                limit_mib = limit_mib
            )),
            Ok(_) => sue_platform::fs::read(path).map_err(|error| error.to_string()),
            Err(error) => Err(error.to_string()),
        };
        let bytes = match bytes {
            Ok(bytes) => bytes,
            Err(reason) => {
                self.shell
                    .notify(tr!("cannot-open", name = name, reason = reason), true);
                return;
            }
        };
        if has_project_extension(path) && sue_paint::sue_project::sniff(&bytes) {
            match self.open_project(path, &bytes) {
                Ok(()) => {
                    // Back in the studio it was saved from, if it takes
                    // what the project holds.
                    let prefer = self
                        .work
                        .recent()
                        .find(|file| file.path == path)
                        .and_then(|file| file.page.clone());
                    let page = self.open_first_page(prefer.as_ref(), textures, now);
                    self.remember(path, false, page);
                }
                Err(reason) => self
                    .shell
                    .notify(tr!("cannot-open", name = name, reason = reason), true),
            }
            self.serve_requests(textures, now);
            return;
        }
        let document = match read_document(path, &name, &bytes) {
            Ok(document) => document,
            Err(reason) => {
                self.shell
                    .notify(tr!("cannot-open", name = name, reason = reason), true);
                return;
            }
        };
        let page = document
            .layers
            .iter()
            .find_map(|layer| self.applets.page_for(layer));
        let Some(applet) = page else {
            // Nothing shows it: it does not stay in the project unseen.
            self.shell
                .notify(tr!("no-studio-tool-opens-yet", name = name), true);
            return;
        };
        let id = self.engine.world.open(document);
        self.remember(path, false, Some(applet.clone()));
        self.request(ShellRequest::OpenIn { entity: id, applet }, textures, now);
    }

    /// Opens (or reopens) the audio output with the riced device and format.
    fn open_audio(&mut self) {
        if !self.interactive {
            self.engine.audio_error = Some(tr!("there-no-audio-device-mode"));
            self.engine.rebuild_catalog();
            return;
        }
        let config = self.engine.audio_config();
        self.engine.audio = None;
        match AudioOutput::open(&config) {
            Ok(output) => {
                let mut sink: Box<dyn AudioSink> = Box::new(output);
                sink.set_volume(
                    self.engine
                        .world
                        .rice
                        .get_f64("audio.volume")
                        .unwrap_or(0.8) as f32,
                );
                self.engine.audio = Some(sink);
                self.engine.audio_error = None;
                // The queue of the old stream is gone: start the clip again.
                let position = self.transport.position();
                self.transport
                    .seek(position, self.engine.audio.as_deref_mut());
                let playing = self.transport.is_playing();
                self.transport
                    .set_playing(playing, self.engine.audio.as_deref_mut());
            }
            Err(error) => {
                self.shell.notify(tr!("audio", error = error), true);
                self.engine.audio_error = Some(error.to_string());
            }
        }
        self.audio_config = Some(config);
        self.engine.rebuild_catalog();
    }

    /// Re-reads the rice file and applies what differs as one undoable step.
    fn reload_rice(&mut self) {
        let path = self.engine.rice_path();
        let text = match sue_platform::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) => {
                self.shell.notify(
                    tr!("cannot-read", path = path.display(), error = error),
                    true,
                );
                return;
            }
        };
        let disk = match RiceSchema::parse(&text) {
            Ok(disk) => disk,
            Err(error) => {
                self.shell
                    .notify(tr!("rice-file-has-error", error = error), true);
                return;
            }
        };
        let changes: Vec<(String, sue_rice::RiceValue)> = disk
            .entries()
            .iter()
            .filter_map(|entry| {
                let value = entry.parameter().value();
                let current = self.engine.world.rice.get(entry.path())?;
                (current != value).then(|| (entry.path().to_owned(), value))
            })
            .collect();
        if changes.is_empty() {
            self.shell
                .notify(tr!("rice-file-matches-what-sue-shows"), false);
            return;
        }
        let count = changes.len();
        let txn = SetRiceValues::new(tr!("reload-default-suerice"), changes);
        self.typing.flush(&mut self.engine.history);
        // Settings are Sue's: they go to Sue's own history.
        let world = &mut self.engine.world;
        let sue = if self.engine.history_key == crate::engine::HistoryKey::Sue {
            &mut self.engine.history
        } else {
            self.engine
                .parked
                .entry(crate::engine::HistoryKey::Sue)
                .or_default()
        };
        match sue.apply(world, RiceEdit(txn)) {
            Ok(_) => self
                .shell
                .notify(tr!("reloaded-values-from-disk", count = count), false),
            Err(error) => self.shell.notify(tr!("reload-failed", error = error), true),
        }
        self.refresh_rice();
    }

    fn export_rice(&mut self) {
        // The system's dialog asks where; `picked` writes it.
        let start = self.engine.paths.home_dir.clone();
        self.engine.requests.push(ShellRequest::PickFile(
            FilePick::save(None, "export-rice", &tr!("export-rice"), "my.toml")
                .extensions(&["toml"])
                .starting_in(Some(start)),
        ));
    }

    /// Runs `work` with an applet context, as an applet would (snapshots,
    /// scripted runs and tests), then serves what it asked for.
    pub fn with_context<R>(
        &mut self,
        textures: &mut dyn TextureUpload,
        now: Instant,
        work: impl FnOnce(&mut sue_wm::AppletContext<'_>) -> R,
    ) -> R {
        let result = {
            let mut io = shell_io!(self, textures);
            self.shell.with_context(&mut io, now, work)
        };
        self.serve_requests(textures, now);
        result
    }

    /// Runs `work` with the shell and everything a frame touches (scripted
    /// runs, snapshots and tests), then serves what it asked for.
    pub fn with_shell<R>(
        &mut self,
        textures: &mut dyn TextureUpload,
        now: Instant,
        work: impl FnOnce(&mut Shell, &mut ShellIo<'_>, Instant) -> R,
    ) -> R {
        let result = {
            let mut io = shell_io!(self, textures);
            work(&mut self.shell, &mut io, now)
        };
        self.serve_requests(textures, now);
        result
    }

    /// Runs a shell request as if an applet had asked (snapshots, scripted
    /// runs and tests).
    pub fn request(
        &mut self,
        request: ShellRequest,
        textures: &mut dyn TextureUpload,
        now: Instant,
    ) {
        self.engine.requests.push(request);
        self.serve_requests(textures, now);
        self.next_tick = Some(self.next_tick.map_or(now, |due| due.min(now)));
    }
}

/// `true` for a `.sue` project (other formats are zip archives too).
fn has_project_extension(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("sue"))
}

/// The document a single file holds: a `.suepaint` as it is, anything else
/// through the format registry, sized to its first raster layer.
fn read_document(path: &Path, name: &str, bytes: &[u8]) -> Result<sue_core::Document, String> {
    let title = path
        .file_stem()
        .map_or_else(|| name.to_owned(), |stem| stem.to_string_lossy().into_owned());
    let suepaint = path.extension().is_some_and(|extension| {
        extension.eq_ignore_ascii_case(sue_paint::suepaint::EXTENSION)
    });
    let mut document = if suepaint {
        sue_paint::suepaint::read(bytes).map_err(|error| error.to_string())?
    } else {
        let bundle = sue_io::formats(sue_model::registry())
            .import(bytes, name, &sue_core::Properties::new())
            .map_err(|error| error.to_string())?;
        let mut document = sue_core::Document {
            layers: bundle.layers,
            ..sue_core::Document::default()
        };
        let size = document.layers.iter().find_map(|layer| match &layer.content {
            sue_core::LayerContent::Raster(tile) => Some((tile.width(), tile.height())),
            _ => None,
        });
        if let Some((width, height)) = size {
            document
                .properties
                .set(sue_model::picture::WIDTH, i64::from(width));
            document
                .properties
                .set(sue_model::picture::HEIGHT, i64::from(height));
        }
        document
    };
    if sue_model::picture::name(&document).is_none() {
        document
            .properties
            .set(sue_model::picture::NAME, title.as_str());
    }
    Ok(document)
}
