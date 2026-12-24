//! Carrying out what applets ask of the shell.

use super::*;

impl Shell {
    // ----- Requests ---------------------------------------------------------

    /// Handles a request meant for the shell; returns the ones for the
    /// engine (messages, files, commands, file dialogs).
    pub fn handle(
        &mut self,
        request: ShellRequest,
        io: &mut ShellIo<'_>,
        now: Instant,
    ) -> Option<ShellRequest> {
        let _language = sue_lang::scope(&crate::sue_language(&io.world.rice));
        match request {
            // Window, Welcome / Jump Back In: shows or hides a Hub panel.
            ShellRequest::Command(name) if name.starts_with("hub-panel:") => {
                self.toggle_hub_panel(&name["hub-panel:".len()..], &mut io.world.rice);
                return None;
            }
            // A studio's default arrangement of its views on Home.
            ShellRequest::Command(name) if name.starts_with("hub-arrange:") => {
                self.hub.arrange = Some(name["hub-arrange:".len()..].to_owned());
                return None;
            }
            ShellRequest::OpenSettings(page) => {
                let id = io
                    .applets
                    .with_role(AppletRole::Window)
                    .next()
                    .map(|manifest| manifest.id.clone());
                if let Some(id) = id {
                    if let (Some(page), Some(applet)) = (page, io.applets.get_mut(&id)) {
                        applet.navigate(&page);
                    }
                    self.open_window(id);
                }
            }
            ShellRequest::Create { applet, key } => {
                let view = self.view(now, 0.0);
                let theme = self.theme.clone();
                let _language = sue_lang::scope(&crate::applet_language(&io.world.rice, &applet));
                let (applets, mut cx) = split(io, &theme, view);
                if let Some(target) = applets.get_mut(&applet) {
                    target.create(&key, &mut cx);
                }
            }
            ShellRequest::Palette => self.open_palette(),
            ShellRequest::Open(id) => self.open(id, io.applets),
            ShellRequest::Hub => {
                self.hub_place = None;
                self.hub();
            }
            ShellRequest::HubPlace(place) => {
                self.hub_place = Some(place);
                self.hub();
            }
            ShellRequest::Pin(id) => self.pin(id, io),
            ShellRequest::Language(setting) => self.set_language(&setting, io),
            ShellRequest::Interface(setting) => self.set_interface(&setting, io),
            ShellRequest::PhoneFrame(on) => self.set_phone_frame(on, io),
            ShellRequest::SueMenu => self.open_sue_menu(io),
            ShellRequest::OpenIn { entity, applet } => {
                if io.world.arena.get_by_id(entity).is_err() {
                    self.notify(tr!("that-is-gone"), true);
                    return None;
                }
                if !io
                    .applets
                    .manifest(&applet)
                    .is_some_and(|manifest| manifest.role.is_page())
                {
                    self.notify(tr!("there-no-studio-tool-called", id = applet), true);
                    return None;
                }
                {
                    let view = self.view(now, 0.0);
                    let theme = self.theme.clone();
                    let _language =
                        sue_lang::scope(&crate::applet_language(&io.world.rice, &applet));
                    let (applets, mut cx) = split(io, &theme, view);
                    if let Some(target) = applets.get_mut(&applet) {
                        target.take_entity("open", entity, &mut cx);
                    }
                }
                if applet.as_str() == bar::MAIN_STUDIO {
                    // The main studio lives on the Hub: its windows come
                    // out there, no page opens and slides away again.
                    self.hub_place = None;
                    self.hub();
                } else {
                    self.open(applet, io.applets);
                }
            }
            ShellRequest::SendEntity {
                to,
                purpose,
                entity,
            } => {
                let view = self.view(now, 0.0);
                let theme = self.theme.clone();
                let _language = sue_lang::scope(&crate::applet_language(&io.world.rice, &to));
                let (applets, mut cx) = split(io, &theme, view);
                if let Some(applet) = applets.get_mut(&to) {
                    applet.take_entity(&purpose, entity, &mut cx);
                }
            }
            ShellRequest::Saved { path, note } => {
                let name = path.file_name().map_or_else(
                    || path.display().to_string(),
                    |name| name.to_string_lossy().into_owned(),
                );
                // A background export is in the list already.
                if !io.transfers.claim_written(&path) {
                    io.transfers
                        .done(crate::TransferKind::Export, &name, Some(path.clone()));
                }
                self.notify_saved(&path, &note);
            }
            ShellRequest::CloseWindow => self.close_window(),
            ShellRequest::OpenView {
                applet,
                view,
                title,
            } => {
                // All the places taken: the first view goes, back to where its
                // applet keeps it, and its place is the new view's.
                let open = window::view_key(&applet, &view);
                if self.views.iter().flatten().all(|held| held.key() != open)
                    && let Some(first) = self.views.iter().flatten().next().map(window::View::key)
                    && self.views.iter().all(Option::is_some)
                {
                    self.close_view(&first, io, now);
                }
                self.open_view(applet, &view, &title);
            }
            ShellRequest::CloseView { applet, view } => {
                self.close_view(&window::view_key(&applet, &view), io, now);
            }
            ShellRequest::OpenWindow(id) => self.open_window(id),
            ShellRequest::AppletCommand { applet, command } => {
                let view = self.view(now, 0.0);
                let theme = self.theme.clone();
                let _language = sue_lang::scope(&crate::applet_language(&io.world.rice, &applet));
                let (applets, mut cx) = split(io, &theme, view);
                if let Some(target) = applets.get_mut(&applet)
                    && !target.command(&command, &mut cx)
                {
                    cx.fail(tr!("is-not-available", command = command));
                }
            }
            ShellRequest::SendFile { to, purpose, path } => {
                let pick = FilePick::open(Some(to.clone()), &purpose, "");
                let view = self.view(now, 0.0);
                let theme = self.theme.clone();
                let _language = sue_lang::scope(&crate::applet_language(&io.world.rice, &to));
                let (applets, mut cx) = split(io, &theme, view);
                if let Some(applet) = applets.get_mut(&to) {
                    applet.picked(&pick, &path, &mut cx);
                }
            }
            ShellRequest::Picked { pick, path } if pick.purpose == "language" => {
                self.language_error = sue_lang::import_file(&path).err();
                self.touch();
            }
            ShellRequest::Picked { pick, path } => {
                let Some(requester) = pick.requester.clone() else {
                    return Some(ShellRequest::Picked { pick, path });
                };
                let view = self.view(now, 0.0);
                let theme = self.theme.clone();
                let _language =
                    sue_lang::scope(&crate::applet_language(&io.world.rice, &requester));
                let (applets, mut cx) = split(io, &theme, view);
                if let Some(applet) = applets.get_mut(&requester) {
                    applet.picked(&pick, &path, &mut cx);
                }
            }
            other => return Some(other),
        }
        self.touch();
        None
    }
}
