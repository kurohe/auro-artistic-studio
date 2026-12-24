//! Categories, cards, pictures and list rows.

use super::*;

/// A row of a category list or tree.
#[derive(Clone, Debug)]
pub struct Category {
    /// Its picture, if any.
    pub glyph: Option<Icon>,
    /// Its name.
    pub label: String,
    /// How deep in the tree, 0 at the top.
    pub depth: u8,
    /// `Some(open)` for a branch that opens and closes.
    pub open: Option<bool>,
}

/// What a click on a category row asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CategoryClick {
    /// Show it.
    Choose,
    /// Open or close the branch.
    Fold,
}

/// One category row `width` wide. Returns what was clicked, with the
/// row's response for a context menu.
pub fn category(
    ui: &mut Ui,
    width: f32,
    row: &Category,
    selected: bool,
    theme: &Theme,
) -> (Option<CategoryClick>, Response) {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 26.0), Sense::click());
    let painter = ui.painter();
    let fill = if selected {
        theme.active
    } else if response.hovered() {
        theme.hover
    } else {
        theme.pill
    };
    painter.rect_filled(rect, theme.radius(Radius::Md), fill);
    if selected {
        painter.rect_stroke(
            rect,
            theme.radius(Radius::Md),
            theme.hairline_active(),
            StrokeKind::Inside,
        );
    }
    let mut x = rect.left() + 6.0 + f32::from(row.depth) * 14.0;
    let mut click = None;
    if let Some(open) = row.open {
        let arrow = Rect::from_min_size(pos2(x, rect.top() + 5.0), Vec2::splat(16.0));
        let fold = ui.interact(arrow, response.id.with("fold"), Sense::click());
        square_icon(
            painter,
            arrow.shrink(3.0),
            if open {
                Icon::ChevronDown
            } else {
                Icon::ChevronRight
            },
            theme.muted,
        );
        if fold.clicked() {
            click = Some(CategoryClick::Fold);
        }
        x += 18.0;
    }
    if let Some(picture) = row.glyph {
        square_icon(
            painter,
            Rect::from_min_size(pos2(x, rect.top() + 6.0), Vec2::splat(14.0)),
            picture,
            theme.text,
        );
        x += 20.0;
    }
    painter.with_clip_rect(rect.shrink(1.0)).text(
        pos2(x, rect.center().y),
        Align2::LEFT_CENTER,
        &row.label,
        theme.font(theme.ui_size),
        if selected {
            theme.text
        } else {
            theme.muted.lerp_to_gamma(theme.text, 0.5)
        },
    );
    if row.open.is_none() && row.depth == 0 && row.glyph.is_none() {
        square_icon(
            painter,
            Rect::from_center_size(
                pos2(rect.right() - 12.0, rect.center().y),
                Vec2::splat(12.0),
            ),
            Icon::ChevronRight,
            theme.muted,
        );
    }
    if click.is_none() && response.clicked() {
        click = Some(CategoryClick::Choose);
    }
    (click, response)
}

/// A card or a list row to draw.
#[derive(Clone, Debug)]
pub struct Card {
    /// Its name.
    pub title: String,
    /// A second line, e.g. when it was saved.
    pub detail: String,
    /// The picture and its size in pixels, once there is one.
    pub picture: Option<(TextureId, [u32; 2])>,
    /// What to draw while there is no picture.
    pub placeholder: Icon,
    /// `Some(on)` to show a heart.
    pub favorite: Option<bool>,
    /// Ticked for a group action.
    pub chosen: bool,
    /// What a hover says.
    pub hover: String,
}

/// What a click on a card asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardClick {
    /// Open it (a click on the picture or the name).
    Open,
    /// Tick it, or take its tick away.
    Choose,
    /// Make it a favorite, or not.
    Favorite,
    /// Show what it is (the `>` button).
    Details,
}

