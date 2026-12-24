//! Settings: a floating window over the page (the Sue menu's Settings, or
//! `Ctrl+,`). A category sidebar on the left; on the right only the chosen
//! category's controls, under a live filter. On a phone (or any sheet too
//! narrow for two panes) the categories are a list that opens one page at a
//! time with a back arrow, and each control sits under its name. Pages are registered data from
//! the engine's catalog; a rice section no page claims lands on a final
//! "Other" page, so every parameter stays reachable. Every edit is
//! an undoable rice transaction; a slider previews live while dragged and
//! records one undo step when released.

/// Text from the language database's `settings` namespace (the Settings window).
macro_rules! tr {
    ($($arg:tt)*) => { sue_lang::tr!("settings", $($arg)*) };
}

#[path = "draw_setting_icons.rs"]
mod icons;
#[path = "edit_keyboard_shortcuts.rs"]
mod keys;
#[path = "list_packages.rs"]
pub(crate) mod packages;

pub(crate) use keys::{SUE_KEYMAP, sue_keymap};

use std::collections::{HashMap, HashSet};

use egui::{Align, Label, Layout, RichText, Sense, Ui, vec2};
use sue_platform::FormFactor;
use sue_rice::{Keybind, RiceEntry, RiceParameter, RiceSchema, RiceValue, SetRiceValue};
use sue_wm::icons::Icon;
use sue_wm::ui::{self, Density, ScrollView, Space, TextRole, Tip};
use sue_wm::{
    AppletContext, AppletManifest, AppletRole, Catalog, SettingsGroup, SettingsItem,
    SettingsPage, ShellRequest, SueApplet, Theme,
};

/// The applet id.
pub const ID: &str = "settings";

/// The id of the last page: the settings file, and every setting no page
/// claims.
pub const ADVANCED_PAGE: &str = "advanced";

/// `high-refresh` reads `High refresh`; numbers stay as they are.
fn choice_label(value: &str) -> String {
    let words = value.replace(['-', '_'], " ");
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// The `rice` message of a setting: its path with a dash for the dot, e.g.
/// `display-ui_scale`. Its value is the setting's name in Settings, its
/// `.description` the line under it, and an attribute per choice
/// (`.high-refresh`) the choice's name.
#[must_use]
pub fn rice_message(path: &str) -> String {
    path.replace('.', "-")
}

/// What Settings calls `entry`, in the language in use.
fn label_of(entry: &RiceEntry) -> String {
    sue_lang::text_or("rice", &rice_message(entry.path()), &entry.label())
}

/// The line under `entry` in Settings, in the language in use.
fn description_of(entry: &RiceEntry) -> Option<String> {
    entry.description().map(|english| {
        let key = format!("{}.description", rice_message(entry.path()));
        sue_lang::text_or("rice", &key, english)
    })
}

/// `true` if choice `value` can be named in the language database (an
/// attribute: a small letter, then letters, digits, `-` and `_`). Numbers and
/// font names stay as they are.
fn named_choice(value: &str) -> bool {
    value.starts_with(|first: char| first.is_ascii_lowercase())
        && value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
}

/// The name of choice `value` of the setting at `path`, in the language in
/// use.
fn choice_of(path: &str, value: &str) -> String {
    if named_choice(value) {
        let key = format!("{}.{value}", rice_message(path));
        sue_lang::text_or("rice", &key, &choice_label(value))
    } else {
        choice_label(value)
    }
}

/// `true` when a page of `pages` (or a key map of `catalog`) shows the
/// setting at `path` in `section`.
fn claimed(pages: &[SettingsPage], catalog: &Catalog, path: &str, section: &str) -> bool {
    catalog.keymaps.iter().any(|map| map.section == section)
        || pages
            .iter()
            .flat_map(SettingsPage::claims)
            .any(|item| match item {
                SettingsItem::Param(param) => param == path,
                SettingsItem::Section(name) => name == section,
                _ => false,
            })
}

/// The registered pages, with every setting no page shows folded into
/// Advanced, one closed group per section (a page of its own when there
/// is no Advanced page), so every setting stays reachable.
pub fn all_pages(catalog: &Catalog, rice: &RiceSchema) -> Vec<SettingsPage> {
    let mut pages = catalog.pages.clone();
    let mut other: Vec<(String, Vec<SettingsItem>)> = Vec::new();
    for entry in rice.entries() {
        if claimed(&pages, catalog, entry.path(), entry.section()) {
            continue;
        }
        let item = SettingsItem::Param(entry.path().to_owned());
        match other
            .iter_mut()
            .find(|(section, _)| section == entry.section())
        {
            Some((_, items)) => items.push(item),
            None => other.push((entry.section().to_owned(), vec![item])),
        }
    }
    if other.is_empty() {
        return pages;
    }
    let groups: Vec<SettingsGroup> = other
        .into_iter()
        .map(|(section, items)| SettingsGroup::new(choice_label(&section), items).advanced())
        .collect();
    match pages.iter_mut().find(|page| page.id == ADVANCED_PAGE) {
        Some(page) => page.groups.extend(groups),
        None => pages.push(SettingsPage::new(ADVANCED_PAGE, tr!("other"), groups)),
    }
    pages
}

/// The rice entries an item shows.
fn entries_of<'r>(rice: &'r RiceSchema, item: &SettingsItem) -> Vec<&'r RiceEntry> {
    match item {
        SettingsItem::Param(path) => rice.entry(path).into_iter().collect(),
        SettingsItem::Section(section) => rice
            .entries()
            .iter()
            .filter(|entry| entry.section() == section)
            .collect(),
        _ => Vec::new(),
    }
}

