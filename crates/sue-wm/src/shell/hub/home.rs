//! The Hub's Home: on a wide window, dockable panels (Welcome, New and
//! Open, Jump Back In); on a phone, one scrolling column
//! of the same parts.

use egui::{Align, Layout, Rect, Ui, UiBuilder, Vec2, vec2};

use super::kit;
use super::{HubAct, HubButton};
use crate::icons::Icon;
use crate::ui::{Density, Space, TextRole};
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
                self.home_header(&mut column, width, io, theme, narrow, acts);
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

    /// The page's name, then New and Open.
    fn home_header(
        &mut self,
        ui: &mut Ui,
        width: f32,
        io: &mut ShellIo<'_>,
        theme: &Theme,
        narrow: bool,
        acts: &mut Vec<HubAct>,
    ) {
        // A phone keeps the small row, with no logo.
        let height = Density::of(ui)
            .icon_button()
            .max(theme.text_size(TextRole::Display) * 1.4);
        let (row, _) = ui.allocate_exact_size(vec2(width, height), egui::Sense::hover());
        Self::welcome_in(ui, row, theme, narrow);
        let mut buttons = ui.new_child(
            UiBuilder::new()
                .max_rect(row)
                .layout(Layout::right_to_left(Align::Center)),
        );
        buttons.spacing_mut().item_spacing.x = theme.space(Space::S4);
        let open = crate::ui::button("sue-hub-open", &tr!("hub-open"))
            .icon(Icon::FileOpen)
            .hint(&tr!("hub-open-hint"))
            .show(&mut buttons, theme);
        self.hub.buttons.push((HubButton::Open, open.rect));
        if open.clicked() {
            acts.push(HubAct::request(ShellRequest::Command(
                "file.open".to_owned(),
            )));
        }
        let new = crate::ui::button("sue-hub-new", &tr!("hub-new"))
            .primary()
            .icon(Icon::Plus)
            .hint(&tr!("hub-new-hint"))
            .show(&mut buttons, theme);
        self.hub.buttons.push((HubButton::New, new.rect));
        // In reading order: New, then Open.
        self.hub.walk.push(new.clone());
        self.hub.walk.push(open.clone());
        self.new_menu_ui(ui, &new, io, theme, acts);
    }

    /// The logo and the name, in `row`. `logo` is the mark's side (none
    /// on a phone).
    fn welcome_in(ui: &mut Ui, row: Rect, theme: &Theme, narrow: bool) {
        ui.painter().text(
            row.left_center(),
            egui::Align2::LEFT_CENTER,
            if narrow {
                tr!("hub-home")
            } else {
                tr!("hub-welcome")
            },
            theme.text_font(TextRole::Display),
            theme.text,
        );
    }

    /// The Welcome panel: the name, filling its rect.
    pub(super) fn welcome_ui(ui: &mut Ui, width: f32, theme: &Theme) {
        let height = Density::of(ui)
            .icon_button()
            .max(theme.text_size(TextRole::Display) * 1.4);
        let (row, _) = ui.allocate_exact_size(vec2(width, height), egui::Sense::hover());
        Self::welcome_in(ui, row, theme, false);
    }

    /// The New and Open panel: the two buttons, New first.
    pub(super) fn new_open_ui(
        &mut self,
        ui: &mut Ui,
        io: &mut ShellIo<'_>,
        theme: &Theme,
        acts: &mut Vec<HubAct>,
    ) {
        let (new, open) = ui
            .horizontal(|ui| {
                let new = crate::ui::button("sue-hub-new", &tr!("hub-new"))
                    .primary()
                    .icon(Icon::Plus)
                    .hint(&tr!("hub-new-hint"))
                    .show(ui, theme);
                let open = crate::ui::button("sue-hub-open", &tr!("hub-open"))
                    .icon(Icon::FileOpen)
                    .hint(&tr!("hub-open-hint"))
                    .show(ui, theme);
                (new, open)
            })
            .inner;
        self.hub.buttons.push((HubButton::New, new.rect));
        self.hub.buttons.push((HubButton::Open, open.rect));
        self.hub.walk.push(new.clone());
        self.hub.walk.push(open.clone());
        if open.clicked() {
            acts.push(HubAct::request(ShellRequest::Command(
                "file.open".to_owned(),
            )));
        }
        self.new_menu_ui(ui, &new, io, theme, acts);
    }

    /// New's menu under `new`: every studio's kinds of work, by category.
    fn new_menu_ui(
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
