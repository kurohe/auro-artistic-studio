//! Icon buttons, split buttons and links.

use super::*;

/// A square button that shows only an icon. Made by [`icon_button`].
#[derive(Clone, Debug)]
#[must_use = "a button is drawn by `show`"]
pub struct IconButton<'a> {
    pub(super) salt: IdSalt,
    pub(super) icon: Icon,
    pub(super) name: &'a str,
    pub(super) kind: ButtonKind,
    pub(super) on: Option<bool>,
    pub(super) enabled: bool,
    pub(super) quiet: bool,
    pub(super) shortcut: Option<&'a str>,
}

/// A ghost button that shows `icon`. `name` says what it does: it is
/// read out by assistive technology and shown when the pointer rests on
/// the button, since an icon alone names nothing.
pub fn icon_button(salt: impl AsIdSalt, icon: Icon, name: &str) -> IconButton<'_> {
    IconButton {
        salt: IdSalt::new(salt),
        icon,
        name,
        kind: ButtonKind::Ghost,
        on: None,
        enabled: true,
        quiet: false,
        shortcut: None,
    }
}

impl<'a> IconButton<'a> {
    /// Makes it a button of `kind`.
    pub fn kind(mut self, kind: ButtonKind) -> Self {
        self.kind = kind;
        self
    }

    /// Makes it a toggle that is lit while `on`. An icon with a solid
    /// twin shows that while on.
    pub fn selected(mut self, on: bool) -> Self {
        self.on = Some(on);
        self
    }

    /// Whether it can be pressed.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Draws the icon in the secondary text color until the pointer is
    /// over it or it is on: for strips of many icons, where the one that
    /// is on should be the one that is seen.
    pub fn quiet(mut self) -> Self {
        self.quiet = true;
        self
    }

    /// Shows its name in Sue's tooltip with `keys`, the keys that run
    /// it (empty: it has none), which a touch screen also opens with a
    /// long press.
    pub fn shortcut(mut self, keys: &'a str) -> Self {
        self.shortcut = Some(keys);
        self
    }

    /// The size it takes: a square.
    #[must_use]
    pub fn size(&self, density: Density) -> Vec2 {
        Vec2::splat(density.icon_button())
    }

    /// Shows it in the layout of `ui`.
    pub fn show(self, ui: &mut Ui, theme: &Theme) -> Response {
        let rect = place(ui, self.size(Density::of(ui)));
        self.show_at(ui, rect, theme)
    }

    /// Shows it at `rect`, where the caller lays things out by hand.
    pub fn show_at(self, ui: &Ui, rect: Rect, theme: &Theme) -> Response {
        let enabled = self.enabled && ui.is_enabled();
        let response = interact(ui, rect, control_id(ui, self.salt), enabled);
        if ui.is_rect_visible(rect) {
            let visual = Visual::of(ui, &response, enabled);
            self.paint(ui.painter(), rect, theme, Density::of(ui), visual);
        }
        let (name, on) = (self.name, self.on);
        response.widget_info(|| match on {
            Some(on) => WidgetInfo::selected(Role::Button, enabled, on, name),
            None => WidgetInfo::labeled(Role::Button, enabled, name),
        });
        if name.is_empty() {
            response
        } else if let Some(keys) = self.shortcut {
            super::super::tooltip::tooltip(
                response,
                &super::super::tooltip::Tip::new(name).shortcut(keys),
                theme,
            )
        } else {
            response.on_hover_text(name)
        }
    }

    pub(super) fn paint(
        &self,
        painter: &Painter,
        rect: Rect,
        theme: &Theme,
        density: Density,
        visual: Visual,
    ) {
        let on = self.on == Some(true);
        let skin = skin(self.kind, on, theme, visual);
        let radius = theme.radius(Radius::Md).min(rect.height() / 2.0);
        paint_body(painter, rect, radius, &skin, visual);
        let framed = matches!(self.kind, ButtonKind::Primary | ButtonKind::Danger);
        let ink = if self.quiet && visual.enabled && !on && !framed {
            mix(theme.text_muted(), skin.ink, visual.hover)
        } else {
            skin.ink
        };
        let side = density
            .icon()
            .min(rect.width().min(rect.height()) * 0.75)
            .round();
        let style = if on {
            IconStyle::Solid
        } else {
            IconStyle::Line
        };
        icons::paint_styled(
            painter,
            Rect::from_center_size(rect.center(), Vec2::splat(side)),
            self.icon,
            style,
            ink,
        );
        focus::paint_focus_ring(painter, rect, radius, visual.focus, theme);
    }
}