/// `true` if `entry` matches the lower-cased `needle`, by its name, what
/// it does, its path, or the other names `words` give it (rice path,
/// words).
fn matches(entry: &RiceEntry, needle: &str, words: &[(String, String)]) -> bool {
    needle.is_empty()
        || words
            .iter()
            .any(|(path, words)| path == entry.path() && words.to_lowercase().contains(needle))
        || entry.label().to_lowercase().contains(needle)
        || label_of(entry).to_lowercase().contains(needle)
        || description_of(entry).is_some_and(|text| text.to_lowercase().contains(needle))
        || entry.path().to_lowercase().contains(needle)
        || entry
            .description()
            .is_some_and(|text| text.to_lowercase().contains(needle))
}

/// Text in `role`, muted or not, wrapping at the edge of `ui`.
fn words(ui: &mut Ui, text: &str, role: TextRole, muted: bool, theme: &Theme) -> egui::Response {
    let color = if muted {
        theme.text_muted()
    } else {
        theme.text
    };
    ui.add(Label::new(RichText::new(text).font(theme.text_font(role)).color(color)).wrap())
}

/// The tooltip of a strip whose parts take the pointer themselves (a
/// segmented strip): shown under it once the pointer rests on it.
pub(crate) fn strip_tip(ui: &Ui, response: &egui::Response, tip: &Tip<'_>, theme: &Theme) {
    if !response.contains_pointer() {
        return;
    }
    let delay = ui.style().interaction.tooltip_delay;
    let still = ui.input(|input| input.pointer.time_since_last_movement());
    if still >= delay {
        let id = response.id.with("sue-strip-tip");
        ui::tip_beside(ui.ctx(), id, response.rect, ui::Side::Below, tip, theme);
    } else {
        ui.ctx().request_repaint_after_secs(delay - still);
    }
}

/// A setting's name and the line under it, as tooltip words: what the
/// control beside them is called.
fn tip_of(entry: &RiceEntry) -> (String, String) {
    (label_of(entry), description_of(entry).unwrap_or_default())
}

/// Catches the next key press while Settings records a shortcut, before
/// the frame starts: the studio under the Settings window never sees it,
/// so recording R does not also pick the Rotate tool.
#[derive(Clone, Default)]
struct Recorder(std::sync::Arc<std::sync::Mutex<Recording>>);

/// What [`Recorder`] holds between frames.
#[derive(Default)]
struct Recording {
    /// A shortcut is being recorded: the next press is caught.
    armed: bool,
    /// The pass that last armed it: a Settings window that closed while
    /// recording stops catching after one frame.
    pass: u64,
    /// The press caught, for Settings to read this frame.
    caught: Option<(egui::Key, egui::Modifiers)>,
}

