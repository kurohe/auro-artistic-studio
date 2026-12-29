//! Color Theory: a square blended from its corner colors, the right two
//! picked on their cards, a curve over it and harmony marks on the hue
//! band.

use egui::{Color32, Id, Mesh, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use sue_picture::rulers::Path as Ruler;
use sue_wm::Theme;
use sue_wm::ui::{self, Radius};

use crate::color::{self, Hsv};
use crate::panels::item_bank::CanvasDrop;
use crate::studio::SuePaint;

/// The curve's four knots as `[saturation, depth]` (depth is 1 - value),
/// top to bottom.
type Curve = [[f32; 2]; 4];

const DEFAULT: Curve = [[0.251, 0.023], [0.345, 0.3], [0.315, 0.66], [0.197, 0.879]];

/// The line through `curve` on a square of `size` points, back in
/// `[saturation, depth]`: straight from each end knot to the next, and the
/// curve ruler's Bezier between the two inner knots, leaving each the way
/// its end piece runs.
fn trace(curve: &Curve, [width, height]: [f32; 2]) -> Vec<[f32; 2]> {
    let knots = curve.map(|[s, d]| [s * width, d * height]);
    let [a, b, c, d] = knots;
    let reach = (c[0] - b[0]).hypot(c[1] - b[1]) / 3.0;
    // The handle of `knot`, carrying on in the direction from `from`.
    let past = |from: [f32; 2], knot: [f32; 2]| {
        let [x, y] = [knot[0] - from[0], knot[1] - from[1]];
        let scale = reach / x.hypot(y).max(f32::EPSILON);
        [knot[0] + x * scale, knot[1] + y * scale]
    };
    let middle = Ruler::bezier(&[b, past(a, b), past(d, c), c]).points;
    std::iter::once(a)
        .chain(middle)
        .chain([d])
        .map(|[x, y]| clamp([x / width, y / height]))
        .collect()
}

/// How many degrees the first dot starts behind the hue's knob and the
/// second ahead of it.
const SPREAD: [f32; 2] = [40.0, 40.0];

fn clamp([s, d]: [f32; 2]) -> [f32; 2] {
    [s.clamp(0.0, 1.0), d.clamp(0.0, 1.0)]
}

/// The top right and bottom right corners before any are picked.
const CORNERS: [[u8; 3]; 2] = [[0, 255, 0], [0, 0, 0]];

/// A color on the square's right edge and how far down it sits, 0 to 1.
type Stop = (f32, [u8; 3]);

/// The stops before any are picked or moved.
fn default_stops() -> Vec<Stop> {
    vec![(0.0, CORNERS[0]), (1.0, CORNERS[1])]
}

/// The color at `[across, down]` of a square with white at its top left,
/// black at its bottom left and `stops` (two or more, top to bottom) down
/// its right edge. Above the first stop and below the last, their colors
/// carry on.
fn blend(stops: &[Stop], [s, d]: [f32; 2]) -> [u8; 3] {
    let index = stops
        .iter()
        .rposition(|stop| stop.0 <= d)
        .unwrap_or(0)
        .min(stops.len() - 2);
    let ((from, top), (to, bottom)) = (stops[index], stops[index + 1]);
    let part = ((d - from) / (to - from).max(f32::EPSILON)).clamp(0.0, 1.0);
    std::array::from_fn(|i| {
        let left = 255.0 * (1.0 - d);
        let edge = f32::from(top[i]) + (f32::from(bottom[i]) - f32::from(top[i])) * part;
        (left + (edge - left) * s).round().clamp(0.0, 255.0) as u8
    })
}

/// The point `t` of the way along the line's length from its bottom end
/// to its top.
fn along(line: &[[f32; 2]], t: f32) -> [f32; 2] {
    let long = |pair: &[[f32; 2]]| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]);
    let mut left = (1.0 - t.clamp(0.0, 1.0)) * line.windows(2).map(long).sum::<f32>();
    for pair in line.windows(2) {
        let length = long(pair);
        if left <= length && length > 0.0 {
            let part = left / length;
            return std::array::from_fn(|i| pair[0][i] + (pair[1][i] - pair[0][i]) * part);
        }
        left -= length;
    }
    line.last().copied().unwrap_or_default()
}

/// The hue shift `t` of the way along the band: the first dot's at the
/// dark end, none in the middle, the second dot's at the light end.
fn shift_at([behind, ahead]: [f32; 2], t: f32) -> f32 {
    let side = t * 2.0 - 1.0;
    side * if side < 0.0 { behind } else { ahead }
}

