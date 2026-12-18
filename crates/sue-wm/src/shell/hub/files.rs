//! The Hub's Files place: the shared browser over the work of every
//! studio, its details popup, and the menu of upkeep that came from Sue
//! Paint's launcher (rebuild thumbnails, forget missing files, clear
//! finished transfers).

use egui::Ui;
use sue_rice::RiceValue;

use super::{HubAct, HubButton, HubRow};
use crate::files::{Event, Item, ProjectKey, Spot, Studio, Type};
use crate::icons::Icon;
use crate::{AppletRole, ItemState, MenuItem, ShellRequest, ShellView, Theme};

use super::super::{Shell, ShellIo, split};

/// The upkeep menu's commands.
const REBUILD: &str = "hub-upkeep:thumbnails";
const FORGET: &str = "hub-upkeep:missing";
const CLEAR: &str = "hub-upkeep:transfers";

/// Every studio (and tool that fills the page) whose work the Hub lists:
/// a file belongs to the studio it was last worked on in.
pub(super) fn studios<'a>(io: &ShellIo<'_>) -> Vec<Studio<'a>> {
    io.applets
        .manifests()
        .filter(|manifest| manifest.role == AppletRole::Studio || manifest.role.is_page())
        .map(|manifest| {
            let _language = sue_lang::scope(&crate::applet_language(&io.world.rice, &manifest.id));
            Studio {
                id: manifest.id.clone(),
                name: manifest.title(),
                opens: None,
            }
        })
        .collect()
}

/// The work that is gone from disk: every remembered file (not kept work)
/// whose file is missing.
pub(super) fn missing(items: &[Item]) -> Vec<Item> {
    items
        .iter()
        .filter(|item| item.kind != Type::Unsaved && !sue_platform::fs::exists(&item.path))
        .cloned()
        .collect()
}

/// The Files place's menu.
fn upkeep_items() -> [MenuItem; 3] {
    [
        MenuItem::action(tr!("hub-rebuild-thumbnails"), REBUILD),
        MenuItem::action(tr!("hub-forget-missing"), FORGET),
        MenuItem::action(tr!("start-clear-completed"), CLEAR),
    ]
}

impl Shell {
    /// Runs the entry of the Files place's menu that reads `label`, as a
    /// click on it does (scripted runs and tests). Returns `false` when
    /// the menu has no such entry.
    pub fn hub_files_menu_pick(&mut self, label: &str, io: &mut ShellIo<'_>) -> bool {
        let command = upkeep_items().into_iter().find_map(|item| match item {
            MenuItem::Action {
                label: name,
                command,
                ..
            } if name == label => Some(command),
            _ => None,
        });
        match command {
            Some(command) => {
                self.hub_upkeep(&command, io);
                true
            }
            None => false,
        }
    }

    /// Jump Back In's top: the search field and the upkeep menu at its
    /// right. The panel's header already says its name.
    pub(super) fn jump_back_in_ui(
        &mut self,
        ui: &mut Ui,
        width: f32,
        io: &mut ShellIo<'_>,
        theme: &Theme,
    ) {
        let side = crate::ui::Density::of(ui).icon_button();
        let gap = ui.spacing().item_spacing.x;
        let mut more = None;
        ui.horizontal(|ui| {
            crate::files::search(
                ui,
                (width - side - gap).max(60.0),
                &mut self.hub.files,
                Some(tr!("hub-search-files")),
                theme,
            );
            more = Some(
                crate::ui::icon_button("sue-hub-upkeep", Icon::More, &tr!("hub-upkeep"))
                    .quiet()
                    .show(ui, theme),
            );
        });
        let Some(more) = more else { return };
        self.hub.buttons.push((HubButton::Upkeep, more.rect));
        self.hub.walk.push(more.clone());
        let items = upkeep_items();
        let picked = self.hub.upkeep.dropdown(
            ui,
            more.rect,
            more.clicked(),
            &items,
            &|_| ItemState::on(),
            theme,
        );
        if let Some(command) = picked {
            self.hub_upkeep(&command, io);
        }
    }