/// A button with a second half that opens a menu. Made by
/// [`split_button`].
#[derive(Clone, Debug)]
#[must_use = "a button is drawn by `show`"]
pub struct SplitButton<'a> {
    pub(super) salt: IdSalt,
    pub(super) label: &'a str,
    pub(super) menu_name: &'a str,
    pub(super) kind: ButtonKind,
    pub(super) icon: Option<Icon>,
    pub(super) enabled: bool,
    pub(super) open: bool,
}

/// What a [`SplitButton`] answers with.
#[derive(Clone, Debug)]
pub struct SplitResponse {
    /// The half with the label: `clicked()` is the action itself.
    pub main: Response,
    /// The half with the chevron: `clicked()` asks for the menu.
    pub menu: Response,
    /// The whole button, to hang the menu under.
    pub rect: Rect,
}

/// A button that says `label`, with a half beside it that opens a menu
/// of related actions. `menu_name` says what that half does ("More ways
/// to save"): it is read out and shown on hover.
pub fn split_button<'a>(
    salt: impl AsIdSalt,
    label: &'a str,
    menu_name: &'a str,
) -> SplitButton<'a> {
    SplitButton {
        salt: IdSalt::new(salt),
        label,
        menu_name,
        kind: ButtonKind::Secondary,
        icon: None,
        enabled: true,
        open: false,
    }
}

