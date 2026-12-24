//! The files browser: search, the chips of studios (when it shows the work
//! of more than one), of types and of tags, the toolbar, and the cards;
//! the popup that says what a project is, and the Data Transfers popup.
//! Built from the start page kit ([`crate::start`]); the studio or the Hub that shows it does what the
//! [`Event`]s it returns ask for.

use egui::{Id, Rect, Sense, Ui, UiBuilder, Vec2, pos2, vec2};

use super::model::{
    Item, ProjectKey, ProjectsState, Shelf, Studio, Type, View, arrange, forget, items, shown,
    tag_key, tags_of, texture_key,
};
use super::thumbs::Thumbs;
use crate::icons::Icon;
use crate::start::{self as page, Card, CardClick, Chosen, PopupOutcome, Row, Trailing};
use crate::ui::{Density, Leading, ListRow, RowAction, Space, Thumbnail, ThumbnailCard};
use crate::{
    AppletContext, LabelEdit, ShellRequest, Theme, TransferKind, TransferState, ago, unix_now,
};

/// The width of a column of places in Sue Paint's Hub.
pub const COLUMN: f32 = 210.0;

/// What the browser asks its host for, after drawing.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Open the project.
    Open(Item),
    /// Say what the project is, in [`project_popup`].
    Details(ProjectKey),
}

/// What a card or the popup calls an item's kind: the studio's name for
/// a file, when the browser shows more than one studio's work.
fn kind_label(item: &Item, studios: &[Studio<'_>]) -> String {
    if item.kind == Type::Picture
        && studios.len() > 1
        && let Some(studio) = studios
            .iter()
            .find(|studio| item.studio.as_ref() == Some(&studio.id))
    {
        return studio.name.clone();
    }
    item.kind.label()
}

/// What the browser draws besides what [`ProjectsState`] keeps: its shape
/// for the room it has, and where it drew each card, for the host's tests
/// and its keyboard.
#[derive(Clone, Debug, Default)]
pub struct Browse {
    /// Narrow (a phone): the tags are chips in the type row above the
    /// cards, and the toolbar keeps only the sort and the view.
    pub compact: bool,
    /// Where the last frame drew each card and each of kept work's two
    /// buttons.
    pub drawn: Vec<(Spot, Rect)>,
    /// The kept work whose Discard was clicked once and asks again.
    pub discard_armed: Option<String>,
    /// What the search field says while empty (`None`: "Search
    /// projects", as Sue Paint's launcher has it).
    pub hint: Option<String>,
    /// Every card the last frame drew, in reading order, for the host's
    /// keyboard walk.
    pub focus: Vec<egui::Response>,
    /// The card being dragged to another place (a press on a card and a
    /// pull moves it; Escape lets it go where it was).
    pub dragging: Option<ProjectKey>,
    /// The file whose + was pressed, and the tags typed for it so far.
    pub tagging: Option<(ProjectKey, String)>,
    /// The card a press started on, and where, until the pointer moves
    /// far enough to pick it up (or the press ends).
    pub press: Option<(ProjectKey, egui::Pos2)>,
    /// How many cards the Jump Back In feed shows; `0` means one page.
    /// Grows as the feed's end scrolls into view (infinite scroll).
    pub feed_limit: usize,
}

/// A place on a card that [`Browse::drawn`] reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Spot {
    /// A whole card (or row): a click opens it, or recovers kept work.
    Card(ProjectKey),
    /// Kept work's Recover button.
    Recover(String),
    /// Kept work's Discard button (a first click asks, a second does it).
    Discard(String),
}