impl Recorder {
    /// The recorder of `ctx`, put in place the first time.
    fn of(ctx: &egui::Context) -> Self {
        let recorder = ctx.data_mut(|data| {
            data.get_temp_mut_or_default::<Self>(egui::Id::unique("sue-settings-recorder"))
                .clone()
        });
        ctx.add_plugin(KeyRecorder(recorder.clone()));
        recorder
    }

    fn state(&self) -> std::sync::MutexGuard<'_, Recording> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Catches the next press from the next frame on (pass `pass` is this
    /// one), or stops.
    fn arm(&self, armed: bool, pass: u64) {
        let mut state = self.state();
        state.armed = armed;
        state.pass = pass;
        if !armed {
            state.caught = None;
        }
    }

    /// The press caught, once.
    fn take(&self) -> Option<(egui::Key, egui::Modifiers)> {
        self.state().caught.take()
    }
}

/// The egui plugin that takes the press out of the frame's input.
struct KeyRecorder(Recorder);

impl egui::plugin::Plugin for KeyRecorder {
    fn debug_name(&self) -> &'static str {
        "sue-settings-key-recorder"
    }

    fn input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        let mut state = self.0.state();
        if !state.armed || state.caught.is_some() || ctx.cumulative_pass_nr() > state.pass + 1 {
            return;
        }
        let pressed = input
            .events
            .iter()
            .position(|event| matches!(event, egui::Event::Key { pressed: true, .. }));
        if let Some(index) = pressed
            && let egui::Event::Key { key, modifiers, .. } = input.events.remove(index)
        {
            state.caught = Some((key, modifiers));
        }
    }
}

/// What one edit asks for.
enum Edit {
    Set(String, RiceValue),
    Preview(String, RiceValue),
    Release(String),
}

/// The Settings window.
#[derive(Debug, Default)]
pub struct Settings {
    page: usize,
    pending: Option<String>,
    filter: String,
    drag: Option<(String, RiceValue)>,
    /// The shortcut being recorded: its setting, and which chord (`None`
    /// adds one).
    recording: Option<(String, Option<usize>)>,
    texts: HashMap<String, String>,
    error: Option<String>,
    /// On a phone: a page is open (with a back arrow) instead of the list
    /// of pages.
    opened: bool,
    /// This frame's rows put the control under the label (narrow sheets).
    stacked: bool,
    /// How wide choices and text fields are this frame.
    field: f32,
    /// Reset All Settings was clicked once; a second click resets.
    confirm_reset: bool,
    /// The closed groups someone opened (and the open ones closed), by
    /// page and title.
    flipped: HashSet<String>,
    /// Every page's search words, (rice path, words), this frame.
    words: Vec<(String, String)>,
    /// A line for the information box: a key just set that another
    /// command holds too.
    notice: Option<String>,
    /// The icon packs.
    icons: icons::IconsUi,
    /// The Packages rows between frames.
    packages: packages::PackagesUi,
}

/// The value `path` starts with: the one in the settings Sue ships.
fn default_of(path: &str) -> Option<RiceValue> {
    static SHIPPED: std::sync::OnceLock<Option<RiceSchema>> = std::sync::OnceLock::new();
    SHIPPED
        .get_or_init(|| RiceSchema::parse(sue_rice::DEFAULT_RICE).ok())
        .as_ref()?
        .get(path)
}

/// The settings among `entries` that differ from how Sue ships, with the
/// value each goes back to.
fn changed<'e>(
    entries: impl IntoIterator<Item = &'e RiceEntry>,
    rice: &RiceSchema,
) -> Vec<(String, RiceValue)> {
    entries
        .into_iter()
        .filter_map(|entry| {
            let shipped = default_of(entry.path())?;
            (rice.get(entry.path()).as_ref() != Some(&shipped))
                .then(|| (entry.path().to_owned(), shipped))
        })
        .collect()
}

