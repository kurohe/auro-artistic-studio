//! The Hub: Sue's workspace, a set of places. A rail at the left holds
//! them (a tab bar at the bottom when the room is narrow): Home, Files,
//! then the places applets add through [`crate::SueApplet::hub_places`]
//! (Sue Paint's materials). Home has a card per studio, New and Open, the
//! work to jump back into (on a first run, kinds of work that start with
//! one click and what is good to know) and the buttons of Your work,
//! which open Files already sorted; Files is the shared browser of
//! [`crate::files`] over the work of every studio, kept work included.
//!
//! Layout by room, sizes by touch: under [`NARROW`] points the rail turns
//! into a tab bar and the cards into rows, on any device; a touch layout
//! makes every target finger sized. Hover and press fade on the riced
//! motion and snap when transitions are instant, so an idle Hub asks for
//! no frame.

mod board;
mod files;
mod home;
mod kit;
mod strip;

use std::path::PathBuf;

use egui::{Align, Layout, Rect, Ui, UiBuilder};
use sue_platform::FormFactor;
use sue_platform::time::Instant;

use super::{Shell, ShellIo, split};
use crate::files::{Browse, ProjectKey, ProjectsState, Thumbs};
use crate::icons::Icon;
use crate::ui::{Density, FocusScope, Roving, Space};
use crate::{AppletId, MenuBar, ShellRequest, Theme};

/// Narrower than this many points, the Hub lays out as on a phone: a tab
/// bar for the rail, rows for the cards.
pub const NARROW: f32 = 560.0;

/// The id of the Hub's Home place.
pub const HUB_HOME: &str = "home";

/// The rice key that keeps the order a person dragged the projects into
/// between runs.
pub const HUB_ORDER_KEY: &str = "display.hub_order";

pub use board::HUB_LAYOUT_KEY;

/// What Home's add-ons (`sue-addon`) are written against: this window's
/// theme, requests and icons. An add-on is `impl HubAddon<HubHost>`.
pub struct HubHost;

impl sue_addon::Host for HubHost {
    type Theme = Theme;
    type Request = ShellRequest;
    type Icon = Icon;

    fn command(name: &str) -> ShellRequest {
        ShellRequest::Command(name.to_owned())
    }
}

/// What a card or a row of the Hub's Files place does when clicked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HubRow {
    /// Open a recent file or a saved project in its studio or tool.
    Open(PathBuf),
    /// Bring back work Sue kept and open it in its studio.
    Recover(String),
    /// Throw kept work away (a first click asks, a second one does it).
    Discard(String),
}

/// A button of the Hub other than a studio's card (those are in
/// [`Shell::hub_boxes`]) and a file's card (in [`Shell::hub_rows`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HubButton {
    /// A place in the rail or the tab bar, by its id: [`HUB_HOME`] or an
    /// applet's.
    Place(String),
    /// New: a menu of every studio's kinds of work.
    New,
    /// Open: the system's open dialog.
    Open,
    /// A card of Jump back in, by its file.
    Jump(PathBuf),
    /// The search field of the top bar: the command palette.
    Search,
    /// The Transfers button of the top bar.
    Transfers,
    /// The Settings button of the top bar.
    Settings,
    /// The menu of the Files place: rebuild thumbnails, forget missing
    /// files, clear finished transfers.
    Upkeep,
}

/// What the Hub was asked to do this frame, done after drawing.
#[derive(Clone, Debug, PartialEq)]
enum HubAct {
    /// Go to a place.
    Place(String),
    /// Hand the engine a request.
    Request(Box<ShellRequest>),
    /// Open a file, or forget it with a word when it is gone.
    OpenFile(PathBuf),
}

impl HubAct {
    /// A request for the engine (boxed: a request is far larger than
    /// the other things the Hub does).
    fn request(request: ShellRequest) -> Self {
        Self::Request(Box::new(request))
    }
}

