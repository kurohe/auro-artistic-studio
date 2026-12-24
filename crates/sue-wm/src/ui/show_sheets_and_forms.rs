//! Bottom sheets and form rows.

use super::*;

/// A sheet: a panel that rises from the bottom edge over a scrim. Drag
/// its top down, click beside it or press Escape to send it away.
#[derive(Clone, Debug)]
#[must_use = "a sheet does nothing until it is shown"]
pub struct Sheet<'a> {
    pub(super) id: Id,
    pub(super) title: &'a str,
    pub(super) theme: &'a Theme,
    pub(super) max_width: f32,
}

/// What showing a sheet gave.
#[derive(Clone, Debug)]
pub struct SheetResponse<R> {
    /// What the body returned.
    pub inner: R,
    /// The sheet was sent away and has slid out: stop showing it.
    pub dismissed: bool,
    /// Where the sheet was drawn.
    pub rect: Rect,
    /// Where its top can be grabbed to drag it.
    pub grip: Rect,
}

/// What a sheet remembers between frames.
#[derive(Clone, Copy)]
pub(super) struct SheetState {
    /// How far down it is dragged.
    pub(super) offset: f32,
    /// How tall it was drawn last.
    pub(super) height: f32,
    /// Let go too early: the spring that takes it back up.
    pub(super) back: Option<SpringDamper>,
    /// Sent away: when, and from which offset it slides out.
    pub(super) leaving: Option<(f64, f32)>,
}

impl<'a> Sheet<'a> {
    /// A sheet named by `salt` with `title` (which may be empty).
    pub fn new(salt: impl egui::AsIdSalt, title: &'a str, theme: &'a Theme) -> Self {
        Self {
            id: Id::unique("sue-sheet").with(salt),
            title,
            theme,
            max_width: SHEET_WIDTH,
        }
    }

    /// How wide it gets on a wide screen. On a narrow one it spans the
    /// screen.
    pub fn max_width(mut self, width: f32) -> Self {
        self.max_width = width;
        self
    }

