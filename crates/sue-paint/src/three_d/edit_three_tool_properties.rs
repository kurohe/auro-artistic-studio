//! The 3D rows of Tool Property, as Clip Studio Paint lays them out for
//! the Object tool on a 3D layer: the object (its place, angle and size,
//! moved by dragging buttons), the camera (turned, moved and brought
//! nearer the same way, its presets and Manga Perspective), the light
//! source, the outline, and for a drawing figure its body shape (type,
//! height, head to body ratio and the body shape chart) and pose. Also
//! the Object tool's settings for a 2D camera folder.

use sue_wm::ui::DotPaint;
use egui::{Pos2, Rect, Sense, Ui, Vec2, pos2, vec2};
use sue_wm::Theme;
use sue_wm::icons::Icon;
use sue_wm::ui::{self, Density, Radius, Space, TextRole, Tip};

use crate::studio::SuePaint;

#[path = "draw_3d_properties.rs"]
mod draw_3d_properties;
use draw_3d_properties::light_rows;
use draw_3d_properties::outline_rows;
use draw_3d_properties::wrap;

/// The commands that turn the object to [`crate::three::ANGLES`], in
/// order.
const ANGLE_COMMANDS: [&str; 6] = [
    "figure.object.angle.0",
    "figure.object.angle.1",
    "figure.object.angle.2",
    "figure.object.angle.3",
    "figure.object.angle.4",
    "figure.object.angle.5",
];

/// How far one press of an arrow key on a drag button drags, in pixels.
const KEY_DRAG: f32 = 12.0;

/// How far the object moves for a pixel of drag, in its own units.
const MOVE_PER_PIXEL: f32 = 0.005;

/// What a drag button reports this frame: how far it was dragged (or
/// stepped with the arrow keys) and whether it was let go.
#[derive(Clone, Copy, Debug, Default)]
struct Dragged {
    delta: Vec2,
    released: bool,
}

/// A slider's change this frame: whether it changed and whether it was
/// let go (or set by a key or the field, which is a let go at once).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Slid {
    pub(super) changed: bool,
    pub(super) released: bool,
}

impl std::ops::BitOrAssign for Slid {
    fn bitor_assign(&mut self, other: Self) {
        self.changed |= other.changed;
        self.released |= other.released;
    }
}

/// A slider of `value` in `range`, named `name` (written before it and in
/// its tooltip), showing `suffix` after the number.
#[allow(clippy::too_many_arguments)]
pub(super) fn slide(
    ui: &mut Ui,
    theme: &Theme,
    salt: impl std::hash::Hash + std::fmt::Debug,
    name: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    suffix: &str,
    decimals: usize,
) -> Slid {
    let mut wide = f64::from(*value);
    let response = ui::slider(
        salt,
        &mut wide,
        f64::from(*range.start())..=f64::from(*range.end()),
    )
    .label(name)
    .suffix(suffix)
    .decimals(decimals)
    .show(ui, theme);
    let response = ui::tooltip(response, &Tip::new(name), theme);
    if response.changed() {
        *value = wide as f32;
    }
    // A change while the pointer is held is a drag (of the track or of
    // the number field); it is kept when the pointer lets go, which
    // `view3d_properties` sees.
    Slid {
        changed: response.changed(),
        released: response.drag_stopped() || (response.changed() && !held(ui)),
    }
}

/// `true` while a pointer button is held anywhere.
fn held(ui: &Ui) -> bool {
    ui.input(|input| input.pointer.any_down())
}

/// A checkbox that says `name`, with a tooltip; `true` when clicked (and
/// `on` flipped).
pub(super) fn check(
    ui: &mut Ui,
    theme: &Theme,
    salt: impl std::hash::Hash + std::fmt::Debug,
    name: &str,
    on: &mut bool,
) -> bool {
    let response = ui::checkbox(salt, name, *on).show(ui, theme);
    let response = ui::tooltip(response, &Tip::new(name), theme);
    if response.clicked() {
        *on = !*on;
    }
    response.clicked()
}

/// One drag button of a [`drag_row`]: its id, icon, the word it shows
/// and the sentence its tooltip says.
struct DragSpec {
    salt: &'static str,
    icon: Icon,
    label: String,
    name: String,
}

