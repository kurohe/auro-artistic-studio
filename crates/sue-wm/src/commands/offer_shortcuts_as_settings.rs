//! Shortcuts for any applet, as settings. An applet lists its commands with
//! their default chords; each becomes a key setting in the applet's own rice
//! section (`<section>.<command>`, dots as underscores), so Settings shows
//! and rebinds them exactly like Sue's own keys, with as many chords per
//! command as people want, and every studio assigns keys the same way.
//!
//! Every command can be given a key, whether or not it ships with one. A
//! command without a default chord gets no setting of its own (a studio
//! has hundreds of them): the keys people give such commands live together
//! in one text setting, `<section>.custom`, read and written as
//! [`SparseKeys`] (`layer.merge_down=Ctrl+E view.grid=F7 or F8`). [`bind`]
//! says which of the two a new key goes to.
//!
//! One chord held by two commands of a studio runs only the first of them;
//! [`conflicts`] finds those, so Settings can mark them.

use std::collections::HashMap;
use std::fmt;

use egui::InputState;
use sue_rice::{Keybind, Keybinds, RiceDeclaration, RiceParameter, RiceSchema, RiceValue};

use crate::{Menu, MenuItem, Theme, keys};

/// One command and the chords that run it by default.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shortcut {
    /// The command, e.g. `file.save_as`.
    pub command: &'static str,
    /// What people read in Settings, e.g. `Save As...`.
    pub label: String,
    /// Its chords unless someone changed them.
    pub chords: Keybinds,
}

impl Shortcut {
    /// `command`, labeled `label`, bound to `chords` (`Ctrl+S or F12`).
    ///
    /// # Panics
    /// If `chords` does not parse (a built-in table is wrong).
    #[must_use]
    pub fn new(command: &'static str, label: impl Into<String>, chords: &str) -> Self {
        Self {
            command,
            label: label.into(),
            chords: chords
                .parse()
                .unwrap_or_else(|error| panic!("built-in shortcut {command} {chords}: {error}")),
        }
    }
}

/// `key` with `modifiers` as settings write a chord (`Ctrl+Shift+S`,
/// `Ctrl+-`), plain ASCII where the key has a character.
#[must_use]
pub fn chord_text(modifiers: egui::Modifiers, key: egui::Key) -> String {
    let mut chord = String::new();
    for (on, name) in [
        (modifiers.command || modifiers.ctrl, "Ctrl+"),
        (modifiers.alt, "Alt+"),
        (modifiers.shift, "Shift+"),
    ] {
        if on {
            chord.push_str(name);
        }
    }
    chord.push_str(match key {
        egui::Key::Minus => "-",
        key => key.symbol_or_name(),
    });
    chord
}

