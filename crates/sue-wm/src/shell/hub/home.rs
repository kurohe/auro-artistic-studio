//! The Hub's Home: on a wide window, dockable panels (Welcome, New and
//! Open, Jump Back In); on a phone, one scrolling column
//! of the same parts.

use egui::{Align, Layout, Rect, Ui, UiBuilder, Vec2, vec2};

use super::HubAct;
use super::kit;
use crate::ui::Space;
use crate::{ItemState, MenuItem, ShellRequest, ShellView, Theme};

use super::super::{Shell, ShellIo, templates};

/// The widest Home grows; past it the page keeps a calm column in the
/// middle.
const COLUMN: f32 = 1240.0;

impl Shell {
    /// Home, in `pane`.
    pub(super) fn home_ui(
        &mut self,
        ui: &mut Ui,
        pane: Rect,
        io: &mut ShellIo<'_>,
        theme: &Theme,
        view: ShellView,
        narrow: bool,
        full: bool,
        acts: &mut Vec<HubAct>,
    ) {
        self.sync_addons(ui);
        if !narrow {
            self.board_ui(ui, pane, io, theme, view, full, acts);
            return;
        }
        let margin = Self::hub_margin(narrow, theme);
        let gap = theme.space(Space::S4);
        egui::ScrollArea::vertical()
            .id_salt("sue-hub-home")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let room = (ui.available_width() - margin * 2.0).max(0.0);
                let width = room.min(COLUMN);
                let left = pane.left() + margin + (room - width) / 2.0;
                let top = ui.cursor().top() + margin;
                let mut column = ui.new_child(
                    UiBuilder::new()
                        .max_rect(Rect::from_min_size(
                            egui::pos2(left, top),
                            vec2(width, f32::INFINITY),
                        ))
                        .layout(Layout::top_down(Align::Min)),
                );
                column.spacing_mut().item_spacing = Vec2::splat(gap);
                self.start_ui(&mut column, width, io, theme, acts);
                let windows: Vec<usize> = (0..self.hub.addons.len())
                    .filter(|i| {
                        let addon = &self.hub.addons[*i];
                        addon.place() == sue_addon::AddonPlace::Window
                    })
                    .collect();
                for index in windows {
                    column.add_space(gap);
                    kit::heading(&mut column, width, &self.hub.addons[index].title(), None, theme);
                    self.addon_ui(index, &mut column, io, theme, acts);
                }
                column.add_space(gap);
                // Jump back in: the most recent work, as a feed the page scrolls.
                kit::heading(&mut column, width, &tr!("hub-jump-back-in"), None, theme);
                self.jump_back_in_ui(&mut column, width, io, theme);
                self.feed_ui(&mut column, io, theme, view.clone(), full, acts);
                column.add_space(gap);
                // Room at the end for the notices, so nothing has to stay
                // under them: the page scrolls clear of the stack.
                column.add_space(margin.max(self.toasts.covered()));
                // The column's height, so the scroll area knows it.
                let used = column.min_rect();
                ui.allocate_space(vec2(
                    ui.available_width(),
                    used.bottom() - ui.cursor().top(),
                ));
            });
    }

    /// The Start panel: the add-on that is the Start panel (Welcome, New
    /// and Open: `bins/sue/addons/welcome.rs`), or else only the buttons other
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
