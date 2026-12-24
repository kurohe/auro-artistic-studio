//! What an add-on is, and where it draws.

use egui::Ui;

use crate::{AddonCx, Host, START_ID};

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