impl SplitButton<'_> {
    /// Makes it a button of `kind`.
    pub fn kind(mut self, kind: ButtonKind) -> Self {
        self.kind = kind;
        self
    }

    /// Makes it the primary button.
    pub fn primary(self) -> Self {
        self.kind(ButtonKind::Primary)
    }

    /// Puts `icon` before the label.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Whether it can be pressed.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Says whether its menu is open now: the half that opened it stays
    /// pressed and its chevron points up.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// The label half, as a button of its own.
    pub(super) fn label_half(&self) -> Button<'_> {
        Button {
            salt: self.salt,
            kind: self.kind,
            icon: self.icon,
            ..button("sue-split-label", self.label)
        }
    }

    /// The width of the half with the chevron.
    pub(super) fn menu_width(density: Density) -> f32 {
        density.control_height().max(density.min_hit())
    }

    /// The size it takes.
    #[must_use]
    pub fn size(&self, painter: &Painter, theme: &Theme, density: Density) -> Vec2 {
        let label = self.label_half().size(painter, theme, density);
        vec2(label.x + Self::menu_width(density), label.y)
    }

    /// Its two halves inside `rect`: the label, then the chevron.
    pub(super) fn halves(rect: Rect, density: Density) -> [Rect; 2] {
        let split = (rect.right() - Self::menu_width(density)).max(rect.center().x);
        [
            Rect::from_min_max(rect.min, pos2(split, rect.bottom())),
            Rect::from_min_max(pos2(split, rect.top()), rect.max),
        ]
    }

    /// Shows it in the layout of `ui`.
    pub fn show(self, ui: &mut Ui, theme: &Theme) -> SplitResponse {
        let rect = place(ui, self.size(ui.painter(), theme, Density::of(ui)));
        self.show_at(ui, rect, theme)
    }

    /// Shows it at `rect`, where the caller lays things out by hand.
    pub fn show_at(self, ui: &Ui, rect: Rect, theme: &Theme) -> SplitResponse {
        let density = Density::of(ui);
        let enabled = self.enabled && ui.is_enabled();
        let id = control_id(ui, self.salt);
        let [label_rect, menu_rect] = Self::halves(rect, density);
        let main = interact(ui, label_rect, id.with("sue-split-main"), enabled);
        let menu = interact(ui, menu_rect, id.with("sue-split-menu"), enabled);
        if ui.is_rect_visible(rect) {
            let turned = motion::timed(
                ui.ctx(),
                id.with("sue-split-open"),
                self.open,
                motion::Pace::Base,
            );
            let mut menu_visual = Visual::of(ui, &menu, enabled);
            menu_visual.pressed |= enabled && self.open;
            self.paint(
                ui.painter(),
                rect,
                theme,
                density,
                [Visual::of(ui, &main, enabled), menu_visual],
                turned,
            );
        }
        let (label, menu_name) = (self.label, self.menu_name);
        main.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
        menu.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, menu_name));
        let menu = if menu_name.is_empty() {
            menu
        } else {
            menu.on_hover_text(menu_name)
        };
        SplitResponse { main, menu, rect }
    }

    pub(super) fn paint(
        &self,
        painter: &Painter,
        rect: Rect,
        theme: &Theme,
        density: Density,
        visuals: [Visual; 2],
        turned: f32,
    ) {
        let [label_rect, menu_rect] = Self::halves(rect, density);
        let radius = theme.radius(Radius::Md).min(rect.height() / 2.0);
        let round = radius.round().clamp(0.0, 255.0) as u8;
        let corners = [
            CornerRadius {
                nw: round,
                sw: round,
                ne: 0,
                se: 0,
            },
            CornerRadius {
                nw: 0,
                sw: 0,
                ne: round,
                se: round,
            },
        ];
        let skins = visuals.map(|visual| skin(self.kind, false, theme, visual));
        for ((half, corner), skin) in [label_rect, menu_rect].into_iter().zip(corners).zip(skins) {
            painter.rect_filled(half, corner, skin.fill);
        }
        // One outline around both halves, and a line between them.
        let rest = skin(
            self.kind,
            false,
            theme,
            Visual {
                enabled: visuals[0].enabled,
                ..Visual::REST
            },
        );
        painter.rect_stroke(rect, radius, rest.stroke, StrokeKind::Inside);
        let inset = rect.height() * DIVIDER_INSET;
        let seam = painter.round_to_pixel_center(menu_rect.left());
        let parted = if skins[0].fill == skins[1].fill {
            rest.ink.gamma_multiply(0.3)
        } else {
            Color32::TRANSPARENT
        };
        painter.line_segment(
            [
                pos2(seam, rect.top() + inset),
                pos2(seam, rect.bottom() - inset),
            ],
            Stroke::new(theme.border_width, parted),
        );
        // The label half is drawn as the button it is, without a body.
        let label = self.label_half();
        let lead_width = label.lead_width(theme, density);
        let room = label_rect.width() - side_padding(theme, density) * 2.0 - lead_width;
        let text = line(painter, self.label, theme.text_font(TextRole::Body), room);
        let mut left = label_rect.center().x - (lead_width + text.size().x) / 2.0;
        if let Some(lead) = label.lead() {
            let side = density.icon();
            let place =
                Rect::from_center_size(pos2(left + side / 2.0, rect.center().y), Vec2::splat(side));
            match lead {
                Lead::Icon(icon) => icons::paint(painter, place, icon, skins[0].ink),
                Lead::Alert => paint_alert(painter, place, skins[0].ink),
            }
            left += lead_width;
        }
        paint_line(painter, left, rect.center().y, text, skins[0].ink);
        paint_chevron(
            painter,
            menu_rect.center(),
            density.icon() * 0.5,
            turned,
            skins[1].ink,
        );
        for (((half, corner), visual), skin) in [label_rect, menu_rect]
            .into_iter()
            .zip(corners)
            .zip(visuals)
            .zip(skins)
        {
            paint_inner_ring(painter, half, corner, skin.ink, visual.focus, theme);
        }
    }
}

/// How far a focus ring drawn inside a part of a control lies from the
/// part's edge.
pub(super) const INNER_RING_GAP: f32 = 2.0;

