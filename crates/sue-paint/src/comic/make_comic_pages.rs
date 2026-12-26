//! Sue Paint's side of manga (Clip Studio Paint's frame borders and
//! balloons): frame border layers made from a layout, panels drawn as
//! rectangles or divided by dragging a line, and balloon layers with
//! balloons and tails. Every edit is one undo step that keeps the shapes
//! and the drawing together.

use crate::find_layers::{FindLayer as _, LayerFacts as _};
use egui::Pos2;
use sue_core::txn::{SetPixels, SetProperty};
use sue_core::{EntityId, PixelFormat, RasterTile2D, Value};
use sue_model::picture::{self, LayerKind};
use sue_wm::AppletContext;

use crate::doc;
use crate::manga::{self, Panel};
use crate::studio::SuePaint;
use crate::tools::SubTool;

type Edit = sue_core::txn::Batch<sue_core::Document>;

/// An Object tool drag on a frame border or effect line layer.
#[derive(Clone, Debug)]
pub(crate) enum ComicEdit {
    /// A panel moved, or one of its corners.
    Panel {
        layer: EntityId,
        base: Vec<Panel>,
        now: Vec<Panel>,
        panel: usize,
        corner: Option<usize>,
        start: [f32; 2],
    },
    /// Effect lines' ends moved: `handle` 0 or 1 one end, 2 both.
    Effect {
        layer: EntityId,
        base: manga::EffectLines,
        now: manga::EffectLines,
        handle: u8,
        start: [f32; 2],
    },
}

impl ComicEdit {
    /// The pointer is at `p` (picture pixels).
    pub(crate) fn to(&mut self, p: Pos2) {
        match self {
            Self::Panel {
                base,
                now,
                panel,
                corner,
                start,
                ..
            } => {
                let by = [p.x - start[0], p.y - start[1]];
                let mut moved = base.clone();
                if let Some(points) = moved.get_mut(*panel) {
                    for (index, point) in points.iter_mut().enumerate() {
                        if corner.is_none_or(|corner| corner == index) {
                            *point = [point[0] + by[0], point[1] + by[1]];
                        }
                    }
                }
                *now = moved;
            }
            Self::Effect {
                base,
                now,
                handle,
                start,
                ..
            } => {
                let by = [p.x - start[0], p.y - start[1]];
                let shift = |q: [f32; 2]| [q[0] + by[0], q[1] + by[1]];
                *now = *base;
                if *handle != 1 {
                    now.a = shift(base.a);
                }
                if *handle != 0 {
                    now.b = shift(base.b);
                }
            }
        }
    }

    /// What to outline on the canvas while dragging (closed shapes).
    pub(crate) fn outlines(&self) -> Vec<Vec<[f32; 2]>> {
        match self {
            Self::Panel { now, panel, .. } => now.get(*panel).cloned().into_iter().collect(),
            Self::Effect { now, .. } => vec![effect_outline(now)],
        }
    }
}

/// Effect lines' handles as drawn: the clear ellipse of saturated lines,
/// or the arrow of speed lines.
pub(crate) fn effect_outline(lines: &manga::EffectLines) -> Vec<[f32; 2]> {
    let (a, b) = (lines.a, lines.b);
    if lines.speed {
        return vec![a, b];
    }
    let (cx, cy) = ((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0);
    let (rx, ry) = ((b[0] - a[0]).abs() / 2.0, (b[1] - a[1]).abs() / 2.0);
    (0..48)
        .map(|index| {
            let angle = index as f32 / 48.0 * std::f32::consts::TAU;
            [cx + rx * angle.cos(), cy + ry * angle.sin()]
        })
        .collect()
}

/// A frame border layer's settings when it is made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FrameSpec {
    /// Which of [`manga::LAYOUTS`].
    pub layout: usize,
    /// Border width in pixels.
    pub border: f32,
    /// Space from the page's edges in pixels.
    pub margin: f32,
    /// Gap between panels across, in pixels.
    pub gap: f32,
    /// Gap between rows, in pixels.
    pub gap_y: f32,
}

/// A balloon layer's line color, `#rrggbb` (`Text`). Saved data: never
/// renamed without a migration. A layer without it has black lines.
pub(crate) const BALLOON_LINE_COLOR: &str = "balloon.line_color";
/// A balloon layer's fill color, `#rrggbb` (`Text`). Without it, white.
pub(crate) const BALLOON_FILL_COLOR: &str = "balloon.fill_color";