impl Settings {
    fn commit(&mut self, cx: &mut AppletContext<'_>, path: &str, value: RiceValue) {
        if cx.rice().get(path).as_ref() == Some(&value) {
            return;
        }
        match cx.edit_rice(SetRiceValue::new(path, value)) {
            Ok(_) => self.error = None,
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    /// Puts `settings` back to how Sue ships them, each an undoable step.
    fn reset(&mut self, cx: &mut AppletContext<'_>, settings: Vec<(String, RiceValue)>) {
        for (path, value) in settings {
            self.commit(cx, &path, value);
        }
    }

    /// The small Reset button of a row that differs from how Sue ships it.
    fn reset_button(ui: &mut Ui, entry: &RiceEntry, cx: &AppletContext<'_>) -> Option<Edit> {
        let shipped = default_of(entry.path())?;
        if cx.rice().get(entry.path()).as_ref() == Some(&shipped) {
            return None;
        }
        let theme = &cx.theme;
        let name = tr!("settings-reset");
        let help = tr!("settings-reset-hint");
        // No name to the button itself, which would show it as a plain
        // tooltip over Sue's own; the name is given for assistive
        // technology here instead.
        let response = ui::icon_button(("sue-setting-reset", entry.path()), Icon::Reset, "")
            .quiet()
            .show(ui, theme);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
        ui::tooltip(response, &Tip::new(&name).help(&help), theme)
            .clicked()
            .then(|| Edit::Set(entry.path().to_owned(), shipped))
    }

    fn apply(&mut self, cx: &mut AppletContext<'_>, edit: Edit) {
        match edit {
            Edit::Set(path, value) => self.commit(cx, &path, value),
            Edit::Preview(path, value) => {
                if self
                    .drag
                    .as_ref()
                    .is_none_or(|(dragging, _)| dragging != &path)
                    && let Some(original) = cx.rice().get(&path)
                {
                    self.drag = Some((path.clone(), original));
                }
                let _ = cx.world.rice.set(&path, value);
            }
            Edit::Release(path) => {
                if let Some((dragging, original)) = self.drag.take()
                    && dragging == path
                    && let Some(value) = cx.rice().get(&path)
                {
                    let _ = cx.world.rice.set(&path, original);
                    self.commit(cx, &path, value);
                }
            }
        }
    }

    fn control(&mut self, ui: &mut Ui, entry: &RiceEntry, cx: &AppletContext<'_>) -> Option<Edit> {
        let theme = cx.theme;
        let path = entry.path().to_owned();
        let (name, help) = tip_of(entry);
        let tip = Tip::new(&name).help(&help);
        if let Some(choices) = cx.catalog.choices.get(entry.path()) {
            let current = cx.rice().get_str(entry.path()).unwrap_or("").to_owned();
            // What can be chosen now, and what is chosen even when it
            // cannot be any more.
            let shown: Vec<_> = choices
                .iter()
                .filter(|choice| choice.enabled || choice.value == current)
                .collect();
            let mut labels: Vec<&str> = shown.iter().map(|choice| choice.label.as_str()).collect();
            // A value none of the choices names (written by an older Sue,
            // or by hand) stays shown as it is, first, and the list still
            // offers every choice to put in its place.
            let unknown = !shown.iter().any(|choice| choice.value == current);
            if unknown {
                labels.insert(0, current.as_str());
            }
            let offset = usize::from(unknown);
            let mut index = shown
                .iter()
                .position(|choice| choice.value == current)
                .map_or(0, |found| found + offset);
            let response = ui::dropdown(("sue-choice", entry.path()), &mut index, &labels)
                .label(&name)
                .width(self.field)
                .show(ui, theme);
            let response = ui::tooltip(response, &tip, theme);
            let picked = index
                .checked_sub(offset)
                .and_then(|at| shown.get(at))
                .filter(|choice| choice.enabled && choice.value != current);
            return picked
                .filter(|_| response.changed())
                .map(|choice| Edit::Set(path, RiceValue::Text(choice.value.clone())));
        }
        match entry.parameter() {
            RiceParameter::Bool { value } => {
                let response = ui::switch(("sue-switch", entry.path()), &name, *value)
                    .bare()
                    .show(ui, theme);
                ui::tooltip(response, &tip, theme)
                    .clicked()
                    .then(|| Edit::Set(path, RiceValue::Bool(!value)))
            }
            RiceParameter::IntRange { value, min, max } => {
                let (min, max) = (min.unwrap_or(0), max.unwrap_or(100));
                let range = min as f64..=max as f64;
                let (number, track) =
                    self.number_control(ui, entry, *value as f64, range, 0, &tip, theme);
                let number = number.round() as i64;
                number_edit(track, path, RiceValue::Int(number), number != *value)
            }
            RiceParameter::FloatRange { value, min, max } => {
                let (min, max) = (min.unwrap_or(0.0), max.unwrap_or(1.0));
                let (number, track) =
                    self.number_control(ui, entry, *value, min..=max, 2, &tip, theme);
                let rounded = (number * 100.0).round() / 100.0;
                number_edit(
                    track,
                    path,
                    RiceValue::Float(rounded),
                    (rounded - value).abs() > f64::EPSILON,
                )
            }
            RiceParameter::ColorHex { value } => {
                // Picked by eye on the color wheel; dragging previews and
                // letting go makes one undo step.
                let mut rgba = [value.r, value.g, value.b, value.a];
                let pick = sue_wm::color_button(ui, ("sue-color", &path), &mut rgba, true, theme);
                if pick.released {
                    return Some(Edit::Release(path));
                }
                if !pick.changed {
                    return None;
                }
                let [r, g, b, a] = rgba;
                let picked = RiceValue::Color(sue_rice::Rgba { r, g, b, a });
                Some(if pick.dragging {
                    Edit::Preview(path, picked)
                } else {
                    Edit::Set(path, picked)
                })
            }
            RiceParameter::EnumChoice { value, options } => {
                let labels: Vec<String> = options
                    .iter()
                    .map(|option| choice_of(entry.path(), option))
                    .collect();
                let selected = options.iter().position(|option| option == value);
                // Side by side when a few short ones fit the row, else a
                // list to pick from.
                let strip = ui::segmented(("sue-enum", entry.path()), &labels, selected);
                let short = labels.len() <= 5
                    && labels.iter().map(String::len).sum::<usize>() < 48
                    && strip.size(ui.painter(), theme, Density::of(ui)).x <= self.field;
                if short {
                    let shown = strip.show(ui, theme);
                    strip_tip(ui, &shown.response, &tip, theme);
                    shown
                        .picked
                        .map(|index| Edit::Set(path, RiceValue::Text(options[index].clone())))
                } else {
                    let mut index = selected.unwrap_or(0);
                    let response =
                        ui::dropdown(("sue-enum-list", entry.path()), &mut index, &labels)
                            .label(&name)
                            .width(self.field)
                            .show(ui, theme);
                    let response = ui::tooltip(response, &tip, theme);
                    (response.changed() && Some(index) != selected)
                        .then(|| Edit::Set(path, RiceValue::Text(options[index].clone())))
                }
            }
            RiceParameter::Keybind { value } => self.keybind_chips(ui, entry, value, theme),
            RiceParameter::Text { value } | RiceParameter::ShaderPath { value } => {
                let text = self
                    .texts
                    .entry(path.clone())
                    .or_insert_with(|| value.clone());
                // An empty field says what empty means (the setting's
                // `.empty` line, where it has one), so it never reads as
                // a value someone forgot.
                let empty_key = format!("{}.empty", rice_message(entry.path()));
                let empty =
                    sue_lang::has("rice", &empty_key).then(|| sue_lang::text("rice", &empty_key));
                let mut field = ui::text_field(("sue-text", entry.path()), text)
                    .label(&name)
                    .width(self.field.min(ui.available_width()));
                if let Some(empty) = &empty {
                    field = field.hint(empty);
                }
                let response = field.show(ui, theme);
                let response = ui::tooltip(response, &tip, theme);
                if response.lost_focus() {
                    let typed = self.texts.remove(&path).unwrap_or_default();
                    return (typed != *value).then_some(Edit::Set(path, RiceValue::Text(typed)));
                }
                if !response.has_focus() {
                    self.texts.insert(path, value.clone());
                }
                None
            }
        }
    }

    /// A slider and the field that types its number, side by side in the
    /// control's room, each with the setting's tooltip. Gives the number
    /// after this frame, and what happened to the slider (a field that
    /// changed reads as a plain change).
    #[expect(
        clippy::too_many_arguments,
        reason = "a number row is drawn from its setting, value, range, decimals and tip, each read from the rice just before the call"
    )]
    fn number_control(
        &self,
        ui: &mut Ui,
        entry: &RiceEntry,
        value: f64,
        range: std::ops::RangeInclusive<f64>,
        decimals: usize,
        tip: &Tip<'_>,
        theme: &Theme,
    ) -> (f64, NumberChange) {
        let density = Density::of(ui);
        let room = ui
            .allocate_space(vec2(
                self.field.min(ui.available_width()),
                density.control_height(),
            ))
            .1;
        let gap = theme.space(Space::S3);
        let field_width = (density.control_height() * 2.4).round();
        let field_rect =
            egui::Rect::from_min_max(egui::pos2(room.right() - field_width, room.top()), room.max);
        let track_rect = egui::Rect::from_min_max(
            room.min,
            egui::pos2((field_rect.left() - gap).max(room.left()), room.bottom()),
        );
        let mut number = value;
        let track = ui::slider(("sue-slider", entry.path()), &mut number, range.clone())
            .name(tip.name)
            .decimals(decimals)
            .field(false)
            .show_at(ui, track_rect, theme);
        let track = ui::tooltip(track, tip, theme);
        let mut typed = number;
        let field = ui::number_field(("sue-number", entry.path()), &mut typed)
            .range(range)
            .decimals(decimals)
            .label(tip.name)
            .show_at(ui, field_rect, theme);
        let field = ui::tooltip(field, tip, theme);
        if field.changed() {
            number = typed;
            return (number, NumberChange::Set);
        }
        let change = if track.drag_stopped() {
            NumberChange::Released
        } else if track.dragged() {
            NumberChange::Dragged
        } else if track.changed() {
            NumberChange::Set
        } else {
            NumberChange::None
        };
        (number, change)
    }

