//! The runtime shared by the live window and offscreen snapshots: one egui
//! frame of the shell, timers, engine commands, the system's file dialogs,
//! and opening and saving files and projects.
//!
//! Pacing: frames keep coming while a spring moves (the shell asks
//! egui for them with `request_repaint`) and for a short riced grace period
//! after any change. Then the window sleeps at 0 FPS, waking only for timed
//! work: the audio queue while something plays, a status message to clear,
//! a typing burst to close into one undo step, unsaved work to keep.
//!
//! The work Sue remembers ([`WorkList`]): every file opened or saved goes
//! first in the recent list, and work nobody saved is kept by itself
//! (`general.autosave_seconds` after a change, and at quit) for the Hub to
//! recover or discard. Saving and keeping run on background jobs from a
//! snapshot of the arena, listed in the transfers ([`save`]); whether the
//! work changed is told by the arena's revision. Opening another project keeps the unsaved work it
//! replaces the same way.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use egui::{Align2, Id, Order, RichText, Sense};
use sue_core::SueFile;
use sue_io::{IngestOptions, NativeJxlPipeline, ingest_bytes, meta};
use sue_platform::time::Instant;
use sue_platform::{
    AudioConfig, AudioOutput, AudioSink, FramePacing, PickNews, Picking, TextureUpload,
    write_atomic,
};
use sue_rice::{RiceSchema, SetRiceValues};
use sue_wm::{
    AppletId, AppletRole, Applets, Autosave, FilePick, Kept, RiceEdit, Shell, ShellIo,
    ShellRequest, Theme, TransferKind, Transfers, Transport, Typing, WorkList, unix_now, widgets,
};

use crate::engine::Engine;
use crate::update::{self, Updater};
use save::{Running, SaveInput};

#[path = "save_the_project.rs"]
mod save;
use crate::util::{file_name, human_bytes};

/// How often the audio queue is topped up while something plays.
const FEED_INTERVAL: Duration = Duration::from_millis(40);
/// How often a file dialog open beside Sue (phones and tablets) is asked
/// for its answer.
const PICK_POLL: Duration = Duration::from_millis(200);
/// How often running transfers report their progress.
const TRANSFER_POLL: Duration = Duration::from_millis(100);

/// Frame-rate telemetry for the status bar.
#[derive(Debug, Default)]
pub struct Telemetry {
    frames: VecDeque<Instant>,
}

impl Telemetry {
    /// Records an animated frame.
    pub fn record(&mut self, now: Instant) {
        self.frames.push_back(now);
        while self.frames.len() > 2
            && self
                .frames
                .front()
                .is_some_and(|first| now.duration_since(*first) > Duration::from_secs(1))
        {
            self.frames.pop_front();
        }
    }

    /// Forgets the frame history (the scene went to sleep).
    pub fn reset(&mut self) {
        self.frames.clear();
    }

    /// Frames per second over the last second of animation.
    #[must_use]
    pub fn fps(&self) -> u32 {
        match (self.frames.front(), self.frames.back()) {
            (Some(first), Some(last)) if self.frames.len() > 1 => {
                let span = last.duration_since(*first).as_secs_f64().max(f64::EPSILON);
                ((self.frames.len() - 1) as f64 / span).round() as u32
            }
            _ => 0,
        }
    }
}

/// Values whose change means the Settings catalog must be rebuilt.
fn catalog_fingerprint(rice: &RiceSchema) -> String {
    [
        "packages.require_signatures",
        "display.gpu_preference",
        "profile.hardware",
        "display.frame_rate_cap",
        "typography.ui_font",
    ]
    .iter()
    .map(|path| {
        rice.get(path)
            .map_or_else(String::new, |value| value.to_string())
    })
    .chain([sue_lang::generation().to_string()])
    // The pages read in Sue's language and name each studio's own.
    .chain(
        rice.entries()
            .iter()
            .filter(|entry| entry.key() == "language")
            .map(|entry| entry.parameter().value().to_string()),
    )
    .chain(std::iter::once(sue_lang::generation().to_string()))
    .collect::<Vec<_>>()
    .join("\u{1F}")
}

