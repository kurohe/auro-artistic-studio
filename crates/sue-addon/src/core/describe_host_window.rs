//! What a window gives its add-ons.

use egui::{Color32, FontId, Response, Ui};

use crate::ShellButton;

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

/// A window that can show the add-ons of this crate. They draw with these
/// alone, so a new add-on needs nothing new from the window.
pub trait WindowHost: Host {
    /// The home icon.
    fn home_icon() -> Self::Icon;
    /// The color of plain words.
    fn text_color(theme: &Self::Theme) -> Color32;
    /// The font of a title.
    fn title_font(theme: &Self::Theme) -> FontId;
    /// The height of a row holding a title and buttons.
    fn row_height(ui: &Ui, theme: &Self::Theme) -> f32;
    /// The space between buttons.
    fn button_gap(theme: &Self::Theme) -> f32;
    /// Draws the window's own `button`.
    fn draw_button(ui: &mut Ui, theme: &Self::Theme, button: ShellButton) -> Response;
}