/// `rgb` with its hue replaced by `hue`.
fn with_hue(rgb: [u8; 3], hue: f32) -> [u8; 3] {
    let hsv = Hsv::from_rgb(color::unit(rgb));
    let h = hue.rem_euclid(360.0);
    color::bytes(Hsv { h, ..hsv }.to_rgb())
}

const LINE: &str = "sue-paint-color-theory-line";
const BASE: &str = "sue-paint-color-theory-base";

/// The hue at the knob. Only the hue band moves it, so picking a color
/// elsewhere leaves the curve band and the sphere as they are.
pub(super) fn base_hue(ui: &Ui, or: f32) -> f32 {
    ui.data_mut(|data| *data.get_temp_mut_or(Id::new(BASE), or))
}

pub(super) fn set_base_hue(ui: &Ui, hue: f32) {
    ui.data_mut(|data| data.insert_temp(Id::new(BASE), hue));
}

/// The colors under the curve, from its bottom end to its top.
pub(super) fn curve_colors(ui: &Ui) -> Vec<[u8; 3]> {
    const STEPS: u8 = 128;
    let spread: [f32; 2] = ui
        .data(|data| data.get_temp(Id::new("sue-paint-color-harmony")))
        .unwrap_or(SPREAD);
    let base = base_hue(ui, 0.0);
    let (line, corners) = ui.data(|data| {
        (
            data.get_temp::<Vec<[f32; 2]>>(Id::new(LINE)),
            data.get_temp::<Vec<Stop>>(Id::new("sue-paint-color-theory-corners"))
                .unwrap_or_else(default_stops),
        )
    });
    let line = line.unwrap_or_else(|| trace(&DEFAULT, [1000.0, 1000.0]));
    (0..=STEPS)
        .map(|step| {
            let t = f32::from(step) / f32::from(STEPS);
            with_hue(blend(&corners, along(&line, t)), base + shift_at(spread, t))
        })
        .collect()
}

/// A ball lit from the upper left, each point colored by how lit it is:
/// `colors` run from the darkest to the lightest.
fn sphere_mesh(center: Pos2, radius: f32, colors: &[[u8; 3]]) -> Mesh {
    const RINGS: u32 = 48;
    const TURNS: u32 = 96;
    const LIGHT: [f32; 3] = [-0.48, -0.56, 0.675];
    let mut mesh = Mesh::default();
    for ring in 0..=RINGS {
        for turn in 0..=TURNS {
            let out = ring as f32 / RINGS as f32;
            let (sin, cos) = (turn as f32 / TURNS as f32 * std::f32::consts::TAU).sin_cos();
            let [x, y] = [out * cos, out * sin];
            let z = (1.0 - out * out).max(0.0).sqrt();
            let facing = x * LIGHT[0] + y * LIGHT[1] + z * LIGHT[2];
            let lit = ((facing + 0.25) / 1.25).clamp(0.0, 1.0);
            let [r, g, b] = colors[(lit * (colors.len() - 1) as f32).round() as usize];
            mesh.colored_vertex(center + vec2(x, y) * radius, Color32::from_rgb(r, g, b));
            if ring > 0 && turn > 0 {
                let here = ring * (TURNS + 1) + turn;
                let inner = here - (TURNS + 1);
                mesh.add_triangle(inner - 1, inner, here);
                mesh.add_triangle(inner - 1, here, here - 1);
            }
        }
    }
    mesh
}

fn square_mesh(square: Rect, corners: &[Stop]) -> Mesh {
    const CELLS: u32 = 64;
    let mut mesh = Mesh::default();
    for row in 0..=CELLS {
        for column in 0..=CELLS {
            let at = [column as f32 / CELLS as f32, row as f32 / CELLS as f32];
            let [r, g, b] = blend(corners, at);
            mesh.colored_vertex(place(square, at), Color32::from_rgb(r, g, b));
            if row > 0 && column > 0 {
                let here = row * (CELLS + 1) + column;
                let up = here - (CELLS + 1);
                mesh.add_triangle(up - 1, up, here);
                mesh.add_triangle(up - 1, here, here - 1);
            }
        }
    }
    mesh
}

fn place(square: Rect, [s, d]: [f32; 2]) -> Pos2 {
    square.min + vec2(s * square.width(), d * square.height())
}

/// The most its channels may differ for a pixel to count as gray.
const GRAY_SPREAD: u8 = 12;

