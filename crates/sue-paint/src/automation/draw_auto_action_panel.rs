//! The Auto Action palette: commands recorded into named actions and
//! played back, in sets that can be shared as files.
//!
//! The palette (gaps CTV-3, FGV-16, A25V-26 of the 0.0.8 plan) has a set
//! picker at the top, a row per action with a check box (an action that
//! is off cannot be played) and an arrow that unfolds its steps, each step
//! with a check box of its own (a step that is off is skipped), and four
//! buttons at the bottom: Record (which turns into Stop while recording),
//! Play, New and Delete. Its palette menu makes, deletes, imports and
//! exports sets. Every action can be given a key (Settings, Keyboard
//! Shortcuts, Auto Action): the key runs `auto.run.<id>`.
//!
//! Recording keeps every command flagged `RECORDABLE` that runs while it
//! lasts, wherever it was run from: the menus, a key, the command bar,
//! Quick Access or a palette's button (gap CT-33), and the strokes drawn
//! on the canvas and the layers dragged in the Layer palette (FGV-16).
//!
//! Each step has a second box: whether the step's dialog shows while the
//! action plays. With it ticked the action waits for the dialog, and
//! Cancel there stops the rest of the action; without it the dialog's
//! settings are taken as they come, as OK would.
//!
//! The sets live in `auto_actions.txt` in Sue Paint's data folder, in the
//! format `docs/paint-auto-action-files.md` describes; an exported set is
//! the same format in a `.sueactions` file. A file of Sue Paint 0.0.75
//! (sections of command names) still reads, as one set.

use egui::{Rect, Ui, pos2, vec2};
use sue_wm::icons::Icon;
use sue_wm::ui::{Density, Space, Tip, TreeRow};
use sue_wm::{AppletContext, AppletId, FilePick, ShellRequest, Theme};

use crate::studio::SuePaint;

#[path = "pick_auto_actions.rs"]
mod pick_auto_actions;

/// The first line of an Auto Action file.
pub(crate) const HEADER: &str = "sue-auto-actions 1";

/// The extension of an exported set.
pub(crate) const EXTENSION: &str = "sueactions";

/// The family that plays an action by its id: `auto.run.<id>`.
pub(crate) const RUN_PREFIX: &str = "auto.run.";

/// A named list of commands.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct AutoAction {
    pub name: String,
    pub steps: Vec<String>,
    /// What its key is kept under (`auto.run.<id>`): made from its name
    /// once and kept when it is renamed.
    pub id: String,
    /// It is turned off: it cannot be played.
    pub off: bool,
    /// Its steps that are turned off (skipped when played), by place;
    /// shorter than `steps` when the last ones are on.
    pub steps_off: Vec<bool>,
    /// Its steps whose dialog shows while it plays, by place; shorter
    /// than `steps` when the last ones show none.
    pub steps_dialog: Vec<bool>,
    /// The settings each step's dialog had when it was recorded, by
    /// place (empty: none kept); shorter than `steps` when the last ones
    /// keep none. Played, the step's dialog takes them.
    pub steps_settings: Vec<String>,
}

/// One step of an action as it plays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Step {
    /// The command it runs.
    pub command: String,
    /// Whether its dialog shows (the action waits for it).
    pub dialog: bool,
    /// The settings its dialog takes (see `auto_settings`).
    pub settings: Option<String>,
}

impl AutoAction {
    /// An action named `name` with `steps`, all on.
    pub(crate) fn new(name: &str, steps: &[&str]) -> Self {
        Self {
            name: name.to_owned(),
            steps: steps.iter().map(|step| (*step).to_owned()).collect(),
            id: slug(name),
            ..Self::default()
        }
    }

    /// Whether step `index` is on.
    pub(crate) fn step_on(&self, index: usize) -> bool {
        !self.steps_off.get(index).copied().unwrap_or(false)
    }

    /// Turns step `index` on or off.
    pub(crate) fn set_step(&mut self, index: usize, on: bool) {
        if index >= self.steps.len() {
            return;
        }
        if self.steps_off.len() <= index {
            self.steps_off.resize(index + 1, false);
        }
        self.steps_off[index] = !on;
        self.tidy();
    }

    /// Whether step `index` shows its dialog while the action plays.
    pub(crate) fn shows_dialog(&self, index: usize) -> bool {
        self.steps_dialog.get(index).copied().unwrap_or(false)
    }