    /// The most recent work, as cards that move. They draw straight into
    /// `ui`, so the panel scrolls them.
    #[allow(clippy::too_many_arguments, reason = "one panel of Home")]
    pub(super) fn feed_ui(
        &mut self,
        ui: &mut Ui,
        io: &mut ShellIo<'_>,
        theme: &Theme,
        view: ShellView,
        full: bool,
        acts: &mut Vec<HubAct>,
    ) {
        let studios = studios(io);
        let arranged = (self.hub.files.order.clone(), self.hub.files.sort);
        self.hub.browse.discard_armed = self.discard_armed.take();
        let events = {
            let (_, mut cx) = split(io, theme, view.clone());
            crate::files::feed(
                ui,
                (&mut self.hub.files, &mut self.hub.browse),
                &mut self.hub.thumbs,
                &studios,
                &mut cx,
                theme,
            )
        };
        self.discard_armed = self.hub.browse.discard_armed.take();
        // A card moved (or the sort changed to or from the arranged order):
        // kept for the next run. Not an edit of anyone's: no undo step.
        if (self.hub.files.order.clone(), self.hub.files.sort) != arranged
            && (!self.hub.files.order.is_empty() || !arranged.0.is_empty())
        {
            let text = crate::files::order_text(&self.hub.files);
            let _ = io.world.rice.set(super::HUB_ORDER_KEY, RiceValue::Text(text));
        }
        self.files_done(ui, events, &studios, io, theme, view, full, acts);
    }

    /// What the Files cards drew and asked for, once they are drawn: their
    /// spots for the keyboard and the tests, their events, and the details
    /// popup over the page. `full` shows popups as sheets.
    #[allow(clippy::too_many_arguments, reason = "one step of the Files cards")]
    fn files_done(
        &mut self,
        ui: &mut Ui,
        events: Vec<Event>,
        studios: &[Studio<'_>],
        io: &mut ShellIo<'_>,
        theme: &Theme,
        view: ShellView,
        full: bool,
        acts: &mut Vec<HubAct>,
    ) {
        // The arrow keys walk on from the menu to the cards.
        self.hub.walk.append(&mut self.hub.browse.focus);
        for (spot, rect) in &self.hub.browse.drawn {
            let row = match spot {
                Spot::Card(ProjectKey::File(path)) => HubRow::Open(path.clone()),
                Spot::Card(ProjectKey::Kept(id)) | Spot::Recover(id) => HubRow::Recover(id.clone()),
                Spot::Discard(id) => HubRow::Discard(id.clone()),
            };
            self.hub_rows.push((row, *rect));
        }
        for event in events {
            match event {
                Event::Open(item) => match item.key {
                    ProjectKey::Kept(id) => {
                        acts.push(HubAct::request(ShellRequest::Recover(id)));
                    }
                    ProjectKey::File(path) => acts.push(HubAct::OpenFile(path)),
                },
                Event::Details(key) => self.hub.details = Some((key, false)),
            }
        }

        // What an item is, over the page.
        if let Some((key, mut armed)) = self.hub.details.take() {
            let all = crate::files::items(io.work, studios);
            if let Some(item) = all.into_iter().find(|item| item.key == key) {
                let (_, mut cx) = split(io, theme, view.clone());
                let (outcome, open) = crate::files::project_popup(
                    ui.ctx(),
                    full,
                    &item,
                    &mut self.hub.thumbs,
                    &mut armed,
                    studios,
                    &mut cx,
                    theme,
                );
                if open {
                    acts.push(HubAct::request(match item.key {
                        ProjectKey::Kept(id) => ShellRequest::Recover(id),
                        ProjectKey::File(path) => ShellRequest::OpenFile(path),
                    }));
                }
                if outcome != crate::start::PopupOutcome::Closed {
                    self.hub.details = Some((key, armed));
                }
            }
        }
    }

    /// Runs an entry of the Files place's menu.
    fn hub_upkeep(&mut self, command: &str, io: &mut ShellIo<'_>) {
        match command {
            REBUILD => {
                self.hub.thumbs.clear();
                self.notify(tr!("hub-thumbnails-rebuilt"), false);
            }
            FORGET => {
                let studios = studios(io);
                let gone = missing(&crate::files::items(io.work, &studios));
                for item in &gone {
                    io.requests.push(ShellRequest::Forget(item.path.clone()));
                }
                self.notify(tr!("hub-forgot", count = gone.len()), false);
            }
            CLEAR => io.transfers.clear_completed(),
            _ => {}
        }
        self.touch();
    }
}
