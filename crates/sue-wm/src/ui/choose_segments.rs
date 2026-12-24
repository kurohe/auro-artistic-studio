//! The segmented strip.

use super::*;

/// A few answers side by side in one frame. Made by [`segmented`].
#[derive(Clone, Debug)]
#[must_use = "a control is drawn by `show`"]
pub struct Segmented<'a, T> {
    pub(super) salt: IdSalt,
    pub(super) options: &'a [T],
    pub(super) icons: &'a [Icon],
    pub(super) chosen: Option<usize>,
    pub(super) enabled: bool,
    pub(super) full_width: bool,
    pub(super) icons_only: bool,
}

/// What a [`Segmented`] answers with.
#[derive(Clone, Debug)]
pub struct SegmentedResponse {
    /// The whole strip.
    pub response: Response,
    /// The answer asked for in this frame, by a click or an arrow key.
    pub picked: Option<usize>,
}

/// A strip of `options` of which `chosen` holds. The arrow keys walk
/// it, and the answer follows them.
pub fn segmented<T: AsRef<str>>(
    salt: impl AsIdSalt,
    options: &[T],
    chosen: Option<usize>,
) -> Segmented<'_, T> {
    Segmented {
        salt: IdSalt::new(salt),
        options,
        icons: &[],
        chosen,
        enabled: true,
        full_width: false,
        icons_only: false,
    }
}

impl<'a, T: AsRef<str>> Segmented<'a, T> {
    /// Gives the options icons, in their order.
    pub fn icons(mut self, icons: &'a [Icon]) -> Self {
        self.icons = icons;
        self
    }

    /// Shows only the icons. The options' names are still read out, and
    /// shown when the pointer rests on one.
    pub fn icons_only(mut self) -> Self {
        self.icons_only = true;
        self
    }

    /// Whether the answer can be changed.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Makes it as wide as the room it is shown in, with equal cells.
    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    pub(super) fn label(&self, index: usize) -> &str {
        if self.icons_only && self.icons.get(index).is_some() {
            ""
        } else {
            self.options[index].as_ref()
        }
    }

    /// The space between the frame and the cells, and between cells.
    pub(super) fn inset(theme: &Theme) -> f32 {
        theme.space(Space::S1)
    }

    pub(super) fn cell_padding(theme: &Theme, density: Density) -> f32 {
        theme.space(match density {
            Density::Compact => Space::S4,
            Density::Regular => Space::S5,
            Density::Touch => Space::S6,
        })
    }

    /// The width a cell takes when nothing stretches it.
    pub(super) fn cell_width(&self, index: usize, painter: &Painter, theme: &Theme, density: Density) -> f32 {
        let label = self.label(index);
        let mut width = Self::cell_padding(theme, density) * 2.0;
        if self.icons.get(index).is_some() {
            width += density.icon();
            if !label.is_empty() {
                width += theme.space(Space::S3);
            }
        }
        if !label.is_empty() {
            width += line(
                painter,
                label,
                theme.text_font(TextRole::Body),
                f32::INFINITY,
            )
            .size()
            .x;
        }
        width.ceil()
    }

    /// The size it takes when nothing stretches it.
    #[must_use]
    pub fn size(&self, painter: &Painter, theme: &Theme, density: Density) -> Vec2 {
        let count = self.options.len();
        let cells: f32 = (0..count)
            .map(|index| self.cell_width(index, painter, theme, density))
            .sum();
        let inset = Self::inset(theme);
        vec2(
            cells + inset * (count.saturating_sub(1) as f32 + 2.0),
            density.control_height(),
        )
    }

    /// The cells inside `rect`. Room beyond what the cells need is
    /// shared out evenly; with [`full_width`](Self::full_width) all
    /// cells are equally wide.
    pub(super) fn cells(&self, rect: Rect, painter: &Painter, theme: &Theme, density: Density) -> Vec<Rect> {
        let count = self.options.len();
        if count == 0 {
            return Vec::new();
        }
        let inset = Self::inset(theme);
        let room = (rect.width() - inset * (count as f32 + 1.0)).max(0.0);
        let natural: Vec<f32> = (0..count)
            .map(|index| self.cell_width(index, painter, theme, density))
            .collect();
        let needed: f32 = natural.iter().sum();
        let widths: Vec<f32> = if self.full_width || needed <= 0.0 {
            vec![room / count as f32; count]
        } else if room >= needed {
            let spare = (room - needed) / count as f32;
            natural.iter().map(|width| width + spare).collect()
        } else {
            natural.iter().map(|width| width * room / needed).collect()
        };
        let mut left = rect.left() + inset;
        widths
            .into_iter()
            .map(|width| {
                let cell = Rect::from_min_max(
                    pos2(left, rect.top() + inset),
                    pos2(left + width, rect.bottom() - inset),
                );
                left += width + inset;
                cell
            })
            .collect()
    }

    /// Shows it in the layout of `ui`.
    pub fn show(self, ui: &mut Ui, theme: &Theme) -> SegmentedResponse {
        let mut size = self.size(ui.painter(), theme, Density::of(ui));
        let room = ui.available_width();
        if self.full_width && room.is_finite() {
            size.x = size.x.max(room);
        }
        let rect = place(ui, size);
        self.show_at(ui, rect, theme)
    }