/// Three drag buttons side by side, sharing the row's width, each with
/// its icon and a word (what each one does reads at a glance; the
/// tooltip says it in full).
fn drag_row(ui: &mut Ui, theme: &Theme, specs: [DragSpec; 3]) -> [Dragged; 3] {
    let gap = ui.spacing().item_spacing.x;
    let height = Density::of(ui).control_height();
    let count = specs.len() as f32;
    let width = ((ui.available_width() - gap * (count - 1.0)) / count).max(height);
    let across = width * count + gap * (count - 1.0);
    let (row, _) = ui.allocate_exact_size(vec2(across, height), Sense::hover());
    let mut left = row.left();
    specs.map(|spec| {
        let rect = Rect::from_min_size(pos2(left, row.top()), vec2(width, height));
        left += width + gap;
        drag_button(ui, theme, rect, &spec)
    })
}

/// A drag button at `rect`: drags what it names while the pointer holds
/// it, and steps it with the arrow keys while it has focus (Clip Studio
/// Paint's camera and object buttons above the model).
fn drag_button(ui: &mut Ui, theme: &Theme, rect: Rect, spec: &DragSpec) -> Dragged {
    let salt = spec.salt;
    // The drag is sensed under the button, which takes the clicks, the
    // focus and the hover on top of it.
    let drag = ui.interact(rect, ui.scope_id().with((salt, "drag")), Sense::drag());
    let button = ui::toggle_button(salt, &spec.label, drag.dragged())
        .icon(spec.icon)
        .show_at(ui, rect, theme);
    let button = ui::tooltip(
        button,
        &Tip::new(&spec.name).help(&tr!("drag-a-button-or-use-arrow-keys")),
        theme,
    );
    let mut delta = if drag.dragged() {
        drag.drag_delta()
    } else {
        Vec2::ZERO
    };
    let mut stepped = false;
    if button.has_focus() {
        ui.input(|input| {
            for (key, by) in [
                (egui::Key::ArrowLeft, -Vec2::X * KEY_DRAG),
                (egui::Key::ArrowRight, Vec2::X * KEY_DRAG),
                (egui::Key::ArrowUp, -Vec2::Y * KEY_DRAG),
                (egui::Key::ArrowDown, Vec2::Y * KEY_DRAG),
            ] {
                if input.key_pressed(key) {
                    delta += by;
                    stepped = true;
                }
            }
        });
    }
    Dragged {
        delta,
        released: drag.drag_stopped() || stepped,
    }
}

