//! Clip Studio Paint's launchers: small bars of buttons under what is
//! being worked on: the Transform launcher under a transform's box, the
//! Text launcher under the current text layer's words, and the Object
//! launcher under the current layer's drawing while the Operation tool is
//! out. View turns each of them on and off.

use egui::{Id, Pos2, Rect, Ui, Vec2, pos2, vec2};
use sue_wm::icons::Icon;
use sue_wm::ui::{Density, Elevation, Radius, Space, Tip};
use sue_wm::{AppletContext, Facts, Theme};

use crate::studio::SuePaint;
use crate::tools::Tool;

/// Where this frame's launchers are, for the canvas: a press there is the
/// launcher's, not the start of a stroke, a selection or a pose (which
/// would hide the launcher before its button saw the click).
fn zones() -> Id {
    Id::NULL.with("sue-paint-launcher-zones")
}

/// Where this frame's launcher buttons are, by what they run.
fn buttons() -> Id {
    Id::NULL.with("sue-paint-launcher-buttons")
}

/// Notes a launcher drawn at `rect` this frame.
pub(crate) fn note(ctx: &egui::Context, rect: Rect) {
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Vec<Rect>>(zones())
            .push(rect);
    });
}

/// The launchers drawn last frame, taken (each frame notes its own).
pub(crate) fn take(ctx: &egui::Context) -> Vec<Rect> {
    ctx.data_mut(|data| {
        data.remove_temp::<Vec<(String, Rect)>>(buttons());
        data.remove_temp::<Vec<Rect>>(zones())
    })
    .unwrap_or_default()
}

/// The launcher buttons the last frame drew: what each runs (a command
/// name, or `launcher.<what>` for a button of its own) and where it is.
/// For tests that click them by where they are, never by a fixed place.
#[must_use]
pub fn shown_buttons(ctx: &egui::Context) -> Vec<(String, Rect)> {
    let pass = ctx.cumulative_pass_nr();
    let mut out = ctx
        .data(|data| data.get_temp::<Vec<(String, Rect)>>(buttons()))
        .unwrap_or_default();
    // The palettes' marks of the last frame (drawn before the canvas takes
    // its own list away); the count of frames goes on as a frame ends.
    if let Some((drawn, marks)) =
        ctx.data(|data| data.get_temp::<(u64, Vec<(String, Rect)>)>(palette_marks()))
        && (drawn == pass || drawn + 1 == pass)
    {
        out.extend(marks);
    }
    out
}

/// Where a palette's marks of the frame are, with the pass they were
/// drawn in.
fn palette_marks() -> Id {
    Id::NULL.with("sue-paint-palette-marks")
}

/// Notes a mark a palette drew at `at` this frame that a drag can take (a
/// keyframe on the Timeline), by its id (`mark.<what>`), for
/// [`shown_buttons`].
pub(crate) fn note_palette_mark(ctx: &egui::Context, id: &str, at: Pos2) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|data| {
        let (drawn, marks) =
            data.get_temp_mut_or_default::<(u64, Vec<(String, Rect)>)>(palette_marks());
        if *drawn != pass {
            *drawn = pass;
            marks.clear();
        }
        marks.push((format!("mark.{id}"), Rect::from_center_size(at, Vec2::ZERO)));
    });
}

/// Notes a mark drawn at `at` this frame that a drag can take (a handle
/// of the camera's frame, of the light table's box, a pin), by its id
/// (`mark.<what>`), for [`shown_buttons`].
pub(crate) fn note_mark(ctx: &egui::Context, id: &str, at: Pos2) {
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Vec<(String, Rect)>>(buttons())
            .push((format!("mark.{id}"), Rect::from_center_size(at, Vec2::ZERO)));
    });
}

/// One button of a launcher.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Button {
    /// What it runs: a command name, or `launcher.<what>`.
    pub id: String,
    pub icon: Icon,
    /// What it is called, for its tooltip and screen readers.
    pub name: String,
    /// The keys that run it, as menus show them; empty for none.
    pub keys: String,
    /// Lit, as a switch that is on.
    pub on: bool,
    /// It can be pressed now.
    pub enabled: bool,
}

impl Button {
    /// A button of the launcher's own, which no key runs.
    pub(crate) fn own(id: &str, icon: Icon, name: String) -> Self {
        Self {
            id: format!("launcher.{id}"),
            icon,
            name,
            keys: String::new(),
            on: false,
            enabled: true,
        }
    }

    /// The same button lit when `on`.
    pub(crate) fn lit(mut self, on: bool) -> Self {
        self.on = on;
        self
    }
}