/// Groups default chords into one shortcut per command holding every
/// chord it has, in first-seen order, labeled by `label`.
#[must_use]
pub fn table(
    defaults: impl IntoIterator<Item = (egui::Modifiers, egui::Key, &'static str)>,
    label: impl Fn(&str) -> String,
) -> Vec<Shortcut> {
    let mut table: Vec<Shortcut> = Vec::new();
    for (modifiers, key, command) in defaults {
        let chord = chord_text(modifiers, key);
        match table
            .iter_mut()
            .find(|shortcut| shortcut.command == command)
        {
            Some(shortcut) => {
                if let Ok(parsed) = chord.parse() {
                    shortcut.chords.push(parsed);
                }
            }
            None => table.push(Shortcut::new(command, label(command), &chord)),
        }
    }
    table
}

/// The setting a command's chords live in, under `section`.
#[must_use]
pub fn setting(section: &str, command: &str) -> String {
    let key: String = command
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    format!("{section}.{key}")
}

/// The key, in a studio's section, of the one setting that holds the keys
/// of every command without a default chord. A command's own setting has
/// an underscore where its name has a dot, so the two meet only for a
/// command named `custom` with no dot at all, which
/// `CommandRegistry::problems` reports.
pub const SPARSE_KEY: &str = "custom";

/// The setting that holds the keys of commands without a default chord,
/// under `section`.
#[must_use]
pub fn sparse_setting(section: &str) -> String {
    format!("{section}.{SPARSE_KEY}")
}

/// The keys people gave to commands that ship without one, as one text:
/// `layer.merge_down=Ctrl+E view.grid=F7 or F8`. Entries are parted by
/// spaces; an entry is a command's name, `=`, and its chords joined by
/// ` or `. Neither a name nor a chord has a space in it, so nothing needs
/// quoting. A name this build does not know is kept as it is (a command of
/// a newer build, a sub tool, an Auto Action).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SparseKeys(Vec<(String, Keybinds)>);

impl SparseKeys {
    /// Reads the text. What does not read (a word that is no entry, a
    /// chord that is no chord) is left out, never an error: the text is a
    /// setting people may edit by hand.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let mut keys = Self::default();
        let mut entry: Option<(String, Keybinds)> = None;
        let mut after_or = false;
        for word in text.split_whitespace() {
            if after_or {
                after_or = false;
                if let (Some((_, chords)), Ok(chord)) = (entry.as_mut(), word.parse()) {
                    chords.push(chord);
                    continue;
                }
                // No chord after `or`: a word that is an entry starts the
                // next command (its key is not lost to a stray `or`), any
                // other word is left out.
                if !word
                    .split_once('=')
                    .is_some_and(|(name, _)| Self::holds(name))
                {
                    continue;
                }
            }
            if word == "or" && entry.is_some() {
                after_or = true;
                continue;
            }
            if let Some((name, chords)) = entry.take() {
                keys.set(&name, chords);
            }
            entry = match word.split_once('=') {
                Some((name, chord)) if Self::holds(name) => {
                    let mut chords = Keybinds::default();
                    if let Ok(chord) = chord.parse() {
                        chords.push(chord);
                    }
                    Some((name.to_owned(), chords))
                }
                _ => None,
            };
        }
        if let Some((name, chords)) = entry {
            keys.set(&name, chords);
        }
        keys
    }

    /// The keys kept in `section`'s setting (none when the studio has not
    /// declared it).
    #[must_use]
    pub fn read(rice: &RiceSchema, section: &str) -> Self {
        rice.get_str(&sparse_setting(section))
            .map(Self::parse)
            .unwrap_or_default()
    }

    /// The chords of `command`, if it was given any.
    #[must_use]
    pub fn get(&self, command: &str) -> Option<&Keybinds> {
        self.0
            .iter()
            .find(|(name, _)| name == command)
            .map(|(_, chords)| chords)
    }

    /// `true` if the text can hold `name`: it is not empty, is not the
    /// word `or`, and has no space and no `=` in it. Every command name is
    /// like that (`CommandRegistry::problems` checks the tables); whoever
    /// makes names from what people type (an Auto Action's title) makes
    /// them so.
    #[must_use]
    pub fn holds(name: &str) -> bool {
        !name.is_empty()
            && name != "or"
            && !name.contains(|ch: char| ch.is_whitespace() || ch == '=')
    }

    /// Gives `command` these chords, in its old place if it had some; no
    /// chords takes it out. A name the text cannot hold ([`Self::holds`])
    /// is left out: written, it would read back as another command's key.
    pub fn set(&mut self, command: &str, chords: Keybinds) {
        if !Self::holds(command) {
            return;
        }
        // A chord is one word here, as every chord a key press makes is.
        let chords = Keybinds::new(
            chords
                .chords()
                .iter()
                .copied()
                .filter(|chord| !chord.to_string().contains(char::is_whitespace)),
        );
        let place = self.0.iter().position(|(name, _)| name == command);
        match (place, chords.is_empty()) {
            (Some(index), true) => {
                self.0.remove(index);
            }
            (Some(index), false) => self.0[index].1 = chords,
            (None, true) => {}
            (None, false) => self.0.push((command.to_owned(), chords)),
        }
    }

    /// Every command with its chords, in the order they were given.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Keybinds)> {
        self.0.iter().map(|(name, chords)| (name.as_str(), chords))
    }

    /// How many commands have keys here.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// `true` with no key at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Display for SparseKeys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, (name, chords)) in self.0.iter().enumerate() {
            if index > 0 {
                f.write_str(" ")?;
            }
            write!(f, "{name}={chords}")?;
        }
        Ok(())
    }
}

/// The key settings for `table`, for an applet's `rice_declarations`: one
/// setting for each command with a default chord and, when the table has
/// commands without one, the one setting that holds the keys people give
/// those ([`SparseKeys`]).
#[must_use]
pub fn declarations(section: &str, table: &[Shortcut]) -> Vec<RiceDeclaration> {
    let mut declarations: Vec<RiceDeclaration> = table
        .iter()
        .filter(|shortcut| !shortcut.chords.is_empty())
        .map(|shortcut| {
            RiceDeclaration::new(
                setting(section, shortcut.command),
                RiceParameter::Keybind {
                    value: shortcut.chords.clone(),
                },
                &shortcut.label,
            )
        })
        .collect();
    if table.iter().any(|shortcut| shortcut.chords.is_empty()) {
        // Settings are declared in English, like the labels of the table.
        let _english = sue_lang::scope(sue_lang::ENGLISH);
        declarations.push(RiceDeclaration::new(
            sparse_setting(section),
            RiceParameter::Text {
                value: String::new(),
            },
            tr!("shortcuts-custom"),
        ));
    }
    declarations
}