    /// Has step `index` show its dialog while the action plays, or not.
    pub(crate) fn set_dialog(&mut self, index: usize, on: bool) {
        if index >= self.steps.len() {
            return;
        }
        if self.steps_dialog.len() <= index {
            self.steps_dialog.resize(index + 1, false);
        }
        self.steps_dialog[index] = on;
        self.tidy();
    }

    /// Takes step `index` out.
    pub(crate) fn remove_step(&mut self, index: usize) {
        if index < self.steps.len() {
            self.steps.remove(index);
            if index < self.steps_off.len() {
                self.steps_off.remove(index);
            }
            if index < self.steps_dialog.len() {
                self.steps_dialog.remove(index);
            }
            if index < self.steps_settings.len() {
                self.steps_settings.remove(index);
            }
            self.tidy();
        }
    }

    /// The steps that play, in order.
    #[cfg(test)]
    pub(crate) fn playing(&self) -> Vec<String> {
        self.playing_steps()
            .into_iter()
            .map(|step| step.command)
            .collect()
    }

    /// The steps that play, in order, each with whether its dialog shows
    /// and the settings it keeps for it.
    pub(crate) fn playing_steps(&self) -> Vec<Step> {
        self.steps
            .iter()
            .enumerate()
            .filter(|(index, _)| self.step_on(*index))
            .map(|(index, step)| Step {
                command: step.clone(),
                dialog: self.shows_dialog(index),
                settings: self.settings(index).map(str::to_owned),
            })
            .collect()
    }

    /// The settings step `index` keeps for its dialog, if any.
    pub(crate) fn settings(&self, index: usize) -> Option<&str> {
        self.steps_settings
            .get(index)
            .map(String::as_str)
            .filter(|settings| !settings.is_empty())
    }

    /// Has step `index` keep `settings` for its dialog (empty: none).
    pub(crate) fn set_settings(&mut self, index: usize, settings: &str) {
        if index >= self.steps.len() {
            return;
        }
        if self.steps_settings.len() <= index {
            self.steps_settings.resize(index + 1, String::new());
        }
        settings.clone_into(&mut self.steps_settings[index]);
        self.tidy();
    }

    /// Drops the marks past the last one that is set, so two actions
    /// that play alike compare alike.
    fn tidy(&mut self) {
        for marks in [&mut self.steps_off, &mut self.steps_dialog] {
            marks.truncate(self.steps.len());
            while marks.last() == Some(&false) {
                marks.pop();
            }
        }
        self.steps_settings.truncate(self.steps.len());
        while self.steps_settings.last().is_some_and(String::is_empty) {
            self.steps_settings.pop();
        }
    }
}

/// A named set of actions.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ActionSet {
    pub name: String,
    pub actions: Vec<AutoAction>,
}

/// The auto actions and what is being recorded.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct AutoActions {
    /// The actions of the set in use.
    pub sets: Vec<AutoAction>,
    /// The action chosen in the palette.
    pub selected: usize,
    /// The action commands are being recorded into.
    pub recording: Option<usize>,
    pub loaded: bool,
    /// The name of the set in use.
    pub set_name: String,
    /// Every other set; the set in use stands at `in_use` among them.
    pub others: Vec<ActionSet>,
    /// The place of the set in use among every set.
    pub in_use: usize,
    /// The step chosen in the chosen action, if a step is.
    pub step: Option<usize>,
    /// The actions whose steps show, by id.
    pub open: Vec<String>,
    /// The action being renamed, and its name as typed.
    pub renaming: Option<(usize, String)>,
    /// The set being renamed, as typed.
    pub renaming_set: Option<String>,
    /// The steps of the action playing that are still to run, each with
    /// whether its dialog shows: the action waits here while one does.
    pub queue: std::collections::VecDeque<Step>,
    /// While recording, the step whose command opened the dialog now
    /// open: OK keeps the dialog's settings with it, Cancel takes the
    /// step out again (it did nothing).
    pub dialog_step: Option<usize>,
}

/// An id made of `name`: lower case letters and digits, dashes between
/// words (`Flip Canvas and Fit` is `flip-canvas-and-fit`); `action` when
/// nothing of the name is left.
pub(crate) fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "action".to_owned()
    } else {
        out
    }
}