/// Recolors every gray pixel of RGBA `pixels` by its lightness, from the
/// first of `colors` (darkest) to the last. Line black, paper white, clear
/// pixels and colored ones are left alone; opacity is kept. `chosen` says
/// how much of pixel `i` may change, 0 to 1.
fn shade(pixels: &mut [u8], colors: &[[u8; 3]], chosen: impl Fn(usize) -> f32) {
    const BLACK: u8 = 16;
    const WHITE: u8 = 240;
    for (i, pixel) in pixels.chunks_exact_mut(4).enumerate() {
        let rgb = [pixel[0], pixel[1], pixel[2]];
        let low = rgb.into_iter().min().unwrap_or(0);
        let high = rgb.into_iter().max().unwrap_or(0);
        if pixel[3] == 0 || high - low > GRAY_SPREAD || high <= BLACK || low >= WHITE {
            continue;
        }
        let light = rgb.into_iter().map(f32::from).sum::<f32>() / 3.0;
        let along = (light - f32::from(BLACK)) / f32::from(WHITE - BLACK);
        let at = (along.clamp(0.0, 1.0) * (colors.len() - 1) as f32).round() as usize;
        let part = chosen(i);
        for (old, new) in pixel.iter_mut().zip(colors[at]) {
            *old = (f32::from(*old) + (f32::from(new) - f32::from(*old)) * part).round() as u8;
        }
    }
}

impl SuePaint {
    /// Colors the current layer's grays with the sphere's `colors`, within
    /// the selection if there is one, as one undo step.
    pub(crate) fn shade_grays(&mut self, colors: &[[u8; 3]], cx: &mut sue_wm::AppletContext<'_>) {
        let Ok(info) = self.drawable(cx.world.current()) else {
            // `rewrite` says why the layer cannot be painted on.
            self.rewrite(cx, &tr!("fill"), |_, _, _| {});
            return;
        };
        let offset = info.style.offset;
        let selection = self.docs.get(self.active).and_then(|doc| doc.selection.clone());
        self.rewrite(cx, &tr!("fill"), |pixels, width, _| {
            shade(pixels, colors, |i| {
                let Some(selection) = &selection else {
                    return 1.0;
                };
                let [across, down] = selection.size().map(i64::from);
                let x = (i % width as usize) as i64 + offset[0];
                let y = (i / width as usize) as i64 + offset[1];
                if x >= 0 && y >= 0 && x < across && y < down {
                    selection.at(x as u32, y as u32)
                } else {
                    0.0
                }
            });
        });
    }

    /// The square with the curve over it and the two corner cards.
    pub(super) fn theory_square(&mut self, ui: &mut Ui, height: f32, theme: &Theme) {
        let size = vec2(ui.available_width(), height);
        let (row, _) = ui.allocate_exact_size(size, Sense::hover());
        // The square on the left, the sphere beside it.
        let ball = height.min(size.x * 0.4);
        let square = Rect::from_min_size(row.min, vec2(size.x - ball, height));
        let response = ui.interact(
            square,
            Id::new("sue-paint-color-theory-square"),
            Sense::click_and_drag(),
        );
        let corners_id = Id::new("sue-paint-color-theory-corners");
        let mut corners: Vec<Stop> = ui
            .data(|data| data.get_temp(corners_id))
            .unwrap_or_else(default_stops);
        ui.painter()
            .add(Shape::mesh(square_mesh(square, &corners)));

        if (response.clicked() || response.dragged())
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let to = (pointer - square.min) / square.size();
            self.set_drawing_color(blend(&corners, clamp([to.x, to.y])));
        }

        let id = Id::new("sue-paint-color-theory");
        let mut curve: Curve = ui.data(|data| data.get_temp(id)).unwrap_or(DEFAULT);
        let mut picked = None;

        // The knots, over the square so they take the pointer first.
        for (index, knot) in curve.iter_mut().enumerate() {
            let hit = Rect::from_center_size(place(square, *knot), vec2(18.0, 18.0));
            let response = ui.interact(hit, id.with(index), Sense::click_and_drag());
            if response.dragged()
                && let Some(at) = response.interact_pointer_pos()
            {
                let to = (at - square.min) / square.size();
                *knot = clamp([to.x, to.y]);
            }
            if response.clicked() || response.dragged() {
                picked = Some(blend(&corners, *knot));
            }
        }
        let line = trace(&curve, [square.width(), square.height()]);
        ui.data_mut(|data| {
            data.insert_temp(id, curve);
            data.insert_temp(Id::new(LINE), line.clone());
        });

