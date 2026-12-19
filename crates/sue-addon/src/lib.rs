//! Add-ons for Sue's Home: your own Rust code, built into the program.
//!
//! An add-on is a small type that implements [`HubAddon`]. It either adds
//! buttons to the Start panel (the merged Welcome, New and Open panel) or
//! becomes a window of its own: a dockable panel on Home that tabs,
//! resizes and keeps its place like every other panel.
//!
//! This crate is only the interface: it does not know Sue's window. The
//! window names its own theme, requests and icons by implementing [`Host`]
//! (`sue_wm::HubHost`), and an add-on is written for that host:
//! `impl HubAddon<sue_wm::HubHost> for MyAddon`.
//!
//! Register one with [`register`] before the window opens. In the `sue`
//! program, drop a `.rs` file into `bins/sue/addons/`; the build finds it
//! and calls its `register` function (see `bins/sue/addons/README.md`).
//! An add-on that is the Start panel ([`AddonPlace::StartPanel`], or the id
//! [`START_ID`]) replaces the whole Start panel, so the welcome area can be
//! yours.

use std::any::Any;
use std::sync::Mutex;

use egui::Ui;

/// How many window add-ons Home can hold (more are ignored).
pub const MAX_WINDOWS: usize = 8;

/// The id of the Start panel. An add-on with this id is the Start panel.
pub const START_ID: &str = "start";

/// What the window that shows add-ons is made of: the types an add-on
/// meets there.
pub trait Host: 'static {
    /// The colors, fonts and spacing of the window.
    type Theme;
    /// What an add-on can ask the window to do.
    type Request;
    /// The icon of a window's tab.
    type Icon;
    /// What a command given by name (`file.open`) turns into.
    fn command(name: &str) -> Self::Request;
}

/// Where an add-on draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddonPlace {
    /// In the Start panel, after Welcome, New and Open.
    Start,
    /// In a dockable window of its own on Home.
    Window,
    /// Behind the windows: it paints the whole page, before the Hub and
    /// the windows, and is not a window or a button. A wallpaper.
    Background,
    /// It is the Start panel itself (Welcome, New and Open): while one is
    /// there, no other Start panel is drawn.
    StartPanel,
}

/// A button the window itself has behavior for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellButton {
    /// New: the window shows its menu of every studio's kinds of work
    /// under it.
    New,
    /// Open: the system's open dialog.
    Open,
}

/// What an add-on can use while it draws, and how it asks the window for
/// things.
pub struct AddonCx<'a, H: Host> {
    /// The colors, fonts and spacing of the window.
    pub theme: &'a H::Theme,
    requests: Vec<H::Request>,
    buttons: Vec<(ShellButton, egui::Response)>,
}

impl<'a, H: Host> AddonCx<'a, H> {
    /// A context for one frame of one add-on (the window makes these).
    #[must_use]
    pub fn new(theme: &'a H::Theme) -> Self {
        Self {
            theme,
            requests: Vec::new(),
            buttons: Vec::new(),
        }
    }

    /// Asks the window for something (open a studio, ...).
    pub fn request(&mut self, request: H::Request) {
        self.requests.push(request);
    }

    /// Runs a command by its name, such as `file.open`.
    pub fn command(&mut self, name: &str) {
        self.requests.push(H::command(name));
    }

    /// Tells the window that `response` is its `button` (so it adds the
    /// menu, the keyboard walk and the guide's pointer to it).
    pub fn shell_button(&mut self, button: ShellButton, response: egui::Response) {
        self.buttons.push((button, response));
    }

    /// What the add-on asked this frame (the window calls this).
    #[must_use]
    pub fn take(self) -> Asked<H> {
        Asked {
            requests: self.requests,
            buttons: self.buttons,
        }
    }
}

/// What an add-on asked for during one frame.
pub struct Asked<H: Host> {
    /// Requests, in the order asked (commands included).
    pub requests: Vec<H::Request>,
    /// Buttons the window has behavior for.
    pub buttons: Vec<(ShellButton, egui::Response)>,
}

/// A piece of your own code on Sue's Home.
pub trait HubAddon<H: Host>: Send {
    /// A name that never changes, for saved layouts.
    fn id(&self) -> &str;

    /// What the window's tab shows.
    fn title(&self) -> String;

    /// The icon of the tab; none draws the window's default.
    fn icon(&self) -> Option<H::Icon> {
        None
    }