/// What goes on a launcher.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Slot {
    Button(Button),
}

/// Where a bar of `count` buttons goes: centered
/// under `corners` (screen points), kept inside `viewport`.
fn bar_rect(
    viewport: Rect,
    corners: &[Pos2],
    count: usize,
    ui: &Ui,
    theme: &Theme,
) -> (Rect, f32) {
    let side = Density::of(ui).icon_button();
    let gap = theme.space(Space::S1);
    let pad = theme.space(Space::S1);
    let bottom = corners
        .iter()
        .map(|corner| corner.y)
        .fold(f32::NEG_INFINITY, f32::max);
    let middle = corners.iter().map(|corner| corner.x).sum::<f32>() / corners.len().max(1) as f32;
    let width = count as f32 * side
        + count.saturating_sub(1) as f32 * gap
        + 2.0 * pad;
    let height = side + 2.0 * pad;
    let bar = Rect::from_min_size(
        pos2(middle - width / 2.0, bottom + theme.space(Space::S4)),
        vec2(width, height),
    );
    let inset = theme.space(Space::S2);
    let bar = bar.translate(vec2(
        (viewport.left() + inset - bar.left()).max(0.0)
            + (viewport.right() - inset - bar.right()).min(0.0),
        (viewport.bottom() - inset - bar.bottom()).min(0.0),
    ));
    (bar, side)
}

/// Draws a launcher of `slots` centered under `corners` (screen points),
/// kept inside `viewport`: a floating bar of icon buttons, each with its
/// name and key in its tooltip and the focus ring when the keyboard is
/// on it. Returns the clicked button's id and the bar's rect.
pub(crate) fn bar(
    ui: &mut Ui,
    viewport: Rect,
    corners: &[Pos2],
    slots: &[Slot],
    theme: &Theme,
) -> (Option<String>, Rect) {
    let (bar, side) = bar_rect(viewport, corners, slots.len(), ui, theme);
    note(ui.ctx(), bar);
    let painter = ui.painter();
    let radius = theme.radius(Radius::Lg);
    painter.add(theme.elevation(Elevation::Raised).as_shape(bar, radius));
    painter.rect_filled(bar, radius, theme.surface(2));
    painter.rect_stroke(bar, radius, theme.hairline(), egui::StrokeKind::Inside);
    let gap = theme.space(Space::S1);
    let pad = theme.space(Space::S1);
    let mut x = bar.left() + pad;
    let mut clicked = None;
    let mut placed = Vec::new();
    for (index, slot) in slots.iter().enumerate() {
        let Slot::Button(button) = slot;
        let at = Rect::from_min_size(pos2(x, bar.top() + pad), Vec2::splat(side));
        x += side + gap;
        let response = sue_wm::ui::icon_button(
            ("sue-paint-launcher", index, &button.id),
            button.icon,
            "",
        )
        .selected(button.on)
        .enabled(button.enabled)
        .show_at(ui, at, theme);
        let (enabled, on, name) = (button.enabled, button.on, button.name.clone());
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, enabled, on, &name)
        });
        let tip = Tip::new(&button.name).shortcut(&button.keys);
        let response = sue_wm::ui::tooltip(response, &tip, theme);
        if button.enabled && response.clicked() {
            clicked = Some(button.id.clone());
        }
        placed.push((button.id.clone(), at));
    }
    ui.ctx().data_mut(|data| {
        data.get_temp_mut_or_default::<Vec<(String, Rect)>>(buttons())
            .extend(placed);
    });
    (clicked, bar)
}

/// What the menus or the registry call `command`, without a trailing
/// ellipsis (a launcher button opens nothing new by its name).
fn name_of(menus: &[sue_wm::Menu], command: &str) -> String {
    crate::menus::label_of(menus, command)
        .map(str::to_owned)
        .or_else(|| crate::commands::registry().label(command))
        .unwrap_or_else(|| command.to_owned())
        .trim_end_matches("...")
        .to_owned()
}

impl SuePaint {
    /// The button for `command` as it stands now.
    fn launcher_button(
        &self,
        command: &str,
        facts: &Facts<'_>,
        cx: &AppletContext<'_>,
    ) -> Option<Button> {
        let (found, _) = crate::commands::registry().find(command)?;
        let icon = Icon::from_name(found.icon)?;
        let state = self.state(command, facts);
        Some(Button {
            id: command.to_owned(),
            icon,
            name: name_of(&self.menus, command),
            keys: crate::key_lookup::keys_with_menus(&self.menus, command, cx.rice()),
            on: state.checked == Some(true),
            enabled: state.enabled,
        })
    }