    /// Draws the sheet for this frame.
    pub fn show<R>(self, ctx: &Context, body: impl FnOnce(&mut Ui) -> R) -> SheetResponse<R> {
        let theme = self.theme;
        let screen = ctx.content_rect();
        let now = ctx.input(|input| input.time);
        let motion = Motion::of(ctx);
        let (appeared, shown) = entered(ctx, self.id, Pace::Slow);
        let memory = self.id.with("sue-sheet-state");
        let mut state = ctx
            .data(|data| data.get_temp::<SheetState>(memory))
            .filter(|_| !appeared)
            .unwrap_or(SheetState {
                offset: 0.0,
                height: 0.0,
                back: None,
                leaving: None,
            });

        // Where it is this frame.
        let mut dismissed = false;
        if let Some((since, from)) = state.leaving {
            let seconds = motion.seconds(Pace::Slow);
            let along = if seconds <= 0.0 {
                1.0
            } else {
                ((now - since) as f32 / seconds).clamp(0.0, 1.0)
            };
            state.offset = from + (state.height - from) * motion::ease(along);
            dismissed = along >= 1.0;
            ctx.request_repaint();
        } else if let Some(spring) = &mut state.back {
            spring.set_params(motion.spring);
            spring.set_mode(motion.mode());
            let dt = ctx.input(|input| input.stable_dt) * motion.speed.max(0.01);
            let moving = spring.step(dt);
            state.offset = spring.position().max(0.0);
            if moving {
                ctx.request_repaint();
            } else {
                state.offset = 0.0;
                state.back = None;
            }
        }
        let rising = (1.0 - shown) * state.height;
        let down = state.offset + rising;
        let there = if state.height > 0.0 {
            (1.0 - down / state.height).clamp(0.0, 1.0)
        } else {
            shown
        };

        let area = Area::new(self.id)
            .kind(UiKind::Modal)
            .order(Layer::Dialog.order())
            .anchor(Align2::CENTER_BOTTOM, vec2(0.0, down))
            .constrain(false)
            .sense(Sense::hover())
            .interactable(true)
            .fade_in(false)
            .accessible_name(self.title);
        let top = ctx.memory_mut(|memory| {
            memory.set_modal_layer(area.layer());
            memory.top_modal_layer() == Some(area.layer())
        }) || appeared;
        let popup_open = egui::Popup::is_any_open(ctx);
        let density = touch_or(ctx, Density::Regular);
        let width = self.max_width.min(screen.width());
        let round = theme.corner(Radius::Xl);
        let frame = Frame::new()
            .fill(theme.surface(1))
            .stroke(theme.hairline())
            .corner_radius(CornerRadius {
                nw: round.nw,
                ne: round.ne,
                sw: 0,
                se: 0,
            })
            .shadow(theme.elevation(Elevation::Modal));
        let margin = theme.dialog_margin();
        let grip_height = theme.space(Space::S7);
        let title_height = if self.title.is_empty() {
            0.0
        } else {
            density.control_height()
        };
        let room = screen.height() * 0.85 - grip_height - title_height - margin;
        let mut leave = false;
        let shown_area = area.show(ctx, |ui| {
            let mut scrim = ui.new_child(
                UiBuilder::new()
                    .sense(Sense::CLICK | Sense::DRAG)
                    .max_rect(screen),
            );
            scrim.set_min_size(screen.size());
            ui.painter()
                .rect_filled(screen, 0.0, theme.scrim().gamma_multiply(there));
            leave |= scrim.response().clicked();
            let panel =
                ui.scope_builder(UiBuilder::new().sense(Sense::CLICK | Sense::DRAG), |ui| {
                    // Unseen on the frame it appears: its height is not
                    // known yet, so it cannot start below the edge.
                    if appeared && shown < 1.0 {
                        ui.set_opacity(0.0);
                    }
                    frame
                        .show(ui, |ui| {
                            // The outline is part of the width: a sheet
                            // as wide as a phone ends at its edges.
                            let width = width - frame.stroke.width * 2.0;
                            ui.set_width(width);
                            ui.spacing_mut().item_spacing = vec2(theme.space(Space::S4), 0.0);
                            let (_, top) =
                                ui.allocate_space(vec2(width, grip_height + title_height));
                            let grip =
                                ui.interact(top, self.id.with("sue-sheet-grip"), Sense::DRAG);
                            let bar = Rect::from_center_size(
                                pos2(top.center().x, top.top() + grip_height / 2.0),
                                vec2(theme.space(Space::S9), theme.space(Space::S2)),
                            );
                            ui.painter().rect_filled(
                                bar,
                                theme.radius(Radius::Full),
                                theme.border_strong_on(theme.surface(1)),
                            );
                            if !self.title.is_empty() {
                                let title = one_line(
                                    ui,
                                    self.title,
                                    TextRole::Title,
                                    theme.text,
                                    width - margin * 2.0,
                                    theme,
                                );
                                let row = Rect::from_min_max(
                                    pos2(top.left(), top.top() + grip_height),
                                    top.max,
                                );
                                ui.painter().galley(
                                    pos2(
                                        row.left() + margin,
                                        row.center().y - title.size().y / 2.0,
                                    ),
                                    title,
                                    theme.text,
                                );
                            }
                            let inner = Frame::new()
                                .inner_margin(Margin::symmetric(
                                    margin.round().clamp(0.0, 127.0) as i8,
                                    0,
                                ))
                                .show(ui, |ui| {
                                    ScrollArea::vertical()
                                        .id_salt(self.id.with("sue-sheet-body"))
                                        .max_height(room.max(0.0))
                                        .auto_shrink([false, true])
                                        .show(ui, |ui| {
                                            ui.spacing_mut().item_spacing =
                                                vec2(theme.space(Space::S4), theme.form_row_gap());
                                            body(ui)
                                        })
                                        .inner
                                })
                                .inner;
                            ui.add_space(margin);
                            (inner, grip)
                        })
                        .inner
                });
            (panel.inner, panel.response.rect)
        });
        let ((inner, grip), rect) = shown_area.inner;
        state.height = rect.height();

        // The drag, Escape and the scrim.
        if state.leaving.is_none() {
            if grip.dragged() {
                state.offset = (state.offset + grip.drag_delta().y).max(0.0);
                state.back = None;
            }
            if grip.drag_stopped() {
                let speed = ctx.input(|input| input.pointer.velocity().y);
                if state.offset > state.height * SHEET_LEAVES || speed > SHEET_FLICK {
                    leave = true;
                } else if state.offset > 0.0 {
                    let mut spring = SpringDamper::new(motion.spring, motion.mode(), state.offset);
                    spring.set_target(0.0);
                    state.back = Some(spring);
                    ctx.request_repaint();
                }
            }
            if top
                && !popup_open
                && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape))
            {
                leave = true;
            }
            if leave {
                state.leaving = Some((now, state.offset));
                state.back = None;
                ctx.request_repaint();
            }
        }
        if dismissed {
            ctx.data_mut(|data| data.remove::<SheetState>(memory));
        } else {
            ctx.data_mut(|data| data.insert_temp(memory, state));
        }
        SheetResponse {
            inner,
            dismissed,
            rect,
            grip: grip.rect,
        }
    }
}