    /// Where it draws.
    fn place(&self) -> AddonPlace {
        AddonPlace::Window
    }

    /// Draws it, once a frame.
    fn ui(&mut self, ui: &mut Ui, cx: &mut AddonCx<'_, H>);

    /// Called once a frame whether or not it is drawn, for an add-on that
    /// works in the background. Returns whether it wants frames soon.
    fn poll(&mut self) -> bool {
        false
    }
}

/// Whether `addon` is the Start panel.
#[must_use]
pub fn is_start_panel<H: Host>(addon: &dyn HubAddon<H>) -> bool {
    addon.place() == AddonPlace::StartPanel || addon.id() == START_ID
}

/// What was registered and not yet taken, for every kind of window. Each is
/// a `Box<dyn HubAddon<H>>` kept as `Any`, since a static cannot be generic.
static PENDING: Mutex<Vec<Box<dyn Any + Send>>> = Mutex::new(Vec::new());

/// Adds an add-on. Call this before the window opens; a second add-on with
/// the same id replaces the first.
pub fn register<H: Host>(addon: Box<dyn HubAddon<H>>) {
    if let Ok(mut list) = PENDING.lock() {
        list.retain(|old| {
            old.downcast_ref::<Box<dyn HubAddon<H>>>()
                .is_none_or(|old| old.id() != addon.id())
        });
        list.push(Box::new(addon));
    }
}

/// Takes what was registered for window kind `H` since the last call.
#[must_use]
pub fn take_registered<H: Host>() -> Vec<Box<dyn HubAddon<H>>> {
    let Ok(mut list) = PENDING.lock() else {
        return Vec::new();
    };
    let mut mine = Vec::new();
    let mut others = Vec::new();
    for item in std::mem::take(&mut *list) {
        match item.downcast::<Box<dyn HubAddon<H>>>() {
            Ok(addon) => mine.push(*addon),
            Err(other) => others.push(other),
        }
    }
    *list = others;
    mine
}

#[cfg(test)]
mod tests {
    use super::*;

    struct One;
    struct Two;

    impl Host for One {
        type Theme = u8;
        type Request = String;
        type Icon = char;
        fn command(name: &str) -> String {
            format!("run {name}")
        }
    }

    impl Host for Two {
        type Theme = ();
        type Request = ();
        type Icon = ();
        fn command(_name: &str) {}
    }

    struct Note(&'static str, AddonPlace);

    impl HubAddon<One> for Note {
        fn id(&self) -> &str {
            self.0
        }
        fn title(&self) -> String {
            self.0.to_owned()
        }
        fn place(&self) -> AddonPlace {
            self.1
        }
        fn ui(&mut self, _ui: &mut Ui, _cx: &mut AddonCx<'_, One>) {}
    }

    impl HubAddon<Two> for Note {
        fn id(&self) -> &str {
            self.0
        }
        fn title(&self) -> String {
            self.0.to_owned()
        }
        fn ui(&mut self, _ui: &mut Ui, _cx: &mut AddonCx<'_, Two>) {}
    }

    #[test]
    fn registered_add_ons_are_taken_once_per_kind_of_window() {
        register::<One>(Box::new(Note("a", AddonPlace::Window)));
        register::<Two>(Box::new(Note("b", AddonPlace::Window)));
        register::<One>(Box::new(Note("a", AddonPlace::Start)));
        let ones = take_registered::<One>();
        assert_eq!(ones.len(), 1, "the second `a` replaced the first");
        assert_eq!(ones[0].place(), AddonPlace::Start);
        assert!(take_registered::<One>().is_empty());
        assert_eq!(take_registered::<Two>().len(), 1, "the other window kept its own");
    }

    #[test]
    fn the_start_panel_is_found_by_place_or_id() {
        assert!(is_start_panel::<One>(&Note("x", AddonPlace::StartPanel)));
        assert!(is_start_panel::<One>(&Note(START_ID, AddonPlace::Window)));
        assert!(!is_start_panel::<One>(&Note("x", AddonPlace::Window)));
    }

    #[test]
    fn commands_become_the_hosts_requests() {
        let theme = 3_u8;
        let mut cx = AddonCx::<One>::new(&theme);
        cx.command("file.open");
        cx.request("other".to_owned());
        let asked = cx.take();
        assert_eq!(asked.requests, ["run file.open", "other"]);
    }
}
