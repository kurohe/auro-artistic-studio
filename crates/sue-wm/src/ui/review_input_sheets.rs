//! Review sheets of every input.

use super::*;

// ----- The review sheet ---------------------------------------------------------

/// What a review sheet of the inputs shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sheet {
    /// Every input in every state, painted as it would look.
    States,
    /// The open lists, and a number being typed.
    Open,
    /// Every input at rest in the three densities, live.
    Densities,
}

impl Sheet {
    /// Every page.
    pub const ALL: [Self; 3] = [Self::States, Self::Open, Self::Densities];

    /// Its name in file names.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::States => "states",
            Self::Open => "open",
            Self::Densities => "densities",
        }
    }
}

/// The table a review sheet is laid out on: a title, a head per column
/// and a name per row. A sheet is a picture for reviewers and no part of
/// Sue's interface, so what it says is not in the language database.
pub(in super::super) struct Table {
    /// The top left corner of the first cell.
    pub(super) origin: Pos2,
    /// The size of a cell.
    pub(super) cell: Vec2,
}

impl Table {
    /// The width of the column that names the rows.
    pub(super) const NAMES: f32 = 168.0;

    /// The height of the title and the column heads.
    pub(super) const HEAD: f32 = 84.0;

    /// Paints the ground, the `title` and the heads of `columns`, and
    /// makes room for `rows` rows no higher than `tallest`.
    pub(in super::super) fn new(
        painter: &Painter,
        rect: Rect,
        theme: &Theme,
        title: &str,
        columns: &[&str],
        rows: usize,
        tallest: f32,
    ) -> Self {
        let card = rect.shrink(theme.space(Space::S6));
        painter.rect(
            card,
            theme.radius(Radius::Lg),
            theme.surface(1),
            theme.hairline(),
            StrokeKind::Inside,
        );
        let inner = card.shrink(theme.space(Space::S7));
        painter.text(
            inner.left_top(),
            Align2::LEFT_TOP,
            title,
            theme.text_font(TextRole::Heading),
            theme.text,
        );
        let origin = pos2(inner.left() + Self::NAMES, inner.top() + Self::HEAD);
        let cell = vec2(
            (inner.width() - Self::NAMES) / columns.len().max(1) as f32,
            ((inner.height() - Self::HEAD) / rows.max(1) as f32).min(tallest),
        );
        for (column, head) in columns.iter().enumerate() {
            painter.text(
                pos2(
                    origin.x + cell.x * column as f32,
                    origin.y - theme.space(Space::S5),
                ),
                Align2::LEFT_BOTTOM,
                head,
                theme.text_font(TextRole::Caption),
                theme.text_muted(),
            );
        }
        Self { origin, cell }
    }

    /// The cell at `row` and `column`.
    pub(in super::super) fn cell(&self, row: usize, column: usize) -> Rect {
        Rect::from_min_size(
            self.origin + vec2(self.cell.x * column as f32, self.cell.y * row as f32),
            self.cell,
        )
    }

    /// The place of something `size` large in the cell at `row` and
    /// `column`: at its left, centered on its height.
    pub(in super::super) fn place(&self, row: usize, column: usize, size: Vec2) -> Rect {
        let cell = self.cell(row, column);
        Rect::from_min_size(pos2(cell.left(), cell.center().y - size.y / 2.0), size)
    }

    /// Writes the name of `row`.
    pub(in super::super) fn name(&self, painter: &Painter, theme: &Theme, row: usize, name: &str) {
        let cell = self.cell(row, 0);
        painter.text(
            pos2(cell.left() - Self::NAMES, cell.center().y),
            Align2::LEFT_CENTER,
            name,
            theme.text_font(TextRole::Caption),
            theme.text_muted(),
        );
    }
}

/// The names of the columns of a states sheet, and the look of each.
pub(in super::super) const STATES: [(&str, Look); 5] = [
    ("Rest", Look::REST),
    ("Hover", Look::HOVER),
    ("Pressed", Look::PRESSED),
    ("Focus or typing", Look::FOCUS),
    ("Disabled", Look::DISABLED),
];

/// What a text-like field of the sheet holds: what is typed, the hint,
/// and whether it is a search field.
pub(super) struct Sample {
    pub(super) text: &'static str,
    pub(super) hint: &'static str,
    pub(super) search: bool,
}

