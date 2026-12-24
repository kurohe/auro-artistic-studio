//! What an add-on can ask for while it draws.

use crate::Host;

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