/// Borrows everything a shell frame touches, field by field.
macro_rules! shell_io {
    ($runtime:expr, $textures:expr) => {
        ShellIo {
            world: &mut $runtime.engine.world,
            history: &mut $runtime.engine.history,
            sue_history: if $runtime.engine.history_key == crate::engine::HistoryKey::Sue {
                None
            } else {
                Some(
                    $runtime
                        .engine
                        .parked
                        .entry(crate::engine::HistoryKey::Sue)
                        .or_default(),
                )
            },
            typing: &mut $runtime.typing,
            applets: &mut $runtime.applets,
            catalog: &$runtime.engine.catalog,
            textures: &mut *$textures,
            audio: $runtime.engine.audio.as_deref_mut(),
            transport: &mut $runtime.transport,
            requests: &mut $runtime.engine.requests,
            work: &$runtime.work,
            transfers: &mut $runtime.transfers,
            fps: ($runtime.telemetry.fps() > 0).then(|| $runtime.telemetry.fps()),
        }
    };
}

/// The engine plus everything the shell needs between frames.
pub struct Runtime {
    /// Every subsystem.
    pub engine: Engine,
    /// The shell.
    pub shell: Shell,
    /// The live applets.
    pub applets: Applets,
    /// Typing waiting to become one undo step.
    pub typing: Typing,
    /// The audio transport.
    pub transport: Transport,
    telemetry: Telemetry,
    applied_revision: u64,
    saved_revision: u64,
    catalog_fingerprint: String,
    audio_config: Option<AudioConfig>,
    next_feed: Option<Instant>,
    next_tick: Option<Instant>,
    asked_for_audio: bool,
    confirm_quit: bool,
    quit: bool,
    restart: bool,
    interactive: bool,
    booted: bool,
    /// A file dialog a headless run could not show, kept for scripted runs
    /// to answer ([`Runtime::answer_pick`]).
    pending_pick: Option<FilePick>,
    /// A file dialog open beside Sue (phones and tablets), whose answer
    /// comes later ([`sue_platform::poll_picks`]).
    waiting_pick: Option<FilePick>,
    /// When to ask the system's file pickers for news again, while one is
    /// open or a picked file is being copied.
    next_pick_poll: Option<Instant>,
    /// Where the open project lives, once saved or opened.
    project: Option<PathBuf>,
    /// The open project file, so chunks this build does not know survive.
    /// Shared, so a keep's job can start from it without a copy on the
    /// interface thread.
    project_file: Arc<SueFile>,
    /// The files of late and the work Sue kept (the Hub's lists).
    work: WorkList,
    /// The files brought in, written out and copied in this run.
    pub(crate) transfers: Transfers,
    /// When to read running transfers' progress next.
    next_transfer_poll: Option<Instant>,
    /// The arena's revision when the work was last looked at for keeping.
    autosave_seen: u64,
    /// When to keep the work next, while a change waits for it.
    next_autosave: Option<Instant>,
    /// The arena's revision when the project was last saved or opened
    /// (`None`: unknown, as after a recovery), so unchanged work is not
    /// kept.
    saved_at: Option<u64>,
    /// The arena's revision the work kept by this run holds.
    kept_at: Option<u64>,
    /// The picture (or entity) whose work this run keeps; when another
    /// is worked on, the kept work starts over under its own id.
    kept_root: Option<sue_core::EntityId>,
    /// The kept work as its files hold it, so the next keep adds only
    /// what changed (`None`: the next keep writes it whole).
    kept: Option<Kept>,
    /// The project save running on a job: its result, where it goes.
    saving: Option<(Running<SavedFile>, PathBuf)>,
    /// Where to save once the running save is done, asked for meanwhile.
    save_next: Option<PathBuf>,
    /// The unsaved work being kept on a job, and where.
    keeping: Option<(Running<KeptWork>, Autosave)>,
    /// Holds a project save's job until it is let go (tests).
    #[cfg(test)]
    pub(crate) save_gate: Option<std::sync::mpsc::Receiver<()>>,
    /// Holds a keep's job until it is let go (tests).
    #[cfg(test)]
    pub(crate) keep_gate: Option<std::sync::mpsc::Receiver<()>>,
    /// Makes a project save fail after this many bytes (tests).
    #[cfg(test)]
    pub(crate) fail_save_after: Option<u64>,
    /// The Hub was open in the last frame; its lists are read again each
    /// time it opens.
    hub_was_open: bool,
    /// Sue's own updates.
    updater: Updater,
    /// When to read a running update check or download next.
    next_update_poll: Option<Instant>,
}