/// The projects of `studios` in `body`: labels on the left; search, type
/// chips, the toolbar and the cards on the right.
pub fn projects_ui(
    ui: &mut Ui,
    body: Rect,
    state: &mut ProjectsState,
    thumbs: &mut Thumbs,
    studios: &[Studio<'_>],
    cx: &mut AppletContext<'_>,
    theme: &Theme,
) -> Vec<Event> {
    browse(
        ui,
        body,
        (state, &mut Browse::default()),
        thumbs,
        studios,
        cx,
        theme,
    )
}

/// The projects of `studios` in `body`, shaped as `options` says: the
/// labels on the left (chips over the cards when compact); search, type
/// chips, the toolbar and the cards on the right. Kept work's cards carry
/// Recover and a Discard that asks once more.
#[expect(
    clippy::too_many_lines,
    reason = "one pass from top to bottom; split up, its steps would be read out of order"
)]
pub fn browse(
    ui: &mut Ui,
    body: Rect,
    (state, options): (&mut ProjectsState, &mut Browse),
    thumbs: &mut Thumbs,
    studios: &[Studio<'_>],
    cx: &mut AppletContext<'_>,
    theme: &Theme,
) -> Vec<Event> {
    let mut events = Vec::new();
    options.drawn.clear();
    options.focus.clear();
    let compact = options.compact;
    let all = items(cx.work, studios);
    // Search, chips and the toolbar.
    let inset = theme.space(Space::S5);
    let right = Rect::from_min_max(
        pos2(
            body.left() + if compact { 0.0 } else { inset },
            body.top() + if compact { 0.0 } else { inset },
        ),
        pos2(
            body.right() - if compact { 0.0 } else { inset },
            body.bottom(),
        ),
    );
    let mut area = ui.new_child(
        UiBuilder::new()
            .max_rect(right)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    area.set_clip_rect(right.intersect(ui.clip_rect()));
    let shown = header(
        &mut area,
        right.width(),
        state,
        options.hint.clone(),
        compact,
        studios,
        &all,
        cx,
        theme,
        true,
    );

    // The cards.
    if shown.is_empty() {
        let message = if all.is_empty() {
            tr!("start-no-projects")
        } else {
            tr!("start-none-match")
        };
        area.add_space(40.0);
        area.vertical_centered(|ui| {
            ui.label(
                egui::RichText::new(message)
                    .color(theme.muted)
                    .size(theme.ui_size),
            );
        });
        return events;
    }
    let pictures = picture_textures(&shown, thumbs, cx);
    let mut clicks = Vec::new();
    egui::ScrollArea::vertical()
        .id_salt("sue-paint-start-projects")
        .auto_shrink([false, false])
        .show(&mut area, |ui| {
            let shape = Shape {
                view: state.view,
                tick: !compact,
                armed: options.discard_armed.clone(),
                lanes: None,
            };
            let drawn = cards(ui, &shown, &pictures, studios, &shape, state, theme);
            card_spots(ui, &shown, drawn, state.view, theme, options, cx, &mut clicks);
        });
    events.extend(take_clicks(clicks, &shown, state, options, cx));
    events
}

/// A label just added is renamed once it shows; a shelf whose label is gone
/// shows everything again.
fn settle_shelf(state: &mut ProjectsState, cx: &AppletContext<'_>) {
    // A label just added is renamed once it shows.
    if let Some(name) = state.adding.take() {
        if cx.work.labels().contains(&name) {
            state.shelf = Shelf::Label(name.clone());
            state.renaming = Some((name.clone(), name));
        } else {
            state.adding = Some(name);
        }
    }
    if let Shelf::Label(label) = &state.shelf
        && !cx.work.labels().contains(label)
        && state.adding.is_none()
    {
        state.shelf = Shelf::All;
    }
}

/// The search field, `width` wide.
pub fn search(
    area: &mut Ui,
    width: f32,
    state: &mut ProjectsState,
    hint: Option<String>,
    theme: &Theme,
) {
    page::search_box(
        area,
        &mut state.search,
        &hint.unwrap_or_else(|| tr!("start-search-projects")),
        width,
        theme,
    );
    area.add_space(8.0);
}

/// Items the chips, tags and search let through; run by whoever draws the
/// cards, whether or not the chips are on the same panel.
pub fn visible(
    state: &mut ProjectsState,
    studios: &[Studio<'_>],
    cx: &mut AppletContext<'_>,
) -> Vec<Item> {
    settle_shelf(state, cx);
    let all = items(cx.work, studios);
    let shown = shown(&all, state, cx.work);
    state
        .chosen
        .retain(|key| all.iter().any(|item| &item.key == key));
    shown
}

/// What a type chip reads. With more than one studio's work shown, a file
/// that is not a project is not always a picture (a Sue Writer text is
/// one too), so that chip reads "File" there.
fn type_label(kind: Type, studios: &[Studio<'_>]) -> String {
    if kind == Type::Picture && studios.len() > 1 {
        tr!("start-type-file")
    } else {
        kind.label()
    }
}

/// Jump back in, as a feed: the most recent work (what the search, chips and
/// tags let through), in three lanes of cards, in a
/// column of at most [`FEED_WIDTH`] centred in `ui`. Its cards draw
/// straight into `ui`, so the page it sits in scrolls them: there is no
/// box and no scroll of its own. Kept work's cards carry Recover and
/// Discard as in the browser. Returns the events the cards asked for.
pub fn feed(
    ui: &mut Ui,
    (state, options): (&mut ProjectsState, &mut Browse),
    thumbs: &mut Thumbs,
    studios: &[Studio<'_>],
    cx: &mut AppletContext<'_>,
    theme: &Theme,
) -> Vec<Event> {
    options.drawn.clear();
    options.focus.clear();
    let all = items(cx.work, studios);
    let available = ui.available_width();
    let width = available.min(FEED_WIDTH);
    let mut events = Vec::new();
    let mut clicks = Vec::new();
    let mut shown = Vec::new();
    let page = FEED_PAGE_ROWS * FEED_LANES;
    ui.horizontal(|ui| {
        ui.add_space(((available - width) / 2.0).max(0.0));
        ui.allocate_ui_with_layout(
            vec2(width, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                shown = visible(state, studios, cx);
                let total = shown.len();
                let limit = if options.feed_limit == 0 {
                    page
                } else {
                    options.feed_limit
                };
                shown.truncate(limit);
                if shown.is_empty() {
                    let message = if all.is_empty() {
                        tr!("start-no-projects")
                    } else {
                        tr!("start-none-match")
                    };
                    ui.label(
                        egui::RichText::new(message)
                            .color(theme.muted)
                            .size(theme.ui_size),
                    );
                    return;
                }
                tag_bar(ui, &all, options, cx, theme);
                let pictures = picture_textures(&shown, thumbs, cx);
                let shape = Shape {
                    view: View::Large,
                    tick: false,
                    armed: options.discard_armed.clone(),
                    lanes: Some(FEED_LANES),
                };
                let drawn = cards(ui, &shown, &pictures, studios, &shape, state, theme);
                let rects: Vec<(usize, Rect)> = drawn
                    .iter()
                    .map(|(index, _, response)| (*index, response.rect))
                    .collect();
                // While a card is held, nothing else under it is clicked.
                let held = options.dragging.is_some();
                card_spots(ui, &shown, drawn, View::Large, theme, options, cx, &mut clicks);
                if held {
                    clicks.clear();
                }
                drag_cards(ui, &all, &shown, &rects, state, options, theme);
                // More cards wait below: when this marker scrolls into view,
                // the next page loads (infinite scroll).
                if total > shown.len() {
                    let (marker, _) = ui.allocate_exact_size(vec2(width, 1.0), Sense::hover());
                    if ui.is_rect_visible(marker) {
                        options.feed_limit = shown.len() + page;
                        ui.ctx().request_repaint();
                    }
                }
            },
        );
    });
    events.extend(take_clicks(clicks, &shown, state, options, cx));
    events
}

/// How far from the top or bottom of the room a held card's pointer has
/// to be for the page to scroll, in points.
const DRAG_EDGE: f32 = 56.0;

/// Cards that move: a press on a card and a pull picks it up, as a window
/// is picked up by its title bar. Nothing is laid over the cards, so their
/// buttons keep their clicks. The card being held is outlined where it
/// would go, and letting go there puts it in that place (the browser then
/// follows the arranged order). Near the top or bottom of the room the page
/// scrolls. Escape gives it back.
fn drag_cards(
    ui: &mut Ui,
    all: &[Item],
    shown: &[Item],
    rects: &[(usize, Rect)],
    state: &mut ProjectsState,
    options: &mut Browse,
    theme: &Theme,
) {
    let ctx = ui.ctx().clone();
    if options.dragging.is_none() {
        let (pressed, origin, released, moved) = ctx.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.press_origin(),
                input.pointer.any_released(),
                input.pointer.is_decidedly_dragging(),
            )
        });
        if pressed {
            options.press = origin.and_then(|at| {
                rects
                    .iter()
                    .find(|(_, rect)| rect.contains(at))
                    .map(|(index, _)| (shown[*index].key.clone(), at))
            });
        }
        if moved && let Some((key, _)) = options.press.take() {
            options.dragging = Some(key);
        } else if released {
            options.press = None;
        }
    }
    let Some(held) = options.dragging.clone() else {
        return;
    };
    let Some(from) = shown.iter().position(|item| item.key == held) else {
        options.dragging = None;
        return;
    };
    let pointer = ctx.pointer_latest_pos();
    let radius = theme.radius(crate::ui::Radius::Md);
    let source = rects
        .iter()
        .find(|(index, _)| *index == from)
        .map_or(Rect::NOTHING, |(_, rect)| *rect);
    let target = pointer.and_then(|at| {
        rects
            .iter()
            .find(|(index, rect)| *index != from && rect.contains(at))
            .copied()
    });
    let painter = ui.painter();
    painter.rect_filled(source, radius, egui::Color32::from_black_alpha(110));
    if let Some((_, rect)) = target {
        painter.rect_stroke(
            rect,
            radius,
            egui::Stroke::new(2.0, theme.border_active),
            egui::StrokeKind::Inside,
        );
    }
    // The page follows a card held at its top or bottom edge.
    let room = ui.clip_rect();
    if let Some(at) = pointer {
        let speed = if at.y < room.top() + DRAG_EDGE {
            14.0
        } else if at.y > room.bottom() - DRAG_EDGE {
            -14.0
        } else {
            0.0
        };
        if speed != 0.0 {
            ui.scroll_with_delta(vec2(0.0, speed));
        }
    }
    ctx.request_repaint();
    let cancelled = ctx.input(|input| input.key_pressed(egui::Key::Escape));
    let released = ctx.input(|input| input.pointer.any_released());
    if cancelled {
        options.dragging = None;
    } else if released {
        options.dragging = None;
        if let Some((to, _)) = target {
            arrange(state, all, shown, from, to);
        }
    }
}

/// The widest the feed grows, in points: a phone's width is the feed's
/// width when it is narrower.
pub const FEED_WIDTH: f32 = 1240.0;

/// How many lanes of cards the feed lays out side by side. A room too
/// narrow for three cards of the least width keeps fewer.
pub const FEED_LANES: usize = 3;

/// How many rows of the feed load at a time; more load as its end scrolls
/// into view.
pub const FEED_PAGE_ROWS: usize = 6;

/// A toolbar's band, `width` wide.
pub fn toolbar_frame(ui: &mut Ui, width: f32, theme: &Theme, add: impl FnOnce(&mut Ui)) {
    let height = Density::of(ui).min_hit() + theme.space(Space::S4);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    ui.painter()
        .rect_filled(rect, theme.radius(crate::ui::Radius::Lg), theme.panel);
    let mut band = ui.new_child(
        UiBuilder::new()
            .max_rect(rect.shrink2(vec2(8.0, 5.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    band.spacing_mut().item_spacing.x = 4.0;
    add(&mut band);
}

/// The view toggles (`small` adds small cards), right to left.
pub fn view_buttons(ui: &mut Ui, view: &mut View, small: bool, theme: &Theme) {
    let mut views = vec![(View::List, Icon::ViewList, tr!("start-view-list"))];
    if small {
        views.push((View::Small, Icon::ViewGridSmall, tr!("start-view-small")));
    }
    views.push((View::Large, Icon::ViewGrid, tr!("start-view-large")));
    for (which, glyph, hint) in views {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
        if page::icon_button(ui, rect, glyph, &hint, *view == which, theme).clicked() {
            *view = which;
        }
    }
}

/// The sort dropdown and its direction, right to left.
pub fn sort_buttons(
    ui: &mut Ui,
    id: &str,
    sort: &mut usize,
    reversed: &mut bool,
    options: &[String],
    theme: &Theme,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
    let glyph = if *reversed {
        Icon::SortUp
    } else {
        Icon::SortDown
    };
    if page::icon_button(ui, rect, glyph, &tr!("start-sort-direction"), false, theme).clicked() {
        *reversed = !*reversed;
    }
    page::dropdown(ui, Id::unique(id), sort, options, 150.0, theme);
}

/// Lays `cards` out as `view` says in `width`, calling `each` with every
/// card's click, if any, and its response (for a context menu).
pub fn lay_out(
    ui: &mut Ui,
    width: f32,
    view: View,
    cards: &[Card],
    theme: &Theme,
    mut each: impl FnMut(usize, Option<CardClick>, &egui::Response),
) {
    let mut report = |index: usize, (click, response): (Option<CardClick>, egui::Response)| {
        each(index, click, &response);
    };
    match view {
        View::List => {
            ui.spacing_mut().item_spacing.y = 4.0;
            for (index, card) in cards.iter().enumerate() {
                let shown = page::list_row(ui, width - 4.0, card, theme);
                report(index, shown);
            }
        }
        View::Large | View::Small => {
            let size = if view == View::Large {
                vec2(150.0, 196.0)
            } else {
                vec2(100.0, 122.0)
            };
            let gap = 10.0;
            let columns = ((width + gap) / (size.x + gap)).floor().max(1.0) as usize;
            for (row, chunk) in cards.chunks(columns).enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (column, card) in chunk.iter().enumerate() {
                        let shown = page::card(ui, size, card, theme);
                        report(row * columns + column, shown);
                    }
                });
                ui.add_space(gap);
            }
        }
    }
}

/// A popup in the middle of the page, or a sheet over the whole screen
/// (`full`, on phones and tablets).
pub fn show(
    full: bool,
    ctx: &egui::Context,
    id: &str,
    title: &str,
    size: Vec2,
    theme: &Theme,
    body: impl FnOnce(&mut Ui),
) -> PopupOutcome {
    if full {
        page::sheet(ctx, id, title, theme, body)
    } else {
        page::popup(ctx, id, title, size, theme, body)
    }
}

/// A large picture at the top of a popup.
pub fn preview(
    ui: &mut Ui,
    picture: Option<(egui::TextureId, [u32; 2])>,
    placeholder: Icon,
    theme: &Theme,
) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 180.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, theme.void);
    match picture {
        Some((texture, [w, h])) if w > 0 && h > 0 => {
            let inner = rect.shrink(8.0);
            let scale = (inner.width() / w as f32).min(inner.height() / h as f32);
            painter.image(
                texture,
                Rect::from_center_size(inner.center(), vec2(w as f32 * scale, h as f32 * scale)),
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }
        _ => page::square_icon(
            painter,
            Rect::from_center_size(rect.center(), Vec2::splat(56.0)),
            placeholder,
            theme.muted,
        ),
    }
    painter.rect_stroke(rect, 0.0, theme.hairline(), egui::StrokeKind::Inside);
}

// The rest of this module, one job to a file.
#[path = "draw_browser_filters.rs"]
mod draw_browser_filters;
pub use draw_browser_filters::*;
#[path = "draw_file_cards.rs"]
mod draw_file_cards;
use draw_file_cards::*;
#[path = "show_browser_popups.rs"]
mod show_browser_popups;
pub use show_browser_popups::*;
