//! The window that floats over the page (Settings and the like), and the
//! applets' views as tiles of a vertical strip inside the main window.
//!
//! On a computer and a tablet the floating window is Sue's dialog host,
//! sized to the screen and how the tablet is held; on a phone it fills the
//! screen, clear of notches, and rises from below.
//!
//! A view ([`ShellRequest::OpenView`](crate::ShellRequest::OpenView)) is
//! a tile of a strip that runs down the page, as in a scrolling window
//! manager that moves only up and down: the tile in focus is in the middle
//! of the page, the ones before and after it peek in above and below, and
//! the strip springs from one to the next (the wheel over a title strip, a
//! gap or a tile out of focus, Alt and the arrow keys, or a click on a
//! tile). No view leaves the main window.

use egui::{
    Align, Id, Layout, Order, Rect, RichText, Sense, Ui, UiBuilder, Vec2, pos2, vec2,
};
use sue_platform::time::Instant;
use sue_platform::{FormFactor, WindowSpec, WindowSupport};

use super::{Shell, ShellIo, split};
use crate::ui::{Answer, Density, Dialog, Elevation, Radius, Space, TextRole};
use crate::{AppletId, Theme, widgets};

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
        // Sized by the screen's real size and shape: a phone's fills it,
        // clear of notches; a tablet's is shaped to how it is held.
        let form = self.form_factor();
        let insets = self.safe_area;
        let area = Rect::from_min_max(
            pos2(screen.left() + insets.left, screen.top() + insets.top),
            pos2(
                screen.right() - insets.right,
                screen.bottom() - insets.bottom,
            ),
        );
        // Every window of Sue's own keeps the strip's padding from the
        // screen's edge; a phone's fills it.
        let area = if form == FormFactor::Mobile {
            area
        } else {
            area.shrink(theme.space(Space::S7))
        };
        let sheet = crate::sheet_rect(form, area);
        let name = io
            .applets
            .manifest(&id)
            .map(|manifest| manifest.title())
            .unwrap_or_default();
        if form == FormFactor::Mobile {
            self.phone_window_ui(ctx, screen, sheet, &id, &name, io, theme, now, dt);
        } else {
            self.dialog_window_ui(ctx, sheet, form, &id, &name, io, theme, now, dt);
        }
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

    /// The window on a phone: the whole screen, rising from below, with a
    /// finger-sized close button in its title bar.
    #[allow(clippy::too_many_arguments, reason = "a window over the screen")]
    fn phone_window_ui(
        &mut self,
        ctx: &egui::Context,
        screen: Rect,
        sheet: Rect,
        id: &AppletId,
        name: &str,
        io: &mut ShellIo<'_>,
        theme: &Theme,
        now: Instant,
        dt: f32,
    ) {
        let appear = self.window_appear.position().clamp(0.0, 1.0);
        // A scrim that closes the window when clicked.
        let scrim = egui::Area::new(Id::unique("sue-window-scrim"))
            .order(Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let response = ui.allocate_rect(screen, Sense::click());
                ui.painter()
                    .rect_filled(screen, 0.0, theme.shadow.gamma_multiply(0.45 * appear));
                response.clicked()
            })
            .inner;
        if scrim {
            self.close_window();
        }
        let size = sheet.size();
        let rise = size.y * 0.2;
        let at = sheet.min + vec2(0.0, (1.0 - appear) * rise);
        self.window_rect = sheet;
        let bar_height = 52.0;
        let view = self.view(now, dt);
        let mut close = false;
        egui::Area::new(Id::unique("sue-window"))
            .order(Order::Foreground)
            .fixed_pos(at)
            .interactable(appear > 0.3)
            .show(ctx, |ui| {
                ui.set_opacity(appear);
                widgets::window_frame(theme).show(ui, |ui| {
                    ui.set_min_size(size);
                    ui.set_max_size(size);
                    let bar = Rect::from_min_size(ui.min_rect().min, vec2(size.x, bar_height));
                    let mut bar_ui = ui.new_child(
                        UiBuilder::new()
                            .max_rect(bar.shrink2(vec2(theme.padding * 1.5, 0.0)))
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    bar_ui.label(RichText::new(name).size(theme.ui_size).color(theme.text));
                    bar_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if crate::ui::icon_button(
                            "sue-window-close",
                            crate::icons::Icon::Close,
                            &tr!("close-esc"),
                        )
                        .quiet()
                        .show(ui, theme)
                        .clicked()
                        {
                            close = true;
                        }
                    });
                    ui.painter()
                        .hline(bar.x_range(), bar.bottom(), theme.hairline());
                    let body =
                        Rect::from_min_max(pos2(bar.left(), bar.bottom()), bar.left_top() + size);
                    let mut body_ui = ui.new_child(
                        UiBuilder::new()
                            .max_rect(body)
                            .id_salt(("sue-window-body", id.as_str()))
                            .layout(Layout::top_down(Align::Min)),
                    );
                    body_ui.set_clip_rect(body);
                    let _language = sue_lang::scope(&crate::applet_language(&io.world.rice, id));
                    let (applets, mut cx) = split(io, theme, view);
                    if let Some(applet) = applets.get_mut(id) {
                        applet.window_ui(&mut body_ui, &mut cx);
                    }
                    ui.allocate_rect(Rect::from_min_size(bar.min, size), Sense::hover());
                });
            });
        if close {
            self.close_window();
        }
    }
}