/// The body shape chart: thin to fat across, less to more muscle up, a
/// dot where `value` is. Dragging or clicking sets it; the arrow keys step
/// it while it has focus. Returns what it did this frame.
fn shape_chart(ui: &mut Ui, theme: &Theme, salt: usize, value: &mut [f32; 2]) -> Slid {
    let density = Density::of(ui);
    let label_height = theme.text_size(TextRole::Caption) + theme.space(Space::S2);
    let side = ui
        .available_width()
        .min(density.control_height() * 5.0)
        .max(density.control_height() * 3.0);
    let (outer, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), side + label_height + label_height),
        Sense::hover(),
    );
    let rect = Rect::from_center_size(outer.center(), Vec2::splat(side));
    let id = ui.scope_id().with(("sue-paint-figure-chart", salt));
    let response = ui.interact(rect, id, Sense::click_and_drag());
    let name = tr!("body-shape-chart");
    let response = ui::tooltip(
        response,
        &Tip::new(&name).help(&tr!("body-shape-chart-help")),
        theme,
    );
    let mut slid = Slid::default();
    if let Some(pointer) = response.interact_pointer_pos()
        && (response.dragged() || response.clicked() || response.drag_started())
    {
        let at = [
            ((pointer.x - rect.center().x) / (side / 2.0)).clamp(-1.0, 1.0),
            ((rect.center().y - pointer.y) / (side / 2.0)).clamp(-1.0, 1.0),
        ];
        if at != *value {
            *value = at;
            slid.changed = true;
        }
    }
    slid.released |= response.drag_stopped() || response.clicked();
    if response.has_focus() {
        let step = 0.05;
        ui.input(|input| {
            for (key, axis, by) in [
                (egui::Key::ArrowLeft, 0, -step),
                (egui::Key::ArrowRight, 0, step),
                (egui::Key::ArrowDown, 1, -step),
                (egui::Key::ArrowUp, 1, step),
            ] {
                if input.key_pressed(key) {
                    value[axis] = (value[axis] + by).clamp(-1.0, 1.0);
                    slid.changed = true;
                    slid.released = true;
                }
            }
        });
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::accesskit::Role::Slider, ui.is_enabled(), &name)
    });
    if ui.is_rect_visible(outer) {
        let painter = ui.painter();
        let radius = theme.radius(Radius::Md);
        let line = egui::Stroke::new(theme.border_width, theme.border);
        painter.rect_filled(rect, radius, theme.surface(2));
        painter.rect_stroke(
            rect,
            radius,
            egui::Stroke::new(theme.border_width, theme.border_strong()),
            egui::StrokeKind::Inside,
        );
        painter.line_segment(
            [
                pos2(rect.center().x, rect.top()),
                pos2(rect.center().x, rect.bottom()),
            ],
            line,
        );
        painter.line_segment(
            [
                pos2(rect.left(), rect.center().y),
                pos2(rect.right(), rect.center().y),
            ],
            line,
        );
        let font = theme.text_font(TextRole::Caption);
        let ink = theme.text_muted();
        let gap = theme.space(Space::S1);
        for (text, at, align) in [
            (
                tr!("muscle"),
                pos2(rect.center().x, rect.top() - gap),
                egui::Align2::CENTER_BOTTOM,
            ),
            (
                tr!("less"),
                pos2(rect.center().x, rect.bottom() + gap),
                egui::Align2::CENTER_TOP,
            ),
            (
                tr!("thin"),
                pos2(rect.left() + gap * 2.0, rect.center().y - gap),
                egui::Align2::LEFT_BOTTOM,
            ),
            (
                tr!("fat"),
                pos2(rect.right() - gap * 2.0, rect.center().y - gap),
                egui::Align2::RIGHT_BOTTOM,
            ),
        ] {
            painter.text(at, align, text, font.clone(), ink);
        }
        let dot = Pos2::new(
            rect.center().x + value[0] * side / 2.0,
            rect.center().y - value[1] * side / 2.0,
        );
        painter.dot_filled(dot, theme.space(Space::S3), theme.text);
        painter.dot_stroke(dot, theme.space(Space::S3), egui::Stroke::new(theme.border_width, theme.surface(2)));
        ui::focus_ring(ui, &response, radius, theme);
    }
    slid
}

impl SuePaint {
    /// A text button that runs `command`, with a tooltip naming it and its
    /// key as Settings has it.
    fn three_command_button(
        &mut self,
        ui: &mut Ui,
        theme: &Theme,
        command: &'static str,
        name: &str,
    ) {
        let key = self
            .bound
            .first_chord(crate::commands::shortcut_table(), command);
        let response = ui::button(command, name).show(ui, theme);
        let response = ui::tooltip(response, &Tip::new(name).shortcut(&key), theme);
        if response.clicked() {
            self.pending_command = Some(command);
        }
    }

    /// An icon button that runs `command`, as [`Self::command_button`].
    fn command_icon(
        &mut self,
        ui: &mut Ui,
        theme: &Theme,
        command: &'static str,
        icon: Icon,
        name: &str,
    ) {
        let key = self
            .bound
            .first_chord(crate::commands::shortcut_table(), command);
        let response = ui::icon_button(command, icon, name).show(ui, theme);
        // The icon button names itself; the key goes in its own tip.
        let response = if key.is_empty() {
            response
        } else {
            ui::tooltip(response, &Tip::new(name).shortcut(&key), theme)
        };
        if response.clicked() {
            self.pending_command = Some(command);
        }
    }