/// Said after opening something over unsaved work, which was kept.
const REPLACED: &str = "; the unsaved work before it is on the Hub, under Unsaved Work";

/// What a project save's job hands back: the project's file, for the
/// next save, and how the write went.
type SavedFile = (SueFile, Result<(), String>);
/// What a keep's job hands back: the kept work's new state.
type KeptWork = Result<Kept, String>;

impl Runtime {
    /// Wraps a booted engine.
    ///
    /// # Errors
    /// Never today; kept for start-up checks.
    pub fn new(engine: Engine) -> Result<Self, String> {
        let theme = Theme::from_rice(&engine.world.rice);
        let shell = Shell::new(
            engine.config.clone(),
            theme,
            engine.profile,
            engine.capabilities.display_refresh_hz,
            engine.form_factor,
        );
        let applets = engine.launchpad.instantiate();
        let revision = engine.world.rice.revision();
        let fingerprint = catalog_fingerprint(&engine.world.rice);
        let updater = Updater::new(&engine.paths);
        Ok(Self {
            engine,
            shell,
            applets,
            typing: Typing::default(),
            transport: Transport::default(),
            telemetry: Telemetry::default(),
            applied_revision: revision,
            saved_revision: revision,
            catalog_fingerprint: fingerprint,
            audio_config: None,
            next_feed: None,
            next_tick: None,
            asked_for_audio: false,
            confirm_quit: false,
            quit: false,
            restart: false,
            interactive: false,
            booted: false,
            pending_pick: None,
            waiting_pick: None,
            next_pick_poll: None,
            project: None,
            project_file: Arc::default(),
            work: WorkList::default(),
            transfers: Transfers::default(),
            next_transfer_poll: None,
            autosave_seen: 0,
            next_autosave: None,
            saved_at: None,
            kept_at: None,
            kept_root: None,
            kept: None,
            saving: None,
            save_next: None,
            keeping: None,
            #[cfg(test)]
            save_gate: None,
            #[cfg(test)]
            keep_gate: None,
            #[cfg(test)]
            fail_save_after: None,
            hub_was_open: false,
            updater,
            next_update_poll: None,
        })
    }

    /// Lets the runtime use the OS: native dialogs, the file manager, audio.
    #[must_use]
    pub fn interactive(mut self, interactive: bool) -> Self {
        self.interactive = interactive;
        self.shell.set_interactive(interactive);
        self.remembering(interactive)
    }

    /// Lets the runtime remember work in Sue's data folder: the files of
    /// late and the work it keeps. Off, nothing is written there (tests and
    /// the self-check run beside people's own lists).
    #[must_use]
    pub fn remembering(mut self, on: bool) -> Self {
        if !on {
            self.work = WorkList::default();
            return self;
        }
        let dir = self.engine.paths.data_dir.join("work");
        let first = !sue_platform::fs::exists(dir.join("recent.txt"));
        self.work = WorkList::open(dir);
        // Sue Paint kept its own recent files before Sue did.
        if first
            && let Ok(text) = sue_platform::fs::read_to_string(
                self.engine.paths.data_dir.join("paint").join("recent.txt"),
            )
        {
            let paint = AppletId::new(sue_paint::ID).ok();
            let now = unix_now();
            let paths: Vec<&str> = text
                .lines()
                .filter(|line| !line.trim().is_empty())
                .collect();
            for (age, path) in paths.iter().enumerate().rev() {
                let when = now.saturating_sub(age as u64);
                let _ = self
                    .work
                    .remember(Path::new(path), false, paint.clone(), when);
            }
        }
        self.work.refresh();
        self.autosave_seen = self.engine.world.arena.revision();
        self
    }