// ----- Views in windows of their own ----------------------------------------

/// One of an applet's views, a tile of the strip
/// ([`ShellRequest::OpenView`](crate::ShellRequest::OpenView)).
#[derive(Clone, Debug)]
pub(super) struct View {
    applet: AppletId,
    view: String,
    title: String,
    /// Where the last frame drew the tile, and its close button
    /// (`NOTHING` while it is out of the page).
    rect: Rect,
    close: Rect,
}

impl View {
    fn key(&self) -> String {
        view_key(&self.applet, &self.view)
    }
}

/// The texture key of the wallpaper.
const WALLPAPER_TEXTURE: u64 = 0x5355_455f_5741_4c4c;

/// The picture behind the tiles, read once from its path.
#[derive(Clone, Debug, Default)]
pub(super) struct Wallpaper {
    /// Where it was read from (empty: none asked for).
    path: String,
    /// Its size and RGBA pixels, `None` when there is none or it could not
    /// be read.
    picture: Option<([u32; 2], Vec<u8>)>,
    /// Changes with every picture, for the texture.
    version: u64,
}

impl Wallpaper {
    fn load(path: String, version: u64) -> Self {
        let picture = (!path.is_empty())
            .then(|| std::fs::read(&path).ok())
            .flatten()
            .and_then(|bytes| sue_io::decode_picture(&bytes, None).ok())
            .and_then(|tile| {
                let (width, height) = (tile.width(), tile.height());
                let bytes = tile.bytes()?;
                (width > 0 && height > 0 && bytes.len() == width as usize * height as usize * 4)
                    .then(|| ([width, height], bytes.to_vec()))
            });
        Self {
            path,
            picture,
            version,
        }
    }
}

/// The key of view `view` of `applet`: names its window while it is open.
#[must_use]
pub fn view_key(applet: &AppletId, view: &str) -> String {
    format!("{}/{view}", applet.as_str())
}

impl Shell {
    /// Kept so the host still builds: views are tiles of the strip now, so
    /// the system's window count changes nothing. Delete with its caller.
    pub fn set_window_support(&mut self, _support: WindowSupport) {}

    /// Kept so the host still builds: the views never have windows of
    /// their own, so there are none to open. Delete with its caller.
    #[must_use]
    pub fn os_windows(&self) -> Vec<WindowSpec> {
        Vec::new()
    }