/// Reads the lines of one action (`id`, `off`, `step`, `dialog`,
/// `settings`) into `action`. A file of a Sue that knew no `dialog` or
/// `settings` line still reads; one such Sue reads a newer file and skips
/// the lines it does not know.
fn read_line(action: &mut AutoAction, line: &str) {
    if let Some(id) = line.strip_prefix("id ") {
        let id = id.trim();
        if sue_wm::shortcuts::SparseKeys::holds(&format!("{RUN_PREFIX}{id}")) {
            id.clone_into(&mut action.id);
        }
    } else if line == "off" {
        action.off = true;
    } else if let Some(step) = line.strip_prefix("step ") {
        let (on, command) = match step.strip_prefix("off ") {
            Some(command) => (false, command),
            None => (true, step),
        };
        action.steps.push(command.trim().to_owned());
        let index = action.steps.len() - 1;
        action.set_step(index, on);
    } else if line == "dialog"
        && let Some(index) = action.steps.len().checked_sub(1)
    {
        action.set_dialog(index, true);
    } else if let Some(settings) = line.strip_prefix("settings ")
        && let Some(index) = action.steps.len().checked_sub(1)
    {
        action.set_settings(index, settings.trim());
    }
}

impl AutoActions {
    /// The actions of an Auto Action file's first set, or of a file of
    /// Sue Paint 0.0.75 (sections of command names).
    #[cfg(test)]
    #[must_use]
    pub fn parse(text: &str) -> Vec<AutoAction> {
        Self::read_sets(text)
            .0
            .into_iter()
            .next()
            .map(|set| set.actions)
            .unwrap_or_default()
    }

    /// Every set of an Auto Action file, and which one was in use; a file
    /// of 0.0.75 is one set of Sue Paint's name.
    #[must_use]
    pub fn read_sets(text: &str) -> (Vec<ActionSet>, usize) {
        let mut sets: Vec<ActionSet> = Vec::new();
        let mut in_use = 0;
        let new = text.lines().next().map(str::trim) == Some(HEADER);
        if !new {
            let actions = crate::extras::sections(text)
                .into_iter()
                .map(|(name, steps)| AutoAction {
                    id: slug(&name),
                    name,
                    steps,
                    ..AutoAction::default()
                })
                .collect();
            sets.push(ActionSet {
                name: tr!("auto-set-sue-paint"),
                actions,
            });
            return (Self::unique(sets), 0);
        }
        for line in text.lines().skip(1) {
            let line = line.trim_end();
            if let Some(name) = line.strip_prefix("set ") {
                sets.push(ActionSet {
                    name: name.to_owned(),
                    actions: Vec::new(),
                });
            } else if line == "in-use" {
                in_use = sets.len().saturating_sub(1);
            } else if let Some(name) = line
                .strip_prefix('[')
                .and_then(|rest| rest.strip_suffix(']'))
            {
                if sets.is_empty() {
                    sets.push(ActionSet {
                        name: tr!("auto-set-sue-paint"),
                        actions: Vec::new(),
                    });
                }
                if let Some(set) = sets.last_mut() {
                    set.actions.push(AutoAction {
                        id: slug(name),
                        name: name.to_owned(),
                        ..AutoAction::default()
                    });
                }
            } else if let Some(action) = sets.last_mut().and_then(|set| set.actions.last_mut()) {
                read_line(action, line.trim_start());
            }
        }
        let in_use = in_use.min(sets.len().saturating_sub(1));
        (Self::unique(sets), in_use)
    }

    /// `sets` with every action's id told apart from the others' (a
    /// second `fit` becomes `fit-2`).
    fn unique(mut sets: Vec<ActionSet>) -> Vec<ActionSet> {
        let mut seen: Vec<String> = Vec::new();
        for action in sets.iter_mut().flat_map(|set| set.actions.iter_mut()) {
            let base = action.id.clone();
            let mut n = 2;
            while seen.contains(&action.id) {
                action.id = format!("{base}-{n}");
                n += 1;
            }
            seen.push(action.id.clone());
        }
        sets
    }

    /// One set as an Auto Action file.
    #[cfg(test)]
    #[must_use]
    pub fn write(actions: &[AutoAction]) -> String {
        Self::write_sets(
            &[ActionSet {
                name: tr!("auto-set-sue-paint"),
                actions: actions.to_vec(),
            }],
            0,
        )
    }

