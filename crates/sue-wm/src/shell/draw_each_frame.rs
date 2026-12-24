//! One frame of the window.

use super::*;

impl Shell {
    // ----- The frame --------------------------------------------------------

    /// Builds one frame into the root `ui`.
    pub fn ui(&mut self, root: &mut Ui, io: &mut ShellIo<'_>, now: Instant) {
        let _language = sue_lang::scope(&crate::sue_language(&io.world.rice));
        let ctx = root.ctx().clone();
        // Dropped `.ftl` files are translations: imported here, so they are
        // not opened as work below.
        let translations: Vec<std::path::PathBuf> = ctx.input_mut(|input| {
            let mut found = Vec::new();
            input.raw.dropped_files.retain(|file| {
                let path = file.path();
                let ftl = path.extension().is_some_and(|ext| ext == "ftl");
                if ftl {
                    found.push(path.to_path_buf());
                }
                !ftl
            });
            found
        });
        if let Some(path) = translations.first() {
            self.language_error = sue_lang::import_file(path).err();
        }
        // Before the language prompt: it needs the fonts too.
        if self.applied_theme.as_ref() != Some(&self.theme) {
            self.theme
                .apply(&ctx, self.config.caret_blink, self.applied_theme.as_ref());
            ctx.options_mut(|options| {
                options.input_options.line_scroll_speed = self.config.wheel_line_px;
                // The interface scale is the rice's alone: egui's own
                // Ctrl+Minus and Ctrl+0 would change it behind Settings'
                // back (and take keys the studios use).
                options.zoom_with_keyboard = false;
            });
            self.applied_theme = Some(self.theme.clone());
        }
        if !sue_lang::any_imported() {
            if language_prompt(root, self.language_error.as_deref()) {
                let mut pick = crate::applet::FilePick::open(None, "language", "Import a language file");
                pick.extensions = vec!["ftl".to_owned()];
                io.requests.push(ShellRequest::PickFile(pick));
            }
            return;
        }
        crate::widgets::set_touch(&ctx, self.form_factor() != FormFactor::Desktop);
        crate::widgets::set_own_frames(&ctx, self.own_frame);
        // The window's title: `Sue`, or what the open studio has open.
        let title = self
            .page
            .as_ref()
            .and_then(|page| io.applets.get(page))
            .and_then(|applet| applet.window_title(&io.world.arena))
            .unwrap_or_else(|| "Auro Artistic Studio".to_owned());
        if title != self.window_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.window_title = title;
        }
        crate::cover::begin_frame(&ctx);
        self.cover_scripts(&ctx, io);
        // Real wall-clock time, clamped; after a sleep, one nominal frame.
        let nominal = 1.0 / self.scheduler.target_hz().max(1) as f32;
        let raw_dt = self
            .last_frame
            .map_or(nominal, |last| now.duration_since(last).as_secs_f32());
        let dt = if raw_dt > 0.1 {
            nominal
        } else {
            raw_dt.clamp(0.0001, 0.05)
        };
        self.last_frame = Some(now);
        let motion_dt = dt * self.config.animation_speed.max(0.01);

        self.apply_scale(&ctx);
        // Where the dialogs were put, kept in the rice between runs.
        dialog_places::load(
            &ctx,
            io.world
                .rice
                .get_str(dialog_places::PLACES_KEY)
                .unwrap_or(""),
        );
        if let Some(places) = dialog_places::take_settled(&ctx) {
            // Kept by Sue, not an edit of anyone's: no undo step.
            let _ = io
                .world
                .rice
                .set(dialog_places::PLACES_KEY, RiceValue::Text(places));
        }
        let theme = self.theme.clone();