    /// Cut and Paste: the selected part of the layer leaves it for a new
    /// layer in the same place, as one undo step.
    /// What was copied before stays copied: the
    /// launcher's pastes do not go through the clipboard.
    pub(crate) fn cut_and_paste(&mut self, cx: &mut AppletContext<'_>) {
        let label = tr!("cut-and-paste");
        let kept = self.clipboard.take();
        one_step(cx, label.clone(), |cx| {
            if self.copy(cx) {
                self.run_clear(cx, false, &label);
                self.paste(cx, &label);
            }
        });
        self.clipboard = kept;
    }

    /// Copy and Paste: the selected part of the layer is copied onto a
    /// new layer in the same place. What was copied before stays copied.
    pub(crate) fn copy_and_paste(&mut self, cx: &mut AppletContext<'_>) {
        let kept = self.clipboard.take();
        if self.copy(cx) {
            self.paste(cx, &tr!("copy-and-paste"));
        }
        self.clipboard = kept;
    }

    /// While the Light table tool is out: the box around what the light
    /// table's layers show, with its corner and edge handles, the turning
    /// handle on its stalk and its middle, and a launcher under it (flip
    /// them left to right, put them back, put the tool away).
    pub(crate) fn light_table_launcher(
        &mut self,
        ui: &mut Ui,
        viewport: Rect,
        size: [u32; 2],
        cx: &mut AppletContext<'_>,
        theme: &Theme,
    ) {
        use crate::canvas::marks;
        use crate::transform_ui::FrameGrip;
        self.keyed_marks(ui, viewport, size, cx, theme);
        if !self.light_tool {
            return;
        }
        let Some((layers, quad)) = self.light_table_box(&cx.world.arena) else {
            return;
        };
        let Some(view) = self.docs.get(self.active).map(|doc| doc.view) else {
            return;
        };
        let grip = match &self.gesture {
            Some(crate::studio::Gesture::LightTable { grip, .. }) => Some(*grip),
            _ => None,
        };
        let shown = quad.map(|at| view.to_screen(viewport, size, pos2(at[0], at[1])));
        let painter = ui.painter().with_clip_rect(viewport);
        marks::guide(&painter, shown.to_vec(), true, theme);
        for (corner, at) in shown.iter().enumerate() {
            marks::handle(
                &painter,
                *at,
                grip == Some(FrameGrip::Corner(corner)),
                theme,
            );
        }
        for edge in 0..4 {
            let (a, b) = (shown[edge], shown[(edge + 1) % 4]);
            marks::handle(
                &painter,
                pos2((a.x + b.x) / 2.0, (a.y + b.y) / 2.0),
                grip == Some(FrameGrip::Edge(edge)),
                theme,
            );
        }
        let (from, stalk) = crate::transform_ui::stalk_of(&shown, marks::STALK);
        marks::stalk(&painter, from, stalk, grip == Some(FrameGrip::Turn), theme);
        for (corner, at) in shown.iter().enumerate() {
            note_mark(ui.ctx(), &format!("light.corner.{corner}"), *at);
        }
        note_mark(ui.ctx(), "light.stalk", stalk);
        let middle = crate::transform_ui::middle(&quad);
        // Its centre of rotation, which a drag moves (the box's middle at
        // first, and it goes along when the box moves); while the box turns
        // it stays where it was.
        let from = match &self.gesture {
            Some(crate::studio::Gesture::LightTable {
                grip: FrameGrip::Turn,
                quad,
                ..
            }) => crate::transform_ui::middle(quad),
            _ => middle,
        };
        let centre = view.to_screen(
            viewport,
            size,
            pos2(
                from[0] + self.light_centre[0],
                from[1] + self.light_centre[1],
            ),
        );
        marks::pivot(&painter, centre, grip == Some(FrameGrip::Centre), theme);
        note_mark(ui.ctx(), "light.centre", centre);
        if self.gesture.is_some() {
            return;
        }
        let facts = Facts::of(cx);
        let mut slots = vec![Slot::Button(Button::own(
            "light.flip",
            Icon::FlipHorizontal,
            tr!("light-table-flip"),
        ))];
        slots.extend(
            ["anim.light_table.reset", "anim.light_table.tool"]
                .iter()
                .filter_map(|command| self.launcher_button(command, &facts, cx))
                .map(Slot::Button),
        );
        match bar(ui, viewport, &shown, &slots, theme).0.as_deref() {
            Some("launcher.light.flip") => {
                let Some(size) = self
                    .picture()
                    .and_then(|picture| cx.world.arena.get_by_id(picture).ok())
                    .and_then(sue_model::picture::size)
                else {
                    return;
                };
                let layers = Self::with_kept(&cx.world.arena, layers);
                for (layer, was, _) in &layers {
                    if let Ok(entity) = cx.world.arena.get_by_id_mut(*layer) {
                        let flipped = was.then(middle, 0.0, 1.0, true, size);
                        entity
                            .properties_mut()
                            .set(crate::anim::PLACE, flipped.text());
                    }
                }
                Self::light_table_step(cx, &layers);
                if let Some(doc) = self.docs.get_mut(self.active) {
                    doc.compositor
                        .refresh(&cx.world.arena, [0, 0, u32::MAX, u32::MAX]);
                }
            }
            Some(command) => {
                let command = command.to_owned();
                self.run(&command, cx);
            }
            None => {}
        }
    }