    /// `sets` as an Auto Action file, with the one at `in_use` marked.
    #[must_use]
    pub fn write_sets(sets: &[ActionSet], in_use: usize) -> String {
        let mut out = format!("{HEADER}\n");
        for (index, set) in sets.iter().enumerate() {
            out.push_str(&format!("set {}\n", one_line(&set.name)));
            if index == in_use && sets.len() > 1 {
                out.push_str("in-use\n");
            }
            for action in &set.actions {
                out.push_str(&format!("[{}]\n", one_line(&action.name)));
                out.push_str(&format!("id {}\n", action.id));
                if action.off {
                    out.push_str("off\n");
                }
                for (step, command) in action.steps.iter().enumerate() {
                    let off = if action.step_on(step) { "" } else { "off " };
                    out.push_str(&format!("step {off}{command}\n"));
                    if action.shows_dialog(step) {
                        out.push_str("dialog\n");
                    }
                    if let Some(settings) = action.settings(step) {
                        out.push_str(&format!("settings {settings}\n"));
                    }
                }
            }
        }
        out
    }

    /// The actions a new install starts with: nine of Sue Paint's own,
    /// each a short run of commands people repeat.
    #[must_use]
    pub fn builtin() -> Vec<AutoAction> {
        [
            (
                tr!("flip-canvas-and-fit"),
                &["canvas.flip_h", "view.fit"][..],
            ),
            (
                tr!("rotate-canvas-right"),
                &["canvas.rotate_right", "view.fit"][..],
            ),
            (
                tr!("auto-reset-the-view"),
                &["view.reset_turn", "view.fit"][..],
            ),
            (
                tr!("auto-new-clipped-layer"),
                &["layer.new", "layer.toggle.clip"][..],
            ),
            (
                tr!("auto-new-draft-layer"),
                &["layer.new", "layer.toggle.draft"][..],
            ),
            (
                tr!("auto-gray-copy"),
                &["layer.duplicate", "filter.grayscale"][..],
            ),
            (
                tr!("auto-fill-and-deselect"),
                &["edit.fill", "select.none"][..],
            ),
            (
                tr!("auto-clear-outside-and-deselect"),
                &["edit.clear_outside", "select.none"][..],
            ),
            (
                tr!("auto-merge-visible-to-new-layer"),
                &["layer.merge_visible"][..],
            ),
        ]
        .iter()
        .map(|(name, steps)| AutoAction::new(name, steps))
        .collect()
    }

    /// Every set in order, the set in use among them.
    #[must_use]
    pub fn all_sets(&self) -> Vec<ActionSet> {
        let mut sets = self.others.clone();
        sets.insert(
            self.in_use.min(sets.len()),
            ActionSet {
                name: self.set_name.clone(),
                actions: self.sets.clone(),
            },
        );
        sets
    }

    /// Takes `sets`, with the one at `in_use` in use.
    pub fn take_sets(&mut self, mut sets: Vec<ActionSet>, in_use: usize) {
        if sets.is_empty() {
            sets.push(ActionSet {
                name: tr!("auto-set-sue-paint"),
                actions: Self::builtin(),
            });
        }
        let in_use = in_use.min(sets.len() - 1);
        let chosen = sets.remove(in_use);
        self.set_name = chosen.name;
        self.sets = chosen.actions;
        self.others = sets;
        self.in_use = in_use;
        self.selected = 0;
        self.step = None;
        self.recording = None;
        self.renaming = None;
    }

    /// Reads them from the text of `auto_actions.txt`, or starts with Sue
    /// Paint's own set.
    pub fn load(&mut self, text: Option<&str>) {
        let (sets, in_use) = text.map(Self::read_sets).unwrap_or_default();
        self.take_sets(sets, in_use);
    }

    /// Them as the text of `auto_actions.txt`.
    #[must_use]
    pub fn to_text(&self) -> String {
        Self::write_sets(&self.all_sets(), self.in_use)
    }

    /// The names of every set, in order.
    #[must_use]
    pub fn set_names(&self) -> Vec<String> {
        self.all_sets().into_iter().map(|set| set.name).collect()
    }

    /// Uses set `index` from now on.
    pub fn use_set(&mut self, index: usize) {
        if index != self.in_use {
            let sets = self.all_sets();
            self.take_sets(sets, index);
        }
    }

    /// An id for an action named `name` that no action of any set has.
    #[must_use]
    pub fn fresh_id(&self, name: &str) -> String {
        let base = slug(name);
        let taken: Vec<String> = self
            .all_sets()
            .into_iter()
            .flat_map(|set| set.actions)
            .map(|action| action.id)
            .collect();
        let mut id = base.clone();
        let mut n = 2;
        while taken.contains(&id) {
            id = format!("{base}-{n}");
            n += 1;
        }
        id
    }