/// A card `size` big: its picture on top, its name under it, a tick box
/// at the top left, and a heart and a `>` at the bottom right. Returns the
/// click and the card's response for a context menu.
pub fn card(ui: &mut Ui, size: Vec2, card: &Card, theme: &Theme) -> (Option<CardClick>, Response) {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let compact = size.x < 120.0;
    let footer = if compact { 22.0 } else { 44.0 };
    let picture_rect = Rect::from_min_max(rect.min, pos2(rect.right(), rect.bottom() - footer));
    let hot = response.hovered();
    let painter = ui.painter().clone();
    painter.rect_filled(
        rect,
        theme.radius(Radius::Lg),
        if hot { theme.hover } else { theme.pill },
    );
    picture(&painter, picture_rect, card, theme);
    painter.rect_stroke(
        rect,
        theme.radius(Radius::Lg),
        if card.chosen {
            Stroke::new(2.0, theme.border_active)
        } else if hot {
            theme.hairline_active()
        } else {
            theme.hairline()
        },
        StrokeKind::Inside,
    );
    let name_rect = Rect::from_min_max(
        pos2(rect.left() + 6.0, picture_rect.bottom()),
        pos2(rect.right() - 6.0, rect.bottom()),
    );
    painter.with_clip_rect(name_rect).text(
        pos2(
            name_rect.left(),
            picture_rect.bottom() + if compact { 11.0 } else { 12.0 },
        ),
        Align2::LEFT_CENTER,
        &card.title,
        theme.font(if compact {
            theme.small_size
        } else {
            theme.ui_size
        }),
        theme.text,
    );
    let mut click = None;
    // The tick box, at the top left; it shows on hover or once ticked.
    let tick = Rect::from_min_size(rect.min + vec2(5.0, 5.0), Vec2::splat(18.0));
    let tick_response = ui.interact(tick, response.id.with("tick"), Sense::click());
    if card.chosen || hot || tick_response.hovered() {
        painter.rect(
            tick,
            theme.radius(Radius::Xs),
            theme.void,
            theme.hairline_active(),
            StrokeKind::Inside,
        );
        if card.chosen {
            square_icon(&painter, tick.shrink(3.0), Icon::Check, theme.text);
        }
    }
    if tick_response.clicked() {
        click = Some(CardClick::Choose);
    }
    if !compact {
        let mut right = rect.right() - 4.0;
        let row_y = rect.bottom() - 13.0;
        let details = Rect::from_center_size(pos2(right - 10.0, row_y), Vec2::splat(20.0));
        if icon_button(ui, details, Icon::Details, "", false, theme).clicked() {
            click = Some(CardClick::Details);
        }
        right -= 24.0;
        if let Some(on) = card.favorite {
            let heart = Rect::from_center_size(pos2(right - 10.0, row_y), Vec2::splat(20.0));
            let heart_response = ui.interact(heart, response.id.with("heart"), Sense::click());
            let ink = if on {
                theme.text
            } else if heart_response.hovered() {
                theme.muted
            } else {
                theme.muted.gamma_multiply(0.55)
            };
            square_icon(&painter, heart.shrink(3.0), Icon::Heart, ink);
            if heart_response.clicked() {
                click = Some(CardClick::Favorite);
            }
        }
        // The detail stops short of the heart and the `>`, never under them.
        let detail_rect = Rect::from_min_max(
            name_rect.min,
            pos2(
                right - if card.favorite.is_some() { 24.0 } else { 0.0 },
                name_rect.bottom(),
            ),
        );
        painter.with_clip_rect(detail_rect).text(
            pos2(name_rect.left(), row_y),
            Align2::LEFT_CENTER,
            &card.detail,
            theme.font(theme.small_size),
            theme.muted,
        );
    } else if card.favorite == Some(true) {
        let heart = Rect::from_center_size(
            pos2(rect.right() - 11.0, rect.bottom() - 11.0),
            Vec2::splat(14.0),
        );
        square_icon(&painter, heart, Icon::Heart, theme.text);
    }
    if click.is_none() && response.clicked() {
        click = Some(
            if response
                .ctx
                .input(|input| input.modifiers.command || input.modifiers.shift)
            {
                CardClick::Choose
            } else {
                CardClick::Open
            },
        );
    }
    let response = if card.hover.is_empty() {
        response
    } else {
        response.on_hover_text(&card.hover)
    };
    (click, response)
}

