impl Runtime {
    /// Keeps the work if it changed and nobody saved it, for the Hub to
    /// offer under Unsaved Work, on a job from a snapshot of the arena
    /// (only what changed since the last keep is written); lets the kept
    /// copy go once the work is saved (or empty) again. While a save or a
    /// keep runs it waits for the next turn.
    fn autosave(&mut self) {
        if self.autosave_interval().is_none() || self.saving.is_some() || self.keeping.is_some() {
            return;
        }
        let revision = self.engine.world.arena.revision();
        if revision == self.autosave_seen {
            return;
        }
        self.autosave_seen = revision;
        if (self.engine.world.arena.is_empty() && self.project.is_none())
            || Some(revision) == self.saved_at
        {
            self.release_kept();
            return;
        }
        if Some(revision) == self.kept_at {
            return;
        }
        let Some(root) = self.focused_root() else {
            return;
        };
        if self.kept_root != Some(root) {
            // Another picture is worked on: its work is kept apart from
            // the last one's, which stays for the Hub to offer.
            self.kept = None;
            self.kept_at = None;
            self.work.start_over();
            self.kept_root = Some(root);
        }
        let keep = picture_closure(&self.engine.world.arena, root);
        let (name, page) = self.what_is_open();
        let Some(autosave) = self
            .work
            .next_keep(self.project.as_deref(), &name, page, unix_now())
        else {
            return;
        };
        // The first keep starts from the open project's file, so chunks
        // this build does not know are kept too. The job copies it, not
        // the interface thread.
        let kept = self.kept.take();
        let project_file = kept.is_none().then(|| Arc::clone(&self.project_file));
        let snapshot = self.engine.world.arena.clone();
        let target = autosave.clone();
        #[cfg(test)]
        let gate = self.keep_gate.take();
        let running = Running::spawn(
            &mut self.transfers,
            TransferKind::Export,
            &tr!("unsaved-work-transfer", title = autosave.title()),
            None,
            revision,
            move |job| {
                #[cfg(test)]
                if let Some(gate) = gate {
                    let _ = gate.recv();
                }
                let kept = kept.unwrap_or_else(|| {
                    Kept::starting_from(project_file.map(Arc::unwrap_or_clone).unwrap_or_default())
                });
                let mut next = kept.file.clone();
                next.set_arena_with(
                    &snapshot,
                    &|entity| keep.contains(&entity.id()),
                    &sue_core::pixels::PixelOptions::AUTOSAVE,
                );
                job.set_progress(0.5);
                let written = target
                    .write(Some(kept), next, || save::preview_of(&snapshot, root))
                    .map_err(|error| error.to_string());
                job.set_progress(1.0);
                let result = written.as_ref().map(|_| ()).map_err(Clone::clone);
                (written, result)
            },
        );
        self.keeping = Some((running, autosave));
        self.next_transfer_poll = Some(Instant::now());
    }

    /// Lets go of the work this run kept: it is saved, or there is none.
    fn release_kept(&mut self) {
        self.kept_at = None;
        self.kept = None;
        let _ = self.work.release();
    }

    /// Takes in the saves and keeps that finished. Returns `true` if one
    /// did.
    fn finish_jobs(&mut self) -> bool {
        let mut done = false;
        if let Some((running, path)) = &self.saving {
            if let Some((file, result)) = running.take() {
                let (revision, path) = (running.revision, path.clone());
                self.saving = None;
                self.project_file = Arc::new(file);
                self.saved(&path, revision, result);
                done = true;
            } else if running.lost(&self.transfers) {
                // The job crashed with the file. The project's file on
                // disk was not replaced, so it is read again for the
                // chunks this build does not know (Rule 3).
                let path = path.clone();
                self.saving = None;
                self.project_file = Arc::new(
                    self.project
                        .as_deref()
                        .and_then(|project| sue_platform::fs::read(project).ok())
                        .and_then(|bytes| SueFile::from_bytes(&bytes).ok())
                        .unwrap_or_default(),
                );
                self.shell.notify(
                    tr!(
                        "cannot-save",
                        value = file_name(&path),
                        error = tr!("the-save-stopped")
                    ),
                    true,
                );
                done = true;
            }
        }
        if let Some((running, autosave)) = &self.keeping {
            let finished = running.take();
            if finished.is_some() || running.lost(&self.transfers) {
                let (revision, autosave) = (running.revision, autosave.clone());
                self.keeping = None;
                match finished {
                    Some(Ok(kept)) => {
                        self.kept = Some(kept);
                        self.kept_at = Some(revision);
                        self.work.kept(autosave);
                        // A save that ended while this keep ran holds this
                        // work or newer: what was just kept goes.
                        if self.saved_at.is_some_and(|saved| saved >= revision) {
                            self.release_kept();
                        }
                    }
                    Some(Err(error)) => {
                        // Written whole next time.
                        self.kept = None;
                        self.shell
                            .notify(tr!("could-not-keep-unsaved-work", error = error), true);
                    }
                    None => self.kept = None,
                }
                done = true;
            }
        }
        if done
            && self.saving.is_none()
            && let Some(path) = self.save_next.take()
        {
            self.start_save(&path);
        }
        done
    }