/// The chords that run `command` now: its own setting, else what
/// `sparse` has for it, else `defaults`.
#[must_use]
pub fn chords_among(
    rice: &RiceSchema,
    section: &str,
    command: &str,
    defaults: &Keybinds,
    sparse: &SparseKeys,
) -> Keybinds {
    rice.get_keybind(&setting(section, command))
        .or_else(|| sparse.get(command).cloned())
        .unwrap_or_else(|| defaults.clone())
}

/// The chords that run `shortcut` now (its setting, else the key it was
/// given among the commands without a default, else its defaults).
#[must_use]
pub fn chords(rice: &RiceSchema, section: &str, shortcut: &Shortcut) -> Keybinds {
    chords_among(
        rice,
        section,
        shortcut.command,
        &shortcut.chords,
        &SparseKeys::read(rice, section),
    )
}

/// The chords of every row of `table` as set now, in the table's order.
/// Use this for a whole table: it reads the keys of the commands without
/// a default once, not once per row.
#[must_use]
pub fn resolve(rice: &RiceSchema, section: &str, table: &[Shortcut]) -> Vec<Keybinds> {
    let sparse = SparseKeys::read(rice, section);
    table
        .iter()
        .map(|shortcut| chords_among(rice, section, shortcut.command, &shortcut.chords, &sparse))
        .collect()
}

/// Where a new set of `chords` for `command` goes: the setting to change
/// and its new value, for a `SetRiceValue` (so the change can be undone).
/// A command with a setting of its own gets it there; any other command
/// (one without a default chord, a sub tool, an Auto Action) gets it in
/// the studio's [`SparseKeys`] setting, where no chords takes it out.
#[must_use]
pub fn bind(
    rice: &RiceSchema,
    section: &str,
    command: &str,
    chords: &Keybinds,
) -> (String, RiceValue) {
    let own = setting(section, command);
    if rice.get_keybind(&own).is_some() {
        return (own, RiceValue::Keybind(chords.clone()));
    }
    let mut sparse = SparseKeys::read(rice, section);
    sparse.set(command, chords.clone());
    (sparse_setting(section), RiceValue::Text(sparse.to_string()))
}

/// The changes that move keys out of the [`SparseKeys`] setting for
/// commands that have a setting of their own by now (a command that gained
/// a default chord in a newer build): the key someone gave it is kept, in
/// its own setting. Empty when there is nothing to move. Each pair is a
/// setting and its new value, to be set in this order.
#[must_use]
pub fn adopt(rice: &RiceSchema, section: &str) -> Vec<(String, RiceValue)> {
    let mut sparse = SparseKeys::read(rice, section);
    let moved: Vec<(String, Keybinds)> = sparse
        .iter()
        .filter(|(command, _)| rice.get_keybind(&setting(section, command)).is_some())
        .map(|(command, chords)| (command.to_owned(), chords.clone()))
        .collect();
    if moved.is_empty() {
        return Vec::new();
    }
    let mut changes = Vec::new();
    for (command, chords) in moved {
        sparse.set(&command, Keybinds::default());
        changes.push((setting(section, &command), RiceValue::Keybind(chords)));
    }
    changes.push((sparse_setting(section), RiceValue::Text(sparse.to_string())));
    changes
}

/// One chord that more than one command of a studio holds. A press of it
/// runs only the first of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    /// The chord, as the first command that holds it writes it.
    pub chord: Keybind,
    /// The commands that hold it, in the table's order.
    pub commands: Vec<String>,
}

/// A chord as a key press tells them apart: Ctrl and Super are one (the
/// command key), as [`keys::consume_chord`] matches them. `None` for a
/// key no press can be.
fn press_of(chord: &Keybind) -> Option<(bool, bool, bool, egui::Key)> {
    keys::egui_key(chord.key).map(|key| {
        (
            chord.modifiers.ctrl || chord.modifiers.super_key,
            chord.modifiers.alt,
            chord.modifiers.shift,
            key,
        )
    })
}