/// Paints a text field of the sheet in `look`: its body, its text or hint,
/// and, while it is typed in, a caret after the text.
pub(super) fn paint_text_sample(
    painter: &Painter,
    rect: Rect,
    theme: &Theme,
    density: Density,
    sample: &Sample,
    look: Look,
    typing: bool,
) {
    let look = Look {
        active: if typing { 1.0 } else { look.active },
        focus: 0.0,
        ..look
    };
    painter.add(body_shape(theme, rect, Body::Inset, look));
    let fill = body_fill(theme, Body::Inset, look);
    let clearable = sample.search && look.enabled && !sample.text.is_empty();
    let trailing = if clearable { rect.height() } else { 0.0 };
    let (left, right) = text_margins(rect, theme, density, sample.search, trailing);
    if sample.search {
        icons::paint(
            painter,
            leading_square(rect, theme, density),
            Icon::Search,
            quiet_ink(theme, look, fill),
        );
    }
    let (shown, ink) = if sample.text.is_empty() {
        (sample.hint, quiet_ink(theme, look, fill))
    } else {
        (sample.text, field_ink(theme, look))
    };
    let galley = line(
        painter,
        shown,
        theme.text_font(TextRole::Body),
        rect.width() - left - right,
    );
    let width = if sample.text.is_empty() {
        0.0
    } else {
        galley.size().x
    };
    painter.galley(
        pos2(rect.left() + left, rect.center().y - galley.size().y / 2.0),
        galley,
        ink,
    );
    if typing {
        paint_caret(painter, rect.left() + left + width + 1.0, rect, theme);
    }
    if clearable {
        let square = trailing_square(rect);
        paint_clear(
            painter,
            square.shrink(square.height() * 0.2),
            theme,
            look.hover,
            quiet_ink(theme, look, fill),
        );
    }
}