/// The Hub's state between frames.
pub(super) struct HubState {
    /// The Files place's browser: shelf, search, chips, sort and view.
    files: ProjectsState,
    /// Its shape and where it drew its cards.
    browse: Browse,
    /// The cards' pictures, made in the background.
    thumbs: Thumbs,
    /// The studios' own thumbnail makers were handed to [`Self::thumbs`].
    makers: bool,
    /// New's menu.
    new_menu: MenuBar,
    /// The Files place's menu.
    upkeep: MenuBar,
    /// The item whose details show, and whether its Remove asks again.
    details: Option<(ProjectKey, bool)>,
    /// The Transfers popup shows.
    transfers: bool,
    /// Where the last frame drew each button.
    pub(super) buttons: Vec<(HubButton, Rect)>,
    /// This frame's controls in reading order, for the arrow keys, and
    /// the one focus starts on.
    walk: Vec<egui::Response>,
    first: Option<egui::Response>,
    /// The arranged order of the projects was read from the rice.
    order_read: bool,
    /// Where each panel of Home sits.
    board: board::Board,
    /// The Home panel layout was read from the rice.
    board_read: bool,
    /// How far Home's strip of rows is scrolled down.
    board_scroll: f32,
    /// The strip of places started on the place shown, and the place it
    /// rests on (or springs to).
    strip_ready: bool,
    strip_focus: usize,
    /// The sideways wheel's turn so far, and whether it has moved a place
    /// and waits for the wheel to rest.
    wheel: f32,
    wheel_spent: bool,
    /// Add-ons taken from the registry: Start ones first, then windows.
    addons: Vec<Box<dyn sue_addon::HubAddon<HubHost>>>,
}

impl Default for HubState {
    fn default() -> Self {
        Self {
            files: ProjectsState::default(),
            browse: Browse::default(),
            thumbs: Thumbs::new(None),
            makers: false,
            new_menu: MenuBar::new(),
            upkeep: MenuBar::new(),
            details: None,
            transfers: false,
            buttons: Vec::new(),
            walk: Vec::new(),
            first: None,
            order_read: false,
            board: board::Board::default(),
            board_read: false,
            board_scroll: 0.0,
            strip_ready: false,
            strip_focus: 0,
            wheel: 0.0,
            wheel_spent: false,
            addons: Vec::new(),
        }
    }
}

/// A place of the rail: its id, its name, its icon, and the applet that
/// draws it (`None`: one of the Hub's own).
struct Place {
    id: String,
    label: String,
    icon: Icon,
    applet: Option<AppletId>,
}

impl Shell {
    /// The places of the rail: Home, Files, then every applet's.
    fn hub_places(io: &ShellIo<'_>) -> Vec<Place> {
        let mut places = vec![
            Place {
                id: HUB_HOME.to_owned(),
                label: tr!("hub-home"),
                icon: Icon::Home,
                applet: None,
            },
        ];
        for (manifest, applet) in io.applets.iter() {
            let _language = sue_lang::scope(&crate::applet_language(&io.world.rice, &manifest.id));
            for place in applet.hub_places() {
                if places.iter().any(|known| known.id == place.id) {
                    continue;
                }
                places.push(Place {
                    id: place.id,
                    label: place.label,
                    icon: place.icon,
                    applet: Some(manifest.id.clone()),
                });
            }
        }
        places
    }

    /// The place the Hub shows: the one asked for, if it exists, else
    /// Home.
    fn hub_current(&self, places: &[Place]) -> String {
        self.hub_place
            .as_ref()
            .filter(|asked| places.iter().any(|place| &place.id == *asked))
            .cloned()
            .unwrap_or_else(|| HUB_HOME.to_owned())
    }