/// A card's picture fitted inside `rect` on a light ground, or its
/// placeholder icon.
pub(super) fn picture(painter: &Painter, rect: Rect, card: &Card, theme: &Theme) {
    let inner = rect.shrink(theme.border_width.max(1.0));
    // Round at the top, as the card around it is; square where the
    // footer meets it.
    let top = theme.corner(Radius::Lg).nw.saturating_sub(1);
    let ground = CornerRadius {
        nw: top,
        ne: top,
        sw: 0,
        se: 0,
    };
    match card.picture {
        Some((texture, [width, height])) if width > 0 && height > 0 => {
            painter.rect_filled(inner, ground, theme.void);
            let scale = (inner.width() / width as f32).min(inner.height() / height as f32);
            let shown = vec2(width as f32 * scale, height as f32 * scale);
            painter.image(
                texture,
                Rect::from_center_size(inner.center(), shown),
                Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        _ => {
            painter.rect_filled(inner, ground, theme.void);
            let side = (inner.width().min(inner.height()) * 0.4).max(10.0);
            square_icon(
                painter,
                Rect::from_center_size(inner.center(), Vec2::splat(side)),
                card.placeholder,
                theme.muted,
            );
        }
    }
}

/// A card as a row `width` wide: a small picture, the name and detail,
/// the heart and the `>` at the right.
pub fn list_row(
    ui: &mut Ui,
    width: f32,
    card: &Card,
    theme: &Theme,
) -> (Option<CardClick>, Response) {
    let height = 44.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let hot = response.hovered();
    let painter = ui.painter().clone();
    painter.rect(
        rect,
        theme.radius(Radius::Md),
        if hot { theme.hover } else { theme.pill },
        if card.chosen {
            Stroke::new(2.0, theme.border_active)
        } else {
            theme.hairline()
        },
        StrokeKind::Inside,
    );
    let mut click = None;
    let tick = Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), Vec2::splat(18.0));
    let tick_response = ui.interact(tick, response.id.with("tick"), Sense::click());
    painter.rect(
        tick,
        theme.radius(Radius::Xs),
        theme.void,
        if card.chosen {
            theme.hairline_active()
        } else {
            theme.hairline()
        },
        StrokeKind::Inside,
    );
    if card.chosen {
        square_icon(&painter, tick.shrink(3.0), Icon::Check, theme.text);
    }
    if tick_response.clicked() {
        click = Some(CardClick::Choose);
    }
    let thumb = Rect::from_min_size(pos2(rect.left() + 32.0, rect.top() + 4.0), vec2(48.0, 36.0));
    picture(&painter, thumb, card, theme);
    let text_left = thumb.right() + 10.0;
    let text_rect = Rect::from_min_max(
        pos2(text_left, rect.top()),
        pos2(rect.right() - 60.0, rect.bottom()),
    );
    painter.with_clip_rect(text_rect).text(
        pos2(text_left, rect.top() + 14.0),
        Align2::LEFT_CENTER,
        &card.title,
        theme.font(theme.ui_size),
        theme.text,
    );
    painter.with_clip_rect(text_rect).text(
        pos2(text_left, rect.top() + 31.0),
        Align2::LEFT_CENTER,
        &card.detail,
        theme.font(theme.small_size),
        theme.muted,
    );
    let details = Rect::from_center_size(
        pos2(rect.right() - 16.0, rect.center().y),
        Vec2::splat(22.0),
    );
    if icon_button(ui, details, Icon::Details, "", false, theme).clicked() {
        click = Some(CardClick::Details);
    }
    if let Some(on) = card.favorite {
        let heart = Rect::from_center_size(
            pos2(rect.right() - 42.0, rect.center().y),
            Vec2::splat(20.0),
        );
        let heart_response = ui.interact(heart, response.id.with("heart"), Sense::click());
        square_icon(
            &painter,
            heart.shrink(3.0),
            Icon::Heart,
            if on {
                theme.text
            } else {
                theme.muted.gamma_multiply(0.55)
            },
        );
        if heart_response.clicked() {
            click = Some(CardClick::Favorite);
        }
    }
    if click.is_none() && response.clicked() {
        click = Some(
            if response
                .ctx
                .input(|input| input.modifiers.command || input.modifiers.shift)
            {
                CardClick::Choose
            } else {
                CardClick::Open
            },
        );
    }
    let response = if card.hover.is_empty() {
        response
    } else {
        response.on_hover_text(&card.hover)
    };
    (click, response)
}
