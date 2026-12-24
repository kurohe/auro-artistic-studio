//! The Hub's Home: dockable panels (Welcome, New and Open, Jump Back In, an
//! add-on's window, an applet's view), on any window.

use egui::{Rect, Ui};

use super::HubAct;
use crate::{ItemState, MenuItem, ShellRequest, ShellView, Theme};

use super::super::{Shell, ShellIo, templates};

impl Shell {
    /// Home, in `pane`: the dock board, whatever the window's size.
    #[expect(clippy::too_many_arguments, reason = "passes one frame on to the Hub board")]
    pub(super) fn home_ui(
        &mut self,
        ui: &mut Ui,
        pane: Rect,
        io: &mut ShellIo<'_>,
        theme: &Theme,
        view: ShellView,
        full: bool,
        acts: &mut Vec<HubAct>,
    ) {
        self.sync_addons(ui);
        self.board_ui(ui, pane, io, theme, view, full, acts);
    }

    /// The Start panel: the add-on that is the Start panel (Welcome, New
    /// and Open: `sue_addon::Welcome`), or else only the buttons other
    /// add-ons put there.
    pub(super) fn start_ui(
        &mut self,
        ui: &mut Ui,
        _width: f32,
        io: &mut ShellIo<'_>,
        theme: &Theme,
        acts: &mut Vec<HubAct>,
    ) {
        if let Some(index) = self
            .hub
            .addons
            .iter()
            .position(|addon| sue_addon::is_start_panel(&**addon))
        {
            self.addon_ui(index, ui, io, theme, acts);
            return;
        }
        self.start_addons_ui(ui, io, theme, acts);
    }

    /// The add-ons that draw in the Start panel, side by side.
    fn start_addons_ui(
        &mut self,
        ui: &mut Ui,
        io: &mut ShellIo<'_>,
        theme: &Theme,
        acts: &mut Vec<HubAct>,
    ) {
        let starts: Vec<usize> = (0..self.hub.addons.len())
            .filter(|index| {
                let addon = &self.hub.addons[*index];
                addon.place() == sue_addon::AddonPlace::Start
            })
            .collect();
        if starts.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for index in starts {
                self.addon_ui(index, ui, io, theme, acts);
            }
        });
    }

    /// New's menu under `new`: every studio's kinds of work, by category.
    pub(super) fn new_menu_ui(
        &mut self,
        ui: &mut Ui,
        new: &egui::Response,
        io: &mut ShellIo<'_>,
        theme: &Theme,
        acts: &mut Vec<HubAct>,
    ) {
        let all = templates(io.applets, &io.world.rice);
        let mut kinds: Vec<(String, Vec<MenuItem>)> = Vec::new();
        for (index, (_, template)) in all.iter().enumerate() {
            let item = MenuItem::action(template.label.clone(), format!("hub-new:{index}"));
            match kinds
                .iter_mut()
                .find(|(kind, _)| *kind == template.category)
            {
                Some((_, list)) => list.push(item),
                None => kinds.push((template.category.clone(), vec![item])),
            }
        }
        let items: Vec<MenuItem> = kinds
            .into_iter()
            .map(|(kind, list)| MenuItem::sub(kind, list))
            .collect();
        let picked = self.hub.new_menu.dropdown(
            ui,
            new.rect,
            new.clicked(),
            &items,
            &|_| ItemState::on(),
            theme,
        );
        if let Some((applet, template)) = picked
            .and_then(|command| command.strip_prefix("hub-new:")?.parse::<usize>().ok())
            .and_then(|index| all.get(index))
        {
            acts.push(HubAct::request(ShellRequest::Create {
                applet: applet.clone(),
                key: template.key.clone(),
            }));
        }
    }
}
