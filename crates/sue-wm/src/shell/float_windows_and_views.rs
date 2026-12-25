//! The window that floats over the page (Settings and the like), the
//! wallpaper behind the main interface, and the applets' views, which are
//! panels of the Hub's Home (`hub/board.rs` draws them).
//!
//! On a computer and a tablet the floating window is Sue's dialog host,
//! sized to the screen and how the tablet is held; a view
//! ([`ShellRequest::OpenView`](crate::ShellRequest::OpenView)) comes up on the
//! Hub, docked there like its other panels. No view leaves the main window.

use egui::{Align, Layout, Rect, Sense, Ui, UiBuilder, pos2, vec2};
use sue_platform::time::Instant;
use sue_platform::FormFactor;

use super::{Shell, ShellIo, split};
use crate::ui::{Answer, Density, Dialog, Space};
use crate::{AppletId, Theme};

impl Shell {
    #[allow(clippy::too_many_arguments, reason = "a window over the screen")]
    pub(super) fn window_ui(
        &mut self,
        ctx: &egui::Context,
        screen: Rect,
        io: &mut ShellIo<'_>,
        theme: &Theme,
        now: Instant,
        dt: f32,
    ) {
        let Some(id) = self.window.clone() else {
            return;
        };
        // Sized by the screen's real size and shape, clear of notches.
        let form = self.form_factor();
        let insets = self.safe_area;
        let area = Rect::from_min_max(
            pos2(screen.left() + insets.left, screen.top() + insets.top),
            pos2(
                screen.right() - insets.right,
                screen.bottom() - insets.bottom,
            ),
        );
        // Every window of Sue's own keeps the main interface's padding from
        // the screen's edge.
        let area = area.shrink(theme.space(Space::S7));
        let sheet = crate::sheet_rect(form, area);
        let name = io
            .applets
            .manifest(&id)
            .map(|manifest| manifest.title())
            .unwrap_or_default();
        self.dialog_window_ui(ctx, sheet, form, &id, &name, io, theme, now, dt);
    }

    /// The window in the dialog host: its title and close button, the
    /// applet's body below; Escape, the close button and a click beside
    /// it close it. Once closing, it is gone at once.
    #[allow(clippy::too_many_arguments, reason = "a window over the screen")]
    fn dialog_window_ui(
        &mut self,
        ctx: &egui::Context,
        sheet: Rect,
        form: FormFactor,
        id: &AppletId,
        name: &str,
        io: &mut ShellIo<'_>,
        theme: &Theme,
        now: Instant,
        dt: f32,
    ) {
        if self.window_appear.target() <= 0.0 {
            return;
        }
        // The host draws a header (a title and the close button in a row
        // of its own), a margin under the body and its outline; the body
        // takes the rest of the sheet.
        let density = if form == FormFactor::Desktop {
            Density::Regular
        } else {
            Density::Touch
        };
        let chrome = theme.space(Space::S4) * 2.0
            + density.icon_button()
            + theme.dialog_margin()
            + theme.hairline().width * 2.0;
        let body_height = (sheet.height() - chrome).max(0.0);
        let view = self.view(now, dt);
        let mut dialog = Dialog::new(("sue-window", id.as_str()), name, theme)
            .width(sheet.width())
            .scrim_cancels()
            .enter_is_the_bodys();
        if form == FormFactor::Desktop {
            // Moved by its header, sized from its corner, as any window.
            dialog = dialog.resizable();
        }
        let body_height = dialog.sized_body_height(ctx).unwrap_or(body_height);
        let shown = dialog.height(body_height).show(ctx, |ui| {
            // The applet lays out its own body in the room it has, a
            // hair short of it so the host's scroll area never needs
            // its bar: only the applet's own lists scroll.
            let size = vec2(ui.available_width(), (body_height - 1.0).max(0.0));
            let (body, _) = ui.allocate_exact_size(size, Sense::hover());
            let mut body_ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(body)
                    .id_salt(("sue-window-body", id.as_str()))
                    .layout(Layout::top_down(Align::Min)),
            );
            body_ui.set_clip_rect(body.intersect(ui.clip_rect()));
            let _language = sue_lang::scope(&crate::applet_language(&io.world.rice, id));
            let (applets, mut cx) = split(io, theme, view);
            if let Some(applet) = applets.get_mut(id) {
                applet.window_ui(&mut body_ui, &mut cx);
            }
        });
        self.window_rect = shown.rect;
        if shown.answer == Some(Answer::Cancel) {
            self.close_window();
        }
    }
}

