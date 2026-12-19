//! Hub add-ons: your own Rust code for Home.
//!
//! An add-on is a small type that implements [`HubAddon`]. It either adds
//! buttons to the Start panel (the merged Welcome, New and Open panel) or
//! becomes a window of its own: a dockable panel on Home that tabs, resizes
//! and keeps its place like every other panel.
//!
//! Register one with [`register`] before the window opens. In the `sue`
//! program, drop a `.rs` file into `bins/sue/addons/`; the build finds it
//! and calls its `register` function (see `bins/sue/addons/README.md`).
//! Registering an add-on whose id is `start` replaces the built-in Start
//! panel, so the whole welcome area can be yours.

use std::sync::Mutex;

use egui::Ui;

use crate::icons::Icon;
use crate::{ShellRequest, Theme};

/// How many window add-ons Home can hold (more are ignored).
pub const MAX_WINDOWS: usize = 8;

/// The id of the built-in Start panel. An add-on with this id replaces it.
pub const START_ID: &str = "start";

/// Where an add-on draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddonPlace {
    /// In the Start panel, after Welcome, New and Open.
    Start,
    /// In a dockable window of its own on Home.
    Window,
    /// It is the Start panel itself (Welcome, New and Open): while one is
    /// ready, the built-in Start is not drawn.
    StartPanel,
    /// Not drawn anywhere yet (an external script still compiling).
    Hidden,
}

/// A button Sue itself has behavior for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellButton {
    /// New: Sue shows its menu of every studio's kinds of work under it.
    New,
    /// Open: the system's open dialog.
    Open,
}

/// What an add-on can use while it draws, and how it asks Sue for things.
pub struct AddonCx<'a> {
    /// The colors, fonts and spacing of the window.
    pub theme: &'a Theme,
    requests: Vec<ShellRequest>,
    buttons: Vec<(ShellButton, egui::Response)>,
}

impl<'a> AddonCx<'a> {
    pub(crate) fn new(theme: &'a Theme) -> Self {
        Self {
            theme,
            requests: Vec::new(),
            buttons: Vec::new(),
        }
    }

    /// Asks Sue for something (open a studio, run a command, ...).
    pub fn request(&mut self, request: ShellRequest) {
        self.requests.push(request);
    }

    /// Runs a Sue command by its name, such as `file.open`.
    pub fn command(&mut self, name: &str) {
        self.requests.push(ShellRequest::Command(name.to_owned()));
    }

    /// Tells Sue that `response` is its `button` (so Sue adds the menu,
    /// the keyboard walk and the guide's pointer to it).
    pub fn shell_button(&mut self, button: ShellButton, response: egui::Response) {
        self.buttons.push((button, response));
    }

    #[allow(clippy::type_complexity, reason = "what one frame of an add-on asked")]
    pub(crate) fn take(self) -> (Vec<ShellRequest>, Vec<(ShellButton, egui::Response)>) {
        (self.requests, self.buttons)
    }

    /// An add-on that is the Start panel.
    pub(crate) fn is_start_panel(addon: &dyn HubAddon) -> bool {
        addon.place() == AddonPlace::StartPanel || addon.id() == START_ID
    }
}

/// A piece of your own code on Sue's Home.
pub trait HubAddon: Send {
    /// A name that never changes, for saved layouts. `start` replaces the
    /// built-in Start panel.
    fn id(&self) -> &str;

    /// What the window's tab shows.
    fn title(&self) -> String;

    /// The icon of the tab.
    fn icon(&self) -> Icon {
        Icon::Plus
    }

    /// Where it draws.
    fn place(&self) -> AddonPlace {
        AddonPlace::Window
    }

    /// Draws it, once a frame.
    fn ui(&mut self, ui: &mut Ui, cx: &mut AddonCx<'_>);

    /// Called once a frame whether or not it is drawn, for an add-on that
    /// works in the background. Returns whether it wants frames soon.
    fn poll(&mut self) -> bool {
        false
    }
}

static PENDING: Mutex<Vec<Box<dyn HubAddon>>> = Mutex::new(Vec::new());

/// Adds an add-on. Call this before the window opens; a second add-on with
/// the same id replaces the first.
pub fn register(addon: Box<dyn HubAddon>) {
    if let Ok(mut list) = PENDING.lock() {
        list.retain(|old| old.id() != addon.id());
        list.push(addon);
    }
}

/// Takes what was registered since the last call.
pub(crate) fn take_registered() -> Vec<Box<dyn HubAddon>> {
    PENDING
        .lock()
        .map(|mut list| std::mem::take(&mut *list))
        .unwrap_or_default()
}