    /// Kept so the host still builds; it is never asked for a window.
    /// Delete with its caller.
    pub fn view_window_ui(&mut self, _key: &str, _root: &mut Ui, _io: &mut ShellIo<'_>, _now: Instant) {}

    /// Opens view `view` of `applet` as the last tile of the strip, or, when
    /// it is open, takes the title and moves the strip to its tile. Either
    /// way the strip comes to rest on it.
    pub fn open_view(&mut self, applet: AppletId, view: &str, title: &str) {
        let key = view_key(&applet, view);
        let index = match self.views.iter().position(|open| open.key() == key) {
            Some(index) => {
                title.clone_into(&mut self.views[index].title);
                index
            }
            None => {
                self.views.push(View {
                    applet,
                    view: view.to_owned(),
                    title: title.to_owned(),
                    rect: Rect::NOTHING,
                    close: Rect::NOTHING,
                });
                self.views.len() - 1
            }
        };
        // Tile 0 is the main interface; the views follow it.
        self.focus_view(index + 1);
    }

    /// Moves the strip to the tile at `index`: 0 is the main interface, the
    /// views follow it (the last tile, past the end).
    pub fn focus_view(&mut self, index: usize) {
        self.focus = index.min(self.views.len());
        self.strip.set_target(self.focus as f32);
        self.touch();
    }

    /// Closes the view named `key` and tells its applet; the strip rests
    /// on the tile that took its place (or the one before the last, the main
    /// interface at the least).
    pub fn close_view(&mut self, key: &str, io: &mut ShellIo<'_>, now: Instant) {
        let Some(index) = self.views.iter().position(|open| open.key() == key) else {
            return;
        };
        let gone = self.views.remove(index);
        let focus = if index + 1 < self.focus {
            self.focus - 1
        } else {
            self.focus
        };
        self.focus_view(focus);
        let theme = self.theme.clone();
        let view = self.view(now, 0.0);
        let _language = sue_lang::scope(&crate::applet_language(&io.world.rice, &gone.applet));
        let (applets, mut cx) = split(io, &theme, view);
        if let Some(applet) = applets.get_mut(&gone.applet) {
            applet.view_closed(&gone.view, &mut cx);
        }
        self.touch();
    }

    /// The keys of the views open, top of the strip first.
    #[must_use]
    pub fn views(&self) -> Vec<String> {
        self.views.iter().map(View::key).collect()
    }

    /// Where the last frame drew the tile of the view named `key`, and its
    /// close button (none while the tile is out of the page).
    #[must_use]
    pub fn view_rects(&self, key: &str) -> Option<(Rect, Rect)> {
        self.views
            .iter()
            .find(|open| open.key() == key)
            .filter(|open| open.rect.is_positive())
            .map(|open| (open.rect, open.close))
    }

    /// Where tile `tile` of the strip is (0 is the main interface, the views
    /// follow): the page's size less the padding all around, one under
    /// another with a gap between, the strip's spring moving them all. A
    /// phone has no padding.
    pub(super) fn strip_tile(&self, page: Rect, theme: &Theme, tile: usize) -> Rect {
        let phone = self.form_factor() == FormFactor::Mobile;
        let pad = if phone { 0.0 } else { theme.space(Space::S7) };
        let gap = theme.space(if phone { Space::S3 } else { Space::S6 });
        let size = vec2(
            (page.width() - 2.0 * pad).max(1.0),
            (page.height() - 2.0 * pad).max(1.0),
        );
        let top = page.top() + pad + (tile as f32 - self.strip.position()) * (size.y + gap);
        Rect::from_min_size(pos2(page.left() + pad, top), size)
    }

    /// Alt and the up and down arrows move the strip a tile.
    pub(super) fn strip_keys(&mut self, ctx: &egui::Context) {
        if self.views.is_empty() {
            return;
        }
        let (down, up) = ctx.input_mut(|input| {
            (
                input.consume_key(egui::Modifiers::ALT, egui::Key::ArrowDown),
                input.consume_key(egui::Modifiers::ALT, egui::Key::ArrowUp),
            )
        });
        if down {
            self.focus_view(self.focus + 1);
        }
        if up {
            self.focus_view(self.focus.saturating_sub(1));
        }
    }

    /// Scrolls the strip to `position`, in tiles (0 is the main interface),
    /// anywhere between the tiles; the focus is the nearest tile.
    fn scroll_strip(&mut self, position: f32) {
        let last = self.views.len() as f32;
        let position = position.clamp(0.0, last);
        self.strip.set_target(position);
        self.focus = (position.round() as usize).min(self.views.len());
        self.touch();
    }

    /// The wheel scrolls the strip freely, pixel by pixel, where nothing
    /// under the pointer took it (a view's own scrolling comes first, so
    /// this runs after every tile is drawn); a bar down the page's right
    /// side shows where the strip is and drags it.
    pub(super) fn strip_wheel_ui(&mut self, ctx: &egui::Context, page: Rect, theme: &Theme) {
        if self.views.is_empty() || self.window.is_some() {
            return;
        }
        let pitch = {
            let tile = self.strip_tile(page, theme, 0);
            let one_more = self.strip_tile(page, theme, 1);
            (one_more.top() - tile.top()).max(1.0)
        };
        if ctx
            .pointer_hover_pos()
            .is_some_and(|pos| page.contains(pos))
        {
            let rest = ctx.input_mut(|input| std::mem::take(&mut input.smooth_scroll_delta.y));
            if rest != 0.0 {
                self.scroll_strip(self.strip.target() - rest / pitch);
            }
        }
        self.strip_bar_ui(ctx, page, theme);
    }

    /// The scroll bar of the strip: a thumb whose place is the strip's.
    fn strip_bar_ui(&mut self, ctx: &egui::Context, page: Rect, theme: &Theme) {
        let last = self.views.len() as f32;
        let width = 12.0;
        let margin = theme.space(Space::S2);
        let track = Rect::from_min_max(
            pos2(page.right() - width - margin, page.top() + margin),
            pos2(page.right() - margin, page.bottom() - margin),
        );
        if track.height() < 40.0 {
            return;
        }
        let thumb_height = (track.height() / (last + 1.0)).clamp(28.0, track.height());
        let room = (track.height() - thumb_height).max(1.0);
        let place = (self.strip.position() / last).clamp(0.0, 1.0);
        let thumb = Rect::from_min_size(
            pos2(track.left(), track.top() + place * room),
            vec2(width, thumb_height),
        );
        let wanted = egui::Area::new(Id::unique("sue-strip-bar"))
            .order(Order::Foreground)
            .fixed_pos(track.min)
            .constrain(false)
            .show(ctx, |ui| {
                let response = ui.interact(
                    track,
                    Id::unique("sue-strip-bar-drag"),
                    Sense::click_and_drag(),
                );
                let painter = ui.painter();
                painter.rect_filled(track, 0.0, egui::Color32::from_black_alpha(70));
                let color = if response.hovered() || response.dragged() {
                    theme.text
                } else {
                    theme.text_muted()
                };
                painter.rect_filled(thumb, 0.0, color.gamma_multiply(0.9));
                if response.dragged() || response.clicked() {
                    response.interact_pointer_pos().map(|pos| {
                        let along = (pos.y - track.top() - thumb_height / 2.0) / room;
                        along.clamp(0.0, 1.0) * last
                    })
                } else {
                    None
                }
            })
            .inner;
        if let Some(position) = wanted {
            self.scroll_strip(position);
        }
    }

    /// Dims the main interface while another tile is in focus; a click on
    /// it takes the focus back.
    pub(super) fn main_tile_cover(
        &mut self,
        ctx: &egui::Context,
        page: Rect,
        main: Rect,
    ) {
        let shown = main.intersect(page);
        if self.focus == 0 || self.views.is_empty() || !shown.is_positive() {
            return;
        }
        let clicked = egui::Area::new(Id::unique("sue-main-tile-cover"))
            .order(Order::Middle)
            .fixed_pos(shown.min)
            .constrain(false)
            .show(ctx, |ui| {
                ui.set_clip_rect(page);
                ui.painter()
                    .rect_filled(shown, 0.0, egui::Color32::from_black_alpha(96));
                ui.interact(shown, Id::unique("sue-main-tile-click"), Sense::click())
                    .clicked()
            })
            .inner;
        if clicked {
            self.focus_view(0);
        }
    }

    /// Paints what is behind the tiles over the page: the wallpaper, covering
    /// it, or a plain surface where there is none.
    pub(super) fn wallpaper_ui(&mut self, root: &mut Ui, page: Rect, io: &mut ShellIo<'_>, theme: &Theme) {
        let path = io
            .world
            .rice
            .get_str(crate::WALLPAPER_KEY)
            .unwrap_or("")
            .trim()
            .to_owned();
        if path != self.wallpaper.path {
            self.wallpaper = Wallpaper::load(path, self.wallpaper.version + 1);
        }
        let painter = root.painter().with_clip_rect(page);
        painter.rect_filled(page, 0.0, theme.surface(0));
        let Some((size, pixels)) = &self.wallpaper.picture else {
            return;
        };
        let Some(texture) = io.textures.texture(
            WALLPAPER_TEXTURE,
            self.wallpaper.version,
            *size,
            4,
            pixels,
            false,
        ) else {
            return;
        };
        // Covering the page: the picture's middle, the page's shape.
        let picture = size[0] as f32 / size[1].max(1) as f32;
        let wanted = page.width() / page.height().max(1.0);
        let uv = if picture > wanted {
            let share = wanted / picture;
            Rect::from_min_max(pos2(0.5 - share / 2.0, 0.0), pos2(0.5 + share / 2.0, 1.0))
        } else {
            let share = picture / wanted;
            Rect::from_min_max(pos2(0.0, 0.5 - share / 2.0), pos2(1.0, 0.5 + share / 2.0))
        };
        painter.image(texture, page, uv, egui::Color32::WHITE);
        // A little darker, so the tiles stand out from it.
        painter.rect_filled(page, 0.0, egui::Color32::from_black_alpha(60));
    }

    /// Draws the views as the tiles after the main interface in the strip,
    /// each with its title and a close button; a tile out of focus is dimmed
    /// and a click on it takes the focus.
    #[allow(clippy::too_many_arguments, reason = "tiles over the page")]
    pub(super) fn views_ui(
        &mut self,
        ctx: &egui::Context,
        page: Rect,
        io: &mut ShellIo<'_>,
        theme: &Theme,
        now: Instant,
        dt: f32,
    ) {
        if self.views.is_empty() {
            self.strip.snap_to(0.0);
            self.focus = 0;
            return;
        }
        let caret_blink = self.config.caret_blink;
        let form = self.form_factor();
        let density = if form == FormFactor::Desktop && !crate::widgets::is_touch(ctx) {
            Density::Compact
        } else {
            Density::Touch
        };
        let strip_height = density.tab_strip();
        let size = self.strip_tile(page, theme, 0).size();

        let focus = self.focus;
        let mut closed = Vec::new();
        let mut focus_on = None;
        for index in 0..self.views.len() {
            let frame = self.strip_tile(page, theme, index + 1);
            if !frame.intersects(page) {
                let entry = &mut self.views[index];
                entry.rect = Rect::NOTHING;
                entry.close = Rect::NOTHING;
                continue;
            }
            let open = self.views[index].clone();
            let key = open.key();
            let in_focus = index + 1 == focus;
            // The frame is Sue's; the view inside wears its applet's theme.
            let page_theme = self.page_theme(&open.applet, &io.world.rice, theme);
            let area = egui::Area::new(Id::unique(("sue-view-frame", key.as_str())))
                .order(Order::Middle)
                .fixed_pos(frame.min)
                .constrain(false);
            let shown = area.show(ctx, |ui| {
                // Nothing of a tile draws outside the page.
                ui.set_clip_rect(page);
                let painter = ui.painter().clone();
                let radius = theme.radius(Radius::Md);
                painter.add(theme.elevation(Elevation::Floating).as_shape(frame, radius));
                painter.rect_filled(frame, radius, page_theme.void);
                let header = Rect::from_min_size(frame.min, vec2(size.x, strip_height));
                let top = radius.round().clamp(0.0, f32::from(u8::MAX)) as u8;
                let corners = egui::CornerRadius {
                    nw: top,
                    ne: top,
                    sw: 0,
                    se: 0,
                };
                painter.rect_filled(header, corners, theme.surface(0));
                painter.hline(header.x_range(), header.bottom(), theme.hairline());
                let edge = if in_focus {
                    theme.hairline()
                } else {
                    egui::Stroke::NONE
                };
                painter.rect_stroke(frame, radius, edge, egui::StrokeKind::Outside);
                let grip = ui.interact(
                    header,
                    Id::unique(("sue-view-grip", key.as_str())),
                    Sense::click(),
                );
                let button = density.icon_button().min(strip_height);
                let close = Rect::from_min_size(
                    pos2(
                        header.right() - button - theme.space(Space::S1),
                        header.center().y - button / 2.0,
                    ),
                    Vec2::splat(button),
                );
                let inset = theme.space(Space::S4);
                let room = (close.left() - header.left() - 2.0 * inset).max(0.0);
                let galley = painter.layout(
                    open.title.clone(),
                    theme.text_font(if density == Density::Touch {
                        TextRole::Body
                    } else {
                        TextRole::Caption
                    }),
                    if in_focus {
                        theme.text
                    } else {
                        theme.text_muted()
                    },
                    room,
                );
                painter.with_clip_rect(header).galley(
                    pos2(
                        header.left() + inset,
                        header.center().y - galley.size().y / 2.0,
                    ),
                    galley,
                    theme.text_muted(),
                );
                let closing = crate::ui::icon_button(
                    ("sue-view-close", key.as_str()),
                    crate::icons::Icon::Close,
                    &tr!("window-close"),
                )
                .show_at(ui, close, theme)
                .clicked();
                let body = Rect::from_min_max(pos2(frame.left(), header.bottom()), frame.max);
                let mut body_ui = ui.new_child(
                    UiBuilder::new()
                        .max_rect(body)
                        .id_salt(("sue-view", key.as_str()))
                        .layout(Layout::top_down(Align::Min)),
                );
                body_ui.set_clip_rect(body.intersect(page));
                body_ui.style_mut().visuals = page_theme.visuals(caret_blink);
                let view = self.view(now, dt);
                let _language =
                    sue_lang::scope(&crate::applet_language(&io.world.rice, &open.applet));
                let (applets, mut cx) = split(io, &page_theme, view);
                if let Some(applet) = applets.get_mut(&open.applet) {
                    applet.view_ui(&open.view, &mut body_ui, &mut cx);
                }
                let mut take_focus = grip.clicked();
                if in_focus {
                    // The tile takes the clicks it covers.
                    ui.allocate_rect(frame, Sense::hover());
                } else {
                    // A tile out of focus is dimmed and shows only where to
                    // click: its view is not reachable until it is in focus.
                    painter.rect_filled(frame, radius, egui::Color32::from_black_alpha(96));
                    let cover = ui.interact(
                        body,
                        Id::unique(("sue-view-cover", key.as_str())),
                        Sense::click(),
                    );
                    take_focus |= cover.clicked();
                }
                (close, closing, take_focus)
            });
            let (close, closing, take_focus) = shown.inner;
            let entry = &mut self.views[index];
            entry.rect = frame;
            entry.close = close;
            if take_focus && !in_focus {
                focus_on = Some(index + 1);
            }
            if closing {
                closed.push(key);
            }
        }
        if let Some(index) = focus_on {
            self.focus_view(index);
        }
        for key in closed {
            self.close_view(&key, io, now);
        }
    }
}

#[cfg(test)]
mod view_tests;