    /// Waits for the running save and keep to finish, and takes them in
    /// (the self-check, which reads the file next).
    pub fn finish_jobs_now(&mut self) {
        self.wait_jobs();
    }

    /// Waits for the running save and keep to finish, and takes them in.
    fn wait_jobs(&mut self) {
        while self.saving.is_some() || self.keeping.is_some() || self.save_next.is_some() {
            self.transfers.poll();
            if !self.finish_jobs() {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }

    /// Keeps the work about to be replaced if nobody saved it, so the Hub
    /// offers it; what comes next is kept apart from it. Returns `true`
    /// when something was kept.
    fn set_aside(&mut self) -> bool {
        if self.autosave_interval().is_none() {
            self.wait_jobs();
            return false;
        }
        self.wait_jobs();
        // Look again, whether or not the timer came.
        self.autosave_seen = self.engine.world.arena.revision().wrapping_add(1);
        self.autosave();
        self.wait_jobs();
        let kept = self.kept_at.is_some();
        self.work.start_over();
        self.kept_at = None;
        self.kept = None;
        self.next_autosave = None;
        kept
    }

    /// What the page shows, by name, and the page: for the kept work's
    /// note.
    fn what_is_open(&self) -> (String, Option<AppletId>) {
        let page = self.shell.page().cloned();
        let focus = page
            .as_ref()
            .and_then(|id| self.applets.get(id))
            .and_then(|applet| applet.focus())
            .and_then(|id| self.engine.world.arena.get_by_id(id).ok())
            .map(|entity| entity.name().to_owned());
        match focus {
            Some(name) => (name, page),
            None => self.first_page(page.as_ref()).map_or_else(
                || (String::new(), page.clone()),
                |(entity, applet)| {
                    let name = self
                        .engine
                        .world
                        .arena
                        .get_by_id(entity)
                        .map(|entity| entity.name().to_owned())
                        .unwrap_or_default();
                    (name, Some(applet))
                },
            ),
        }
    }

    /// The first thing in the project a studio works on (or else a tool),
    /// and where: `prefer` first, when it takes something.
    fn first_page(&self, prefer: Option<&AppletId>) -> Option<(sue_core::EntityId, AppletId)> {
        let mut studio = None;
        let mut tool = None;
        for (_, entity) in self.engine.world.arena.iter() {
            if let Some(prefer) = prefer
                && self
                    .applets
                    .get(prefer)
                    .is_some_and(|applet| applet.accepts(entity))
            {
                return Some((entity.id(), prefer.clone()));
            }
            let Some(applet) = self.applets.page_for(entity) else {
                continue;
            };
            let role = self.applets.manifest(&applet).map(|manifest| manifest.role);
            if role == Some(AppletRole::Studio) {
                studio.get_or_insert((entity.id(), applet));
            } else {
                tool.get_or_insert((entity.id(), applet));
            }
        }
        studio.or(tool)
    }

    /// Opens what the project holds in its studio (`prefer` first). Returns
    /// the studio or tool, if anything opened.
    fn open_first_page(
        &mut self,
        prefer: Option<&AppletId>,
        textures: &mut dyn TextureUpload,
        now: Instant,
    ) -> Option<AppletId> {
        let (entity, applet) = self.first_page(prefer)?;
        self.request(
            ShellRequest::OpenIn {
                entity,
                applet: applet.clone(),
            },
            textures,
            now,
        );
        Some(applet)
    }

    /// Brings back the work kept as `id` and opens it in its studio. The
    /// work it replaces is kept first if nobody saved it.
    fn recover(&mut self, id: &str, textures: &mut dyn TextureUpload, now: Instant) {
        let Some(kept) = self.work.autosave(id).cloned() else {
            self.shell.notify(tr!("that-unsaved-work-is-gone"), true);
            return;
        };
        let file = match kept.load() {
            Ok(file) => file,
            Err(error) => {
                self.shell.notify(
                    tr!("cannot-recover", title = kept.title(), error = error),
                    true,
                );
                return;
            }
        };
        let replaced = self.set_aside();
        self.typing.flush(&mut self.engine.history);
        self.transport
            .set_playing(false, self.engine.audio.as_deref_mut());
        if let Err(error) = self
            .engine
            .world
            .load_file(&file, &sue_model::registry())
        {
            self.shell.notify(
                tr!("cannot-recover", title = kept.title(), error = error),
                true,
            );
            return;
        }
        self.engine.forget_histories();
        self.typing = Typing::default();
        self.project.clone_from(&kept.project);
        self.project_file = Arc::new(file);
        // This run keeps it from now on, until it is saved; its next keep
        // writes it whole.
        self.work.adopt(&kept.id);
        self.saved_at = None;
        self.kept_at = Some(self.engine.world.arena.revision());
        self.kept = None;
        self.autosave_seen = self.engine.world.arena.revision();
        self.shell.notify(
            tr!(
                "recovered-save-keep",
                title = kept.title(),
                value = if replaced { REPLACED } else { "" }
            ),
            false,
        );
        self.open_first_page(kept.page.as_ref(), textures, now);
    }

    /// Throws away the work kept as `id`.
    fn discard(&mut self, id: &str) {
        let title = self
            .work
            .autosave(id)
            .map_or_else(String::new, sue_wm::Autosave::title);
        match self.work.discard(id) {
            Ok(()) => self.shell.notify(tr!("discarded", title = title), false),
            Err(error) => self
                .shell
                .notify(tr!("cannot-discard", title = title, error = error), true),
        }
    }

    /// Puts `path` first in the files of late.
    fn remember(&mut self, path: &Path, saved: bool, page: Option<AppletId>) {
        if !saved {
            self.transfers.done(
                TransferKind::Import,
                &file_name(path),
                Some(path.to_path_buf()),
            );
        }
        if let Err(error) = self.work.remember(path, saved, page, unix_now()) {
            self.shell
                .notify(tr!("cannot-remember-the-recent-files", error = error), true);
        }
    }

    /// Writes the rice back to its file if it changed. Untouched lines are
    /// written byte for byte.
    pub fn persist(&mut self) -> Option<std::io::Result<PathBuf>> {
        let revision = self.engine.world.rice.revision();
        if revision == self.saved_revision {
            return None;
        }
        self.saved_revision = revision;
        let path = self.engine.rice_path();
        Some(write_atomic(&path, self.engine.world.rice.to_toml().as_bytes()).map(|()| path))
    }

    /// Carries out what applets and the shell asked the engine for.
    fn serve_requests(&mut self, textures: &mut dyn TextureUpload, now: Instant) {
        for _ in 0..8 {
            let requests = std::mem::take(&mut self.engine.requests);
            if requests.is_empty() {
                break;
            }
            for request in requests {
                let leftover = {
                    let mut io = shell_io!(self, textures);
                    self.shell.handle(request, &mut io, now)
                };
                match leftover {
                    Some(ShellRequest::Notify(text)) => self.shell.notify(text, false),
                    Some(ShellRequest::Fail(text)) => self.shell.notify(text, true),
                    Some(ShellRequest::OpenFile(path)) => self.open_path(&path, textures, now),
                    Some(ShellRequest::Command(command)) => self.run_command(&command),
                    Some(ShellRequest::Picked { pick, path }) => {
                        self.picked(&pick, &path, textures, now);
                    }
                    Some(ShellRequest::PickFile(pick)) => self.pick_with_system_dialog(pick),
                    Some(ShellRequest::Remember { path, saved }) => {
                        let page = self.shell.page().cloned();
                        self.remember(&path, saved, page);
                    }
                    Some(ShellRequest::Forget(path)) => {
                        let _ = self.work.forget(&path);
                    }
                    Some(ShellRequest::Recover(id)) => self.recover(&id, textures, now),
                    Some(ShellRequest::Discard(id)) => self.discard(&id),
                    Some(ShellRequest::Labels(edit)) => {
                        if let Err(error) = self.work.edit_labels(&edit) {
                            self.shell.notify(
                                tr!("cannot-remember-the-recent-files", error = error),
                                true,
                            );
                        }
                    }
                    Some(_) | None => {}
                }
            }
        }
        if self.transfers.running() > 0 {
            self.next_transfer_poll.get_or_insert(now + TRANSFER_POLL);
        }
        // Files just written to paths a dialog chose go on to the place
        // the person chose, where the system keeps it apart (phones and
        // tablets).
        sue_platform::deliver_picked_files();
        if sue_platform::picks_busy() {
            self.next_pick_poll.get_or_insert(now + PICK_POLL);
        } else {
            self.next_pick_poll = None;
        }
    }

    fn run_command(&mut self, command: &str) {
        match command {
            "file.open" => self.pick_and_open(),
            "file.save" => self.save_project(false),
            "file.save_as" => self.save_project(true),
            "app.quit" => {
                if self.close_requested() {
                    self.quit = true;
                }
            }
            "app.quit.checked" => {
                self.quit_checked();
            }
            "rice.reload" => self.reload_rice(),
            "app.check_updates" => {
                if self.interactive {
                    self.updater.check(false);
                    self.shell.touch();
                } else {
                    self.shell.notify(tr!("checking-for-updates"), false);
                }
            }
            "rice.export" => self.export_rice(),
            "rice.reveal" => {
                let dir = self.engine.paths.rice_dir();
                self.reveal(&dir);
            }
            "app.restart" => {
                self.shutdown();
                self.restart = true;
                self.quit = true;
            }
            "audio.start" => {
                if self.engine.audio.is_none() {
                    self.open_audio();
                }
            }
            other => {
                if let Some(path) = other.strip_prefix("reveal:") {
                    self.reveal(Path::new(path));
                } else if let Some(path) = other.strip_prefix("reveal-file:") {
                    self.reveal_file(Path::new(path));
                } else if let Some(link) = other.strip_prefix("open-url:") {
                    self.open_url(link);
                } else {
                    self.shell
                        .notify(tr!("unknown-command", other = other), true);
                }
            }
        }
    }

    /// Opens a web page in the system's browser.
    fn open_url(&mut self, link: &str) {
        if !self.interactive {
            self.shell.notify(tr!("link", link = link), false);
            return;
        }
        if let Err(error) = sue_platform::open_url(link) {
            self.shell
                .notify(tr!("cannot-open-the-link", error = error), true);
        }
    }

    fn reveal(&mut self, dir: &Path) {
        if !self.interactive {
            self.shell.notify(tr!("folder", dir = dir.display()), false);
            return;
        }
        if let Err(error) = sue_platform::reveal_folder(dir) {
            self.shell
                .notify(tr!("cannot-open-the-folder", error = error), true);
        }
    }

    /// Shows a file selected in the system file manager.
    fn reveal_file(&mut self, path: &Path) {
        if !self.interactive {
            self.shell.notify(tr!("file", path = path.display()), false);
            return;
        }
        if let Err(error) = sue_platform::reveal_file(path) {
            self.shell
                .notify(tr!("cannot-show-the-file", error = error), true);
        }
    }

    /// Asks the system's dialog for a file to open.
    fn pick_and_open(&mut self) {
        self.engine
            .requests
            .push(ShellRequest::PickFile(FilePick::open(
                None,
                "open",
                &tr!("open-file"),
            )));
    }

    /// Carries out a file the system's dialog picked for the shell or
    /// engine.
    fn picked(
        &mut self,
        pick: &FilePick,
        path: &Path,
        textures: &mut dyn TextureUpload,
        now: Instant,
    ) {
        match pick.purpose.as_str() {
            "open" => self.open_path(path, textures, now),
            "save-project" => self.save_to(path),
            "export-rice" => {
                let text = self.engine.world.rice.to_toml();
                match write_atomic(path, text.as_bytes()) {
                    Ok(()) => self.shell.notify_saved(path, "rice"),
                    Err(error) => self.shell.notify(tr!("export-failed", error = error), true),
                }
            }
            other => self
                .shell
                .notify(tr!("nothing-asked-file", other = other), true),
        }
    }

    /// Shows the system's open, save or folder dialog for `pick`; the
    /// chosen path comes back as [`ShellRequest::Picked`], at once on
    /// desktops and later on phones and tablets. A headless run keeps the
    /// pick for a script to answer.
    fn pick_with_system_dialog(&mut self, pick: FilePick) {
        if !self.interactive {
            self.shell
                .notify(tr!("choosing-files-needs-desktop-window"), false);
            self.pending_pick = Some(pick);
            return;
        }
        let filters = pick.filters();
        let start = pick
            .start
            .clone()
            .unwrap_or_else(|| self.engine.paths.home_dir.clone());
        let mut pick = pick;
        let answer = match &pick.save_as {
            Some(name) => sue_platform::pick_save_file(&pick.title, Some(&start), name, &filters),
            None if pick.folders => sue_platform::pick_folder(&pick.title, Some(&start)),
            // Several files: the first is the answer, the rest go with it.
            None if pick.many => {
                match sue_platform::pick_open_files(&pick.title, Some(&start), &filters) {
                    Ok(mut files) => {
                        let first = files.remove(0);
                        pick.also = files;
                        Picking::Chosen(first)
                    }
                    Err(answer) => answer,
                }
            }
            None => sue_platform::pick_open_file(&pick.title, Some(&start), &filters),
        };
        self.answered(pick, answer);
    }

    /// Carries out a system dialog's answer to `pick`.
    fn answered(&mut self, pick: FilePick, answer: Picking) {
        match answer {
            Picking::Chosen(path) => self
                .engine
                .requests
                .push(ShellRequest::Picked { pick, path }),
            Picking::Cancelled => {}
            Picking::Waiting => self.waiting_pick = Some(pick),
            Picking::Failed(why) => self
                .shell
                .notify(tr!("cannot-choose-a-file", why = why), true),
        }
    }

    /// Takes the answers of file dialogs open beside Sue (phones and
    /// tablets) and serves them. Returns `true` if any came.
    fn poll_system_dialogs(&mut self, textures: &mut dyn TextureUpload, now: Instant) -> bool {
        if self.next_pick_poll.is_none() {
            return false;
        }
        let news = sue_platform::poll_picks();
        self.next_pick_poll = sue_platform::picks_busy().then_some(now + PICK_POLL);
        if news.is_empty() {
            return false;
        }
        for news in news {
            match news {
                PickNews::Answered(answer) => {
                    if let Some(pick) = self.waiting_pick.take() {
                        self.answered(pick, answer);
                    }
                }
                PickNews::Failed(why) => self.shell.notify(why, true),
            }
        }
        self.serve_requests(textures, now);
        true
    }

    /// The file dialog a headless run could not show, if any (tests).
    #[cfg(test)]
    #[must_use]
    pub fn pending_pick(&self) -> Option<&FilePick> {
        self.pending_pick.as_ref()
    }

    /// Answers the pending file dialog with `path`, as if it had been
    /// chosen there (scripted runs, snapshots and tests). Returns `false`
    /// when no dialog was waiting.
    pub fn answer_pick(
        &mut self,
        path: &Path,
        textures: &mut dyn TextureUpload,
        now: Instant,
    ) -> bool {
        let Some(pick) = self.pending_pick.take() else {
            return false;
        };
        self.request(
            ShellRequest::Picked {
                pick,
                path: path.to_path_buf(),
            },
            textures,
            now,
        );
        true
    }

    /// The open project's path, if it has one.
    #[must_use]
    pub fn project(&self) -> Option<&Path> {
        self.project.as_deref()
    }

    /// Saves the project to its file, asking where first if it has none
    /// (or when `choose` is set).
    pub fn save_project(&mut self, choose: bool) {
        let path = match (&self.project, choose) {
            (Some(path), false) => path.clone(),
            _ => {
                // The system's dialog asks where; `picked` saves.
                let start = self
                    .project
                    .as_ref()
                    .and_then(|path| path.parent().map(Path::to_path_buf))
                    .unwrap_or_else(|| self.engine.paths.home_dir.clone());
                self.engine.requests.push(ShellRequest::PickFile(
                    FilePick::save(
                        None,
                        "save-project",
                        &tr!("save-project"),
                        &tr!("untitled-sue"),
                    )
                    .types(vec![sue_wm::FileType::new(&tr!("sue-project"), &["sue"])])
                    .starting_in(Some(start)),
                ));
                return;
            }
        };
        self.save_to(&path);
    }

    /// Saves the project to `path`: on a job when people work in Sue's
    /// window ([`Self::start_save`]), before it returns in a scripted run
    /// (tests, the self-check, snapshots), whose next step reads the file.
    fn save_to(&mut self, path: &Path) {
        if self.interactive {
            self.start_save(path);
        } else {
            // A failure is said by `saved`.
            let _ = self.save_project_to(path);
        }
    }

    /// Starts writing the project to `path` on a job, from a snapshot of
    /// the document; people go on working meanwhile, and the transfers
    /// list shows how far it got. A save asked for while one runs follows
    /// it.
    pub fn start_save(&mut self, path: &Path) {
        if self.saving.is_some() {
            self.save_next = Some(path.to_path_buf());
            return;
        }
        self.typing.flush(&mut self.engine.history);
        let input = self.save_input(path);
        #[cfg(test)]
        let gate = self.save_gate.take();
        let running = Running::spawn(
            &mut self.transfers,
            TransferKind::Export,
            &file_name(path),
            Some(path.to_path_buf()),
            self.engine.world.arena.revision(),
            move |job| {
                #[cfg(test)]
                if let Some(gate) = gate {
                    let _ = gate.recv();
                }
                let (file, result) = save::save(input, Some(job));
                ((file, result.clone()), result)
            },
        );
        self.saving = Some((running, path.to_path_buf()));
        self.next_transfer_poll = Some(Instant::now());
        self.shell.touch();
    }

    /// `true` while a project save runs (tests).
    #[cfg(test)]
    #[must_use]
    pub fn is_saving(&self) -> bool {
        self.saving.is_some() || self.save_next.is_some()
    }

    /// What a save of the document now to `path` takes to its job: the
    /// project's file (lent, it comes back) and a snapshot of the arena,
    /// which shares every raster's pixels.
    fn save_input(&mut self, path: &Path) -> SaveInput {
        SaveInput {
            file: std::mem::take(&mut self.project_file),
            arena: self.engine.world.arena.clone(),
            path: path.to_path_buf(),
            root: self.focused_root(),
            #[cfg(test)]
            fail_after: self.fail_save_after,
            #[cfg(not(test))]
            fail_after: None,
        }
    }

    /// Writes the project to `path` (atomically) and remembers the path,
    /// before it returns: the same work as [`Self::start_save`], here.
    ///
    /// # Errors
    /// The file system's message.
    pub fn save_project_to(&mut self, path: &Path) -> Result<(), String> {
        self.wait_jobs();
        self.typing.flush(&mut self.engine.history);
        let revision = self.engine.world.arena.revision();
        let (file, result) = save::save(self.save_input(path), None);
        self.project_file = Arc::new(file);
        match &result {
            Ok(()) => self.transfers.done(
                TransferKind::Export,
                &file_name(path),
                Some(path.to_path_buf()),
            ),
            Err(error) => self.transfers.failed(
                TransferKind::Export,
                &file_name(path),
                Some(path.to_path_buf()),
                error,
            ),
        };
        self.saved(path, revision, result.clone());
        result
    }

    /// A save of the arena at `revision` to `path` ended with `result`.
    fn saved(&mut self, path: &Path, revision: u64, result: Result<(), String>) {
        if let Err(error) = result {
            self.shell.notify(
                tr!("cannot-save", value = file_name(path), error = error),
                true,
            );
            return;
        }
        self.project = Some(path.to_path_buf());
        self.saved_at = Some(revision);
        // Saved: nothing is kept for it any more, unless it changed while
        // the save ran.
        if self.engine.world.arena.revision() == revision {
            self.release_kept();
            self.autosave_seen = revision;
            self.next_autosave = None;
        }
        let page = self.shell.page().cloned();
        self.remember(path, true, page);
        self.shell.notify_saved(path, "project");
    }

    /// Replaces the open document with the project in `bytes`.
    ///
    /// # Errors
    /// Why the project could not be read; nothing changes then.
    pub fn open_project(&mut self, path: &Path, bytes: &[u8]) -> Result<(), String> {
        let file = SueFile::from_bytes(bytes).map_err(|error| error.to_string())?;
        let replaced = self.set_aside();
        self.typing.flush(&mut self.engine.history);
        self.transport
            .set_playing(false, self.engine.audio.as_deref_mut());
        self.engine
            .world
            .load_file(&file, &sue_model::registry())
            .map_err(|error| error.to_string())?;
        // Old steps name entities that are gone.
        self.engine.forget_histories();
        self.typing = Typing::default();
        self.project = Some(path.to_path_buf());
        self.project_file = Arc::new(file);
        self.saved_at = Some(self.engine.world.arena.revision());
        self.kept_at = None;
        self.kept = None;
        self.autosave_seen = self.engine.world.arena.revision();
        // Opening shows the file itself; only what happened behind it
        // (the work before it was kept) is worth a notice.
        if replaced {
            self.shell.notify(
                tr!("opened-2", value = file_name(path), value2 = REPLACED),
                false,
            );
        }
        Ok(())
    }
}
