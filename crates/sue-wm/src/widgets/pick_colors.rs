//! The color wheel every color control shares: a saturation and value
//! square with a hue bar along its bottom, an opacity bar, a hex code
//! field, and a popup that holds them, opened by a swatch button
//! ([`color_button`]) or at any place a caller names ([`color_popup_at`]).
//! The popup knows nothing about what the color is for: it edits the bytes
//! it is given and says when it closed.

use egui::{Color32, Id, Mesh, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use crate::Theme;
use crate::ui::{Elevation, Layer, Radius, Space, TextRole, focus_ring, motion, text_field};

/// What a color control did this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ColorPick {
    /// The color changed.
    pub changed: bool,
    /// The pointer is still dragging, so the change is a preview.
    pub dragging: bool,
    /// A drag ended this frame: commit what it previewed.
    pub released: bool,
}

impl ColorPick {
    fn merge(self, other: Self) -> Self {
        Self {
            changed: self.changed || other.changed,
            dragging: self.dragging || other.dragging,
            released: self.released || other.released,
        }
    }
}

/// Hue (0 to 360), saturation and value (0 to 1) of sRGB bytes. Gray keeps
/// hue 0.
#[must_use]
pub fn hsv_of([r, g, b]: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = [r, g, b].map(|value| f32::from(value) / 255.0);
    let max = r.max(g).max(b);
    let delta = max - r.min(g).min(b);
    let h = if delta <= 0.0 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / delta).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / delta + 2.0)
    } else {
        60.0 * ((r - g) / delta + 4.0)
    };
    [h, if max <= 0.0 { 0.0 } else { delta / max }, max]
}

/// sRGB bytes of hue (0 to 360), saturation and value (0 to 1).
#[must_use]
pub fn rgb_of([h, s, v]: [f32; 3]) -> [u8; 3] {
    let h = h.rem_euclid(360.0) / 60.0;
    let c = v * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [r + m, g + m, b + m].map(|value| (value * 255.0).round().clamp(0.0, 255.0) as u8)
}