        let painter = ui.painter_at(square);
        let thin = Stroke::new(1.0, Color32::from_white_alpha(110));
        let points: Vec<Pos2> = line.iter().map(|&at| place(square, at)).collect();
        for (width, tint) in [
            (6.0, Color32::from_rgba_unmultiplied(120, 230, 255, 60)),
            (2.0, Color32::WHITE),
        ] {
            painter.add(Shape::line(points.clone(), Stroke::new(width, tint)));
        }
        for knot in curve {
            painter.circle_filled(place(square, knot), 5.0, Color32::WHITE);
            painter.circle_stroke(place(square, knot), 9.0, thin);
        }

        // The cards down the right edge: each opens the color picker for
        // its color.
        let room = (square.height() - 8.0) / corners.len() as f32 - 4.0;
        let side = (square.height() * 0.2)
            .min(square.width() * 0.16)
            .min(room)
            .clamp(4.0, 96.0);
        let x = square.right() - side - 4.0;
        let travel = (square.height() - side - 8.0).max(1.0);
        let mut removed = None;
        for number in 0..corners.len() {
            let y = square.top() + 4.0 + travel * corners[number].0;
            let card = Rect::from_min_size(pos2(x, y), vec2(side, side));
            let [r, g, b] = corners[number].1;
            let mut rgba = [r, g, b, 255];
            sue_wm::swatch(ui, card, rgba, theme);
            ui.painter().rect_stroke(
                card,
                theme.radius(Radius::Xs),
                thin,
                StrokeKind::Outside,
            );
            let card_id = id.with(("card", number));
            let open_id = card_id.with("open");
            let response = ui.interact(card, card_id, Sense::click_and_drag());
            // Dragged up or down, never past its neighbors.
            if response.dragged() {
                let low = if number == 0 { 0.0 } else { corners[number - 1].0 };
                let high = corners.get(number + 1).map_or(1.0, |next| next.0);
                let moved = corners[number].0 + response.drag_delta().y / travel;
                corners[number].0 = moved.clamp(low, high);
            }
            let mut open: bool = ui.data(|data| data.get_temp(open_id)).unwrap_or(false);
            let name = color::hex(corners[number].1);
            if ui::tooltip(response, &ui::Tip::new(&name), theme).clicked() {
                open = !open;
            }
            let popup =
                sue_wm::color_popup_at(ui.ctx(), card_id, card, open, &mut rgba, false, theme);
            open &= popup.closed.is_none();
            corners[number].1 = [rgba[0], rgba[1], rgba[2]];
            ui.data_mut(|data| data.insert_temp(open_id, open));

            // A minus button floats on an added card under the pointer.
            let added = number > 0 && number + 1 < corners.len();
            if added && ui.rect_contains_pointer(card) {
                let size = side.min(16.0);
                let minus = Rect::from_min_size(card.min, vec2(size, size));
                ui.painter()
                    .rect_filled(minus, 3.0, Color32::from_black_alpha(190));
                let arm = vec2(size * 0.3, 0.0);
                ui.painter().line_segment(
                    [minus.center() - arm, minus.center() + arm],
                    Stroke::new(1.5, Color32::WHITE),
                );
                if ui
                    .interact(minus, card_id.with("remove"), Sense::click())
                    .clicked()
                {
                    removed = Some(number);
                }
            }
        }
        if let Some(number) = removed {
            corners.remove(number);
        }
        // The button that adds a card above the bottom one, in the color
        // the edge has there, halfway from the card above.
        let plus = Rect::from_min_size(
            pos2(x - 26.0, square.center().y - 10.0),
            vec2(20.0, 20.0),
        );
        ui.painter()
            .rect_filled(plus, 4.0, Color32::from_black_alpha(160));
        let line_of = Stroke::new(1.5, Color32::WHITE);
        let (middle, arm) = (plus.center(), 5.0);
        ui.painter().line_segment(
            [middle - vec2(arm, 0.0), middle + vec2(arm, 0.0)],
            line_of,
        );
        ui.painter().line_segment(
            [middle - vec2(0.0, arm), middle + vec2(0.0, arm)],
            line_of,
        );
        if ui
            .interact(plus, id.with("add"), Sense::click())
            .clicked()
        {
            let last = corners.len() - 1;
            let halfway = (corners[last - 1].0 + corners[last].0) / 2.0;
            corners.insert(last, (halfway, blend(&corners, [1.0, halfway])));
        }
        ui.data_mut(|data| data.insert_temp(corners_id, corners));

        // The same colors as the curve band.
        let colors = curve_colors(ui);
        let center = pos2(row.right() - ball / 2.0, row.center().y);
        ui.painter()
            .add(Shape::mesh(sphere_mesh(center, ball * 0.42, &colors)));
        // Dragged onto the canvas, the sphere colors the layer's grays.
        let grip = Rect::from_center_size(center, vec2(ball * 0.84, ball * 0.84));
        let response = ui
            .interact(grip, Id::new("sue-paint-color-theory-sphere"), Sense::drag())
            .on_hover_cursor(egui::CursorIcon::Grab);
        if response.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        response.dnd_set_drag_payload(CanvasDrop::Shading(colors));