    pub(super) fn view3d_properties(
        &mut self,
        ui: &mut Ui,
        layer: sue_core::EntityId,
        arena: &sue_core::Arena,
        theme: &Theme,
    ) {
        let Ok(entity) = arena.get_by_id(layer) else {
            return;
        };
        let gap = theme.space(Space::S4);
        ui.spacing_mut().item_spacing.y = theme.space(Space::S2);
        let now = crate::three::View3D::of(entity);
        let mut view = now;
        let mut slid = Slid::default();
        let model =
            crate::three::model_of(arena, layer).and_then(|model| arena.get_by_id(model).ok());
        let place_now = model.map(crate::three::Placement::of);
        let mut place = place_now;
        if let Some(place) = place.as_mut() {
            slid |= self.object_rows(ui, theme, &view, place);
            ui.add_space(gap);
        }
        slid |= self.camera_rows(ui, theme, layer, &mut view);
        ui.add_space(gap);
        slid |= light_rows(ui, theme, &mut view);
        ui.add_space(gap);
        slid |= outline_rows(ui, theme, &mut view);
        let figure = model.filter(|model| crate::figure::is_figure(model));
        let mut shape: Option<(crate::figure::Body, crate::figure::Body)> = None;
        // A model from a file: its colors, limits and morph targets.
        let mut look = None;
        if let Some(model) = model.filter(|model| crate::model3d::is_imported(model)) {
            ui.add_space(gap);
            let (set, moved) = self.look_rows(ui, theme, model);
            look = set;
            slid |= moved;
        }
        if let Some(model) = figure {
            let body = crate::figure::Body::of(model);
            ui.add_space(gap);
            self.model_rows(ui, theme, &body);
            ui.add_space(gap);
            // A body has its type, height, ratio and chart, then every
            // part's sliders; a hand its size and its own sliders.
            let mut shaped = body;
            if body.kind == crate::figure::Kind::Body {
                slid |= self.body_rows(ui, theme, &mut shaped);
                ui.add_space(gap);
            }
            ui.add_space(gap);
            self.figure_properties(
                ui,
                layer,
                &crate::figure::Pose::of(model),
                &body,
                arena,
                theme,
            );
            if body.kind != crate::figure::Kind::Imported {
                shape = Some((body, shaped));
            }
        }
        ui.add_space(gap);
        ui.label(
            egui::RichText::new(tr!("drag-canvas-turn-camera-shift-moves"))
                .font(theme.text_font(TextRole::Caption))
                .color(theme.text_muted()),
        );
        let place_changed = place != place_now;
        let shape_changed = shape.is_some_and(|(was, now)| was != now);
        if view != now || place_changed || shape_changed || look.is_some() {
            if self
                .view3d_before
                .as_ref()
                .is_none_or(|(id, _, _)| *id != layer)
            {
                let before = crate::doc::raster(arena, layer)
                    .and_then(|raster| raster.bytes())
                    .map(<[u8]>::to_vec)
                    .unwrap_or_default();
                self.view3d_before = Some((layer, now, before));
            }
            if let Some(place) = place.filter(|_| place_changed) {
                self.pending_place = Some((layer, place));
            }
            if let Some((_, shaped)) = shape.filter(|_| shape_changed) {
                self.pending_shape = Some((layer, shaped));
            }
            if let Some(look) = look {
                self.pending_look = Some((layer, look));
            }
            self.pending_view3d = Some((layer, view));
        }
        // Kept when let go: by a control that says so, or as soon as no
        // pointer is held any more (a drag that ended outside its
        // control, a number field dragged).
        if self.view3d_before.is_some() && (slid.released || !held(ui)) {
            self.view3d_release = true;
        }
    }