    /// With the Object tool on a layer whose keyframes are on: the box
    /// round its drawing where it shows at this frame, with its corner and
    /// edge handles, the turning handle on its stalk and its centre.
    fn keyed_marks(
        &self,
        ui: &Ui,
        viewport: Rect,
        size: [u32; 2],
        cx: &AppletContext<'_>,
        theme: &Theme,
    ) {
        use crate::canvas::marks;
        use crate::transform_ui::FrameGrip;
        let Some((_, pose, quad, _)) = self.keyed_box(&cx.world.arena) else {
            return;
        };
        let Some(view) = self.docs.get(self.active).map(|doc| doc.view) else {
            return;
        };
        let grip = match &self.gesture {
            Some(crate::studio::Gesture::Keyed { grip, .. }) => Some(*grip),
            _ => None,
        };
        let shown = quad.map(|at| view.to_screen(viewport, size, pos2(at[0], at[1])));
        let painter = ui.painter().with_clip_rect(viewport);
        marks::guide(&painter, shown.to_vec(), true, theme);
        for (corner, at) in shown.iter().enumerate() {
            marks::handle(
                &painter,
                *at,
                grip == Some(FrameGrip::Corner(corner)),
                theme,
            );
            note_mark(ui.ctx(), &format!("keyed.corner.{corner}"), shown[corner]);
        }
        for edge in 0..4 {
            let (a, b) = (shown[edge], shown[(edge + 1) % 4]);
            marks::handle(
                &painter,
                pos2((a.x + b.x) / 2.0, (a.y + b.y) / 2.0),
                grip == Some(FrameGrip::Edge(edge)),
                theme,
            );
        }
        let (from, stalk) = crate::transform_ui::stalk_of(&shown, marks::STALK);
        marks::stalk(&painter, from, stalk, grip == Some(FrameGrip::Turn), theme);
        note_mark(ui.ctx(), "keyed.stalk", stalk);
        let middle = crate::transform_ui::middle(&quad);
        let _ = pose;
        marks::pivot(
            &painter,
            view.to_screen(viewport, size, pos2(middle[0], middle[1])),
            false,
            theme,
        );
        note_mark(
            ui.ctx(),
            "keyed.middle",
            view.to_screen(viewport, size, pos2(middle[0], middle[1])),
        );
    }

    /// The Text launcher, under the current text layer's words: edit
    /// them, make them smaller or larger, set them upright or centered.
    pub(crate) fn text_launcher(
        &mut self,
        ui: &mut Ui,
        viewport: Rect,
        size: [u32; 2],
        cx: &mut AppletContext<'_>,
        theme: &Theme,
    ) {
        if !self.text_launcher
            || self.gesture.is_some()
            || self.dialog.is_some()
            || self.files.dialog_open()
        {
            return;
        }
        let tool = self.toolbox.tool();
        if !matches!(tool, Tool::Text | Tool::Operation) {
            return;
        }
        let Some(doc) = self.docs.get(self.active) else {
            return;
        };
        let Some(layer) = doc.layer else {
            return;
        };
        let Some(entity) = cx.world.arena.get_by_id(layer).ok() else {
            return;
        };
        let (Some(lettering), Some([x0, y0, x1, y1])) = (
            crate::lettering::Lettering::of(entity),
            crate::lettering::area_of(entity),
        ) else {
            return;
        };
        let view = doc.view;
        let corners = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
            .map(|[x, y]| view.to_screen(viewport, size, pos2(x, y)));
        let slots = [
            Button::own("text.edit", Icon::Edit, tr!("edit-text")),
            Button::own("text.smaller", Icon::TextSmaller, tr!("smaller-text")),
            Button::own("text.larger", Icon::TextLarger, tr!("larger-text")),
            Button::own("text.vertical", Icon::TextVertical, tr!("vertical-text"))
                .lit(lettering.vertical),
            Button::own("text.center", Icon::TextCenter, tr!("center-text")).lit(lettering.center),
        ]
        .map(Slot::Button);
        let (Some(clicked), _) = bar(ui, viewport, &corners, &slots, theme) else {
            return;
        };
        let mut next = lettering.clone();
        match clicked.as_str() {
            "launcher.text.edit" => {
                self.dialog = Some(crate::dialogs::Dialog::Text(Some(layer), lettering));
                return;
            }
            "launcher.text.smaller" => next.size = (next.size / 1.2).max(4.0),
            "launcher.text.larger" => next.size = (next.size * 1.2).min(2000.0),
            "launcher.text.vertical" => next.vertical = !next.vertical,
            _ => next.center = !next.center,
        }
        self.put_text(cx, Some(layer), &next);
    }