    /// A setting's keys as chips: a click on one changes it, its cross
    /// takes it away, + adds another.
    fn keybind_chips(
        &mut self,
        ui: &mut Ui,
        entry: &RiceEntry,
        value: &sue_rice::Keybinds,
        theme: &Theme,
    ) -> Option<Edit> {
        let path = entry.path().to_owned();
        let recording = self
            .recording
            .as_ref()
            .filter(|(known, _)| known == entry.path())
            .map(|(_, index)| *index);
        let mut edit = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme.space(Space::S2);
            for (index, chord) in value.chords().iter().enumerate() {
                let on = recording == Some(Some(index));
                let text = if on {
                    tr!("press-keys-ellipsis")
                } else {
                    chord.to_string()
                };
                let take = tr!("take-this-shortcut-away");
                let chip = ui::chip(("sue-chord", entry.path(), index), &text, on)
                    .removable(&take)
                    .show(ui, theme);
                if chip.removed {
                    let mut next = value.clone();
                    next.remove(index);
                    edit = Some(Edit::Set(path.clone(), RiceValue::Keybind(next)));
                } else {
                    let help = tr!("click-then-press-shortcut-put-here");
                    let tip = Tip::new(&text).help(&help);
                    if ui::tooltip(chip.response, &tip, theme).clicked() {
                        self.recording = Some((path.clone(), Some(index)));
                    }
                }
            }
            if value.is_empty() && recording.is_none() {
                words(ui, &tr!("none"), TextRole::Body, true, theme);
            }
            let adding = recording == Some(None);
            if adding {
                let _ = ui::chip(
                    ("sue-chord-new", entry.path()),
                    &tr!("press-keys-ellipsis"),
                    true,
                )
                .show(ui, theme);
            } else {
                let name = tr!("add-another-shortcut-as-many-as");
                if ui::icon_button(("sue-chord-add", entry.path()), Icon::Plus, &name)
                    .show(ui, theme)
                    .clicked()
                {
                    self.recording = Some((path.clone(), None));
                }
            }
        });
        if edit.is_some() {
            return edit;
        }
        let index = recording?;
        self.record_chord(ui, value, index)
            .map(|next| Edit::Set(path, RiceValue::Keybind(next)))
    }

    /// The next key press with its modifiers, as a chord put in place of
    /// chord `index` of `current` (or added when `None`): the chords that
    /// result.
    fn record_chord(
        &mut self,
        ui: &Ui,
        current: &sue_rice::Keybinds,
        index: Option<usize>,
    ) -> Option<sue_rice::Keybinds> {
        let (key, modifiers) = Recorder::of(ui.ctx()).take()?;
        self.recording = None;
        if key == egui::Key::Escape && modifiers.is_none() {
            return None;
        }
        let chord = sue_wm::shortcuts::chord_text(modifiers, key);
        match chord.parse::<Keybind>() {
            Ok(keybind) => {
                let mut next = current.clone();
                match index {
                    Some(index) => next.replace(index, keybind),
                    None => next.push(keybind),
                }
                Some(next)
            }
            Err(error) => {
                self.error = Some(error.to_string());
                None
            }
        }
    }

    fn param_row(&mut self, ui: &mut Ui, entry: &RiceEntry, cx: &mut AppletContext<'_>) {
        let theme = cx.theme.clone();
        let width = ui.available_width();
        let mut edit = None;
        let switch = matches!(entry.parameter(), RiceParameter::Bool { .. });
        // A slider needs a long track: where the room beside its name is
        // short (fingers, a narrow window), it goes under the name.
        let slider = matches!(
            entry.parameter(),
            RiceParameter::IntRange { .. } | RiceParameter::FloatRange { .. }
        ) && !cx.catalog.choices.contains_key(entry.path());
        let density = Density::of(ui);
        let beside = width * 0.5 - theme.space(Space::S5) - density.icon_button();
        let short = slider && beside < density.control_height() * 7.0;
        if (self.stacked || short) && !switch {
            // Narrow: the name and what it does, then the control under
            // them across the whole width.
            self.field = width;
            words(ui, &label_of(entry), TextRole::Body, false, &theme);
            if let Some(description) = description_of(entry) {
                words(ui, &description, TextRole::Caption, true, &theme);
            }
            ui.add_space(theme.space(Space::S2));
            ui.horizontal_wrapped(|ui| {
                ui.set_max_width(width);
                // Room for the reset button beside the control.
                self.field = (width - Density::of(ui).icon_button() - theme.space(Space::S3))
                    .max(Density::of(ui).control_height() * 3.0);
                edit = self.control(ui, entry, cx);
                if let Some(reset) = Self::reset_button(ui, entry, cx) {
                    edit = Some(reset);
                }
            });
        } else {
            self.side_by_side(ui, entry, width, &mut edit, cx);
        }
        ui.add_space(theme.space(Space::S2));
        let line = ui.available_rect_before_wrap();
        ui.painter()
            .hline(line.x_range(), line.top(), theme.hairline());
        ui.add_space(theme.space(Space::S3));
        if let Some(edit) = edit {
            self.apply(cx, edit);
        }
    }

    /// A row with the name and what it does at the left and the control at
    /// the right.
    fn side_by_side(
        &mut self,
        ui: &mut Ui,
        entry: &RiceEntry,
        width: f32,
        edit: &mut Option<Edit>,
        cx: &mut AppletContext<'_>,
    ) {
        let theme = cx.theme.clone();
        let density = Density::of(ui);
        let gap = theme.space(Space::S5);
        let label_width = if self.stacked {
            (width - density.icon_button() * 2.0).max(density.control_height() * 3.0)
        } else {
            (width * 0.5).max(theme.space(Space::S9) * 4.0)
        };
        // The control takes the rest of the row, less the reset button,
        // and no more than a comfortable field.
        self.field = (width - label_width - gap - density.icon_button()).clamp(
            density.control_height() * 3.0,
            density.control_height() * 10.0,
        );
        ui.horizontal(|ui| {
            ui.set_width(width);
            ui.vertical(|ui| {
                ui.set_width(label_width);
                words(ui, &label_of(entry), TextRole::Body, false, &theme);
                if let Some(description) = description_of(entry) {
                    words(ui, &description, TextRole::Caption, true, &theme);
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                *edit = self.control(ui, entry, cx);
                if let Some(reset) = Self::reset_button(ui, entry, cx) {
                    *edit = Some(reset);
                }
            });
        });
    }
}

include!("draw_page_rows.rs");

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