/// The colors a balloon layer draws its balloons in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BalloonStyle {
    pub line: [u8; 3],
    pub fill: [u8; 3],
}

/// `rgb` as `#rrggbb`.
fn hex(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

/// How strongly a picked panel is tinted with the selection color, 0 to 1:
/// enough to see which panel is picked, little enough to see the drawing.
const SELECTION_TINT: f32 = 0.3;

/// Divide Frame Border Equally: panel `panel` of frame layer `layer` cut
/// into `across` by `down` panels, `gap_x` and `gap_y` apart (pixels).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DivideSpec {
    pub layer: EntityId,
    pub panel: usize,
    pub across: f64,
    pub down: f64,
    pub gap_x: f64,
    pub gap_y: f64,
}

/// Divide Frame Border Equally's settings.
pub(crate) fn divide_frame_ui(
    ui: &mut egui::Ui,
    spec: &mut DivideSpec,
    theme: &sue_wm::Theme,
) -> crate::dialogs::Outcome {
    let px = tr!("px");
    sue_wm::ui::form_grid(ui, "sue-paint-divide-frame", theme, |form| {
        form.row(&tr!("panels-across"), |ui| {
            sue_wm::ui::number_field("sue-paint-divide-across", &mut spec.across)
                .range(1.0..=MOST_PANELS)
                .show(ui, theme);
        });
        form.row(&tr!("panels-down"), |ui| {
            sue_wm::ui::number_field("sue-paint-divide-down", &mut spec.down)
                .range(1.0..=MOST_PANELS)
                .show(ui, theme);
        });
        form.row(&tr!("gutter-across"), |ui| {
            sue_wm::ui::number_field("sue-paint-divide-gap-x", &mut spec.gap_x)
                .range(0.0..=MOST_GUTTER)
                .suffix(&px)
                .show(ui, theme);
        });
        form.row(&tr!("gutter-down"), |ui| {
            sue_wm::ui::number_field("sue-paint-divide-gap-y", &mut spec.gap_y)
                .range(0.0..=MOST_GUTTER)
                .suffix(&px)
                .show(ui, theme);
        });
    });
    ui.add_space(theme.space(sue_wm::ui::Space::S4));
    let mut outcome = crate::dialogs::Outcome::Open;
    crate::dialogs::button_row(ui, |ui| {
        if sue_wm::ui::button("sue-paint-divide-ok", &tr!("ok"))
            .primary()
            .show(ui, theme)
            .clicked()
        {
            outcome = crate::dialogs::Outcome::Ok;
        }
        if sue_wm::ui::button("sue-paint-divide-cancel", &tr!("cancel"))
            .show(ui, theme)
            .clicked()
        {
            outcome = crate::dialogs::Outcome::Cancel;
        }
    });
    outcome
}

/// The most panels Divide Frame Border Equally makes each way.
const MOST_PANELS: f64 = 12.0;
/// The widest gutter it leaves, in pixels.
const MOST_GUTTER: f64 = 500.0;