        // Files dropped anywhere open in the studio or tool that takes them.
        let dropped: Vec<PathBuf> = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|file| file.path().to_path_buf())
                .filter(|path| !path.as_os_str().is_empty())
                .collect()
        });
        for path in dropped {
            io.requests.push(ShellRequest::OpenFile(path));
        }
        self.global_keys(&ctx, io, now);

        // Springs.
        let mut moving = false;
        moving |= self.reveal.step(motion_dt);
        moving |= self.window_appear.step(motion_dt);
        moving |= self.hub_strip.step(motion_dt);
        if let Some(palette) = self.palette.as_mut() {
            moving |= palette.step(motion_dt);
        }
        if self.window_appear.target() == 0.0 && self.window_appear.is_settled() {
            self.window = None;
        }
        if self.palette.as_ref().is_some_and(Palette::is_gone) {
            self.palette = None;
        }
        self.advance();

        let mut window = root.max_rect();
        if self.own_frame {
            // Sue's own title bar, as Clip Studio Paint's: the title in the
            // middle, the window's buttons at the right.
            let bar =
                Rect::from_min_size(window.min, vec2(window.width(), crate::widgets::TITLE_BAR));
            let title = self.window_title.clone();
            if crate::widgets::title_bar(root, bar, &title, true, &theme) {
                io.requests
                    .push(ShellRequest::Command("app.quit".to_owned()));
            }
            window.min.y = bar.bottom();
        }
        let frame = self.frame(window);
        if frame != window {
            // Phone shaped: the window around the column stays empty.
            let painter = root.painter();
            painter.rect_filled(window, 0.0, theme.void);
            painter.rect_filled(window, 0.0, theme.shadow.gamma_multiply(0.5));
            painter.rect_stroke(
                frame.expand(0.5),
                0.0,
                theme.hairline(),
                egui::StrokeKind::Outside,
            );
        }
        let layout = solve_layout(&LayoutRequest {
            viewport: frame,
            safe_area: self.safe_area,
            form_factor: self.form_factor(),
            metrics: self.config.metrics,
        });
        self.page_rect = layout.page;
        self.sue_button = layout.sue_button;
        self.hub_boxes.clear();
        self.hub_rows.clear();
        self.hub.buttons.clear();
        // Covered once the page has come all the way in: a swing back
        // past it (a bouncy spring) does not uncover the Hub again, which
        // flickered.
        let settled = self.shown.is_some() && self.reveal.target() >= 1.0 && self.reveal.reached();
        // The picture behind the main interface, in the padding.
        self.wallpaper_ui(root, layout.page, io, &theme);
        // The main interface: the Hub, or the page over it.
        let main = window::main_tile(layout.page);
        // The Hub, unless a page covers it whole.
        if !settled {
            self.hub_ui(root, main, io, &theme, now, dt);
        }
        // The page, wearing its own theme if it has one, with its menus in
        // the bar after the Sue button.
        let page = self
            .shown
            .clone()
            .map(|id| (id.clone(), self.page_theme(&id, &io.world.rice, &theme)));
        if let Some((id, page_theme)) = &page {
            self.with_theme(&ctx, page_theme, |shell| {
                shell.page_layer(root, id, main, !settled, io, page_theme, now, dt);
            });
        }
        let bar_theme = page.as_ref().map_or(&theme, |(_, theme)| theme).clone();
        self.with_theme(&ctx, &bar_theme, |shell| {
            shell.bar_ui(
                root,
                &layout,
                page.as_ref().map(|(id, _)| id),
                !settled,
                io,
                &bar_theme,
                now,
                dt,
            );
        });
        if layout.status.height() >= 1.0 {
            self.status_ui(root, layout.status, io, &theme);
        }
        // On a narrow Hub the places are a tab bar along the bottom of the
        // page: notices sit above it, so they never cover a place.
        let mut room = layout.page;
        if self.hub_open()
            && let Some(top) = self
                .hub
                .buttons
                .iter()
                .filter(|(button, rect)| {
                    matches!(button, HubButton::Place(_)) && rect.bottom() >= main.bottom() - 1.0
                })
                .map(|(_, rect)| rect.top())
                .reduce(f32::min)
        {
            room.max.y = top.max(room.top());
        }
        // A studio may keep the notices off its work (Sue Paint: on the
        // canvas's view, never on a timeline or a palette docked under
        // it). A small room keeps them too: a notice narrows to it, and
        // never falls back over the work around it.
        if !self.hub_open()
            && let Some((id, _)) = &page
            && let Some(clear) = io.applets.get(id).and_then(|applet| applet.notice_room())
        {
            let inside = clear.intersect(room);
            if inside.is_positive() {
                room = inside;
            }
        }
        self.notice_ui(&ctx, room, io, &theme);
        self.palette_ui(&ctx, io, &theme, now);
        self.window_ui(&ctx, frame, io, &theme, now, dt);
        self.quit_ui(&ctx, io, &theme, now);
        if self.own_frame {
            crate::widgets::resize_edges(root, root.max_rect());
        }

        self.animating = moving;
        self.scheduler.set_animating(self.animating);
        if self.animating {
            ctx.request_repaint();
        }
        if io.typing.flush_if_paused(io.history, now) {
            self.touch();
        }
        crate::theme::reshape_handles(&ctx);
    }

    /// The theme a page wears: its own (its rice section's `theme`), or
    /// Sue's.
    pub(super) fn page_theme(&self, id: &AppletId, rice: &RiceSchema, theme: &Theme) -> Theme {
        let section = id.as_str().replace('-', "_");
        theme
            .with_density_from(rice, &section)
    }

    /// Runs `draw` with `theme` as egui's style, so menus and popups wear it
    /// too, and Sue's again afterwards.
    pub(super) fn with_theme(&mut self, ctx: &egui::Context, theme: &Theme, draw: impl FnOnce(&mut Self)) {
        let own = *theme != self.theme;
        if own {
            let visuals = theme.visuals(self.config.caret_blink);
            ctx.all_styles_mut(|style| style.visuals = visuals.clone());
        }
        draw(self);
        if own {
            let visuals = self.theme.visuals(self.config.caret_blink);
            ctx.all_styles_mut(|style| style.visuals = visuals.clone());
        }
    }

    /// The studio or tool itself. While it comes in or goes out (`lifted`)
    /// it paints on a layer above the Hub and a shield takes the clicks;
    /// its widgets keep the same ids either way.
    #[allow(clippy::too_many_arguments, reason = "one layer of a page")]
    pub(super) fn page_layer(
        &mut self,
        root: &mut Ui,
        id: &AppletId,
        area: Rect,
        lifted: bool,
        io: &mut ShellIo<'_>,
        theme: &Theme,
        now: Instant,
        dt: f32,
    ) {
        let view = self.view(now, dt);
        // A child takes its parent's style, not the context's: the page
        // wears its own theme only when handed the style `with_theme` set.
        let mut builder = UiBuilder::new()
            .max_rect(area)
            .id_salt(("sue-page", id.as_str()))
            .style(root.ctx().global_style())
            .layout(Layout::top_down(Align::Min));
        if lifted {
            builder = builder.layer_id(LayerId::new(Order::Middle, Id::unique("sue-page-lifted")));
        }
        let mut page_ui = root.new_child(builder);
        page_ui.set_clip_rect(area);
        if lifted {
            // A gentle fade over the Hub; studios slide their palettes too.
            let t = self.reveal();
            page_ui.set_opacity(t * t * (3.0 - 2.0 * t));
        }
        let _language = sue_lang::scope(&crate::applet_language(&io.world.rice, id));
        let (applets, mut cx) = split(io, theme, view);
        match applets.get_mut(id) {
            Some(applet) => applet.page_ui(&mut page_ui, &mut cx),
            None => {
                self.page = None;
                self.shown = None;
            }
        }
        if lifted {
            egui::Area::new(Id::unique("sue-page-shield"))
                .order(Order::Middle)
                .fixed_pos(area.min)
                .show(root.ctx(), |ui| {
                    ui.allocate_rect(area, Sense::click_and_drag());
                });
        }
    }
}