    /// The Hub: the rail (or the tab bar) and the place chosen.
    #[allow(clippy::too_many_arguments, reason = "one frame of the Hub")]
    pub(super) fn hub_ui(
        &mut self,
        root: &mut Ui,
        area: Rect,
        io: &mut ShellIo<'_>,
        theme: &Theme,
        now: Instant,
        dt: f32,
    ) {
        if !self.hub.order_read {
            // What a person arranged by hand, kept between runs.
            let saved = io.world.rice.get_str(HUB_ORDER_KEY).unwrap_or("").to_owned();
            crate::files::read_order(&mut self.hub.files, &saved);
            self.hub.order_read = true;
        }
        self.hub.buttons.clear();
        self.hub.walk.clear();
        self.hub.first = None;
        if !self.hub.makers {
            for (manifest, applet) in io.applets.iter() {
                if let Some(maker) = applet.thumbnail() {
                    self.hub.thumbs.set_maker(manifest.id.clone(), maker);
                }
            }
            self.hub.makers = true;
        }
        // A page on its way in takes no clicks on the Hub under it.
        let live = self.page.is_none();
        let touch = self.form_factor() != FormFactor::Desktop;
        let narrow = area.width() < NARROW;
        let places = Self::hub_places(io);
        let current = self.hub_current(&places);
        // With a strip of places the page behind the tiles is the void,
        // as it is behind the views' tiles; a Hub of Home alone is one
        // surface.
        root.painter().rect_filled(
            area,
            0.0,
            if places.len() > 1 {
                theme.void
            } else {
                theme.surface(0)
            },
        );
        let mut ui = root.new_child(
            UiBuilder::new()
                .max_rect(area)
                .id_salt("sue-hub")
                .layout(Layout::top_down(Align::Min)),
        );
        ui.set_clip_rect(area);
        if !live {
            ui.disable();
        }
        let density = if touch {
            Density::Touch
        } else {
            Density::Regular
        };
        let mut acts = Vec::new();
        density.scope(&mut ui, |ui| {
            let items: Vec<(String, String, Icon)> = places
                .iter()
                .map(|place| (place.id.clone(), place.label.clone(), place.icon))
                .collect();
            // Home alone needs no rail: its page takes the whole Hub.
            let rail = items.len() > 1;
            let (nav, pane) = if rail {
                kit::split_area(area, narrow, density, theme)
            } else {
                (Rect::from_min_size(area.min, egui::Vec2::ZERO), area)
            };
            let (clicked, rects) = if rail {
                kit::places(ui, nav, &items, &current, narrow, theme)
            } else {
                (None, Vec::new())
            };
            for (id, response) in rects {
                if id == current {
                    self.hub.first = Some(response.clone());
                }
                self.hub.buttons.push((HubButton::Place(id), response.rect));
                self.hub.walk.push(response);
            }
            if let Some(id) = clicked {
                acts.push(HubAct::Place(id));
            }
            if places.len() < 2 {
                // Home alone: its page takes the whole Hub.
                let mut pane_ui = ui.new_child(
                    UiBuilder::new()
                        .max_rect(pane)
                        .id_salt(("sue-hub-place", current.as_str()))
                        .layout(Layout::top_down(Align::Min)),
                );
                pane_ui.set_clip_rect(pane.intersect(area));
                let view = self.view(now, dt);
                self.home_ui(
                    &mut pane_ui,
                    pane,
                    io,
                    theme,
                    view,
                    narrow,
                    narrow || touch,
                    &mut acts,
                );
            } else {
                // The places are tiles of a strip, as the views are.
                let index = places
                    .iter()
                    .position(|place| place.id == current)
                    .unwrap_or(0);
                self.hub_strip_ui(
                    ui, pane, &places, index, io, theme, now, dt, narrow, touch, density,
                    &mut acts,
                );
            }
        });
        // The keyboard: Tab is the command palette's, so the arrow keys
        // walk the Hub's controls in reading order, starting on the place
        // shown; Enter or Space uses the one that has focus.
        if live {
            let mut scope = FocusScope::new("sue-hub").roving(Roving::Both);
            let first = self.hub.first.take();
            for response in self.hub.walk.drain(..) {
                if first.as_ref().is_some_and(|first| first.id == response.id) {
                    scope.add_initial(&response);
                } else {
                    scope.add(&response);
                }
            }
            scope.finish(root.ctx());
        }
        if self.hub.thumbs.poll() {
            root.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
        if self.hub.transfers {
            let view = self.view(now, dt);
            let (_, mut cx) = split(io, theme, view);
            let full = narrow || touch;
            if crate::files::transfers_popup(full, root.ctx(), &mut cx, theme)
                == crate::start::PopupOutcome::Closed
            {
                self.hub.transfers = false;
            }
        }
        if live {
            for act in acts {
                self.hub_act(act, io);
            }
        }
    }

    /// Does what the Hub was asked to.
    fn hub_act(&mut self, act: HubAct, io: &mut ShellIo<'_>) {
        match act {
            HubAct::Place(id) => {
                self.discard_armed = None;
                self.hub_place = (id != HUB_HOME).then_some(id);
            }
            HubAct::Request(request) => io.requests.push(*request),
            HubAct::OpenFile(path) => {
                self.discard_armed = None;
                if sue_platform::fs::exists(&path) {
                    io.requests.push(ShellRequest::OpenFile(path));
                } else {
                    self.notify(tr!("hub-file-gone", path = path.display()), true);
                    io.requests.push(ShellRequest::Forget(path));
                }
            }
        }
        self.touch();
    }

    /// `true` while the Hub's thumbnails are still being made (it takes
    /// in those that are done).
    pub fn hub_working(&mut self) -> bool {
        self.hub.thumbs.poll()
    }

    /// Opens the Transfers popup over the Hub.
    pub(super) fn hub_transfers(&mut self) {
        self.hub.transfers = true;
        self.touch();
    }

    /// The margin around the Hub's places: roomy on a wide screen, tight
    /// on a narrow one.
    fn hub_margin(narrow: bool, theme: &Theme) -> f32 {
        theme.space(if narrow { Space::S6 } else { Space::S9 })
    }
}