fn opaque([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// A checkerboard under translucent colors.
fn checker(ui: &Ui, rect: Rect, radius: f32) {
    checker_fill(ui.painter(), rect, radius, 6.0);
}

/// What clear looks like: a checkerboard of `cell`-point squares filling
/// `rect`, its corners rounded by `radius` (a pill when it is half the
/// height). Every transparent swatch and opacity track in Sue draws it, so
/// clear looks the same everywhere.
pub fn checker_fill(painter: &egui::Painter, rect: Rect, radius: f32, cell: f32) {
    let ctx = painter.ctx();
    let id = Id::NULL.with("sue-checker-texture");
    let texture = ctx.data(|data| data.get_temp::<egui::TextureHandle>(id));
    let texture = texture.unwrap_or_else(|| {
        let (light, dark) = (Color32::WHITE, Color32::from_gray(204));
        let image = egui::ColorImage::new([2, 2], vec![light, dark, dark, light]);
        let handle = ctx.load_texture("sue-checker", image, egui::TextureOptions::NEAREST_REPEAT);
        ctx.data_mut(|data| data.insert_temp(id, handle.clone()));
        handle
    });
    let uv = Rect::from_min_size(pos2(0.0, 0.0), rect.size() / (cell.max(0.5) * 2.0));
    painter.add(
        egui::epaint::RectShape::filled(rect, radius, Color32::WHITE)
            .with_texture(texture.id(), uv),
    );
}

/// The color of saturation `s` and value `v` at `hue`, as a vertex color.
fn shade(hue: f32, s: f32, v: f32) -> Color32 {
    opaque(rgb_of([hue, s, v]))
}

/// The saturation and value square at `hue`.
fn square_mesh(square: Rect, hue: f32) -> Mesh {
    let mut mesh = Mesh::default();
    // Two points to a cell: fewer and the grid, and the crease along each
    // cell's diagonal, show up as a blocky pattern in the gradient.
    let cells = ((square.width() / 2.0).round() as usize).clamp(24, 96);
    for row in 0..=cells {
        for column in 0..=cells {
            let (s, v) = (
                column as f32 / cells as f32,
                1.0 - row as f32 / cells as f32,
            );
            mesh.colored_vertex(
                pos2(
                    square.left() + s * square.width(),
                    square.top() + (1.0 - v) * square.height(),
                ),
                shade(hue, s, v),
            );
            if row > 0 && column > 0 {
                let at = (row * (cells + 1) + column) as u32;
                let up = at - (cells + 1) as u32;
                mesh.add_triangle(up - 1, up, at);
                mesh.add_triangle(up - 1, at, at - 1);
            }
        }
    }
    mesh
}

/// Where the square and the hue bar lie in a wheel's area: the saturation
/// and value rectangle fills the area's width and all of its height but
/// the bar under it, which fills the area's full width. Nothing pads
/// either: they touch each other and the edges of the area.
struct Band {
    square: Rect,
    bar: Rect,
}

impl Band {
    fn of(area: Rect) -> Self {
        let short = area.width().min(area.height());
        let row = (short * 0.09).clamp(16.0, 28.0).min(area.height() / 2.0);
        let square = Rect::from_min_size(area.min, vec2(area.width(), area.height() - row));
        let bar = Rect::from_min_max(square.left_bottom(), area.max);
        Self { square, bar }
    }

    /// The hue (0 to 360) under the pointer's `x`, held to the bar.
    fn hue_at(&self, x: f32) -> f32 {
        ((x - self.bar.left()) / self.bar.width()).clamp(0.0, 1.0) * 360.0
    }
}

/// The hue bar: every hue left to right, red at both ends.
fn hue_bar_mesh(bar: Rect) -> Mesh {
    let mut mesh = Mesh::default();
    // The hues are straight lines between the six primaries and
    // secondaries, so six cells show them exactly.
    for step in 0..=6u32 {
        let t = step as f32 / 6.0;
        let x = bar.left() + t * bar.width();
        let color = shade(t * 360.0, 1.0, 1.0);
        mesh.colored_vertex(pos2(x, bar.top()), color);
        mesh.colored_vertex(pos2(x, bar.bottom()), color);
        if step > 0 {
            let low = (step - 1) * 2;
            mesh.add_triangle(low, low + 1, low + 2);
            mesh.add_triangle(low + 1, low + 3, low + 2);
        }
    }
    mesh
}

/// A saturation and value square with a hue bar under it, `side` points
/// across, editing `rgba` in place. The hue of a gray is remembered under
/// `id`, so dragging into gray and back keeps it.
pub fn color_wheel(ui: &mut Ui, id: Id, rgba: &mut [u8; 4], side: f32) -> ColorPick {
    color_wheel_sized(ui, id, rgba, Vec2::splat(side))
}

/// [`color_wheel`] in an area of `size`: the square and the bar stretch to
/// fill all of it, with no padding.
pub fn color_wheel_sized(ui: &mut Ui, id: Id, rgba: &mut [u8; 4], size: Vec2) -> ColorPick {
    let (area, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let hue_id = id.with("hue");
    let mut hsv = hsv_of([rgba[0], rgba[1], rgba[2]]);
    // The hue the wheel last picked, with the very color that pick made.
    // A gray carries no hue in its bytes, and a color's bytes round its
    // hue (by a degree or more near black or gray): while the color is
    // still the one the wheel made, the wheel keeps the hue it was given,
    // so a drag inside the square never turns the bar.
    let kept: Option<(f32, [u8; 3])> = ui.data(|data| data.get_temp(hue_id));
    if let Some((hue, made)) = kept
        && (hsv[1] <= 0.0 || hsv[2] <= 0.0 || made == [rgba[0], rgba[1], rgba[2]])
    {
        hsv[0] = hue;
    }

    let band = Band::of(area);
    let square = band.square;
    ui.painter().add(Shape::mesh(square_mesh(square, hsv[0])));
    ui.painter().add(Shape::mesh(hue_bar_mesh(band.bar)));
    let mark = pos2(
        square.left() + hsv[1] * square.width(),
        square.top() + (1.0 - hsv[2]) * square.height(),
    );

    // Markers, white over black so they show on any color. The hue marker
    // stays inside the bar's ends.
    let radius = band.bar.height() / 2.0 - 1.0;
    let inset = radius + 1.0;
    let ring_mark = pos2(
        (band.bar.left() + hsv[0] / 360.0 * band.bar.width())
            .max(band.bar.left() + inset)
            .min(band.bar.right() - inset),
        band.bar.center().y,
    );
    ui.painter()
        .circle_stroke(ring_mark, radius, Stroke::new(1.5, Color32::WHITE));
    ui.painter()
        .circle_stroke(ring_mark, radius + 1.0, Stroke::new(1.0, Color32::BLACK));
    ui.painter()
        .circle_stroke(mark, 4.5, Stroke::new(1.5, Color32::WHITE));
    ui.painter()
        .circle_stroke(mark, 5.5, Stroke::new(1.0, Color32::BLACK));

    let mut pick = ColorPick {
        dragging: response.dragged(),
        released: response.drag_stopped(),
        ..ColorPick::default()
    };

    // Picking: a press on the bar turns the hue, one in the square sets
    // saturation and value, and the drag keeps doing what the press began.
    if let Some(pointer) = response.interact_pointer_pos()
        && (response.dragged() || response.clicked() || response.drag_started())
    {
        let press = ui
            .input(|input| input.pointer.press_origin())
            .unwrap_or(pointer);
        let mut next = hsv;
        if band.bar.contains(press) {
            next[0] = band.hue_at(pointer.x);
        } else if square.contains(press) {
            next[1] = ((pointer.x - square.left()) / square.width()).clamp(0.0, 1.0);
            next[2] = 1.0 - ((pointer.y - square.top()) / square.height()).clamp(0.0, 1.0);
        } else {
            return pick;
        }
        let [r, g, b] = rgb_of(next);
        ui.data_mut(|data| data.insert_temp(hue_id, (next[0], [r, g, b])));
        if [r, g, b] != [rgba[0], rgba[1], rgba[2]] {
            *rgba = [r, g, b, rgba[3]];
            pick.changed = true;
        }
    }
    pick
}

/// The saturation and value square alone, stretched to `size`, for a
/// palette with its hue band elsewhere. The saturation and value picked.
pub fn color_square(ui: &mut Ui, size: Vec2, hsv: [f32; 3]) -> Option<(f32, f32)> {
    let (square, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    ui.painter().add(Shape::mesh(square_mesh(square, hsv[0])));
    let mark = pos2(
        square.left() + hsv[1] * square.width(),
        square.top() + (1.0 - hsv[2]) * square.height(),
    );
    ui.painter()
        .circle_stroke(mark, 4.5, Stroke::new(1.5, Color32::WHITE));
    ui.painter()
        .circle_stroke(mark, 5.5, Stroke::new(1.0, Color32::BLACK));
    let pointer = response.interact_pointer_pos()?;
    (response.dragged() || response.clicked() || response.drag_started()).then(|| {
        (
            ((pointer.x - square.left()) / square.width()).clamp(0.0, 1.0),
            1.0 - ((pointer.y - square.top()) / square.height()).clamp(0.0, 1.0),
        )
    })
}

/// An opacity bar under the wheel, `width` points wide.
pub fn alpha_bar(ui: &mut Ui, rgba: &mut [u8; 4], width: f32) -> ColorPick {
    let (bar, response) = ui.allocate_exact_size(vec2(width, 14.0), Sense::click_and_drag());
    checker(ui, bar, 0.0);
    let mut mesh = Mesh::default();
    let [r, g, b] = [rgba[0], rgba[1], rgba[2]];
    mesh.colored_vertex(bar.left_top(), Color32::from_rgba_unmultiplied(r, g, b, 0));
    mesh.colored_vertex(bar.right_top(), opaque([r, g, b]));
    mesh.colored_vertex(bar.right_bottom(), opaque([r, g, b]));
    mesh.colored_vertex(
        bar.left_bottom(),
        Color32::from_rgba_unmultiplied(r, g, b, 0),
    );
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(Shape::mesh(mesh));
    // The handle, white over black like the wheel's marks, so it shows on
    // the light checkerboard of a light theme too.
    let x = bar.left() + f32::from(rgba[3]) / 255.0 * bar.width();
    let handle = Rect::from_center_size(pos2(x, bar.center().y), vec2(5.0, bar.height() + 4.0));
    ui.painter().rect_stroke(
        handle,
        0.0,
        Stroke::new(1.5, Color32::WHITE),
        StrokeKind::Middle,
    );
    ui.painter().rect_stroke(
        handle.expand(1.0),
        0.0,
        Stroke::new(1.0, Color32::BLACK),
        StrokeKind::Middle,
    );
    let mut pick = ColorPick {
        dragging: response.dragged(),
        released: response.drag_stopped(),
        ..ColorPick::default()
    };
    if let Some(pointer) = response.interact_pointer_pos()
        && (response.dragged() || response.clicked() || response.drag_started())
    {
        let alpha =
            (((pointer.x - bar.left()) / bar.width()).clamp(0.0, 1.0) * 255.0).round() as u8;
        if alpha != rgba[3] {
            rgba[3] = alpha;
            pick.changed = true;
        }
    }
    pick
}

/// A swatch with corners of `radius`, a checkerboard under its
/// translucent part and `edge` around it.
fn swatch_with(ui: &Ui, rect: Rect, rgba: [u8; 4], radius: f32, edge: Stroke) {
    if rgba[3] < 255 {
        checker(ui, rect, radius);
    }
    ui.painter().rect_filled(
        rect,
        radius,
        Color32::from_rgba_unmultiplied(rgba[0], rgba[1], rgba[2], rgba[3]),
    );
    ui.painter()
        .rect_stroke(rect, radius, edge, StrokeKind::Inside);
}

/// The swatch of a color, with a checkerboard under its translucent part.
pub fn swatch(ui: &mut Ui, rect: Rect, rgba: [u8; 4], theme: &Theme) {
    swatch_with(ui, rect, rgba, theme.radius(Radius::Xs), theme.hairline());
}

/// A swatch button that opens the color popup ([`color_popup_at`]) next
/// to it, with the opacity bar when `alpha`.
/// It is as tall as the other controls of its row, so it never makes a
/// toolbar or a settings row taller (a touch layout makes the whole row
/// taller, not one swatch), and twice as wide.
pub fn color_button(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    rgba: &mut [u8; 4],
    alpha: bool,
    theme: &Theme,
) -> ColorPick {
    let height = ui.spacing().interact_size.y.round();
    let (rect, response) = ui.allocate_exact_size(vec2(height * 2.0, height), Sense::click());
    let corner = theme.radius(Radius::Md);
    let edge = if response.hovered() {
        theme.hairline_active()
    } else {
        Stroke::new(theme.border_width, theme.border_strong())
    };
    swatch_with(ui, rect, *rgba, corner, edge);
    focus_ring(ui, &response, corner, theme);
    let label = tr!("pick-a-color");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(label);
    let id = ui.scope_id().with(id_salt);
    let open_id = id.with("open");
    let mut open = ui
        .data(|data| data.get_temp::<bool>(open_id))
        .unwrap_or(false);
    if response.clicked() {
        open = !open;
    }
    let popup = color_popup_at(ui.ctx(), id, rect, open, rgba, alpha, theme);
    if popup.closed.is_some() {
        open = false;
    }
    ui.data_mut(|data| data.insert_temp(open_id, open));
    popup.pick
}

/// How a color popup was closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupClose {
    /// A press outside it, or Enter in its hex field: keep the color.
    Done,
    /// Esc: a caller that has not applied the color yet leaves it.
    Cancelled,
}

/// What a color popup did this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ColorPopup {
    /// What was picked.
    pub pick: ColorPick,
    /// Set on the frame the popup is closed; the caller then passes
    /// `open` as `false`.
    pub closed: Option<PopupClose>,
}

/// The color popup beside `anchor`: the wheel (and the opacity bar when
/// `alpha`), the color's numbers, its hex code to read or type, and a row
/// of grays, editing `rgba` in place. Call it every frame; it fades in
/// while `open` and out after. `id` names this popup's state.
pub fn color_popup_at(
    ctx: &egui::Context,
    id: Id,
    anchor: Rect,
    open: bool,
    rgba: &mut [u8; 4],
    alpha: bool,
    theme: &Theme,
) -> ColorPopup {
    let mut out = ColorPopup::default();
    let size_id = id.with("size");
    // The popup fades in when it opens and out when it closes.
    let shown = motion::fade(ctx, id.with("fade"), open);
    if shown <= 0.0 {
        return out;
    }
    // Below the anchor, right-aligned to it, flipped above when the
    // window has no room; over the window it was opened from.
    let gap = theme.space(Space::S3);
    let margin = theme.space(Space::S2);
    let screen = ctx.content_rect();
    let size = ctx
        .data(|data| data.get_temp::<Vec2>(size_id))
        .unwrap_or(vec2(200.0, 330.0));
    let mut at = pos2(anchor.right() - size.x, anchor.bottom() + gap);
    if at.y + size.y > screen.bottom() - margin {
        at.y = (anchor.top() - gap - size.y).max(screen.top() + margin);
    }
    at.x = at.x.clamp(
        screen.left() + margin,
        (screen.right() - size.x - margin).max(margin),
    );
    let popup = egui::Area::new(id.with("popup"))
        .order(Layer::Popover.order())
        .fixed_pos(at)
        .fade_in(false)
        .interactable(open)
        .show(ctx, |ui| {
            ui.set_opacity(shown);
            crate::widgets::window_frame(theme)
                .shadow(theme.elevation(Elevation::Floating))
                .inner_margin(egui::Margin::same(
                    theme.card_padding().clamp(0.0, 127.0) as i8
                ))
                .show(ui, |ui| color_popup(ui, id, rgba, alpha, theme))
                .inner
        });
    if !open {
        return out;
    }
    let (pick, entered) = popup.inner;
    out.pick = pick;
    let inside = popup.response.rect;
    ctx.data_mut(|data| data.insert_temp(size_id, inside.size()));
    // A press anywhere else closes it, and so does Esc.
    let outside = ctx.input(|input| {
        input.pointer.any_pressed()
            && input
                .pointer
                .interact_pos()
                .is_some_and(|point| !inside.contains(point) && !anchor.contains(point))
    });
    if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        out.closed = Some(PopupClose::Cancelled);
    } else if outside || entered {
        out.closed = Some(PopupClose::Done);
    }
    if let Some(closed) = out.closed {
        // A short code still being typed counts when the popup is closed
        // to keep the color.
        let draft = ctx.data_mut(|data| data.remove_temp::<String>(hex_draft_id(id)));
        if closed == PopupClose::Done
            && let Some(next) = draft.and_then(|text| parse_code(&text, rgba[3], alpha))
            && next != *rgba
        {
            *rgba = next;
            out.pick.changed = true;
        }
    }
    out
}

/// Where the popup keeps a hex code while it is being typed.
fn hex_draft_id(id: Id) -> Id {
    id.with("hex-draft")
}

/// The color's hex code: `#rrggbb`, or `#rrggbbaa` for a translucent
/// color where opacity is edited.
fn code_of([r, g, b, a]: [u8; 4], alpha: bool) -> String {
    sue_rice::Rgba::new(r, g, b, if alpha { a } else { u8::MAX }).to_hex()
}

/// Reads `rgb` or `rrggbb`, with or without `#`; `rgba` and `rrggbbaa`
/// too where opacity is edited. A code with no opacity keeps `opacity`.
fn parse_code(text: &str, opacity: u8, alpha: bool) -> Option<[u8; 4]> {
    let digits = text.trim().trim_start_matches('#');
    let color = sue_rice::Rgba::parse_hex(&format!("#{digits}"))?;
    let has_opacity = matches!(digits.len(), 4 | 8);
    if has_opacity && !alpha {
        return None;
    }
    let a = if has_opacity { color.a } else { opacity };
    Some([color.r, color.g, color.b, a])
}

/// The popup's hex code field. A full code applies as it is typed or
/// pasted, a short one when typing ends. Also answers whether Enter
/// ended the typing.
fn hex_field(
    ui: &mut Ui,
    id: Id,
    rgba: &mut [u8; 4],
    alpha: bool,
    theme: &Theme,
) -> (ColorPick, bool) {
    let draft_id = hex_draft_id(id);
    let mut text = ui
        .data(|data| data.get_temp::<String>(draft_id))
        .unwrap_or_else(|| code_of(*rgba, alpha));
    let label = tr!("color-hex-code");
    let field = text_field("sue-color-hex", &mut text)
        .label(&label)
        .width(POPUP_WHEEL)
        .show(ui, theme);
    let full = matches!(text.trim().trim_start_matches('#').len(), 6 | 8);
    let mut pick = ColorPick::default();
    if ((field.changed() && full) || field.lost_focus())
        && let Some(next) = parse_code(&text, rgba[3], alpha)
        && next != *rgba
    {
        *rgba = next;
        pick.changed = true;
    }
    let entered = field.lost_focus()
        && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    if field.has_focus() {
        ui.data_mut(|data| data.insert_temp(draft_id, text));
    } else {
        ui.data_mut(|data| data.remove_temp::<String>(draft_id));
    }
    (pick, entered)
}

/// How wide the wheel in the color button's popup is.
const POPUP_WHEEL: f32 = 180.0;

/// What the color popup holds: the wheel, the opacity bar, the numbers,
/// the hex code and a row of grays. Also answers whether Enter ended the
/// typing of a code.
fn color_popup(
    ui: &mut Ui,
    id: Id,
    rgba: &mut [u8; 4],
    alpha: bool,
    theme: &Theme,
) -> (ColorPick, bool) {
    let mut pick = ColorPick::default();
    ui.spacing_mut().item_spacing = Vec2::splat(theme.space(Space::S3));
    pick = pick.merge(color_wheel(ui, id, rgba, POPUP_WHEEL));
    if alpha {
        pick = pick.merge(alpha_bar(ui, rgba, POPUP_WHEEL));
    }
    // The numbers of the color space the wheel shows.
    let percent = |share: f32| share * 100.0;
    let [h, sat, v] = hsv_of([rgba[0], rgba[1], rgba[2]]);
    let numbers = format!("H {h:.0}  S {:.0}  V {:.0}", percent(sat), percent(v));
    let numbers = if alpha {
        format!("{numbers}  A {:.0}%", f32::from(rgba[3]) / 2.55)
    } else {
        numbers
    };
    ui.label(
        egui::RichText::new(numbers)
            .font(theme.text_font(TextRole::Caption))
            .color(theme.text_muted()),
    );
    let (typed, entered) = hex_field(ui, id, rgba, alpha, theme);
    pick = pick.merge(typed);
    // A row of grays for Sue's monochrome look, as wide as the wheel.
    const GRAYS: [u8; 9] = [0, 32, 64, 96, 128, 160, 192, 224, 255];
    let gap = theme.space(Space::S1);
    let cell = (POPUP_WHEEL - gap * (GRAYS.len() - 1) as f32) / GRAYS.len() as f32;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for value in GRAYS {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(cell), Sense::click());
            swatch(ui, rect, [value, value, value, 255], theme);
            if response.hovered() {
                ui.painter().rect_stroke(
                    rect,
                    theme.radius(Radius::Xs),
                    theme.hairline_active(),
                    StrokeKind::Inside,
                );
            }
            if response.clicked() {
                let next = [value, value, value, rgba[3]];
                if next != *rgba {
                    *rgba = next;
                    pick.changed = true;
                }
            }
        }
    });
    (pick, entered)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Pos2};

    #[test]
    fn hsv_round_trips_through_rgb() {
        for rgb in [
            [255, 0, 0],
            [12, 200, 99],
            [128, 128, 128],
            [0, 0, 0],
            [250, 250, 10],
        ] {
            assert_eq!(rgb_of(hsv_of(rgb)), rgb, "{rgb:?}");
        }
        assert_eq!(hsv_of([255, 0, 0]), [0.0, 1.0, 1.0]);
        assert_eq!(rgb_of([120.0, 1.0, 1.0]), [0, 255, 0]);
    }

    #[test]
    fn hex_codes_are_read_with_or_without_the_hash() {
        assert_eq!(parse_code("#3a7bd5", 255, false), Some([58, 123, 213, 255]));
        assert_eq!(parse_code(" 3A7BD5 ", 9, false), Some([58, 123, 213, 9]));
        assert_eq!(parse_code("#f80", 255, false), Some([255, 136, 0, 255]));
        assert_eq!(
            parse_code("#3a7bd580", 255, true),
            Some([58, 123, 213, 128])
        );
        assert_eq!(parse_code("#3a7bd580", 255, false), None, "no opacity here");
        for bad in ["", "#", "#12", "#12345", "#tet453", "#3a7bd5ff0"] {
            assert_eq!(parse_code(bad, 255, true), None, "{bad:?}");
        }
        assert_eq!(code_of([58, 123, 213, 128], true), "#3a7bd580");
        assert_eq!(code_of([58, 123, 213, 128], false), "#3a7bd5");
    }

    fn press(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// Draws a wheel 200 points across at the top left for each frame of
    /// events, and answers what each frame picked.
    fn wheel_frames(
        ctx: &egui::Context,
        rgba: &mut [u8; 4],
        frames: Vec<Vec<Event>>,
    ) -> Vec<ColorPick> {
        let mut picks = Vec::new();
        for events in frames {
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 400.0))),
                events,
                ..egui::RawInput::default()
            };
            ctx.run_ui(raw, |ui| {
                egui::Area::new(Id::unique("wheel"))
                    .fixed_pos(Pos2::ZERO)
                    .show(ui.ctx(), |ui| {
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        picks.push(color_wheel(ui, Id::unique("test"), rgba, 200.0));
                    });
            })
            .drop_without_applying_deltas();
        }
        picks
    }

    /// A click at `at` after two quiet frames, so egui knows the wheel.
    fn click_at(at: Pos2) -> Vec<Vec<Event>> {
        vec![
            Vec::new(),
            Vec::new(),
            vec![Event::PointerMoved(at)],
            vec![press(at, true)],
            vec![press(at, false)],
            Vec::new(),
        ]
    }

    /// The color button's popup sits on the popover layer, the order of
    /// dialogs: opened from a dialog, it still lies over it and takes the
    /// picks, and a press beside it closes it.
    #[test]
    fn the_popup_over_a_dialog_takes_the_pick() {
        let ctx = egui::Context::default();
        let theme = Theme::from_rice(&sue_rice::RiceSchema::parse(sue_rice::DEFAULT_RICE).unwrap());
        let dialog = Id::unique("test-dialog");
        let mut rgba = [255, 255, 255, 255];
        let frame = |events: Vec<Event>, rgba: &mut [u8; 4]| {
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 600.0))),
                events,
                ..egui::RawInput::default()
            };
            let mut pick = ColorPick::default();
            ctx.run_ui(raw, |ui| {
                egui::Area::new(dialog)
                    .order(Layer::Dialog.order())
                    .fixed_pos(pos2(100.0, 20.0))
                    .show(ui.ctx(), |ui| {
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        ui.set_min_size(vec2(400.0, 400.0));
                        pick = color_button(ui, "test", rgba, false, &theme);
                    });
            })
            .drop_without_applying_deltas();
            pick
        };
        let click = |at: Pos2| {
            vec![
                vec![Event::PointerMoved(at)],
                vec![press(at, true)],
                vec![press(at, false)],
            ]
        };
        for _ in 0..2 {
            frame(Vec::new(), &mut rgba);
        }
        // The swatch is the dialog's first widget, at its top left.
        for events in click(pos2(110.0, 30.0)) {
            frame(events, &mut rgba);
        }
        for _ in 0..30 {
            frame(Vec::new(), &mut rgba);
        }
        let popup = ctx.memory(|memory| {
            memory
                .layer_ids()
                .filter(|layer| layer.order == Layer::Popover.order() && layer.id != dialog)
                .find_map(|layer| memory.area_rect(layer.id))
        });
        let popup = popup.expect("the popup opened");
        let top = ctx.memory(|memory| memory.layer_ids().last());
        assert_ne!(
            top.map(|layer| layer.id),
            Some(dialog),
            "the dialog covers the popup"
        );
        // The middle of the wheel, the first thing in the popup.
        let margin = theme.card_padding().clamp(0.0, 127.0).trunc();
        let middle = popup.min + Vec2::splat(margin + POPUP_WHEEL / 2.0);
        let mut changed = false;
        for events in click(middle) {
            changed |= frame(events, &mut rgba).changed;
        }
        assert!(changed, "the press on the popup's wheel picked nothing");
        assert_ne!(rgba, [255, 255, 255, 255]);
        // A press beside it closes it.
        for events in click(pos2(560.0, 560.0)) {
            frame(events, &mut rgba);
        }
        for _ in 0..30 {
            frame(Vec::new(), &mut rgba);
        }
        let before = rgba;
        for events in click(middle) {
            frame(events, &mut rgba);
        }
        assert_eq!(rgba, before, "the closed popup still picked");
    }

    #[test]
    fn the_wheel_picks_by_eye() {
        let ctx = egui::Context::default();
        let mut rgba = [255, 255, 255, 255];
        let picks = wheel_frames(&ctx, &mut rgba, click_at(square_of_200().center()));
        // The middle of the square: half saturation, half value, hue 0.
        assert!(picks.iter().any(|pick| pick.changed));
        let [h, s, v] = hsv_of([rgba[0], rgba[1], rgba[2]]);
        assert!(h.abs() < 1.0 && (s - 0.5).abs() < 0.05 && (v - 0.5).abs() < 0.05);
        assert_eq!(rgba[3], 255, "opacity untouched");
    }

    /// The square of a 200 point wheel at the top left.
    fn square_of_200() -> Rect {
        Band::of(Rect::from_min_size(Pos2::ZERO, vec2(200.0, 200.0))).square
    }

    /// The hue the wheel under `Id::unique("test")` keeps.
    fn kept_hue(ctx: &egui::Context) -> f32 {
        ctx.data(|data| data.get_temp::<(f32, [u8; 3])>(Id::unique("test").with("hue")))
            .expect("the wheel picked")
            .0
    }

    /// A press in the square's far corner sets saturation and value and
    /// leaves the hue alone.
    #[test]
    fn picking_the_squares_corner_keeps_the_hue() {
        let ctx = egui::Context::default();
        let mut rgba = [0, 128, 0, 255];
        let corner = square_of_200().right_top() + vec2(-0.5, 0.5);
        wheel_frames(&ctx, &mut rgba, click_at(corner));
        let [h, s, v] = hsv_of([rgba[0], rgba[1], rgba[2]]);
        assert!((h - 120.0).abs() < 1.0, "the hue stayed green: {rgba:?}");
        assert!(s > 0.95 && v > 0.95, "{rgba:?}");
    }

    /// Picks inside the square never turn the hue, not by the fraction
    /// of a degree a color's bytes round it by.
    #[test]
    fn dragging_inside_the_square_keeps_the_hue_bit_exact() {
        let ctx = egui::Context::default();
        let mut rgba = [255, 0, 0, 255];
        // A hue no byte holds exactly: 37.3 degrees on the bar.
        let bar = Band::of(Rect::from_min_size(Pos2::ZERO, vec2(200.0, 200.0))).bar;
        let on_bar = pos2(bar.left() + bar.width() * 37.3 / 360.0, bar.center().y);
        wheel_frames(&ctx, &mut rgba, click_at(on_bar));
        let hue = kept_hue(&ctx);
        assert!((hue - 37.3).abs() < 0.5, "{hue}");
        for at in [
            pos2(70.0, 130.0),
            pos2(60.0, 150.0),
            pos2(120.0, 140.0),
            pos2(90.0, 90.0),
        ] {
            wheel_frames(&ctx, &mut rgba, click_at(at));
            assert_eq!(kept_hue(&ctx).to_bits(), hue.to_bits(), "at {at:?}");
        }
    }

    /// The bar turns the hue and the square sets saturation and value,
    /// keeping the hue.
    #[test]
    fn the_bar_picks_hue_and_the_square_saturation_and_value() {
        let ctx = egui::Context::default();
        let band = Band::of(Rect::from_min_size(Pos2::ZERO, vec2(200.0, 200.0)));
        // A third of the way along the bar: green, hue 120.
        let mut rgba = [200, 40, 40, 255];
        let at = pos2(
            band.bar.left() + band.bar.width() / 3.0,
            band.bar.center().y,
        );
        wheel_frames(&ctx, &mut rgba, click_at(at));
        let [h, s, v] = hsv_of([rgba[0], rgba[1], rgba[2]]);
        assert!((h - 120.0).abs() < 2.0, "hue {h}");
        assert!(s > 0.7 && v > 0.7, "the hue bar moved s {s} v {v}");
        // The square's top left: no saturation, full value, the hue kept.
        wheel_frames(
            &ctx,
            &mut rgba,
            click_at(band.square.left_top() + vec2(0.5, 0.5)),
        );
        let [_, s, v] = hsv_of([rgba[0], rgba[1], rgba[2]]);
        assert!(s < 0.02 && v > 0.98, "s {s} v {v}");
    }

    /// The square and the bar have no padding: they touch each other and
    /// the area's edges all round.
    #[test]
    fn the_square_and_the_bar_leave_no_padding() {
        let area = Rect::from_min_size(pos2(10.0, 20.0), vec2(200.0, 160.0));
        let band = Band::of(area);
        assert_eq!(band.square.left_top(), area.left_top());
        assert_eq!(band.square.right(), area.right());
        assert_eq!(band.square.bottom(), band.bar.top());
        assert_eq!(band.bar.left_bottom(), area.left_bottom());
        assert_eq!(band.bar.right_bottom(), area.right_bottom());
    }

    /// The meshes follow the wheel's size, so no grid shows in the
    /// square's gradient at any size.
    #[test]
    fn the_wheel_stays_smooth_at_every_size() {
        let ctx = egui::Context::default();
        let mut largest = Vec::new();
        for side in [140.0_f32, 300.0] {
            let mut rgba = [255, 0, 0, 255];
            let mut biggest = 0;
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    Pos2::ZERO,
                    vec2(side + 20.0, side + 20.0),
                )),
                ..egui::RawInput::default()
            };
            let output = ctx.run_ui(raw, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                color_wheel(ui, Id::unique("test"), &mut rgba, side);
            });
            // The meshes can sit in a layer's shape list inside another.
            fn look(shape: &Shape, biggest: &mut usize) {
                match shape {
                    Shape::Mesh(mesh) => *biggest = (*biggest).max(mesh.vertices.len()),
                    Shape::Vec(shapes) => {
                        for shape in shapes {
                            look(shape, biggest);
                        }
                    }
                    _ => {}
                }
            }
            for clipped in &output.shapes {
                look(&clipped.shape, &mut biggest);
            }
            output.drop_without_applying_deltas();
            largest.push(biggest);
        }
        assert!(
            largest[1] > largest[0],
            "the meshes do not follow the wheel's size: {largest:?}"
        );
    }
}