    /// The steps that play of the action `id`, in whichever set it is,
    /// and its name; none for an action that is off.
    #[must_use]
    pub(crate) fn steps_of(&self, id: &str) -> Option<(String, Vec<Step>)> {
        self.all_sets()
            .into_iter()
            .flat_map(|set| set.actions)
            .find(|action| action.id == id && !action.off)
            .map(|action| (action.name.clone(), action.playing_steps()))
    }
}

/// `text` on one line, for a file's `set` and `[name]` lines.
fn one_line(text: &str) -> String {
    text.replace(['\n', '\r', '[', ']'], " ").trim().to_owned()
}

impl SuePaint {
    /// Keeps the Auto Actions in Sue Paint's data folder.
    pub(crate) fn save_auto(&mut self, cx: &mut AppletContext<'_>) {
        let folder = crate::colorsets::folder(cx);
        if let Err(error) = crate::extras::write(
            folder.as_deref(),
            crate::extras::AUTO_FILE,
            &self.auto.to_text(),
        ) {
            cx.fail(tr!("cannot-keep-the-palettes-settings", error = error));
        }
    }

    /// Plays auto action `index`: each of its steps that is on, in turn.
    pub(crate) fn play_auto(&mut self, index: usize, cx: &mut AppletContext<'_>) {
        let Some(steps) = self
            .auto
            .sets
            .get(index)
            .filter(|action| !action.off)
            .map(AutoAction::playing_steps)
        else {
            return;
        };
        self.play_steps(steps, cx);
    }

    /// Runs `steps` in turn, recording none of them. A step whose dialog
    /// shows waits for it: the rest runs once it is closed with OK
    /// ([`Self::auto_continue`]). An action played while another waits
    /// takes its place.
    pub(crate) fn play_steps(&mut self, steps: Vec<Step>, cx: &mut AppletContext<'_>) {
        self.auto.queue = steps.into();
        self.auto_continue(cx);
    }

    /// Runs the steps still to run of the action playing, until one shows
    /// its dialog. A step's dialog takes the settings the step kept when
    /// it was recorded; a step whose dialog does not show goes on with
    /// them at once, as OK would.
    pub(crate) fn auto_continue(&mut self, cx: &mut AppletContext<'_>) {
        let recording = self.auto.recording.take();
        while self.dialog.is_none() {
            let Some(step) = self.auto.queue.pop_front() else {
                break;
            };
            self.run(&step.command, cx);
            if let (Some(settings), Some(dialog)) = (&step.settings, self.dialog.as_mut()) {
                super::auto_settings::apply(dialog, settings);
            }
            if !step.dialog
                && let Some(dialog) = self.dialog.take()
            {
                self.dialog_ok(cx, dialog);
            }
        }
        self.auto.recording = recording;
    }

    /// While recording: the dialog that just closed with OK (`kept`) or
    /// Cancel (`None`). OK keeps the dialog's settings with the step that
    /// opened it; Cancel takes that step out, as it did nothing.
    pub(crate) fn record_dialog_closed(&mut self, kept: Option<&crate::dialogs::Dialog>) {
        let Some(step) = self.auto.dialog_step.take() else {
            return;
        };
        let Some(action) = self
            .auto
            .recording
            .and_then(|index| self.auto.sets.get_mut(index))
        else {
            return;
        };
        match kept {
            Some(dialog) => {
                if let Some(settings) = super::auto_settings::of_dialog(dialog) {
                    action.set_settings(step, &settings);
                }
            }
            None => action.remove_step(step),
        }
    }

    /// Plays the action whose id is `id` (its key, `auto.run.<id>`).
    pub(crate) fn play_auto_id(&mut self, id: &str, cx: &mut AppletContext<'_>) {
        if let Some((_, steps)) = self.auto.steps_of(id) {
            self.play_steps(steps, cx);
        }
    }

    /// Keeps `command` in the auto action being recorded.
    pub(crate) fn record_auto(&mut self, command: &str) {
        if let Some(index) = self.auto.recording
            && crate::commands::registry()
                .flags(command)
                .has(sue_wm::Flags::RECORDABLE)
            && let Some(set) = self.auto.sets.get_mut(index)
        {
            set.steps.push(command.to_owned());
        }
    }

    /// Record, or Stop while recording: recording goes into the chosen
    /// action, or a new one when there is none.
    pub(crate) fn auto_record(&mut self, cx: &mut AppletContext<'_>) {
        if self.auto.recording.take().is_some() {
            self.save_auto(cx);
            return;
        }
        if self.auto.sets.get(self.auto.selected).is_none() {
            self.auto_new(cx);
        }
        self.auto.recording = Some(self.auto.selected);
        if let Some(action) = self.auto.sets.get(self.auto.selected) {
            let id = action.id.clone();
            if !self.auto.open.contains(&id) {
                self.auto.open.push(id);
            }
        }
    }

