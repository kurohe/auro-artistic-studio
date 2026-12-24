//! Review sheets of every button.

use super::*;

/// What a review sheet shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sheet {
    /// Every control in every state, painted as it would look.
    States,
    /// Every control at rest in the three densities, live.
    Densities,
}

impl Sheet {
    /// Both.
    pub const ALL: [Self; 2] = [Self::States, Self::Densities];

    /// Its name in file names: `states`, `densities`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::States => "states",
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
    /// makes room for `rows` rows.
    pub(in super::super) fn new(
        painter: &Painter,
        rect: Rect,
        theme: &Theme,
        title: &str,
        columns: &[&str],
        rows: usize,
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
            egui::Align2::LEFT_TOP,
            title,
            theme.text_font(TextRole::Heading),
            theme.text,
        );
        let origin = pos2(inner.left() + Self::NAMES, inner.top() + Self::HEAD);
        let cell = vec2(
            (inner.width() - Self::NAMES) / columns.len().max(1) as f32,
            ((inner.height() - Self::HEAD) / rows.max(1) as f32).min(56.0),
        );
        for (column, head) in columns.iter().enumerate() {
            painter.text(
                pos2(
                    origin.x + cell.x * column as f32,
                    origin.y - theme.space(Space::S5),
                ),
                egui::Align2::LEFT_BOTTOM,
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
            egui::Align2::LEFT_CENTER,
            name,
            theme.text_font(TextRole::Caption),
            theme.text_muted(),
        );
    }
}

/// Lays `columns` live columns out over `rect`, one per density, with a
/// title: the ground of a [`Sheet::Densities`] page. `column` draws one.
pub(in super::super) fn density_columns(
    painter: &Painter,
    rect: Rect,
    theme: &Theme,
    title: &str,
    mut column: impl FnMut(&mut Ui, Density),
) {
    let names = ["Compact", "Regular", "Touch"];
    let table = Table::new(painter, rect, theme, title, &names, 1);
    for (index, density) in Density::ALL.into_iter().enumerate() {
        let top = table.cell(0, index).left_top();
        let room = Rect::from_min_max(
            top,
            pos2(
                top.x + table.cell.x - theme.space(Space::S7),
                rect.bottom() - theme.space(Space::S9),
            ),
        );
        let mut ui = Ui::new(
            painter.ctx().clone(),
            Id::unique(("sue-ui-sheet", title, index)),
            UiBuilder::new().max_rect(room).layer_id(painter.layer_id()),
        );
        ui.spacing_mut().item_spacing = Vec2::splat(theme.space(Space::S5));
        density.scope(&mut ui, |ui| column(ui, density));
    }
}

/// Draws the review sheet `page` of the buttons over `rect`: what a
/// reviewer looks at to judge every button in every state. It is drawn
/// in `theme`, at the scale of the painter.
pub fn sheet(painter: &Painter, rect: Rect, theme: &Theme, page: Sheet) {
    match page {
        Sheet::States => states_sheet(painter, rect, theme),
        Sheet::Densities => {
            density_columns(painter, rect, theme, "Buttons", |ui, _| {
                live_column(ui, theme);
            });
        }
    }
}

/// One row of the states sheet: its name, and how to paint its control
/// at a place found from the control's size.
pub(super) type StateRow<'a> = (&'a str, PaintCell<'a>);

/// Paints one control of the states sheet into the cell at a row and a
/// column of the table, in a state.
pub(super) type PaintCell<'a> = Box<dyn Fn(&Table, usize, usize, Visual) + 'a>;