    /// Shows it at `rect`, where the caller lays things out by hand.
    pub fn show_at(self, ui: &Ui, rect: Rect, theme: &Theme) -> SegmentedResponse {
        let density = Density::of(ui);
        let enabled = self.enabled && ui.is_enabled();
        let id = control_id(ui, self.salt);
        let response = ui.interact(rect, id, egui::Sense::hover());
        response.widget_info(|| WidgetInfo::new(Role::RadioGroup));
        let cells = self.cells(rect, ui.painter(), theme, density);
        let mut picked = None;
        let members: Vec<Response> = cells
            .iter()
            .enumerate()
            .map(|(index, cell)| {
                let member = interact(ui, *cell, id.with(index), enabled);
                let (name, on) = (self.options[index].as_ref(), self.chosen == Some(index));
                member.widget_info(|| WidgetInfo::selected(Role::RadioButton, enabled, on, name));
                if member.clicked() {
                    picked = Some(index);
                }
                if self.label(index).is_empty() && !name.is_empty() {
                    member.on_hover_text(name)
                } else {
                    member
                }
            })
            .collect();
        if let Some(index) = rove(ui, &members, Roving::Horizontal) {
            picked = Some(index);
        }
        if ui.is_rect_visible(rect) {
            // The thumb slides to the chosen cell on the spring. It is
            // kept as an offset from the strip, so that scrolling the
            // strip moves nothing.
            let thumb = self.chosen.and_then(|index| cells.get(index)).map(|cell| {
                let left = motion::spring(
                    ui.ctx(),
                    id.with("sue-thumb-left"),
                    cell.left() - rect.left(),
                );
                // A bouncy spring never swings it out of the strip.
                let width = motion::spring(ui.ctx(), id.with("sue-thumb-width"), cell.width())
                    .clamp(0.0, rect.width());
                let left = left.clamp(0.0, (rect.width() - width).max(0.0));
                Rect::from_min_size(
                    pos2(rect.left() + left, cell.top()),
                    vec2(width, cell.height()),
                )
            });
            let visuals: Vec<Visual> = members
                .iter()
                .map(|member| Visual::of(ui, member, enabled))
                .collect();
            self.paint(ui.painter(), rect, theme, density, &visuals, thumb);
        }
        SegmentedResponse { response, picked }
    }

    pub(super) fn paint(
        &self,
        painter: &Painter,
        rect: Rect,
        theme: &Theme,
        density: Density,
        visuals: &[Visual],
        thumb: Option<Rect>,
    ) {
        let enabled = visuals.first().is_none_or(|visual| visual.enabled);
        let radius = theme.radius(Radius::Md).min(rect.height() / 2.0);
        let inner = nested_radius(radius, Self::inset(theme));
        let track = theme.surface(0);
        painter.rect(
            rect,
            radius,
            track,
            Stroke::new(theme.border_width, edge(theme)),
            StrokeKind::Inside,
        );
        if let Some(thumb) = thumb {
            let (fill, stroke) = if enabled {
                (theme.fill_selected(), theme.hairline_active())
            } else {
                (
                    mix(track, theme.fill_selected(), 0.5),
                    Stroke::new(theme.border_width, disabled_ink(theme)),
                )
            };
            painter.rect(thumb, inner, fill, stroke, StrokeKind::Inside);
        }
        let cells = self.cells(rect, painter, theme, density);
        for (index, (cell, visual)) in cells.iter().zip(visuals).enumerate() {
            let on = self.chosen == Some(index);
            if visual.enabled && !on {
                let fill = if visual.pressed {
                    theme.fill_pressed()
                } else {
                    theme.fill_hover().gamma_multiply(visual.hover)
                };
                painter.rect_filled(*cell, inner, fill);
            }
            let ink = if !visual.enabled {
                disabled_ink(theme)
            } else if on {
                theme.text
            } else {
                mix(theme.text_muted_on(track), theme.text, visual.hover)
            };
            let label = self.label(index);
            let icon = self.icons.get(index).copied();
            let side = density.icon();
            let gap = if icon.is_some() && !label.is_empty() {
                theme.space(Space::S3)
            } else {
                0.0
            };
            let lead = if icon.is_some() { side + gap } else { 0.0 };
            let room = cell.width() - Self::cell_padding(theme, density) - lead;
            let text = line(painter, label, theme.text_font(TextRole::Body), room);
            let width = if label.is_empty() { 0.0 } else { text.size().x };
            let mut left = cell.center().x - (lead + width) / 2.0;
            if let Some(icon) = icon {
                icons::paint(
                    painter,
                    Rect::from_center_size(
                        pos2(left + side / 2.0, cell.center().y),
                        Vec2::splat(side),
                    ),
                    icon,
                    ink,
                );
                left += lead;
            }
            if !label.is_empty() {
                paint_line(painter, left, cell.center().y, text, ink);
            }
            let corner = CornerRadius::same(inner.round().clamp(0.0, 255.0) as u8);
            paint_inner_ring(painter, *cell, corner, theme.focus(), visual.focus, theme);
        }
    }
}