/// The chords more than one of `rows` (a command and its chords) hold, in
/// the order the chords first appear.
#[must_use]
pub fn conflicts_among(rows: &[(&str, Keybinds)]) -> Vec<Conflict> {
    let mut found: Vec<Conflict> = Vec::new();
    let mut places: HashMap<(bool, bool, bool, egui::Key), usize> = HashMap::new();
    for (command, chords) in rows {
        for chord in chords.chords() {
            let Some(press) = press_of(chord) else {
                continue;
            };
            let place = *places.entry(press).or_insert_with(|| {
                found.push(Conflict {
                    chord: *chord,
                    commands: Vec::new(),
                });
                found.len() - 1
            });
            let holders = &mut found[place].commands;
            if !holders.iter().any(|holder| holder == command) {
                holders.push((*command).to_owned());
            }
        }
    }
    found.retain(|conflict| conflict.commands.len() > 1);
    found
}

/// The chords that more than one command of `table` holds as the keys are
/// set now, for marks in Settings.
#[must_use]
pub fn conflicts(rice: &RiceSchema, section: &str, table: &[Shortcut]) -> Vec<Conflict> {
    let rows: Vec<(&str, Keybinds)> = table
        .iter()
        .map(|shortcut| shortcut.command)
        .zip(resolve(rice, section, table))
        .collect();
    conflicts_among(&rows)
}

/// Consumes this frame's presses of `table`'s chords, as they are set now,
/// and returns the commands they run, in the table's order.
pub fn take(
    input: &mut InputState,
    rice: &RiceSchema,
    section: &str,
    table: &[Shortcut],
) -> Vec<&'static str> {
    take_resolved(input, table, &resolve(rice, section, table))
}

/// [`take`] with the chords of each row already at hand.
fn take_resolved(
    input: &mut InputState,
    table: &[Shortcut],
    chords: &[Keybinds],
) -> Vec<&'static str> {
    table
        .iter()
        .zip(chords)
        .filter(|(_, chords)| !chords.is_empty() && keys::consume(input, chords))
        .map(|(shortcut, _)| shortcut.command)
        .collect()
}