/// Paints a number field of the sheet in `look`. While it is typed in it
/// shows what is typed (all of it chosen) and the unit.
#[allow(clippy::too_many_arguments, reason = "one sample in one state")]
pub(in super::super) fn paint_number_sample(
    painter: &Painter,
    rect: Rect,
    theme: &Theme,
    density: Density,
    value: f64,
    suffix: &str,
    look: Look,
    typed: Option<&str>,
) {
    let typing = typed.is_some();
    let invalid = typed.is_some_and(|text| parse_number(text, suffix).is_none());
    let look = Look {
        active: if typing { 1.0 } else { look.active },
        focus: 0.0,
        invalid,
        ..look
    };
    painter.add(body_shape(theme, rect, Body::Inset, look));
    let Some(typed) = typed else {
        paint_number_face(
            painter,
            rect,
            theme,
            density,
            &shown_number(value, 0),
            suffix,
            look,
        );
        return;
    };
    let fill = body_fill(theme, Body::Inset, look);
    let padding = side_padding(theme, density);
    let font = theme.text_font(TextRole::Body);
    let mut right = rect.right() - padding;
    if !suffix.is_empty() {
        let unit = line(painter, suffix, font.clone(), f32::INFINITY);
        right -= unit.size().x;
        painter.galley(
            pos2(right, rect.center().y - unit.size().y / 2.0),
            unit,
            quiet_ink(theme, look, fill),
        );
        right -= unit_gap(theme);
    }
    let galley = line(painter, typed, font, f32::INFINITY);
    let text_rect = Rect::from_min_size(
        pos2(
            right - galley.size().x,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley.size(),
    );
    if !invalid {
        painter.rect_filled(text_rect, 0.0, theme.selection);
    }
    painter.galley(
        text_rect.min,
        galley,
        if invalid {
            theme.text
        } else {
            theme.selection_text
        },
    );
    if invalid {
        paint_caret(painter, text_rect.right() + 1.0, rect, theme);
        paint_invalid_mark(painter, rect, theme, density);
    }
}

/// Draws the review sheet `page` of the inputs over `rect`, in `theme`,
/// at the scale of the painter.
pub fn sheet(painter: &Painter, rect: Rect, theme: &Theme, page: Sheet) {
    match page {
        Sheet::States => states_sheet(painter, rect, theme),
        Sheet::Open => open_sheet(painter, rect, theme),
        Sheet::Densities => densities_sheet(painter, rect, theme),
    }
}

pub(super) fn states_sheet(painter: &Painter, rect: Rect, theme: &Theme) {
    let density = Density::Regular;
    let columns: Vec<&str> = STATES.iter().map(|(name, _)| *name).collect();
    let rows: [&str; 9] = [
        "Text field, empty",
        "Text field",
        "Search field, empty",
        "Search field",
        "Number field",
        "Number field, unit",
        "Number field, typo",
        "Dropdown",
        "Combo",
    ];
    let table = Table::new(
        painter,
        rect,
        theme,
        "Inputs",
        &columns,
        rows.len(),
        density.control_height() + theme.space(Space::S6),
    );
    let size = vec2(
        (table.cell(0, 0).width() - theme.space(Space::S6)).min(220.0),
        density.control_height(),
    );
    for (row, name) in rows.iter().enumerate() {
        table.name(painter, theme, row, name);
        for (column, (_, look)) in STATES.iter().enumerate() {
            let place = table.place(row, column, size);
            let typing = column == 3;
            match row {
                0..=3 => {
                    let sample = Sample {
                        text: if row % 2 == 1 { "Morning light" } else { "" },
                        hint: if row < 2 { "Title" } else { "Search" },
                        search: row >= 2,
                    };
                    paint_text_sample(painter, place, theme, density, &sample, *look, typing);
                }
                4 | 5 => {
                    let (value, suffix) = if row == 4 { (24.0, "") } else { (1200.0, "px") };
                    let typed = typing.then(|| plain_number(value, 0));
                    paint_number_sample(
                        painter,
                        place,
                        theme,
                        density,
                        value,
                        suffix,
                        *look,
                        typed.as_deref(),
                    );
                }
                6 => {
                    let typed = (column != 4).then_some("12x");
                    paint_number_sample(painter, place, theme, density, 12.0, "px", *look, typed);
                }
                7 => {
                    let look = if typing { Look::FOCUS } else { *look };
                    paint_dropdown(painter, place, theme, density, "Multiply", look, 0.0);
                }
                _ => {
                    let sample = Sample {
                        text: "12",
                        hint: "",
                        search: false,
                    };
                    paint_text_sample(painter, place, theme, density, &sample, *look, typing);
                    let square = trailing_square(place);
                    paint_combo_button(
                        painter,
                        square,
                        theme,
                        density,
                        *look,
                        if column == 1 || column == 2 { 1.0 } else { 0.0 },
                        0.0,
                    );
                }
            }
        }
    }
}

/// The blend modes the open sheet lists (Sue's own, in its order): a long
/// list, as dropdowns hold.
pub(super) const SAMPLE_OPTIONS: [&str; 16] = [
    "Normal",
    "Darken",
    "Multiply",
    "Color Burn",
    "Linear Burn",
    "Subtract",
    "Darker Color",
    "Lighten",
    "Screen",
    "Color Dodge",
    "Add",
    "Lighter Color",
    "Overlay",
    "Soft Light",
    "Hard Light",
    "Vivid Light",
];

/// Paints an open list of `options` under `anchor` as it would hang in
/// `screen`, `chosen` checked and `lit` highlighted, scrolled `scroll`
/// rows down. Returns where it lies.
#[allow(clippy::too_many_arguments, reason = "one list and how it lies")]
pub(super) fn paint_open_list(
    painter: &Painter,
    anchor: Rect,
    screen: Rect,
    options: &[&str],
    chosen: Option<usize>,
    lit: usize,
    scroll: usize,
    theme: &Theme,
    density: Density,
) -> Rect {
    let metrics = ListMetrics::new(theme, density);
    let width = list_width(painter, options, theme, density);
    let place = list_rect(anchor, screen, width, options.len(), &metrics);
    paint_list_ground(painter, place, theme, &metrics);
    let inner = place.shrink(metrics.padding);
    let clipped = painter.with_clip_rect(inner);
    for (index, option) in options.iter().enumerate().skip(scroll) {
        let top = inner.top() + (index - scroll) as f32 * metrics.row;
        if top >= inner.bottom() {
            break;
        }
        let row = Rect::from_min_size(pos2(inner.left(), top), vec2(inner.width(), metrics.row));
        paint_row(
            &clipped,
            row,
            option,
            chosen == Some(index),
            index == lit,
            theme,
            density,
            &metrics,
        );
    }
    place
}

pub(super) fn open_sheet(painter: &Painter, rect: Rect, theme: &Theme) {
    let columns = ["Compact", "Regular", "Touch"];
    let table = Table::new(
        painter,
        rect,
        theme,
        "Inputs, open",
        &columns,
        1,
        f32::INFINITY,
    );
    for (column, density) in Density::ALL.into_iter().enumerate() {
        let cell = table.cell(0, column);
        let width = (cell.width() - theme.space(Space::S7)).min(240.0);
        let mut top = cell.top();
        let at = |top: f32, height: f32| {
            Rect::from_min_size(pos2(cell.left(), top), vec2(width, height))
        };
        let height = density.control_height();
        // A dropdown open on its chosen answer, the pointer on another.
        let anchor = at(top, height);
        paint_dropdown(
            painter,
            anchor,
            theme,
            density,
            "Multiply",
            Look::ACTIVE,
            1.0,
        );
        let screen = Rect::from_min_max(anchor.min, pos2(cell.right(), rect.bottom()));
        let options = &SAMPLE_OPTIONS[..6];
        let list = paint_open_list(
            painter,
            anchor,
            screen,
            options,
            Some(2),
            4,
            0,
            theme,
            density,
        );
        top = list.bottom() + theme.space(Space::S7);
        // A combo being typed in, its list on the first match.
        let anchor = at(top, height);
        let sample = Sample {
            text: "1",
            hint: "",
            search: false,
        };
        paint_text_sample(painter, anchor, theme, density, &sample, Look::REST, true);
        paint_combo_button(
            painter,
            trailing_square(anchor),
            theme,
            density,
            Look::ACTIVE,
            0.0,
            1.0,
        );
        let sizes = ["8", "10", "12", "14", "18", "24"];
        let list = paint_open_list(
            painter,
            anchor,
            Rect::from_min_max(anchor.min, pos2(cell.right(), rect.bottom())),
            &sizes,
            None,
            1,
            0,
            theme,
            density,
        );
        top = list.bottom() + theme.space(Space::S7);
        // A long list that scrolls, in a short room.
        let anchor = at(top, height);
        paint_dropdown(
            painter,
            anchor,
            theme,
            density,
            "Overlay",
            Look::ACTIVE,
            1.0,
        );
        let room = Rect::from_min_max(
            anchor.min,
            pos2(cell.right(), anchor.bottom() + 5.5 * density.row()),
        );
        let list = paint_open_list(
            painter,
            anchor,
            room,
            &SAMPLE_OPTIONS,
            Some(12),
            12,
            8,
            theme,
            density,
        );
        top = list.bottom() + theme.space(Space::S7);
        // A number being typed: all of it chosen, then a typo.
        let field = at(top, height);
        top = field.bottom() + theme.space(Space::S6);
        let field = Rect::from_min_size(field.min, vec2(width.min(120.0), height));
        paint_number_sample(
            painter,
            field,
            theme,
            density,
            35.0,
            "%",
            Look::REST,
            Some(&plain_number(35.0, 0)),
        );
        let field = at(top, height);
        top = field.bottom() + theme.space(Space::S6);
        let field = Rect::from_min_size(field.min, vec2(width.min(120.0), height));
        paint_number_sample(
            painter,
            field,
            theme,
            density,
            35.0,
            "%",
            Look::REST,
            Some("3,5,"),
        );
    }
}

/// The live column of one density: one of each input, as a studio draws
/// them.
pub(super) fn live_column(ui: &mut Ui, theme: &Theme) {
    let width = ui.available_width();
    let mut empty = String::new();
    let mut title = "Morning light".to_owned();
    let mut search = "lin".to_owned();
    let mut number = 24.0;
    let mut size = 1200.0;
    let mut chosen = 2;
    let mut points = "12".to_owned();
    text_field("empty", &mut empty)
        .hint("Title")
        .width(width)
        .show(ui, theme);
    text_field("title", &mut title).width(width).show(ui, theme);
    search_field("search", &mut search)
        .hint("Search")
        .width(width)
        .show(ui, theme);
    ui.horizontal(|ui| {
        number_field("number", &mut number).show(ui, theme);
        number_field("size", &mut size)
            .suffix("px")
            .range(1.0..=4000.0)
            .show(ui, theme);
    });
    dropdown("blend", &mut chosen, &SAMPLE_OPTIONS).show(ui, theme);
    combo("points", &mut points, &["8", "10", "12", "14"])
        .width(width.min(140.0))
        .show(ui, theme);
    text_field("disabled", &mut title)
        .width(width)
        .enabled(false)
        .show(ui, theme);
}

pub(super) fn densities_sheet(painter: &Painter, rect: Rect, theme: &Theme) {
    let columns = ["Compact", "Regular", "Touch"];
    let table = Table::new(
        painter,
        rect,
        theme,
        "Inputs, live",
        &columns,
        1,
        f32::INFINITY,
    );
    for (column, density) in Density::ALL.into_iter().enumerate() {
        let cell = table.cell(0, column);
        let room = Rect::from_min_max(
            cell.min,
            pos2(
                cell.right() - theme.space(Space::S7),
                rect.bottom() - theme.space(Space::S9),
            ),
        );
        let mut ui = Ui::new(
            painter.ctx().clone(),
            Id::unique(("sue-inputs-sheet", column)),
            UiBuilder::new().max_rect(room).layer_id(painter.layer_id()),
        );
        ui.spacing_mut().item_spacing = Vec2::splat(theme.space(Space::S5));
        density.scope(&mut ui, |ui| live_column(ui, theme));
    }
}