    /// The object: buttons that move, turn and slide it along the ground
    /// while dragged; its angle (presets, the turns, Reset); its position
    /// (Put on the ground, Reset); its scale (Reset).
    fn object_rows(
        &mut self,
        ui: &mut Ui,
        theme: &Theme,
        view: &crate::three::View3D,
        place: &mut crate::three::Placement,
    ) -> Slid {
        let mut slid = Slid::default();
        ui::section(ui, theme, &tr!("section-object-3d"), |ui| {
            let [move_by, turn_by, slide_by] = drag_row(
                ui,
                theme,
                [
                    DragSpec {
                        salt: "sue-paint-3d-move",
                        icon: Icon::ToolMoveLayer,
                        label: tr!("drag-move"),
                        name: tr!("move-object"),
                    },
                    DragSpec {
                        salt: "sue-paint-3d-turn",
                        icon: Icon::RotateRight,
                        label: tr!("drag-rotate"),
                        name: tr!("turn-object"),
                    },
                    DragSpec {
                        salt: "sue-paint-3d-slide",
                        icon: Icon::SnapGrid,
                        label: tr!("drag-slide"),
                        name: tr!("slide-object"),
                    },
                ],
            );
            // Across the screen and up, or across and away along the
            // ground: the camera's right, and its forward flattened.
            let yaw = view.yaw.to_radians();
            let right = [yaw.cos(), 0.0, -yaw.sin()];
            let away = [-yaw.sin(), 0.0, -yaw.cos()];
            for (dragged, along) in [(move_by, false), (slide_by, true)] {
                if dragged.delta != Vec2::ZERO {
                    let (dx, dy) = (
                        dragged.delta.x * MOVE_PER_PIXEL,
                        dragged.delta.y * MOVE_PER_PIXEL,
                    );
                    for axis in [0, 2] {
                        place.position[axis] += right[axis] * dx;
                        if along {
                            place.position[axis] -= away[axis] * dy;
                        }
                    }
                    if !along {
                        place.position[1] -= dy;
                    }
                    slid.changed = true;
                }
                slid.released |= dragged.released;
            }
            if turn_by.delta != Vec2::ZERO {
                place.turn[0] = wrap(place.turn[0] + turn_by.delta.x * 0.5);
                place.turn[1] = (place.turn[1] + turn_by.delta.y * 0.5).clamp(-180.0, 180.0);
                slid.changed = true;
            }
            slid.released |= turn_by.released;
            // The angle.
            ui.horizontal(|ui| {
                let names: Vec<String> = std::iter::once(tr!("choose-an-angle"))
                    .chain(
                        crate::three::ANGLES
                            .iter()
                            .map(|(name, _)| crate::localize(name)),
                    )
                    .collect();
                let mut chosen = 0;
                let response = ui::dropdown("sue-paint-3d-angle", &mut chosen, &names)
                    .label(&tr!("object-angle"))
                    .show(ui, theme);
                let response = ui::tooltip(response, &Tip::new(&tr!("object-angle")), theme);
                if response.changed()
                    && let Some(command) =
                        chosen.checked_sub(1).and_then(|at| ANGLE_COMMANDS.get(at))
                {
                    self.pending_command = Some(command);
                }
                self.command_icon(
                    ui,
                    theme,
                    "figure.object.reset_angle",
                    Icon::Reset,
                    &tr!("reset-angle"),
                );
            });
            for (axis, name) in [tr!("turn-round"), tr!("turn-lean"), tr!("turn-tilt")]
                .iter()
                .enumerate()
            {
                slid |= slide(
                    ui,
                    theme,
                    ("sue-paint-3d-turn", axis),
                    name,
                    &mut place.turn[axis],
                    -180.0..=180.0,
                    &tr!("deg"),
                    0,
                );
            }
            // The position.
            for (axis, name) in [tr!("position-x"), tr!("position-y"), tr!("position-z")]
                .iter()
                .enumerate()
            {
                slid |= slide(
                    ui,
                    theme,
                    ("sue-paint-3d-position", axis),
                    name,
                    &mut place.position[axis],
                    -10.0..=10.0,
                    "",
                    2,
                );
            }
            ui.horizontal(|ui| {
                self.three_command_button(ui, theme, "figure.object.ground", &tr!("put-on-ground"));
                self.command_icon(
                    ui,
                    theme,
                    "figure.object.reset_position",
                    Icon::Reset,
                    &tr!("reset-position"),
                );
            });
            // The size, in percent.
            ui.horizontal(|ui| {
                let mut percent = place.scale * 100.0;
                let range = crate::three::Placement::SCALES;
                let room =
                    ui.available_width() - Density::of(ui).icon_button() - theme.space(Space::S2);
                let mut wide = f64::from(percent);
                let response = ui::slider(
                    "sue-paint-3d-scale",
                    &mut wide,
                    f64::from(*range.start() * 100.0)..=f64::from(*range.end() * 100.0),
                )
                .label(&tr!("object-scale"))
                .suffix(&tr!("percent"))
                .logarithmic()
                .width(room)
                .show(ui, theme);
                let response = ui::tooltip(response, &Tip::new(&tr!("object-scale")), theme);
                if response.changed() {
                    percent = wide as f32;
                    place.scale = (percent / 100.0).clamp(*range.start(), *range.end());
                    slid.changed = true;
                }
                slid.released |= response.drag_stopped() || (response.changed() && !held(ui));
                self.command_icon(
                    ui,
                    theme,
                    "figure.object.reset_scale",
                    Icon::Reset,
                    &tr!("reset-scale"),
                );
            });
        });
        slid
    }