    /// The files of late and the work Sue kept (tests).
    #[cfg(test)]
    #[must_use]
    pub fn work(&self) -> &WorkList {
        &self.work
    }

    /// Sue's updates, for the snapshot tour to show a release without
    /// the network.
    pub(crate) fn updater_mut(&mut self) -> &mut Updater {
        &mut self.updater
    }

    /// The current theme.
    pub fn theme(&self) -> &Theme {
        self.shell.theme()
    }

    /// `true` once the user confirmed quitting.
    #[must_use]
    pub fn wants_exit(&self) -> bool {
        self.quit
    }

    /// `true` when Sue should start again after closing (Restart Sue).
    #[must_use]
    pub fn wants_restart(&self) -> bool {
        self.restart
    }

    /// The applets' views that want windows of their own, for the host
    /// to open (none where the system gives Sue one window).
    #[must_use]
    pub fn windows(&self) -> Vec<sue_platform::WindowSpec> {
        self.shell.os_windows()
    }

    /// Builds one frame of the window of the view named `key` into `ui`,
    /// which covers that window, then serves what it asked for.
    pub fn window_ui(
        &mut self,
        key: &str,
        ui: &mut egui::Ui,
        textures: &mut dyn TextureUpload,
        now: Instant,
    ) {
        let _language = sue_lang::scope(&sue_wm::sue_language(&self.engine.world.rice));
        {
            let mut io = shell_io!(self, textures);
            self.shell.view_window_ui(key, ui, &mut io, now);
        }
        self.serve_requests(textures, now);
        self.refresh_rice();
    }

    /// The window of the view named `key` was closed (its close button,
    /// or the system's).
    pub fn window_closed(&mut self, key: &str, textures: &mut dyn TextureUpload, now: Instant) {
        let mut io = shell_io!(self, textures);
        self.shell.close_view(key, &mut io, now);
    }