/// One row of a form: `label` in a column `label_width` wide, then the
/// control `add` draws, on one line and level with each other. The
/// response is the label's, for
/// [`labelled_by`](egui::Response::labelled_by).
pub fn form_row<R>(
    ui: &mut Ui,
    label: &str,
    label_width: f32,
    theme: &Theme,
    add: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let height = Density::of(ui).control_height();
    let font = theme.text_font(TextRole::Body);
    let color = theme.text_muted();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = theme.space(Space::S4);
        let text = ui
            .painter()
            .layout(label.to_owned(), font, color, label_width);
        let (rect, response) =
            ui.allocate_exact_size(vec2(label_width, height.max(text.size().y)), Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, label));
        ui.painter().galley(
            pos2(rect.left(), rect.center().y - text.size().y / 2.0),
            text,
            color,
        );
        ui.add_space(theme.label_gap() - theme.space(Space::S4));
        ui.set_min_height(height);
        InnerResponse::new(add(ui), response)
    })
    .inner
}

/// The rows of a [`form_grid`].
pub struct FormGrid<'u, 't> {
    pub(super) ui: &'u mut Ui,
    pub(super) theme: &'t Theme,
    /// The width of the label column this frame.
    pub(super) label_width: f32,
    /// The widest label met this frame.
    pub(super) widest: f32,
    /// Labels stand over their controls: the form is too narrow for two
    /// columns.
    pub(super) stacked: bool,
}

impl FormGrid<'_, '_> {
    /// A row: `label`, then the control `add` draws. The response is the
    /// label's.
    pub fn row<R>(&mut self, label: &str, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let theme = self.theme;
        let font = theme.text_font(TextRole::Body);
        let natural = self
            .ui
            .painter()
            .layout_no_wrap(label.to_owned(), font.clone(), theme.text_muted())
            .size()
            .x;
        self.widest = self.widest.max(natural.ceil());
        if !self.stacked {
            return form_row(self.ui, label, self.label_width, theme, add);
        }
        let height = Density::of(self.ui).control_height();
        self.ui
            .vertical(|ui| {
                ui.spacing_mut().item_spacing.y = theme.space(Space::S2);
                let response = ui.add(
                    egui::Label::new(
                        egui::RichText::new(label)
                            .font(font)
                            .color(theme.text_muted()),
                    )
                    .wrap(),
                );
                let inner = ui
                    .horizontal(|ui| {
                        ui.set_min_height(height);
                        add(ui)
                    })
                    .inner;
                InnerResponse::new(inner, response)
            })
            .inner
    }

    /// A row without a label, its control in the control column: a check
    /// box, a note.
    pub fn wide<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> R {
        if self.stacked {
            return self.ui.horizontal(add).inner;
        }
        form_row(self.ui, "", self.label_width, self.theme, add).inner
    }

    /// A heading over the rows that follow, with a hairline to its
    /// right.
    pub fn section(&mut self, title: &str) {
        let theme = self.theme;
        let ui = &mut *self.ui;
        if ui.min_rect().height() > 0.0 {
            ui.add_space(theme.space(Space::S4));
        }
        let text = ui.painter().layout_no_wrap(
            title.to_owned(),
            theme.text_font(TextRole::Body),
            theme.text,
        );
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), text.size().y), Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, title));
        let line = rect.left() + text.size().x + theme.space(Space::S4);
        ui.painter().galley(rect.min, text, theme.text);
        if line < rect.right() {
            ui.painter()
                .hline(line..=rect.right(), rect.center().y, theme.hairline());
        }
    }

    /// The `Ui` the rows are drawn in, for anything that spans both
    /// columns.
    pub fn ui(&mut self) -> &mut Ui {
        self.ui
    }
}

/// A form: rows of a label and a control, the labels in one column as
/// wide as the widest of them. Where the room is too narrow for two
/// columns, each label stands over its control. `salt` names the form
/// among those of the same `ui`.
pub fn form_grid<R>(
    ui: &mut Ui,
    salt: impl egui::AsIdSalt,
    theme: &Theme,
    add: impl FnOnce(&mut FormGrid<'_, '_>) -> R,
) -> R {
    let memory = ui.scope_id().with(("sue-form", Id::unique(salt)));
    let known: Option<f32> = ui.data(|data| data.get_temp(memory));
    let room = ui.available_width();
    // A label column is at most 45 percent of the form: longer labels
    // wrap.
    let label_width = known.unwrap_or(0.0).min(room * 0.45);
    let control_room = theme.space(Space::S9) * 4.0;
    let stacked = known.is_some_and(|_| room - label_width - theme.label_gap() < control_room);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = theme.form_row_gap();
        let mut form = FormGrid {
            ui,
            theme,
            label_width,
            widest: 0.0,
            stacked,
        };
        let inner = add(&mut form);
        let widest = form.widest;
        if known != Some(widest) {
            // The labels changed (or this is the first frame): lay the
            // form out again with the column they need.
            ui.data_mut(|data| data.insert_temp(memory, widest));
            ui.ctx().request_discard("sue form labels");
        }
        inner
    })
    .inner
}