// ----- Windows of their own ----------------------------------------------
//
// This shell keeps every view in the main window (see the module docs),
// so it asks the host for no windows.

impl Shell {
    /// What the system allows; unused, as no view leaves the main window.
    pub fn set_window_support(&mut self, _support: sue_platform::WindowSupport) {}

    /// The windows wanted besides the main one: none.
    #[must_use]
    pub fn os_windows(&self) -> Vec<sue_platform::WindowSpec> {
        Vec::new()
    }

    /// Draws the window of the view `key`; there are no such windows.
    pub fn view_window_ui(
        &mut self,
        _key: &str,
        _ui: &mut Ui,
        _io: &mut ShellIo<'_>,
        _now: Instant,
    ) {
    }
}

// ----- Views ------------------------------------------------------------------

/// How many views the Hub holds at once, one dock panel each.
pub(super) const MAX_VIEWS: usize = 32;

/// One of an applet's views, a panel of the Hub's Home
/// ([`ShellRequest::OpenView`](crate::ShellRequest::OpenView)).
#[derive(Clone, Debug)]
pub(super) struct View {
    pub(super) applet: AppletId,
    pub(super) view: String,
    pub(super) title: String,
}

impl View {
    pub(super) fn key(&self) -> String {
        view_key(&self.applet, &self.view)
    }
}

/// Where the main interface (the Hub, or the page over it) is: the page less
/// the padding at its sides and bottom, with the wallpaper showing in it. It
/// meets the top bar.
pub(super) fn main_tile(page: Rect) -> Rect {
    // 1% of the page's shorter side; with the dock's own group inset the
    // visible edge comes to about 1% of a desktop window's width.
    let pad = (page.width().min(page.height()) * 0.01).max(2.0);
    Rect::from_min_size(
        pos2(page.left() + pad, page.top()),
        vec2((page.width() - 2.0 * pad).max(1.0), (page.height() - pad).max(1.0)),
    )
}

/// The key of view `view` of `applet`: names its window while it is open.
#[must_use]
pub fn view_key(applet: &AppletId, view: &str) -> String {
    format!("{}/{view}", applet.as_str())
}

impl Shell {
    /// Opens view `view` of `applet` in the first free place of the Hub's
    /// Home, which comes up to show it, or, when it is open, takes the title.
    pub fn open_view(&mut self, applet: AppletId, view: &str, title: &str) {
        let key = view_key(&applet, view);
        if let Some(open) = self.views.iter_mut().flatten().find(|open| open.key() == key) {
            title.clone_into(&mut open.title);
        } else if let Some(free) = self.views.iter_mut().find(|place| place.is_none()) {
            *free = Some(View {
                applet,
                view: view.to_owned(),
                title: title.to_owned(),
            });
        }
        self.hub_place = None;
        self.hub();
    }

    /// Closes the view named `key` and tells its applet.
    pub fn close_view(&mut self, key: &str, io: &mut ShellIo<'_>, now: Instant) {
        let Some(gone) = self
            .views
            .iter_mut()
            .find(|place| place.as_ref().is_some_and(|open| open.key() == key))
            .and_then(Option::take)
        else {
            return;
        };
        let theme = self.theme.clone();
        let view = self.view(now, 0.0);
        let _language = sue_lang::scope(&crate::applet_language(&io.world.rice, &gone.applet));
        let (applets, mut cx) = split(io, &theme, view);
        if let Some(applet) = applets.get_mut(&gone.applet) {
            applet.view_closed(&gone.view, &mut cx);
        }
        self.touch();
    }

    /// The keys of the views open, by their places.
    #[must_use]
    pub fn views(&self) -> Vec<String> {
        self.views.iter().flatten().map(View::key).collect()
    }

    /// Paints what is behind the tiles over the page: the plain surface,
    /// then the Background add-ons (a wallpaper) over it.
    pub(super) fn wallpaper_ui(&mut self, root: &mut Ui, page: Rect, io: &mut ShellIo<'_>, theme: &Theme) {
        root.painter()
            .with_clip_rect(page)
            .rect_filled(page, 0.0, theme.surface(0));
        self.background_ui(root, page, io, theme);
    }

}