    /// A new action, chosen and recording.
    pub(crate) fn auto_new(&mut self, cx: &mut AppletContext<'_>) {
        let name = tr!("auto-action", value = self.auto.sets.len() + 1);
        let id = self.auto.fresh_id(&name);
        self.auto.sets.push(AutoAction {
            name,
            id: id.clone(),
            ..AutoAction::default()
        });
        self.auto.selected = self.auto.sets.len() - 1;
        self.auto.step = None;
        self.auto.recording = Some(self.auto.selected);
        self.auto.open.push(id);
        self.save_auto(cx);
    }

    /// Deletes the chosen step, or the chosen action when no step is.
    pub(crate) fn auto_delete(&mut self, cx: &mut AppletContext<'_>) {
        let selected = self.auto.selected;
        match self.auto.step.take() {
            Some(step) => {
                if let Some(action) = self.auto.sets.get_mut(selected) {
                    action.remove_step(step);
                }
            }
            None if selected < self.auto.sets.len() => {
                self.auto.sets.remove(selected);
                self.auto.selected = selected.saturating_sub(1);
                // Recording goes on into the action it was recording
                // into, unless that one is gone.
                self.auto.recording = match self.auto.recording {
                    Some(at) if at == selected => None,
                    Some(at) if at > selected => Some(at - 1),
                    other => other,
                };
            }
            None => return,
        }
        self.save_auto(cx);
    }

    /// A copy of the chosen action under it.
    pub(crate) fn auto_duplicate(&mut self, cx: &mut AppletContext<'_>) {
        let Some(mut copy) = self.auto.sets.get(self.auto.selected).cloned() else {
            return;
        };
        copy.name = tr!("auto-copy-of", name = copy.name);
        copy.id = self.auto.fresh_id(&copy.name);
        self.auto.sets.insert(self.auto.selected + 1, copy);
        // The action being recorded stays the one recorded into.
        if let Some(recording) = self.auto.recording.as_mut()
            && *recording > self.auto.selected
        {
            *recording += 1;
        }
        self.auto.selected += 1;
        self.auto.step = None;
        self.save_auto(cx);
    }

    /// A new, empty set, in use.
    pub(crate) fn auto_new_set(&mut self, cx: &mut AppletContext<'_>) {
        let mut sets = self.auto.all_sets();
        let name = tr!("auto-set-n", value = sets.len() + 1);
        sets.push(ActionSet {
            name,
            actions: Vec::new(),
        });
        let last = sets.len() - 1;
        self.auto.take_sets(sets, last);
        self.save_auto(cx);
    }

    /// Deletes the set in use, when it is not the only one.
    pub(crate) fn auto_delete_set(&mut self, cx: &mut AppletContext<'_>) {
        let mut sets = self.auto.all_sets();
        if sets.len() < 2 {
            return;
        }
        let at = self.auto.in_use.min(sets.len() - 1);
        sets.remove(at);
        self.auto.take_sets(sets, at.saturating_sub(1));
        self.save_auto(cx);
    }

    /// Puts Sue Paint's own actions back as a set of their own, in use.
    pub(crate) fn auto_restore(&mut self, cx: &mut AppletContext<'_>) {
        let mut sets = self.auto.all_sets();
        let name = tr!("auto-set-sue-paint");
        sets.retain(|set| set.name != name);
        sets.insert(
            0,
            ActionSet {
                name,
                actions: AutoActions::builtin(),
            },
        );
        self.auto.take_sets(AutoActions::unique(sets), 0);
        self.save_auto(cx);
    }

    /// Asks where to read a shared set from, or where to write the set in
    /// use.
    pub(crate) fn auto_file(&mut self, export: bool, cx: &mut AppletContext<'_>) {
        let me = AppletId::new(crate::studio::ID).ok();
        let pick = if export {
            FilePick::save(
                me,
                "auto-export",
                &tr!("auto-export-set"),
                &format!("{}.{EXTENSION}", self.auto.set_name),
            )
        } else {
            FilePick::open(me, "auto-import", &tr!("auto-import-set"))
        };
        cx.request(ShellRequest::PickFile(pick.extensions(&[EXTENSION, "txt"])));
    }
}

#[cfg(test)]
#[path = "test_auto_action.rs"]
mod tests;