/// The box round `panel`: `[left, top, right, bottom]`.
fn bounds(panel: &Panel) -> [f32; 4] {
    panel.iter().fold(
        [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
        |[x0, y0, x1, y1], p| [x0.min(p[0]), y0.min(p[1]), x1.max(p[0]), y1.max(p[1])],
    )
}

/// `pieces` each cut into `count` equal parts along `axis` (0 across, 1
/// down), `gap` apart, the earlier part first.
fn cut_equally(pieces: Vec<Panel>, count: usize, axis: usize, gap: f32) -> Vec<Panel> {
    let mut out = Vec::new();
    for piece in pieces {
        let [x0, y0, x1, y1] = bounds(&piece);
        let (start, length) = if axis == 0 {
            (x0, x1 - x0)
        } else {
            (y0, y1 - y0)
        };
        let cell = (length - gap * (count as f32 - 1.0)) / count as f32;
        if count < 2 || cell < 1.0 {
            out.push(piece);
            continue;
        }
        let mut done = Vec::new();
        let mut rest = piece;
        for step in 1..count {
            let at = start + step as f32 * cell + (step as f32 - 0.5) * gap;
            let (a, b) = if axis == 0 {
                ([at, y0 - 1.0], [at, y1 + 1.0])
            } else {
                ([x0 - 1.0, at], [x1 + 1.0, at])
            };
            let Some(mut two) = manga::divide(std::slice::from_ref(&rest), a, b, gap) else {
                break;
            };
            two.sort_by(|p, q| bounds(p)[axis].total_cmp(&bounds(q)[axis]));
            let Some(later) = two.pop() else {
                break;
            };
            done.extend(two);
            rest = later;
        }
        done.push(rest);
        out.extend(done);
    }
    out
}

/// `panel` cut into `across` columns and `down` rows of equal size,
/// `gap` (across, down) apart, in reading order: row by row, each left
/// to right.
pub(crate) fn divide_equally(
    panel: &Panel,
    across: usize,
    down: usize,
    gap: [f32; 2],
) -> Vec<Panel> {
    let rows = cut_equally(vec![panel.clone()], down, 1, gap[1]);
    cut_equally(rows, across, 0, gap[0])
}

/// `panels` with the panels at `picked` (two or more) made one: the
/// smallest convex panel holding them all, where the first of them was.
/// The panels after and the new one's index; `None` if fewer than two
/// of them exist.
pub(crate) fn combine_panels(panels: &[Panel], picked: &[usize]) -> Option<(Vec<Panel>, usize)> {
    if picked.iter().filter(|index| **index < panels.len()).count() < 2 {
        return None;
    }
    let first = *picked.iter().min()?;
    let mut points: Vec<[f32; 2]> = picked
        .iter()
        .filter_map(|index| panels.get(*index))
        .flatten()
        .copied()
        .collect();
    // Andrew's monotone chain: the convex hull, lower half then upper.
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    points.dedup();
    let turn = |o: [f32; 2], a: [f32; 2], b: [f32; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut hull: Vec<[f32; 2]> = Vec::new();
    for upper in [false, true] {
        let start = hull.len();
        let mut walk = |point: [f32; 2]| {
            while hull.len() >= start + 2
                && turn(hull[hull.len() - 2], hull[hull.len() - 1], point) <= 0.0
            {
                hull.pop();
            }
            hull.push(point);
        };
        if upper {
            points.iter().rev().for_each(|point| walk(*point));
        } else {
            points.iter().for_each(|point| walk(*point));
        }
        hull.pop();
    }
    if hull.len() < 3 {
        return None;
    }
    let mut out: Vec<Panel> = Vec::new();
    let mut at = 0;
    for (index, panel) in panels.iter().enumerate() {
        if index == first {
            at = out.len();
            out.push(hull.clone());
        } else if !picked.contains(&index) {
            out.push(panel.clone());
        }
    }
    Some((out, at))
}

/// `true` when `panel` turns the same way at every corner.
fn is_convex(panel: &Panel) -> bool {
    let count = panel.len();
    let mut sign = 0.0_f32;
    for index in 0..count {
        let (a, b, c) = (
            panel[index],
            panel[(index + 1) % count],
            panel[(index + 2) % count],
        );
        let turn = (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]);
        if turn.abs() < f32::EPSILON {
            continue;
        }
        if sign != 0.0 && turn.signum() != sign {
            return false;
        }
        sign = turn.signum();
    }
    count >= 3
}

/// A folder made by the Frame Border tool for one frame (`Bool`): its
/// mask follows the panels of the frame border layer in it. Saved data.
pub(crate) const FRAME_FOLDER: &str = "frame.folder";

/// `true` if `folder` is a frame folder ([`FRAME_FOLDER`]).
pub(crate) fn is_frame_folder(arena: &sue_core::Document, folder: EntityId) -> bool {
    arena.find_layer(folder).is_ok_and(|entity| {
        entity
            .property(FRAME_FOLDER)
            .and_then(Value::as_bool)
            .unwrap_or(false)
    })
}

/// How much of each pixel of a `size` picture the panels cover, 0 to
/// 255: a frame folder's mask.
fn cover_pixels(cover: Vec<u8>) -> Vec<u8> {
    cover
        .into_iter()
        .flat_map(|alpha| [255, 255, 255, alpha])
        .collect()
}

fn panel_cover(panels: &[Panel], [width, height]: [u32; 2]) -> Vec<u8> {
    let mut out = vec![0_u8; (width * height) as usize];
    for panel in panels {
        let [x0, y0, x1, y1] = bounds(panel);
        let clamp = |value: f32, top: u32| (value.max(0.0) as u32).min(top);
        for y in clamp(y0 - 1.0, height)..clamp(y1 + 2.0, height) {
            for x in clamp(x0 - 1.0, width)..clamp(x1 + 2.0, width) {
                let d = manga::outside(panel, [x as f32 + 0.5, y as f32 + 0.5]);
                let cover = ((0.5 - d).clamp(0.0, 1.0) * 255.0).round() as u8;
                let at = &mut out[(y * width + x) as usize];
                *at = (*at).max(cover);
            }
        }
    }
    out
}

impl Default for FrameSpec {
    fn default() -> Self {
        Self {
            layout: 5,
            border: 6.0,
            margin: 60.0,
            gap: 20.0,
            gap_y: 40.0,
        }
    }
}

impl SuePaint {
    /// The current picture, its size and its paper's color.
    pub(crate) fn page(&self, arena: &sue_core::Document) -> Option<(EntityId, [u32; 2], [u8; 3])> {
        let picture = self.picture()?;
        let size = picture::size(arena)?;
        let paper = doc::layers(arena)
            .into_iter()
            .find(|info| info.kind == LayerKind::Paper)
            .and_then(|info| arena.find_layer(info.id).ok())
            .map_or([255, 255, 255], |entity| {
                crate::color::bytes(picture::paper_color(entity).rgb)
            });
        Some((picture, size, paper))
    }

    /// The topmost layer of class `class` in the current picture: the
    /// current layer if it is one.
    fn layer_of_class(&self, arena: &sue_core::Document, class: &str) -> Option<EntityId> {
        let _picture = self.picture()?;
        let is = |id: EntityId| {
            arena
                .find_layer(id)
                .is_ok_and(|entity| crate::doc::live_kind(entity) == Some(class))
        };
        self.doc()
            .and_then(|doc| doc.layer)
            .filter(|id| is(*id))
            .or_else(|| {
                doc::layers(arena)
                    .into_iter()
                    .rev()
                    .map(|info| info.id)
                    .find(|id| is(*id))
            })
    }

    /// Spawns a layer of `class` drawn as `pixels`, on top, and makes it
    /// the current layer.
    pub(crate) fn spawn_drawn_layer(
        &mut self,
        cx: &mut AppletContext<'_>,
        name: &str,
        class: &str,
        pixels: Vec<u8>,
        properties: Vec<(&str, Value)>,
    ) -> Option<EntityId> {
        let (_, [width, height], _) = self.page(cx.world.current())?;
        let raster = RasterTile2D::from_bytes(width, height, PixelFormat::Rgba8, pixels).ok()?;
        let mut layer = sue_core::Layer::new(name, sue_core::LayerContent::Raster(raster));
        // A drawn layer is found again by its kind.
        layer.properties.set(picture::KIND, class);
        for (key, value) in properties {
            layer.properties.set(key, value);
        }
        let id = layer.id;
        // Where every new layer goes: in the picked folder, or right
        // above the picked layer in its folder.
        let edit = Edit::new(tr!("new", name = name)).then(doc::landed(cx.world.current(), self.layer(), layer));
        if !Self::apply(cx, edit) {
            return None;
        }
        self.sync_docs(&cx.world);
        if let Some(doc) = self.doc_mut() {
            doc.layer = Some(id);
        }
        Some(id)
    }

    /// Makes a frame border layer with `spec`'s layout.
    pub(crate) fn add_frame_layer(&mut self, cx: &mut AppletContext<'_>, spec: FrameSpec) {
        let Some((_, [width, height], paper)) = self.page(cx.world.current()) else {
            cx.fail(tr!("open-a-page-first"));
            return;
        };
        let rows = manga::LAYOUTS[spec.layout.min(manga::LAYOUTS.len() - 1)].1;
        let panels = manga::layout(
            rows,
            width as f32,
            height as f32,
            spec.margin,
            spec.gap,
            spec.gap_y,
        );
        let pixels = manga::render_frames(&panels, width, height, spec.border, paper);
        self.spawn_drawn_layer(
            cx,
            &tr!("frame"),
            manga::FRAME,
            pixels,
            vec![
                (manga::PANELS, Value::from(manga::encode_panels(&panels))),
                (manga::BORDER, Value::from(f64::from(spec.border))),
                (manga::GUTTER, Value::from(f64::from(spec.gap))),
            ],
        );
    }

    /// A frame layer's panels, border and gutter.
    fn frame_of(arena: &sue_core::Document, layer: EntityId) -> Option<(Vec<Panel>, f32, f32)> {
        let entity = arena.find_layer(layer).ok()?;
        let number = |key, default: f64| {
            entity
                .property(key)
                .and_then(Value::as_f64)
                .unwrap_or(default) as f32
        };
        let panels = entity
            .property(manga::PANELS)
            .and_then(Value::as_str)
            .map(manga::decode_panels)
            .unwrap_or_default();
        Some((
            panels,
            number(manga::BORDER, 6.0),
            number(manga::GUTTER, 20.0),
        ))
    }

    /// Gives a drawn layer new shapes: the property and the drawing, as
    /// one undo step.
    fn redraw_layer(
        &mut self,
        cx: &mut AppletContext<'_>,
        layer: EntityId,
        label: &str,
        key: &str,
        text: String,
        pixels: Vec<u8>,
    ) {
        let Some((_, [width, height], _)) = self.page(cx.world.current()) else {
            return;
        };
        let Ok(raster) = RasterTile2D::from_bytes(width, height, PixelFormat::Rgba8, pixels) else {
            return;
        };
        let mut edit = Edit::new(label);
        // A frame folder's mask shows its panels as they are now.
        if key == manga::PANELS
            && let Some(_picture) = self.picture()
            && let Some(mask) = Some(())
                .and_then(|()| doc::folder_of(cx.world.current(), layer))
                .filter(|folder| is_frame_folder(cx.world.current(), *folder))
                .and_then(|folder| {
                    doc::layers(cx.world.current())
                        .into_iter()
                        .rev()
                        .find(|info| {
                            doc::folder_of(cx.world.current(), info.id) == Some(folder)
                                && doc::is_masking(cx.world.current(), info.id)
                        })
                        .map(|info| info.id)
                })
            && let Ok(cover) = RasterTile2D::from_bytes(
                width,
                height,
                PixelFormat::Rgba8,
                cover_pixels(panel_cover(&manga::decode_panels(&text), [width, height])),
            )
        {
            edit = edit.then(SetPixels::new(mask, cover, label));
        }
        let edit = edit
            .then(SetProperty::new(layer, key, Value::from(text)))
            .then(SetPixels::new(layer, raster, label));
        Self::apply(cx, edit);
    }

    /// The colors a new balloon of `sub` is drawn in: its Line color and
    /// Fill color, the drawing color, the other of the main and sub
    /// colors, or its own (by default the line in the drawing color and
    /// the inside in the other: black on white, as Clip Studio Paint's
    /// main and sub colors give).
    fn balloon_style(&self, sub: &SubTool) -> BalloonStyle {
        let (drawing, other) = if self.sub_active {
            (self.sub, self.main)
        } else {
            (self.main, self.sub)
        };
        BalloonStyle {
            line: sub.line_color.rgb(drawing, other),
            fill: sub.fill_color.rgb(drawing, other),
        }
    }

    /// Whether the current layer is one the Object tool edits as comic
    /// parts (a frame border or effect line layer).
    pub(crate) fn on_comic_layer(&self, arena: &sue_core::Document) -> bool {
        self.layer()
            .and_then(|layer| arena.find_layer(layer).ok())
            .is_some_and(|entity| matches!(crate::doc::live_kind(entity), Some(manga::FRAME | manga::EFFECT)))
    }

    /// The Object tool pressed at `p` on a frame border or effect line
    /// layer: a panel's corner or the panel under it to move, or effect
    /// lines' ends. `reach` is how near a handle counts (picture pixels).
    /// The panel pressed becomes the one picked; with `add` (Shift) it is
    /// added to the panels picked, or taken out of them.
    pub(crate) fn comic_object_at(
        &mut self,
        p: Pos2,
        reach: f32,
        add: bool,
        arena: &sue_core::Document,
    ) -> Option<crate::studio::Gesture> {
        let layer = self.layer()?;
        let entity = arena.find_layer(layer).ok()?;
        let at = [p.x, p.y];
        let near = |q: [f32; 2]| (q[0] - at[0]).hypot(q[1] - at[1]) <= reach;
        let edit = if crate::doc::live_kind(entity) == Some(manga::FRAME) {
            let (panels, _, _) = Self::frame_of(arena, layer)?;
            // A corner first, then the panel the press is inside.
            let found = panels
                .iter()
                .enumerate()
                .find_map(|(panel, points)| {
                    points
                        .iter()
                        .position(|q| near(*q))
                        .map(|corner| (panel, Some(corner)))
                })
                .or_else(|| {
                    panels
                        .iter()
                        .position(|points| manga::signed_distance(points, at) <= 0.0)
                        .map(|panel| (panel, None))
                });
            let Some((panel, corner)) = found else {
                if !add {
                    self.comic_picked = None;
                }
                return None;
            };
            self.pick_panel(layer, panel, add);
            ComicEdit::Panel {
                layer,
                now: panels.clone(),
                base: panels,
                panel,
                corner,
                start: at,
            }
        } else {
            let lines = Self::effect_of(arena, layer)?;
            let handle = if near(lines.a) {
                0
            } else if near(lines.b) {
                1
            } else {
                2
            };
            ComicEdit::Effect {
                layer,
                base: lines,
                now: lines,
                handle,
                start: at,
            }
        };
        Some(crate::studio::Gesture::Comic(Box::new(edit)))
    }

    /// Picks panel `panel` of frame layer `layer`; with `add`, adds it to
    /// the panels picked on that layer or takes it out of them.
    fn pick_panel(&mut self, layer: EntityId, panel: usize, add: bool) {
        match &mut self.comic_picked {
            Some((on, picked)) if add && *on == layer => {
                if let Some(at) = picked.iter().position(|known| *known == panel) {
                    picked.remove(at);
                } else {
                    picked.push(panel);
                }
            }
            _ => self.comic_picked = Some((layer, vec![panel])),
        }
    }

    /// The frame border layer to divide or combine on, and the panels
    /// picked on it that still exist, in order. A layer of one panel has
    /// that panel picked.
    pub(crate) fn picked_panels(&self, arena: &sue_core::Document) -> Option<(EntityId, Vec<usize>)> {
        let layer = self.layer_of_class(arena, manga::FRAME)?;
        let (panels, _, _) = Self::frame_of(arena, layer)?;
        let mut picked: Vec<usize> = match &self.comic_picked {
            Some((on, picked)) if *on == layer => picked
                .iter()
                .copied()
                .filter(|panel| *panel < panels.len())
                .collect(),
            _ if panels.len() == 1 => vec![0],
            _ => Vec::new(),
        };
        picked.sort_unstable();
        picked.dedup();
        Some((layer, picked))
    }

    /// Layer, Ruler/Frame, Divide Frame Border Equally: asks how, for the
    /// one panel picked.
    pub(crate) fn ask_divide_frame(&mut self, cx: &mut AppletContext<'_>) {
        let arena = cx.world.current();
        let Some((layer, picked)) = self.picked_panels(arena) else {
            cx.fail(tr!("make-frame-borders-first-layer-new"));
            return;
        };
        let [panel] = picked[..] else {
            cx.notify(tr!("pick-one-panel-to-divide"));
            return;
        };
        let gutter = Self::frame_of(arena, layer).map_or(20.0, |(_, _, gutter)| gutter);
        self.dialog = Some(crate::dialogs::Dialog::DivideFrame(DivideSpec {
            layer,
            panel,
            across: 2.0,
            down: 1.0,
            gap_x: f64::from(gutter),
            gap_y: f64::from(gutter * 2.0),
        }));
    }

    /// Divides the panel `spec` names as it says, as one undo step; the
    /// new panels are picked.
    pub(crate) fn divide_frame_ok(&mut self, cx: &mut AppletContext<'_>, spec: &DivideSpec) {
        let Some((_, [width, height], paper)) = self.page(cx.world.current()) else {
            return;
        };
        let Some((mut panels, border, _)) = Self::frame_of(cx.world.current(), spec.layer) else {
            return;
        };
        let Some(panel) = panels.get(spec.panel) else {
            return;
        };
        let pieces = divide_equally(
            panel,
            spec.across.round().max(1.0) as usize,
            spec.down.round().max(1.0) as usize,
            [spec.gap_x as f32, spec.gap_y as f32],
        );
        if pieces.len() < 2 {
            return;
        }
        let made = pieces.len();
        panels.splice(spec.panel..=spec.panel, pieces);
        let pixels = manga::render_frames(&panels, width, height, border, paper);
        self.redraw_layer(
            cx,
            spec.layer,
            &tr!("divide-frame-border-equally"),
            manga::PANELS,
            manga::encode_panels(&panels),
            pixels,
        );
        self.comic_picked = Some((spec.layer, (spec.panel..spec.panel + made).collect()));
    }

    /// Layer, Ruler/Frame, Combine Frames: the panels picked become one,
    /// the smallest convex panel holding them all, as one undo step.
    pub(crate) fn combine_frames(&mut self, cx: &mut AppletContext<'_>) {
        let Some((_, [width, height], paper)) = self.page(cx.world.current()) else {
            return;
        };
        let Some((layer, picked)) = self.picked_panels(cx.world.current()) else {
            return;
        };
        if picked.len() < 2 {
            cx.notify(tr!("pick-panels-to-combine"));
            return;
        }
        let Some((panels, border, _)) = Self::frame_of(cx.world.current(), layer) else {
            return;
        };
        let Some((combined, at)) = combine_panels(&panels, &picked) else {
            return;
        };
        let pixels = manga::render_frames(&combined, width, height, border, paper);
        self.redraw_layer(
            cx,
            layer,
            &tr!("combine-frames"),
            manga::PANELS,
            manga::encode_panels(&combined),
            pixels,
        );
        self.comic_picked = Some((layer, vec![at]));
    }

    /// What the canvas shows over the page for comic work: the panels the
    /// Object tool picked.
    pub(crate) fn comic_overlay(
        &self,
        ui: &egui::Ui,
        viewport: egui::Rect,
        size: [u32; 2],
        cx: &AppletContext<'_>,
        theme: &sue_wm::Theme,
    ) {
        let Some(doc) = self.doc() else {
            return;
        };
        let view = doc.view;
        let screen = |p: [f32; 2]| view.to_screen(viewport, size, egui::pos2(p[0], p[1]));
        let painter = ui.painter().with_clip_rect(viewport);
        let stroke = egui::Stroke::new(theme.focus_stroke().width, theme.selection.to_opaque());
        let arena = cx.world.current();
        if self.toolbox.tool() == crate::tools::Tool::Operation
            && self.on_comic_layer(arena)
            && let Some((layer, picked)) = self.picked_panels(arena)
            && self
                .comic_picked
                .as_ref()
                .is_some_and(|(on, _)| *on == layer)
            && let Some((panels, _, _)) = Self::frame_of(arena, layer)
        {
            for panel in picked.iter().filter_map(|index| panels.get(*index)) {
                let points: Vec<egui::Pos2> = panel.iter().map(|p| screen(*p)).collect();
                // Tinted as a selection is; a panel that is not convex
                // (a polyline frame) is outlined only, as a fill could
                // spill out of it.
                if is_convex(panel) {
                    painter.add(egui::Shape::convex_polygon(
                        points.clone(),
                        theme.selection.gamma_multiply(SELECTION_TINT),
                        egui::Stroke::NONE,
                    ));
                }
                painter.add(egui::Shape::closed_line(points, stroke));
            }
        }
    }

    /// The Object tool let go: the moved panel or effect lines kept as one
    /// undo step.
    pub(crate) fn finish_comic_edit(&mut self, edit: ComicEdit, cx: &mut AppletContext<'_>) {
        let Some((_, [width, height], paper)) = self.page(cx.world.current()) else {
            return;
        };
        match edit {
            ComicEdit::Panel {
                layer, base, now, ..
            } => {
                if now == base {
                    return;
                }
                let Some((_, border, _)) = Self::frame_of(cx.world.current(), layer) else {
                    return;
                };
                let pixels = manga::render_frames(&now, width, height, border, paper);
                self.redraw_layer(
                    cx,
                    layer,
                    &tr!("edit-frame"),
                    manga::PANELS,
                    manga::encode_panels(&now),
                    pixels,
                );
            }
            ComicEdit::Effect {
                layer, base, now, ..
            } => {
                if now != base {
                    self.redraw_effect(cx, layer, &now);
                }
            }
        }
    }

    /// An effect line layer's settings.
    pub(crate) fn effect_of(
        arena: &sue_core::Document,
        layer: EntityId,
    ) -> Option<manga::EffectLines> {
        arena
            .find_layer(layer)
            .ok()
            .filter(|entity| crate::doc::live_kind(entity) == Some(manga::EFFECT))?
            .property(manga::EFFECT_SPEC)
            .and_then(Value::as_str)
            .and_then(manga::EffectLines::decode)
    }

    /// Draws effect line layer `layer` again as `lines`, as one undo step.
    pub(crate) fn redraw_effect(
        &mut self,
        cx: &mut AppletContext<'_>,
        layer: EntityId,
        lines: &manga::EffectLines,
    ) {
        let Some((_, [width, height], _)) = self.page(cx.world.current()) else {
            return;
        };
        let pixels = lines.draw(width, height);
        self.redraw_layer(
            cx,
            layer,
            &tr!("edit-effect-lines"),
            manga::EFFECT_SPEC,
            lines.encode(),
            pixels,
        );
    }

    /// Layer, New Layer, Balloon: an empty balloon layer on top.
    pub(crate) fn add_balloon_layer(&mut self, cx: &mut AppletContext<'_>) {
        let Some((_, [width, height], _)) = self.page(cx.world.current()) else {
            return;
        };
        let balloon = self.toolbox.of(crate::tools::Tool::Balloon).clone();
        self.spawn_drawn_layer(
            cx,
            &tr!("balloon"),
            manga::BALLOON,
            vec![0; (width * height * 4) as usize],
            vec![
                (manga::SHAPES, Value::from(String::new())),
                (manga::LINE, Value::from(3.0)),
                (
                    BALLOON_LINE_COLOR,
                    Value::from(hex(self.balloon_style(&balloon).line)),
                ),
                (
                    BALLOON_FILL_COLOR,
                    Value::from(hex(self.balloon_style(&balloon).fill)),
                ),
            ],
        );
        self.toolbox.pick(crate::tools::Tool::Balloon);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panel_divides_into_equal_panels_with_gutters_between() {
        let panel = manga::rectangle([0.0, 0.0], [220.0, 100.0]);
        let pieces = divide_equally(&panel, 3, 2, [20.0, 10.0]);
        assert_eq!(pieces.len(), 6);
        let near = |a: f32, b: f32| (a - b).abs() < 0.01;
        // Reading order: the first row left to right, then the second.
        for (index, piece) in pieces.iter().enumerate() {
            let b = bounds(piece);
            let (column, row) = ((index % 3) as f32, (index / 3) as f32);
            assert!(near(b[0], column * 80.0), "{index}: {b:?}");
            assert!(near(b[2] - b[0], 60.0), "{index}: {b:?}");
            assert!(near(b[1], row * 55.0), "{index}: {b:?}");
            assert!(near(b[3] - b[1], 45.0), "{index}: {b:?}");
        }
        // One by one is the panel itself.
        assert_eq!(divide_equally(&panel, 1, 1, [20.0, 10.0]), vec![panel]);
    }

    #[test]
    fn panels_combine_into_the_one_that_holds_them() {
        let panels = vec![
            manga::rectangle([0.0, 0.0], [100.0, 50.0]),
            manga::rectangle([0.0, 60.0], [45.0, 120.0]),
            manga::rectangle([55.0, 60.0], [100.0, 120.0]),
        ];
        let (combined, at) = combine_panels(&panels, &[1, 2]).unwrap();
        assert_eq!(combined.len(), 2);
        assert_eq!(at, 1);
        assert_eq!(bounds(&combined[1]), [0.0, 60.0, 100.0, 120.0]);
        assert_eq!(combined[1].len(), 4, "a rectangle again: {:?}", combined[1]);
        assert_eq!(combined[0], panels[0]);
        // One panel alone combines with nothing.
        assert!(combine_panels(&panels, &[0]).is_none());
    }

    #[test]
    fn convex_panels_are_told_from_others() {
        assert!(is_convex(&manga::rectangle([0.0, 0.0], [10.0, 5.0])));
        let notch = vec![
            [0.0, 0.0],
            [10.0, 0.0],
            [5.0, 3.0],
            [10.0, 10.0],
            [0.0, 10.0],
        ];
        assert!(!is_convex(&notch));
    }
}