/// Each shortcut's label and its chords as set now, for a Keyboard
/// Shortcuts list.
#[must_use]
pub fn rows(rice: &RiceSchema, section: &str, table: &[Shortcut]) -> Vec<(String, String)> {
    table
        .iter()
        .zip(resolve(rice, section, table))
        .map(|(shortcut, chords)| {
            let text = if chords.is_empty() {
                tr!("none")
            } else {
                chords
                    .chords()
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            (label(section, shortcut), text)
        })
        .collect()
}

/// What `shortcut` is called in the language in use: its setting's
/// description in the language database (`rice` namespace), else its
/// English label.
#[must_use]
pub fn label(section: &str, shortcut: &Shortcut) -> String {
    let key = format!(
        "{}.description",
        setting(section, shortcut.command).replace('.', "-")
    );
    sue_lang::text_or("rice", &key, &shortcut.label)
}

/// Lays out `rows` in two columns, what on the left and its keys on the
/// right.
pub fn grid_ui(ui: &mut egui::Ui, id: &str, rows: &[(String, String)], theme: &Theme) {
    egui::Grid::new(id)
        .num_columns(2)
        .spacing(egui::vec2(24.0, 6.0))
        .striped(true)
        .show(ui, |ui| {
            for (what, keys) in rows {
                ui.label(egui::RichText::new(what).color(theme.text));
                ui.label(egui::RichText::new(keys).color(theme.muted));
                ui.end_row();
            }
        });
}

/// The commands every studio hands to the shell, and the shell's own key
/// settings that run them (`[keys]` of the rice).
const SHELL_KEYS: [(&str, &[&str]); 5] = [
    ("edit.undo", &["keys.undo"]),
    ("edit.redo", &["keys.redo", "keys.redo_alt"]),
    ("file.open", &["keys.open_file"]),
    ("file.save", &["keys.save"]),
    ("app.quit", &["keys.quit"]),
];

/// The chords the shell runs `command` with now, or `None` when it is not
/// one of the shell's commands (or the shell's keys are not in `rice`).
fn shell_chords(rice: &RiceSchema, command: &str) -> Option<Vec<Keybind>> {
    let (_, settings) = SHELL_KEYS.iter().find(|(name, _)| *name == command)?;
    let found: Vec<Keybinds> = settings
        .iter()
        .filter_map(|setting| rice.get_keybind(setting))
        .collect();
    if found.is_empty() {
        return None;
    }
    Some(
        found
            .iter()
            .flat_map(|chords| chords.chords().iter().copied())
            .collect(),
    )
}

/// [`show_in_menus`] with the chords of each row already at hand.
fn show_resolved(menus: &mut [Menu], rice: &RiceSchema, table: &[Shortcut], chords: &[Keybinds]) {
    fn walk(items: &mut [MenuItem], shown: &dyn Fn(&str, &str) -> Option<String>) {
        for item in items {
            match item {
                MenuItem::Action {
                    command, shortcut, ..
                } => {
                    if let Some(text) = shown(command, shortcut) {
                        *shortcut = text;
                    }
                }
                MenuItem::Sub { items, .. } => walk(items, shown),
                _ => {}
            }
        }
    }
    let rows: HashMap<&str, &Keybinds> = table
        .iter()
        .zip(chords)
        .rev()
        .map(|(shortcut, chords)| (shortcut.command, chords))
        .collect();
    // A chord of the studio's own wins over the shell's while it is open.
    let own: std::collections::HashSet<_> = chords
        .iter()
        .flat_map(|chords| chords.chords().iter().filter_map(press_of))
        .collect();
    let shown = |command: &str, now: &str| {
        if let Some(chords) = rows.get(command) {
            return Some(
                chords
                    .first()
                    .map(|chord| chord.to_string())
                    .unwrap_or_default(),
            );
        }
        let real: Vec<Keybind> = shell_chords(rice, command)?
            .into_iter()
            .filter(|chord| press_of(chord).is_some_and(|press| !own.contains(&press)))
            .collect();
        let still_true = now
            .parse::<Keybind>()
            .is_ok_and(|shown| real.iter().any(|chord| press_of(chord) == press_of(&shown)));
        if still_true {
            return None;
        }
        Some(
            real.first()
                .map(|chord| chord.to_string())
                .unwrap_or_default(),
        )
    };
    for menu in menus {
        walk(&mut menu.items, &shown);
    }
}

/// A studio's shortcuts as set now: the chords it keeps from the shell
/// while open, and the keys its menus show. Refresh it every frame; it
/// only does work when the settings changed.
#[derive(Clone, Debug, Default)]
pub struct Bound {
    revision: Option<u64>,
    chords: Vec<Keybind>,
    /// The chords of each row of the table, as of `revision`.
    rows: Vec<Keybinds>,
}

impl Bound {
    /// Catches up with the settings: the menus' keys and the chords.
    pub fn refresh(
        &mut self,
        menus: &mut [Menu],
        rice: &RiceSchema,
        section: &str,
        table: &[Shortcut],
    ) {
        if self.revision == Some(rice.revision()) {
            return;
        }
        self.revision = Some(rice.revision());
        self.rows = resolve(rice, section, table);
        show_resolved(menus, rice, table, &self.rows);
        self.chords = self
            .rows
            .iter()
            .flat_map(|chords| chords.chords().to_vec())
            .collect();
    }

    /// Makes the next [`Self::refresh`] write the keys into the menus
    /// again (after the menus were built anew, in another language).
    pub fn invalidate(&mut self) {
        self.revision = None;
    }

    /// Every chord the shortcuts use (their defaults until the first
    /// refresh).
    #[must_use]
    pub fn chords(&self, table: &[Shortcut]) -> Vec<Keybind> {
        if self.revision.is_none() {
            table
                .iter()
                .flat_map(|shortcut| shortcut.chords.chords().to_vec())
                .collect()
        } else {
            self.chords.clone()
        }
    }

    /// The first chord that runs `command` of `table` now, as people read
    /// it (its default until the first refresh), for a tooltip; empty when
    /// it has none.
    #[must_use]
    pub fn first_chord(&self, table: &[Shortcut], command: &str) -> String {
        let Some(at) = table
            .iter()
            .position(|shortcut| shortcut.command == command)
        else {
            return String::new();
        };
        let chords = if self.revision.is_some() && self.rows.len() == table.len() {
            &self.rows[at]
        } else {
            &table[at].chords
        };
        chords
            .chords()
            .first()
            .map(ToString::to_string)
            .unwrap_or_default()
    }

    /// As [`take`], reading the settings only when they changed since the
    /// last [`Self::refresh`]: what a studio with a row for every command
    /// calls each frame.
    pub fn take(
        &self,
        input: &mut InputState,
        rice: &RiceSchema,
        section: &str,
        table: &[Shortcut],
    ) -> Vec<&'static str> {
        if self.revision == Some(rice.revision()) && self.rows.len() == table.len() {
            take_resolved(input, table, &self.rows)
        } else {
            take(input, rice, section, table)
        }
    }
}

#[cfg(test)]
#[path = "test_offer_shortcuts_as_settings.rs"]
mod tests;