    /// Changes whenever what a window shows may have changed: a document
    /// or a setting.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.engine
            .world
            .arena
            .revision()
            .wrapping_add(self.engine.world.rice.revision())
    }

    /// Builds one frame of the whole window into the root `ui`.
    /// Puts in use the history of the studio or tool on the page and its
    /// document, or Sue's own on the Hub; typing still open goes to the
    /// history it was typed in first.
    pub fn follow_history(&mut self) {
        let key = match self.shell.page() {
            Some(page) => crate::engine::HistoryKey::Applet(
                page.clone(),
                self.applets
                    .get(page)
                    .and_then(|applet| applet.history_scope(&self.engine.world.arena)),
            ),
            None => crate::engine::HistoryKey::Sue,
        };
        if key != self.engine.history_key {
            self.typing.flush(&mut self.engine.history);
        }
        self.engine.use_history(key);
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, textures: &mut dyn TextureUpload, now: Instant) {
        let _language = sue_lang::scope(&sue_wm::sue_language(&self.engine.world.rice));
        if !self.booted {
            self.booted = true;
            // The icon pack chosen in Settings, and icons replaced one by
            // one, from the first frame on.
            let icons = sue_wm::icons::pack::IconHome::of(&self.engine.paths);
            if icons.chosen().is_some() || !icons.overrides().is_empty() {
                let _ = sue_wm::icons::pack::refresh(ui.ctx(), &icons);
            }
            let mut io = shell_io!(self, textures);
            self.shell.boot(&mut io);
            if self.interactive
                && self
                    .engine
                    .world
                    .rice
                    .get_bool("updates.check_automatically")
                    .unwrap_or(true)
            {
                self.updater.check_at_start();
            }
        }
        self.poll_system_dialogs(textures, now);
        self.follow_history();
        {
            let mut io = shell_io!(self, textures);
            self.shell.ui(ui, &mut io, now);
        }
        if self.confirm_quit {
            self.quit_dialog(ui.ctx());
        }
        self.updates(ui.ctx(), now);
        // Input or a request may have changed what an applet's tick
        // looks after (Space starts a clock, a click asks a monitor for
        // a frame): the ticks run right after this frame, not only when
        // something else wakes the loop.
        let asked =
            !self.engine.requests.is_empty() || ui.ctx().input(|input| !input.events.is_empty());
        self.serve_requests(textures, now);
        if asked {
            self.next_tick = Some(self.next_tick.map_or(now, |due| due.min(now)));
        }
        self.refresh_rice();
        // The Hub's lists are read again each time it opens.
        let hub = self.shell.hub_open();
        if hub && !self.hub_was_open {
            self.work.refresh();
        }
        self.hub_was_open = hub;
        self.schedule_autosave(now);
        if self.shell.is_animating() {
            self.telemetry.record(now);
        } else {
            self.telemetry.reset();
        }
        if !ui.ctx().input(|input| input.pointer.any_down())
            && let Some(Err(error)) = self.persist()
        {
            self.shell
                .notify(tr!("could-not-save-the-rice", error = error), true);
        }
    }

    /// Reads a running update check or download and draws the update
    /// window when it shows.
    fn updates(&mut self, ctx: &egui::Context, now: Instant) {
        let polled = self.updater.poll();
        let theme = self.shell.theme().clone();
        let clicked = self.updater.ui(ctx, &theme);
        for action in [polled, clicked].into_iter().flatten() {
            match action {
                update::Action::OpenUrl(link) => self.open_url(&link),
                update::Action::Copy(text) => match sue_platform::copy_text(&text) {
                    Ok(()) => self.shell.notify(tr!("update-command-copied"), false),
                    Err(error) => self.shell.notify(error, true),
                },
                update::Action::Quit => {
                    self.shutdown();
                    self.quit = true;
                }
                update::Action::CheckAgain => self.updater.check(false),
            }
        }
        self.next_update_poll = self.updater.busy().then(|| now + update::POLL);
    }

    fn quit_dialog(&mut self, ctx: &egui::Context) {
        let theme = self.shell.theme().clone();
        let screen = ctx.content_rect();
        egui::Area::new(Id::unique("sue-quit-scrim"))
            .order(Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.allocate_rect(screen, Sense::click());
                ui.painter()
                    .rect_filled(screen, 0.0, theme.shadow.gamma_multiply(0.5));
            });
        let mut answer = None;
        egui::Area::new(Id::unique("sue-quit"))
            .order(Order::Foreground)
            .pivot(Align2::CENTER_CENTER)
            .fixed_pos(screen.center())
            .show(ctx, |ui| {
                widgets::window_frame(&theme).show(ui, |ui| {
                    egui::Frame::new()
                        .inner_margin(egui::Margin::same(16))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(tr!("quit-sue"))
                                    .size(theme.heading_size)
                                    .color(theme.text),
                            );
                            ui.label(
                                RichText::new(tr!("your-settings-are-saved-first"))
                                    .color(theme.muted),
                            );
                            ui.add_space(theme.padding);
                            ui.horizontal(|ui| {
                                if widgets::pill_button(ui, &tr!("quit"), true, &theme).clicked() {
                                    answer = Some(true);
                                }
                                if widgets::pill_button(ui, &tr!("cancel"), false, &theme).clicked()
                                {
                                    answer = Some(false);
                                }
                            });
                        });
                });
            });
        let (enter, escape) = ctx.input(|input| {
            (
                input.key_pressed(egui::Key::Enter),
                input.key_pressed(egui::Key::Escape),
            )
        });
        if enter {
            answer = Some(true);
        }
        if escape {
            answer = Some(false);
        }
        if let Some(yes) = answer {
            self.confirm_quit = false;
            if yes {
                self.shutdown();
                self.quit = true;
            }
            self.shell.touch();
        }
    }

    /// Re-applies config, profile and theme after any rice change (an edit,
    /// a live slider preview, an undo or a redo).
    fn refresh_rice(&mut self) {
        let revision = self.engine.world.rice.revision();
        if revision == self.applied_revision {
            return;
        }
        self.applied_revision = revision;
        if let Err(error) = self.engine.refresh_config() {
            self.shell
                .notify(tr!("settings-error", error = error), true);
            return;
        }
        if self.interactive {
            // Threads outside the frame (background jobs) read the global
            // language; frames open a scope of their own.
            sue_lang::set_language(&self.engine.config.language);
        }
        let theme = Theme::from_rice(&self.engine.world.rice);
        self.shell
            .apply_config(self.engine.config.clone(), theme, self.engine.profile);
        let fingerprint = catalog_fingerprint(&self.engine.world.rice);
        if fingerprint != self.catalog_fingerprint {
            self.catalog_fingerprint = fingerprint;
            self.engine.rebuild_catalog();
        }
        // An open audio stream follows its settings.
        if self.engine.audio.is_some()
            && self.audio_config.as_ref() != Some(&self.engine.audio_config())
        {
            self.open_audio();
        }
    }

    /// What the loop should do next.
    pub fn pacing(&self, now: Instant) -> FramePacing {
        if self.quit {
            return FramePacing::Sleep;
        }
        let shell = self.shell.pacing(now);
        let shell_wake = match shell {
            FramePacing::WakeAt(at) => Some(at),
            _ => None,
        };
        let wake = [
            shell_wake,
            self.transport
                .is_playing()
                .then_some(self.next_feed.unwrap_or(now)),
            self.typing.deadline(),
            self.next_tick,
            self.next_pick_poll,
            self.next_autosave,
            self.next_transfer_poll,
            self.next_update_poll,
        ]
        .into_iter()
        .flatten()
        .min();
        if matches!(shell, FramePacing::Animate { .. }) {
            // The loop runs the timer only for a wake that is due: one
            // that is due goes first, so the applets' ticks (a playing
            // clock) never starve while the shell animates.
            return match wake {
                Some(at) if at <= now => FramePacing::WakeAt(at),
                _ => shell,
            };
        }
        wake.map_or(FramePacing::Sleep, FramePacing::WakeAt)
    }

    /// Runs timed work that is due. Returns `true` if the window must be
    /// redrawn.
    pub fn timer(&mut self, textures: &mut dyn TextureUpload, now: Instant) -> bool {
        let _language = sue_lang::scope(&sue_wm::sue_language(&self.engine.world.rice));
        let mut redraw = self.shell.expire(now);
        redraw |= self.poll_system_dialogs(textures, now);
        if self.typing.flush_if_paused(&mut self.engine.history, now) {
            redraw = true;
        }
        if self.transport.is_playing() && self.next_feed.is_none_or(|due| due <= now) {
            let volume = self
                .engine
                .world
                .rice
                .get_f64("audio.volume")
                .unwrap_or(0.8) as f32;
            match self.engine.audio.as_deref_mut() {
                Some(sink) => {
                    self.asked_for_audio = false;
                    self.transport.pump(&self.engine.world, sink, volume);
                }
                None if !self.asked_for_audio => {
                    self.asked_for_audio = true;
                    self.open_audio();
                }
                None => {}
            }
            self.next_feed = Some(now + FEED_INTERVAL);
            redraw = true;
        }
        if !self.transport.is_playing() {
            self.next_feed = None;
        }
        if self.next_tick.is_none_or(|due| due <= now) {
            let tick = {
                let mut io = shell_io!(self, textures);
                self.shell.tick(&mut io, now)
            };
            self.next_tick = tick.wake;
            redraw |= tick.repaint || tick.animating;
            self.serve_requests(textures, now);
        }
        if self.next_autosave.is_some_and(|due| due <= now) {
            self.next_autosave = None;
            self.autosave();
            redraw = true;
        }
        if self.next_transfer_poll.is_none_or(|due| due <= now) {
            let seen = self.transfers.revision();
            self.next_transfer_poll = self.transfers.poll().then_some(now + TRANSFER_POLL);
            redraw |= self.finish_jobs();
            if self.transfers.revision() != seen {
                // The start pages show the progress.
                self.shell.touch();
                redraw = true;
            }
        }
        // A running update check or download is read, and its window
        // drawn, in the frame.
        if self.next_update_poll.is_some_and(|due| due <= now) {
            self.next_update_poll = None;
            redraw = true;
        }
        self.schedule_autosave(now);
        redraw
    }

    /// Closing: each piece of work not saved is asked about first (the
    /// shell's Save, Do Not Save, Cancel), then "Quit Sue?" when the rice
    /// asks for it. Returns `true` to close now.
    pub fn close_requested(&mut self) -> bool {
        if self.quit {
            return true;
        }
        if !self.interactive {
            return self.quit_checked();
        }
        self.shell.begin_quit();
        false
    }

    /// Every piece of work not saved has been asked about: "Quit Sue?"
    /// when the rice asks for it, else quit. Returns `true` when closing.
    fn quit_checked(&mut self) -> bool {
        if self
            .engine
            .world
            .rice
            .get_bool("general.confirm_on_exit")
            .unwrap_or(false)
        {
            self.confirm_quit = true;
            self.shell.touch();
            return false;
        }
        self.shutdown();
        self.quit = true;
        true
    }

    /// Saves what must survive: the open typing group, the rice, and the
    /// work nobody saved (kept for the Hub to offer next time).
    pub fn shutdown(&mut self) {
        self.typing.flush(&mut self.engine.history);
        if let Some(Err(error)) = self.persist() {
            eprintln!("sue: could not save the rice: {error}");
        }
        // A save that runs is let finish, then the work is kept.
        self.wait_jobs();
        self.autosave();
        self.wait_jobs();
    }

    /// How often unsaved work is kept, or `None` when it is not (no folder
    /// to keep it in, or `general.autosave_seconds` is 0).
    fn autosave_interval(&self) -> Option<Duration> {
        self.work.dir()?;
        let seconds = self
            .engine
            .world
            .rice
            .get_i64("general.autosave_seconds")
            .unwrap_or(60);
        u64::try_from(seconds)
            .ok()
            .filter(|seconds| *seconds > 0)
            .map(Duration::from_secs)
    }

    /// After a change, keeps the work once the riced interval has passed.
    fn schedule_autosave(&mut self, now: Instant) {
        if self.next_autosave.is_none()
            && self.engine.world.arena.revision() != self.autosave_seen
            && let Some(interval) = self.autosave_interval()
        {
            self.next_autosave = Some(now + interval);
        }
    }

    /// The picture the user works on (or, when the page shows something
    /// that is not a picture, the entity it works on). Only its work is
    /// kept: other pictures open in the same arena are not.
    fn focused_root(&self) -> Option<sue_core::EntityId> {
        let arena = &self.engine.world.arena;
        let page = self.shell.page().cloned();
        let focus = page
            .as_ref()
            .and_then(|id| self.applets.get(id))
            .and_then(|applet| applet.focus())
            .or_else(|| self.first_page(page.as_ref()).map(|(entity, _)| entity))?;
        let entity = arena.get_by_id(focus).ok()?;
        if sue_model::picture::is_picture(entity) {
            return Some(focus);
        }
        sue_model::picture::picture_of(arena, focus).or(Some(focus))
    }
}

include!("save_and_open.rs");
include!("open_files.rs");

#[cfg(test)]
#[path = "tests/mod.rs"]
pub(crate) mod tests;