    /// The camera: buttons that turn it, move it and bring it nearer while
    /// dragged; its presets; its angle, height, distance and perspective;
    /// Manga Perspective.
    fn camera_rows(
        &mut self,
        ui: &mut Ui,
        theme: &Theme,
        layer: sue_core::EntityId,
        view: &mut crate::three::View3D,
    ) -> Slid {
        let mut slid = Slid::default();
        ui::section(ui, theme, &tr!("section-camera"), |ui| {
            let [turn, pan, zoom] = drag_row(
                ui,
                theme,
                [
                    DragSpec {
                        salt: "sue-paint-3d-orbit",
                        icon: Icon::ToolRotateView,
                        label: tr!("drag-orbit"),
                        name: tr!("turn-camera"),
                    },
                    DragSpec {
                        salt: "sue-paint-3d-pan",
                        icon: Icon::ToolHand,
                        label: tr!("drag-pan"),
                        name: tr!("pan-camera"),
                    },
                    DragSpec {
                        salt: "sue-paint-3d-zoom",
                        icon: Icon::ToolZoom,
                        label: tr!("drag-zoom"),
                        name: tr!("zoom-camera"),
                    },
                ],
            );
            // As the canvas drags them (canvas/drag.rs, Gesture::Orbit).
            if turn.delta != Vec2::ZERO {
                view.yaw = wrap(view.yaw - turn.delta.x * 0.4);
                view.pitch = (view.pitch + turn.delta.y * 0.4).clamp(-89.0, 89.0);
                slid.changed = true;
            }
            if pan.delta != Vec2::ZERO {
                let scale = view.distance / 600.0;
                view.pan = [
                    view.pan[0] - pan.delta.x * scale,
                    view.pan[1] + pan.delta.y * scale,
                ];
                slid.changed = true;
            }
            if zoom.delta.y != 0.0 {
                view.distance = (view.distance * (zoom.delta.y / 200.0).exp()).clamp(0.6, 100.0);
                slid.changed = true;
            }
            slid.released |= turn.released || pan.released || zoom.released;
            ui.label(
                egui::RichText::new(tr!("drag-a-button-or-use-arrow-keys"))
                    .font(theme.text_font(TextRole::Caption))
                    .color(theme.text_muted()),
            );
            let names: Vec<String> = std::iter::once(tr!("choose-a-view"))
                .chain(
                    crate::three::CAMERAS
                        .iter()
                        .map(|(name, _, _)| crate::localize(name)),
                )
                .collect();
            let mut chosen = 0;
            let response = ui::dropdown(("sue-paint-3d-camera", layer), &mut chosen, &names)
                .label(&tr!("camera-view"))
                .show(ui, theme);
            let response = ui::tooltip(response, &Tip::new(&tr!("camera-view")), theme);
            if response.changed()
                && let Some(index) = chosen.checked_sub(1)
            {
                *view = view.preset(index);
                slid.changed = true;
                slid.released = true;
            }
            slid |= slide(
                ui,
                theme,
                "sue-paint-3d-yaw",
                &tr!("camera-angle"),
                &mut view.yaw,
                -180.0..=180.0,
                &tr!("deg"),
                0,
            );
            slid |= slide(
                ui,
                theme,
                "sue-paint-3d-pitch",
                &tr!("camera-height"),
                &mut view.pitch,
                -89.0..=89.0,
                &tr!("deg"),
                0,
            );
            slid |= slide(
                ui,
                theme,
                "sue-paint-3d-distance",
                &tr!("distance"),
                &mut view.distance,
                0.6..=30.0,
                "",
                1,
            );
            slid |= slide(
                ui,
                theme,
                "sue-paint-3d-fov",
                &tr!("perspective"),
                &mut view.fov,
                5.0..=120.0,
                &tr!("deg"),
                0,
            );
            let mut manga = view.manga > 0.0;
            if check(
                ui,
                theme,
                "sue-paint-3d-manga",
                &tr!("manga-perspective"),
                &mut manga,
            ) {
                view.manga = if manga { 0.5 } else { 0.0 };
                slid.changed = true;
                slid.released = true;
            }
            if view.manga > 0.0 {
                slid |= slide(
                    ui,
                    theme,
                    "sue-paint-3d-manga-strength",
                    &tr!("manga-strength"),
                    &mut view.manga,
                    0.01..=1.0,
                    "",
                    2,
                );
            }
        });
        slid
    }
}

/// A value of the 2D camera as Tool Property lists it: its channel, its
/// name, how many times the stored value it reads (degrees, percent), its
/// unit, its range, and the command of the key button beside it.
struct CameraRow {
    channel: &'static str,
    name: String,
    times: f64,
    suffix: String,
    range: std::ops::RangeInclusive<f64>,
    key: &'static str,
}

#[cfg(test)]
#[path = "test_three.rs"]
mod tests;
