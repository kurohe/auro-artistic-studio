//! What an applet can ask the shell to do.

use super::*;

/// Something an applet asks the shell or the engine for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShellRequest {
    /// A message for the status bar.
    Notify(String),
    /// An error for the status bar.
    Fail(String),
    /// Read a file and open it in the studio or tool that takes it.
    OpenFile(PathBuf),
    /// An engine command such as `audio.start`, `file.open` or `rice.reload`.
    Command(String),
    /// Open Settings, optionally at a page.
    OpenSettings(Option<String>),
    /// Make a new file from an applet's template.
    Create {
        /// The applet.
        applet: AppletId,
        /// The template's key.
        key: String,
    },
    /// Open the command palette.
    Palette,
    /// Fill the page with a studio or tool.
    Open(AppletId),
    /// Go back to the Hub.
    Hub,
    /// Go to the Hub and show one of its places: a place an applet adds
    /// ([`SueApplet::hub_places`], by its [`HubPlace::id`]), or one of the
    /// Hub's own, such as `files`.
    HubPlace(String),
    /// Pin a studio or tool, so Sue opens straight into it at launch, or
    /// take the pin away (`None`: Sue opens on the Hub).
    Pin(Option<AppletId>),
    /// Ask for a file through the system's open or save dialog.
    PickFile(FilePick),
    /// The file a [`FilePick`] asked for.
    Picked {
        /// The request it answers.
        pick: FilePick,
        /// The chosen file (for a save, where to write it).
        path: PathBuf,
    },
    /// Show an applet's window (its `window_ui`) floating over the page.
    OpenWindow(AppletId),
    /// Run one of an applet's commands, as the palette does.
    AppletCommand {
        /// The applet.
        applet: AppletId,
        /// The command, e.g. `file.export.png`.
        command: String,
    },
    /// Open an entity in a studio or tool (it gets the entity through
    /// [`SueApplet::take_entity`] with the purpose `open`, then fills the
    /// page). How work moves between studios.
    OpenIn {
        /// The entity.
        entity: sue_core::EntityId,
        /// The studio or tool.
        applet: AppletId,
    },
    /// Hand an entity to an applet (`SueApplet::take_entity`), e.g. a
    /// picture to Sue Writer as a figure.
    SendEntity {
        /// Who gets it.
        to: AppletId,
        /// What it is for.
        purpose: String,
        /// The entity.
        entity: sue_core::EntityId,
    },
    /// Open the Sue menu.
    SueMenu,
    /// Set Sue's language: a language tag, or `system` for the system's.
    Language(String),
    /// Set the layout the whole app uses (`display.interface`): `auto`,
    /// `desktop`, `tablet` or `phone`.
    Interface(String),
    /// Keep the phone layout on a computer to a phone-wide column, or let
    /// it fill the window.
    PhoneFrame(bool),
    /// Hand a file to an applet, as if it had picked it.
    SendFile {
        /// Who gets it.
        to: AppletId,
        /// What it is for, e.g. `import`.
        purpose: String,
        /// The file or folder.
        path: PathBuf,
    },
    /// Close the floating window.
    CloseWindow,
    /// A file was written: say where, and show it in its folder on a click.
    Saved {
        /// The file.
        path: PathBuf,
        /// What it is, e.g. `JPEG XL, lossless, 1.2 MiB`.
        note: String,
    },
    /// Put a file first in the work Sue remembers (the Hub's lists and
    /// every Open Recent): it was opened, or `saved`.
    Remember {
        /// The file.
        path: PathBuf,
        /// `true` when it was saved, `false` when opened.
        saved: bool,
    },
    /// Forget a file in the work Sue remembers.
    Forget(PathBuf),
    /// Bring back work Sue kept by itself (an autosave, by its id) and open
    /// it in its studio.
    Recover(String),
    /// Throw away work Sue kept by itself (an autosave, by its id).
    Discard(String),
    /// Change the labels of the work Sue remembers (favorites, Work and
    /// the labels people add).
    Labels(crate::LabelEdit),
    /// Show one of an applet's views ([`SueApplet::view_ui`]) as a panel
    /// of the Hub's Home, which comes up to show it (the Hub holds eight;
    /// past that the first one is closed). Asking again for a view that
    /// is open changes its title.
    OpenView {
        /// The applet that draws it.
        applet: AppletId,
        /// Which of its views, in the applet's own words (such as
        /// `canvas:<entity id>`); stays the same while the window is open.
        view: String,
        /// The window's title, in the reader's language.
        title: String,
    },
    /// Close the window of one of an applet's views.
    CloseView {
        /// The applet that draws it.
        applet: AppletId,
        /// Which of its views.
        view: String,
    },
}