        if let Some(rgb) = picked {
            self.set_drawing_color(rgb);
        }
    }

    /// The two dots over the hue band in `band`, joined by a line through
    /// the hue's knob. Each dot has its own distance from the knob;
    /// dragging the band moves all three. The line runs across the band's
    /// ends where needed.
    pub(super) fn harmony_marks(&mut self, ui: &mut Ui, band: Rect, hue: f32) {
        let id = Id::new("sue-paint-color-harmony");
        let wide = band.width();
        let y = band.center().y;
        let x_of = |hue: f32| band.left() + hue.rem_euclid(360.0) / 360.0 * wide;
        let hue_at = |x: f32| ((x - band.left()) / wide * 360.0).rem_euclid(360.0);
        let mut spread: [f32; 2] = ui.data(|data| data.get_temp(id)).unwrap_or(SPREAD);
        let mut picked = None;

        let response = ui.interact(band, id, Sense::click_and_drag());
        if (response.clicked() || response.dragged())
            && let Some(pointer) = response.interact_pointer_pos()
        {
            picked = Some(hue_at(pointer.x));
        }
        // After the band, so the dots take the pointer first.
        let radius = (band.height() / 2.0 - 2.0).min(7.0);
        let ends = [hue - spread[0], hue + spread[1]];
        for (index, end) in ends.into_iter().enumerate() {
            let hit = Rect::from_center_size(
                pos2(x_of(end), y),
                vec2(radius * 2.0 + 2.0, band.height()),
            );
            let response = ui.interact(hit, id.with(index), Sense::click_and_drag());
            if response.dragged()
                && let Some(pointer) = response.interact_pointer_pos()
            {
                // The shortest way from the dot to the pointer, held
                // on its own side of the knob.
                let step = (hue_at(pointer.x) - end + 180.0).rem_euclid(360.0) - 180.0;
                let step = if index == 0 { -step } else { step };
                let room = 359.0 - spread[1 - index];
                spread[index] = (spread[index] + step).clamp(0.0, room);
            }
        }
        ui.data_mut(|data| data.insert_temp(id, spread));

        let hue = picked.unwrap_or(hue);
        let start = x_of(hue - spread[0]);
        let length = (spread[0] + spread[1]) / 360.0 * wide;
        let painter = ui.painter_at(band);
        for shift in [0.0, -wide] {
            painter.line_segment(
                [pos2(start + shift, y), pos2(start + length + shift, y)],
                Stroke::new(1.0, Color32::from_white_alpha(160)),
            );
        }
        for end in [hue - spread[0], hue + spread[1]] {
            for shift in [-wide, 0.0, wide] {
                painter.circle_stroke(
                    pos2(x_of(end) + shift, y),
                    radius,
                    Stroke::new(1.5, Color32::WHITE),
                );
            }
        }

        if let Some(next) = picked {
            let now = Hsv::from_rgb(color::unit(self.drawing_color()));
            self.set_drawing_color(color::bytes(Hsv { h: next, ..now }.to_rgb()));
            self.hue = next;
            set_base_hue(ui, next);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curve_runs_from_its_bottom_knot_to_its_top() {
        let line = trace(&DEFAULT, [400.0, 200.0]);
        for (t, knot) in [(0.0, DEFAULT[3]), (1.0, DEFAULT[0])] {
            let at = along(&line, t);
            assert!((at[0] - knot[0]).hypot(at[1] - knot[1]) < 0.01, "{at:?}");
        }
    }

    #[test]
    fn colors_carry_on_past_the_end_stops() {
        let stops = [(0.25, [255, 0, 0]), (0.75, [0, 0, 255])];
        assert_eq!(blend(&stops, [1.0, 0.0]), [255, 0, 0]);
        assert_eq!(blend(&stops, [1.0, 1.0]), [0, 0, 255]);
    }

    #[test]
    fn the_square_reaches_its_corners() {
        let corners = default_stops();
        assert_eq!(blend(&corners, [0.0, 0.0]), [255, 255, 255]);
        assert_eq!(blend(&corners, [1.0, 0.0]), [0, 255, 0]);
        assert_eq!(blend(&corners, [1.0, 1.0]), [0, 0, 0]);
        assert_eq!(blend(&corners, [0.0, 1.0]), [0, 0, 0]);
    }
}