pub(super) fn states_sheet(painter: &Painter, rect: Rect, theme: &Theme) {
    let density = Density::Regular;
    let labelled = |make: fn() -> Button<'static>| -> PaintCell<'_> {
        Box::new(move |table, row, column, visual| {
            let button = make();
            let place = table.place(row, column, button.size(painter, theme, density));
            button.paint(painter, place, theme, density, visual);
        })
    };
    let icon = |make: fn() -> IconButton<'static>| -> PaintCell<'_> {
        Box::new(move |table, row, column, visual| {
            let button = make();
            let place = table.place(row, column, button.size(density));
            button.paint(painter, place, theme, density, visual);
        })
    };
    let split = |make: fn() -> SplitButton<'static>, half: usize| -> PaintCell<'_> {
        Box::new(move |table, row, column, visual| {
            let button = make();
            let place = table.place(row, column, button.size(painter, theme, density));
            let rest = Visual {
                enabled: visual.enabled,
                ..Visual::REST
            };
            let mut visuals = [rest; 2];
            visuals[half] = visual;
            button.paint(painter, place, theme, density, visuals, 0.0);
        })
    };
    let rows: Vec<StateRow<'_>> = vec![
        ("Primary", labelled(|| button(0, "Save").primary())),
        ("Secondary", labelled(|| button(0, "Cancel"))),
        ("Ghost", labelled(|| button(0, "Skip").ghost())),
        ("Danger", labelled(|| button(0, "Delete").danger())),
        (
            "Primary with icon",
            labelled(|| button(0, "New picture").primary().icon(Icon::Picture)),
        ),
        (
            "Secondary with icon",
            labelled(|| button(0, "Open folder").icon(Icon::Folder)),
        ),
        (
            "Danger with icon",
            labelled(|| button(0, "Delete layer").danger().icon(Icon::Delete)),
        ),
        ("Toggle, off", labelled(|| toggle_button(0, "Snap", false))),
        ("Toggle, on", labelled(|| toggle_button(0, "Snap", true))),
        (
            "Icon button",
            icon(|| icon_button(0, Icon::Settings, "Settings")),
        ),
        (
            "Icon button, quiet",
            icon(|| icon_button(0, Icon::Search, "Search").quiet()),
        ),
        (
            "Icon toggle, on",
            icon(|| icon_button(0, Icon::Star, "Favorite").selected(true)),
        ),
        (
            "Icon button, framed",
            icon(|| icon_button(0, Icon::Folder, "Open").kind(ButtonKind::Secondary)),
        ),
        (
            "Split, label half",
            split(|| split_button(0, "Export", "More ways to export"), 0),
        ),
        (
            "Split primary, menu half",
            split(|| split_button(0, "Save", "More ways to save").primary(), 1),
        ),
        (
            "Link",
            Box::new(|table, row, column, visual| {
                let link = link(0, "Read the guide");
                let place = table.place(row, column, link.size(painter, theme));
                link.paint(painter, place, theme, visual);
            }),
        ),
    ];
    let heads = Visual::STATES.map(|(name, _)| name);
    let table = Table::new(painter, rect, theme, "Buttons", &heads, rows.len());
    for (row, (name, paint)) in rows.iter().enumerate() {
        table.name(painter, theme, row, name);
        for (column, (_, visual)) in Visual::STATES.into_iter().enumerate() {
            paint(&table, row, column, visual);
        }
    }
}

/// Every button, live and at rest, at the density of `ui`.
pub(super) fn live_column(ui: &mut Ui, theme: &Theme) {
    ui.horizontal_wrapped(|ui| {
        let _ = button("primary", "Save").primary().show(ui, theme);
        let _ = button("secondary", "Cancel").show(ui, theme);
        let _ = button("ghost", "Skip").ghost().show(ui, theme);
        let _ = button("danger", "Delete").danger().show(ui, theme);
    });
    ui.horizontal_wrapped(|ui| {
        let _ = button("new", "New picture")
            .primary()
            .icon(Icon::Picture)
            .show(ui, theme);
        let _ = button("open", "Open folder")
            .icon(Icon::Folder)
            .show(ui, theme);
    });
    ui.horizontal_wrapped(|ui| {
        let _ = toggle_button("snap", "Snap", true).show(ui, theme);
        let _ = toggle_button("grid", "Grid", false).show(ui, theme);
        let _ = button("off", "Not now").enabled(false).show(ui, theme);
    });
    ui.horizontal_wrapped(|ui| {
        let _ = icon_button("settings", Icon::Settings, "Settings").show(ui, theme);
        let _ = icon_button("search", Icon::Search, "Search")
            .quiet()
            .show(ui, theme);
        let _ = icon_button("star", Icon::Star, "Favorite")
            .selected(true)
            .show(ui, theme);
        let _ = icon_button("eye", Icon::Eye, "Show")
            .selected(false)
            .show(ui, theme);
        let _ = icon_button("folder", Icon::Folder, "Open")
            .kind(ButtonKind::Secondary)
            .show(ui, theme);
        let _ = icon_button("delete", Icon::Delete, "Delete")
            .enabled(false)
            .show(ui, theme);
    });
    ui.horizontal_wrapped(|ui| {
        let _ = split_button("export", "Export", "More ways to export").show(ui, theme);
        let _ = split_button("save", "Save", "More ways to save")
            .primary()
            .show(ui, theme);
    });
    ui.horizontal_wrapped(|ui| {
        let _ = link("guide", "Read the guide").show(ui, theme);
        let _ = link("notes", "Release notes")
            .role(TextRole::Caption)
            .show(ui, theme);
    });
    let _ = button("wide", "As wide as the column")
        .full_width()
        .show(ui, theme);
}