/// Paints the focus ring of one part of a control (a half of a split
/// button, a cell of a strip) inside `rect`, whose corners are `corner`,
/// in `ink` at `opacity`. A ring around such a part would cross the
/// frame it shares with its neighbours, so this one lies within it, in
/// the color of what is drawn on the part so it reads on any fill.
pub(in super::super) fn paint_inner_ring(
    painter: &Painter,
    rect: Rect,
    corner: CornerRadius,
    ink: Color32,
    opacity: f32,
    theme: &Theme,
) {
    if opacity <= 0.0 {
        return;
    }
    let stroke = Stroke::new(
        theme.focus_stroke().width,
        ink.gamma_multiply(opacity.min(1.0)),
    );
    let gap = INNER_RING_GAP;
    // Where the part meets its neighbour it has no corner of its own,
    // but a ring with a sharp corner there reads as a mistake: it is
    // rounded as the small radius, like every other corner of the ring.
    let least = theme.radius(Radius::Sm);
    let inner = |radius: u8| {
        nested_radius(f32::from(radius), gap)
            .max(least)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    painter.rect_stroke(
        rect.shrink(gap),
        CornerRadius {
            nw: inner(corner.nw),
            ne: inner(corner.ne),
            sw: inner(corner.sw),
            se: inner(corner.se),
        },
        stroke,
        StrokeKind::Inside,
    );
}

/// A line of text that leads somewhere. Made by [`link`].
#[derive(Clone, Debug)]
#[must_use = "a link is drawn by `show`"]
pub struct Link<'a> {
    pub(super) salt: IdSalt,
    pub(super) text: &'a str,
    pub(super) role: TextRole,
    pub(super) enabled: bool,
}

/// A link that says `text`. It is underlined, since the shipped themes
/// give links no color of their own. A click asks to follow it; the
/// caller does the following.
pub fn link(salt: impl AsIdSalt, text: &str) -> Link<'_> {
    Link {
        salt: IdSalt::new(salt),
        text,
        role: TextRole::Body,
        enabled: true,
    }
}

impl Link<'_> {
    /// Sets its text in `role`: a link in a caption is a caption.
    pub fn role(mut self, role: TextRole) -> Self {
        self.role = role;
        self
    }

    /// Whether it can be followed.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// The size it takes: that of its text.
    #[must_use]
    pub fn size(&self, painter: &Painter, theme: &Theme) -> Vec2 {
        line(
            painter,
            self.text,
            theme.text_font(self.role),
            f32::INFINITY,
        )
        .size()
    }

    /// Shows it in the layout of `ui`.
    pub fn show(self, ui: &mut Ui, theme: &Theme) -> Response {
        let rect = place(ui, self.size(ui.painter(), theme));
        self.show_at(ui, rect, theme)
    }

    /// Shows it at `rect`, where the caller lays things out by hand.
    pub fn show_at(self, ui: &Ui, rect: Rect, theme: &Theme) -> Response {
        let enabled = self.enabled && ui.is_enabled();
        let response = interact(ui, rect, control_id(ui, self.salt), enabled);
        if ui.is_rect_visible(rect) {
            self.paint(
                ui.painter(),
                rect,
                theme,
                Visual::of(ui, &response, enabled),
            );
        }
        let text = self.text;
        response.widget_info(|| WidgetInfo::labeled(Role::Link, enabled, text));
        if enabled {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        }
    }

    pub(super) fn paint(&self, painter: &Painter, rect: Rect, theme: &Theme, visual: Visual) {
        let font = theme.text_font(self.role);
        let size = font.size;
        let text = line(painter, self.text, font, rect.width());
        let ink = if !visual.enabled {
            disabled_ink(theme)
        } else if visual.pressed {
            theme.text_muted()
        } else {
            theme.link()
        };
        let width = text.size().x;
        paint_line(painter, rect.left(), rect.center().y, text, ink);
        // The line under it is faint at rest and full under the pointer.
        let under = if visual.enabled {
            ink.gamma_multiply(0.45 + 0.55 * visual.hover)
        } else {
            ink.gamma_multiply(0.45)
        };
        let level = painter.round_to_pixel_center(rect.center().y + size * 0.56);
        painter.line_segment(
            [pos2(rect.left(), level), pos2(rect.left() + width, level)],
            Stroke::new(theme.border_width.max(1.0), under),
        );
        // The ring keeps clear of the text and of the line under it.
        focus::paint_focus_ring(
            painter,
            rect.expand2(vec2(theme.space(Space::S2), theme.space(Space::S1))),
            theme.radius(Radius::Sm),
            visual.focus,
            theme,
        );
    }
}
