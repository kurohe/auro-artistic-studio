//! Review sheets of every slider.

use super::*;

// ----- The review sheet ---------------------------------------------------------

/// What a review sheet of the sliders shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sheet {
    /// Every slider in every state, painted as it would look.
    States,
    /// Every slider in the three densities, live.
    Densities,
}

impl Sheet {
    /// Both pages.
    pub const ALL: [Self; 2] = [Self::States, Self::Densities];

    /// Its name in file names.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::States => "states",
            Self::Densities => "densities",
        }
    }
}

/// Draws the review sheet `page` of the sliders over `rect`, in `theme`,
/// at the scale of the painter.
pub fn sheet(painter: &Painter, rect: Rect, theme: &Theme, page: Sheet) {
    match page {
        Sheet::States => states_sheet(painter, rect, theme),
        Sheet::Densities => densities_sheet(painter, rect, theme),
    }
}

pub(super) fn states_sheet(painter: &Painter, rect: Rect, theme: &Theme) {
    let density = Density::Regular;
    let split = rect.top() + rect.height() * 0.62;
    let upper = Rect::from_min_max(rect.min, pos2(rect.right(), split));
    let lower = Rect::from_min_max(pos2(rect.left(), split - theme.space(Space::S6)), rect.max);
    let columns: Vec<&str> = STATES.iter().map(|(name, _)| *name).collect();
    let rows = ["Slider", "Slider, label and field", "Range", "Wedge"];
    let table = Table::new(
        painter,
        upper,
        theme,
        "Sliders",
        &columns,
        rows.len(),
        density.control_height() + theme.space(Space::S7),
    );
    let width = (table.cell(0, 0).width() - theme.space(Space::S6)).min(230.0);
    for (row, name) in rows.iter().enumerate() {
        table.name(painter, theme, row, name);
        for (column, (_, look)) in STATES.iter().enumerate() {
            let place = table.place(row, column, vec2(width, density.control_height()));
            match row {
                0 => {
                    let track = rail_in(place, density);
                    paint_rail(painter, track, 0.0, 0.6, theme, *look);
                    paint_handle(
                        painter,
                        pos2(track.left() + 0.6 * track.width(), track.center().y),
                        density,
                        theme,
                        *look,
                    );
                }
                1 => paint_slider_sample(painter, place, theme, density, *look),
                2 => {
                    let track = rail_in(place, density);
                    paint_rail(painter, track, 0.25, 0.7, theme, *look);
                    for (share, focused) in [(0.25, false), (0.7, true)] {
                        let handle_look = Look {
                            focus: if focused { look.focus } else { 0.0 },
                            pressed: focused && look.pressed,
                            ..*look
                        };
                        paint_handle(
                            painter,
                            pos2(track.left() + share * track.width(), track.center().y),
                            density,
                            theme,
                            handle_look,
                        );
                    }
                }
                _ => {
                    let place = Rect::from_min_size(
                        pos2(place.left(), place.center().y - wedge_height(density) / 2.0),
                        vec2(width, wedge_height(density)),
                    );
                    paint_wedge(painter, place, 0.45, theme, *look);
                }
            }
        }
    }
    // The tall sliders, a pair in each state.
    let tall = Table::new(
        painter,
        lower,
        theme,
        "Tall sliders: size and opacity",
        &columns,
        1,
        f32::INFINITY,
    );
    for (column, (_, look)) in STATES.iter().enumerate() {
        let cell = tall.cell(0, column);
        let height = (cell.height() - theme.space(Space::S6)).max(40.0);
        for (index, fading) in [false, true].into_iter().enumerate() {
            let lane = Rect::from_min_size(
                pos2(
                    cell.left() + index as f32 * density.icon_button() * 1.5,
                    cell.top(),
                ),
                vec2(density.icon_button(), height),
            );
            let geometry = TallGeometry::new(painter, lane, density, fading);
            paint_tall(
                painter,
                &geometry,
                if fading { 0.8 } else { 0.35 },
                theme,
                *look,
            );
        }
    }
}

/// Paints a slider with a label and a field, as [`Slider::show_at`] lays
/// it out, in `look`.
pub(super) fn paint_slider_sample(
    painter: &Painter,
    place: Rect,
    theme: &Theme,
    density: Density,
    look: Look,
) {
    let gap = theme.space(ROW.gap);
    let label = theme.space(ROW.label_space) * 1.5;
    let field = (density.control_height() * ROW.field_heights).round();
    paint_label(
        painter,
        Rect::from_min_size(place.min, vec2(label, place.height())),
        "Size",
        theme,
        look,
    );
    let room = Rect::from_min_max(
        pos2(place.left() + label + gap, place.top()),
        pos2(place.right() - field - gap, place.bottom()),
    );
    let track = rail_in(room, density);
    paint_rail(painter, track, 0.0, 0.3, theme, look);
    paint_handle(
        painter,
        pos2(track.left() + 0.3 * track.width(), track.center().y),
        density,
        theme,
        look,
    );
    let field_rect = Rect::from_min_max(pos2(place.right() - field, place.top()), place.max);
    let field_look = Look {
        hover: 0.0,
        pressed: false,
        focus: 0.0,
        ..look
    };
    paint_number_sample(
        painter, field_rect, theme, density, 12.0, "px", field_look, None,
    );
}

/// The live column of one density: one of each slider, as a studio draws
/// them.
pub(super) fn live_column(ui: &mut Ui, theme: &Theme) {
    let width = ui.available_width();
    let mut size = 12.0;
    let mut plain = 0.6;
    let mut low = 20.0;
    let mut high = 80.0;
    let mut wedge_value = 40.0;
    let mut tall_size = 30.0;
    let mut opacity = 80.0;
    let mut off = 50.0;
    slider("size", &mut size, 1.0..=1000.0)
        .label("Size")
        .suffix("px")
        .logarithmic()
        .decimals(1)
        .width(width)
        .show(ui, theme);
    slider("plain", &mut plain, 0.0..=1.0)
        .name("Plain")
        .field(false)
        .decimals(2)
        .width(width)
        .show(ui, theme);
    range("range", &mut low, &mut high, 0.0..=100.0)
        .label("Pressure")
        .suffix("%")
        .width(width)
        .show(ui, theme);
    wedge("wedge", &mut wedge_value, 0.0..=100.0)
        .label("Opacity")
        .width(width.min(160.0))
        .show(ui, theme);
    slider("off", &mut off, 0.0..=100.0)
        .label("Disabled")
        .enabled(false)
        .width(width)
        .show(ui, theme);
    ui.horizontal(|ui| {
        let height = ui.spacing().interact_size.y * 6.0;
        tall_slider("tall", &mut tall_size, 1.0..=100.0)
            .label("Size")
            .height(height)
            .show(ui, theme);
        tall_slider("opacity", &mut opacity, 0.0..=100.0)
            .label("Opacity")
            .fading()
            .height(height)
            .show(ui, theme);
    });
}

pub(super) fn densities_sheet(painter: &Painter, rect: Rect, theme: &Theme) {
    let columns = ["Compact", "Regular", "Touch"];
    let table = Table::new(
        painter,
        rect,
        theme,
        "Sliders, live",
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
            Id::unique(("sue-sliders-sheet", column)),
            UiBuilder::new().max_rect(room).layer_id(painter.layer_id()),
        );
        ui.spacing_mut().item_spacing = Vec2::splat(theme.space(Space::S5));
        density.scope(&mut ui, |ui| live_column(ui, theme));
    }
}