    /// The Object launcher, under the current layer's drawing while the
    /// Operation tool is out: scale and turn it, flip it, its properties,
    /// or delete it.
    pub(crate) fn object_launcher(
        &mut self,
        ui: &mut Ui,
        viewport: Rect,
        size: [u32; 2],
        cx: &mut AppletContext<'_>,
        theme: &Theme,
    ) {
        if !self.object_launcher
            || self.gesture.is_some()
            || self.transform.is_some()
            || self.light_tool
            || self.toolbox.tool() != Tool::Operation
        {
            return;
        }
        let Some(info) = self.layer_info(&cx.world.arena) else {
            return;
        };
        if cx
            .world
            .arena
            .get_by_id(info.id)
            .ok()
            .and_then(crate::lettering::Lettering::of)
            .is_some()
        {
            // Text has its own launcher.
            return;
        }
        // Where its drawing is, worked out again only when it changes.
        if self
            .object_bounds
            .is_none_or(|(layer, revision, _)| layer != info.id || revision != info.revision)
        {
            let bounds = crate::doc::raster(&cx.world.arena, info.id).and_then(|raster| {
                let bytes = raster.bytes()?;
                let width = raster.width() as usize;
                let mut found: Option<[usize; 4]> = None;
                for (index, pixel) in bytes.as_chunks::<4>().0.iter().enumerate() {
                    if pixel[3] > 0 {
                        let (x, y) = (index % width, index / width);
                        let b = found.get_or_insert([x, y, x, y]);
                        b[0] = b[0].min(x);
                        b[1] = b[1].min(y);
                        b[2] = b[2].max(x);
                        b[3] = b[3].max(y);
                    }
                }
                found
            });
            self.object_bounds = Some((
                info.id,
                info.revision,
                bounds.map(|[x0, y0, x1, y1]| {
                    let [ox, oy] = info.style.offset.map(|value| value as f32);
                    [
                        x0 as f32 + ox,
                        y0 as f32 + oy,
                        x1 as f32 + 1.0 + ox,
                        y1 as f32 + 1.0 + oy,
                    ]
                }),
            ));
        }
        let Some((_, _, Some([x0, y0, x1, y1]))) = self.object_bounds else {
            return;
        };
        let Some(view) = self.docs.get(self.active).map(|doc| doc.view) else {
            return;
        };
        let corners = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
            .map(|[x, y]| view.to_screen(viewport, size, pos2(x, y)));
        let facts = Facts::of(cx);
        let slots: Vec<Slot> = [
            "edit.transform.scale",
            "edit.flip_h",
            "edit.flip_v",
            "window.layer_property",
            "layer.delete",
        ]
        .iter()
        .filter_map(|command| self.launcher_button(command, &facts, cx))
        .map(Slot::Button)
        .collect();
        if let (Some(command), _) = bar(ui, viewport, &corners, &slots, theme) {
            self.run(&command, cx);
        }
    }
}

/// Runs `work` as one undo step called `label`, however many edits it
/// applies.
pub(crate) fn one_step(
    cx: &mut AppletContext<'_>,
    label: String,
    work: impl FnOnce(&mut AppletContext<'_>),
) {
    cx.typing.flush(cx.history);
    let mark = cx.history.cursor();
    work(cx);
    let mut steps = cx.history.take_since(mark);
    if steps.len() == 1 {
        cx.history.record_boxed(steps.remove(0));
    } else if !steps.is_empty() {
        let mut batch = sue_core::txn::Batch::new(label);
        for step in steps {
            batch.push(step);
        }
        cx.history.record(batch);
    }
}
