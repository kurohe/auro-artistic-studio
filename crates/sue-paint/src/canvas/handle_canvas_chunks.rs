//! The canvas on screen as one textured quad per chunk: only the chunks in
//! view are sent to the GPU, and a picture seen small is sampled coarser.
//! While the pointer is down only the chunks being edited are sent (and only
//! the changed part of each); the rest wait, blurred or as last shown.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use egui::epaint::{Mesh, Vertex};
use egui::{Color32, Id, Pos2, Rect, Shape, TextureId, pos2};

/// Texture pixels a side of a chunk.
const SIDE: u32 = 256;

/// The fewest and most chunks brought up to date in one frame, not counting
/// those being edited; the rest wait their turn.
const SHARP_A_FRAME: (u32, u32) = (1, 2);

/// The setting for the frame rate chunks blur to hold.
pub(crate) const BLUR_FPS_KEY: &str = "sue_paint.blur_chunk_fps";

/// The frame rate held when the setting says nothing.
pub(crate) const BLUR_FPS: i64 = 60;

/// How many chunks to send after `budget` of them and a frame `dt` seconds
/// long, aiming for `fps`: the fewest at once when slow, one more when quick.
fn paced(budget: u32, dt: f32, fps: f32) -> u32 {
    let (least, most) = SHARP_A_FRAME;
    if dt > 1.0 / fps {
        least
    } else if dt < 6.0 / (7.0 * fps) {
        // Room to spare: a sixth over the target rate.
        (budget + 1).min(most)
    } else {
        budget.clamp(least, most)
    }
}

/// Chunks nearest the middle of the view that stay sharp through lag.
const CENTER: usize = 4;

/// Picture pixels a second a brush is assumed to keep up with.
const THROUGHPUT: f32 = 1.0e9;

/// How much smaller a blurred chunk is than a sharp one, a side.
const BLUR: u32 = 32;

/// Which version of the picture each chunk last changed in.
#[derive(Clone, Default)]
struct Versions {
    seen: u64,
    step: u32,
    /// The version of every chunk not in `changed`.
    base: u64,
    changed: HashMap<[u32; 2], u64>,
    /// The version of each chunk's sharp texture, once it has one.
    sent: HashMap<[u32; 2], u64>,
    /// Chunks to send sharp a frame, paced by how long frames take.
    budget: u32,
    /// The picture's version when the pointer went down.
    stroke: Option<u64>,
}

/// What to draw: the picture's image and where it shows.
pub(super) struct Chunked<'a> {
    pub key: u64,
    pub version: u64,
    pub size: [u32; 2],
    pub pixels: &'a [u8],
    /// The picture's corners on screen, clockwise from its top left.
    pub corners: [Pos2; 4],
    /// Where the canvas shows on screen.
    pub viewport: Rect,
    /// The part in view, `[x0, y0, x1, y1]` in picture pixels.
    pub visible: [u32; 4],
    /// Screen pixels to a picture pixel.
    pub scale: f32,
    pub nearest: bool,
    /// The frame rate to hold: the higher, the sooner chunks blur.
    pub fps: f32,
    pub tint: Color32,
}

/// The chunks across and down, `[x0, y0, x1, y1]` with ends excluded, that
/// `rect` touches at `span` picture pixels a chunk.
fn touched([x0, y0, x1, y1]: [u32; 4], span: u32) -> [u32; 4] {
    [x0 / span, y0 / span, x1.div_ceil(span), y1.div_ceil(span)]
}

/// Whether any of the turned rectangle `quad` is in `view`. Its bounding
/// box alone is not enough: at an angle, the box reaches into the view while
/// the chunk itself is still outside it.
fn on_view(view: Rect, quad: [Pos2; 4]) -> bool {
    if !view.intersects(Rect::from_points(&quad)) {
        return false;
    }
    let seen = [
        view.left_top(),
        view.right_top(),
        view.right_bottom(),
        view.left_bottom(),
    ];
    // Separating axes: the view's own are the box test above, these are
    // the chunk's two.
    [quad[1] - quad[0], quad[3] - quad[0]].into_iter().all(|edge| {
        let span = |points: [Pos2; 4]| {
            points
                .iter()
                .map(|point| point.to_vec2().dot(edge.rot90()))
                .fold((f32::MAX, f32::MIN), |(low, high), at| {
                    (low.min(at), high.max(at))
                })
        };
        let (a, b) = (span(quad), span(seen));
        a.0 <= b.1 && b.0 <= a.1
    })
}

/// How many picture pixels a texture pixel stands for: from the zoom alone,
/// so scrolling never changes it and sends every chunk again.
fn step_for(scale: f32) -> u32 {
    let mut step = 1;
    while step < 128 && scale * (step * 2) as f32 <= 1.0 {
        step *= 2;
    }
    step
}

/// A small soft copy of a chunk, `size` pixels, one for each `step` by
/// `step` block from `[left, top]`: the mean of a few pixels in the block.
fn blurred(what: &Chunked<'_>, [left, top]: [u32; 2], size: [u32; 2], step: u32) -> Vec<u8> {
    let [width, height] = what.size;
    let mut out = Vec::with_capacity((size[0] * size[1] * 4) as usize);
    for y in 0..size[1] {
        for x in 0..size[0] {
            let mut sum = [0_u32; 4];
            for (i, j) in (0..4).flat_map(|j| (0..4).map(move |i| (i, j))) {
                let px = (left + x * step + i * step / 4).min(width - 1);
                let py = (top + y * step + j * step / 4).min(height - 1);
                let at = (py as usize * width as usize + px as usize) * 4;
                for (total, value) in sum.iter_mut().zip(&what.pixels[at..at + 4]) {
                    *total += u32::from(*value);
                }
            }
            out.extend(sum.map(|total| (total / 16) as u8));
        }
    }
    out
}

/// The host's texture store, as [`shapes`] calls it.
type Upload<'a> = dyn FnMut(
        u64,
        u64,
        [u32; 2],
        &[u8],
        bool,
        &dyn Fn(u64) -> Option<Vec<[u32; 4]>>,
    ) -> Option<TextureId>
    + 'a;

/// The shapes that draw `what`; `None` when the host has no textures.
/// `upload` is the host's texture store: key, version, size, pixels,
/// whether to sample nearest, and the texels changed since an older version
/// (`None` sends all). Given no pixels it answers only for a texture it
/// holds at that version.
pub(super) fn shapes(
    ctx: &egui::Context,
    what: &Chunked<'_>,
    changed: &dyn Fn(u64) -> Option<Vec<[u32; 4]>>,
    upload: &mut Upload<'_>,
) -> Option<Vec<Shape>> {
    let [width, height] = what.size;
    let [x0, y0, x1, y1] = what.visible;
    let visible = [x0, y0, x1.min(width), y1.min(height)];
    let step = step_for(what.scale);
    let span = SIDE * step;

    let id = Id::unique(("sue-paint-chunks", what.key));
    let mut versions: Versions = ctx
        .data_mut(|data| data.remove_temp(id))
        .unwrap_or_default();
    let held_down = ctx.input(|input| input.pointer.any_down());
    // Taken before this frame's changes, so the stroke's first dab counts.
    versions.stroke = held_down.then(|| versions.stroke.unwrap_or(versions.seen));
    if versions.step != step {
        versions = Versions {
            seen: what.version,
            step,
            base: what.version,
            changed: HashMap::new(),
            sent: HashMap::new(),
            budget: versions.budget,
            stroke: versions.stroke,
        };
    } else if versions.seen != what.version {
        match changed(versions.seen) {
            Some(rects) => {
                for rect in rects {
                    let [a, b, c, d] = touched(rect, span);
                    for y in b..d {
                        for x in a..c {
                            versions.changed.insert([x, y], what.version);
                        }
                    }
                }
            }
            None => {
                versions.base = what.version;
                versions.changed.clear();
            }
        }
        versions.seen = what.version;
    }

    // A place on screen for a place in the picture, turned and flipped as
    // the view is.
    let [top_left, top_right, _, bottom_left] = what.corners;
    let across = (top_right - top_left) / width.max(1) as f32;
    let down = (bottom_left - top_left) / height.max(1) as f32;
    let screen = |x: u32, y: u32| top_left + across * x as f32 + down * y as f32;

    let mut drawn = Vec::new();
    let mut held = true;
    let [first_x, first_y, end_x, end_y] = touched(visible, span);
    // Nearest the middle of the view first, so sharpness spreads outward.
    let mut order: Vec<[u32; 2]> = (first_y..end_y)
        .flat_map(|ty| (first_x..end_x).map(move |tx| [tx, ty]))
        .collect();
    // By distance on screen from the middle of the view.
    let far = |[tx, ty]: [u32; 2]| {
        let middle = screen(tx * span + span / 2, ty * span + span / 2);
        middle.distance_sq(what.viewport.center())
    };
    order.sort_by(|&a, &b| far(a).total_cmp(&far(b)));
    // `stable_dt` leaves out the time spent idle between repaints.
    let dt = ctx.input(|input| input.stable_dt);
    versions.budget = if versions.budget == 0 {
        SHARP_A_FRAME.0
    } else {
        paced(versions.budget, dt, what.fps)
    };
    let mut left_to_send = versions.budget;
    let (drawing, pointer) =
        ctx.input(|input| (input.pointer.any_down(), input.pointer.latest_pos()));
    let mut waiting = false;
    // Too big to repaint inside one frame at the target rate.
    let lagging = width as f32 * height as f32 > THROUGHPUT / what.fps;
    for (rank, [tx, ty]) in order.into_iter().enumerate() {
            let [left, top] = [tx * span, ty * span];
            let [right, bottom] = [(left + span).min(width), (top + span).min(height)];
            if left >= right || top >= bottom {
                continue;
            }
            // A turned view's box of picture pixels takes in chunks that
            // are off screen: those are not loaded.
            let quad = [
                screen(left, top),
                screen(right, top),
                screen(right, bottom),
                screen(left, bottom),
            ];
            if !on_view(what.viewport, quad) {
                continue;
            }
            let size = [(right - left).div_ceil(step), (bottom - top).div_ceil(step)];
            let mut hasher = DefaultHasher::new();
            (what.key, step, tx, ty).hash(&mut hasher);
            let key = hasher.finish();
            let version = versions
                .changed
                .get(&[tx, ty])
                .copied()
                .unwrap_or(versions.base);
            let none = |_: u64| -> Option<Vec<[u32; 4]>> { None };
            let centre = rank < CENTER;
            let touched_now = versions.stroke.is_some_and(|start| {
                pointer.is_some_and(|at| Rect::from_points(&quad).contains(at))
                    || versions.changed.get(&[tx, ty]).is_some_and(|&v| v > start)
            });
            // Through lag, everything else shows blurred.
            let sharp = !lagging || centre || touched_now;
            let mut texture = sharp
                .then(|| upload(key, version, size, &[], what.nearest, &none))
                .flatten();
            if texture.is_some() {
                versions.sent.insert([tx, ty], version);
            } else if sharp {
                let sent = versions.sent.get(&[tx, ty]).copied();
                // Active: under the pen, or one the stroke has changed. It
                // goes at once, whatever the frame rate.
                let live = touched_now || (lagging && centre);
                if live || (!drawing && left_to_send > 0) {
                    if !live {
                        left_to_send -= 1;
                    }
                    let mut pixels = Vec::with_capacity((size[0] * size[1] * 4) as usize);
                    for y in 0..size[1] {
                        let row = (top + y * step) as usize * width as usize;
                        if step == 1 {
                            let start = (row + left as usize) * 4;
                            let end = start + size[0] as usize * 4;
                            pixels.extend_from_slice(&what.pixels[start..end]);
                        } else {
                            for x in 0..size[0] {
                                let at = (row + (left + x * step) as usize) * 4;
                                pixels.extend_from_slice(&what.pixels[at..at + 4]);
                            }
                        }
                    }
                    // What changed, in this chunk's texels.
                    let texels = |since: u64| {
                        changed(since).map(|rects| {
                            rects
                                .into_iter()
                                .filter_map(|[x0, y0, x1, y1]| {
                                    let a = x0.max(left);
                                    let b = y0.max(top);
                                    let c = x1.min(right);
                                    let d = y1.min(bottom);
                                    (a < c && b < d).then(|| {
                                        [
                                            (a - left).div_ceil(step),
                                            (b - top).div_ceil(step),
                                            (c - left).div_ceil(step),
                                            (d - top).div_ceil(step),
                                        ]
                                    })
                                })
                                .collect()
                        })
                    };
                    texture = upload(key, version, size, &pixels, what.nearest, &texels);
                    if texture.is_some() {
                        versions.sent.insert([tx, ty], version);
                    }
                } else if let Some(sent) = sent {
                    // Out of date but sharp: better than a blur until its
                    // turn.
                    texture = upload(key, sent, size, &[], what.nearest, &none);
                    waiting |= texture.is_some();
                }
            }
            // The size and texture step shown: sharp, or else blurred.
            let mut shown = (size, step);
            if texture.is_none() {
                waiting |= sharp;
                let soft = step * BLUR;
                let small = [(right - left).div_ceil(soft), (bottom - top).div_ceil(soft)];
                let mut hasher = DefaultHasher::new();
                (key, BLUR).hash(&mut hasher);
                let soft_key = hasher.finish();
                texture = upload(soft_key, version, small, &[], false, &none).or_else(|| {
                    let pixels = blurred(what, [left, top], small, soft);
                    upload(soft_key, version, small, &pixels, false, &none)
                });
                shown = (small, soft);
            }
            let Some(texture) = texture else {
                held = false;
                break;
            };
            // The last texture pixel may reach past the picture's edge.
            let (size, step) = shown;
            let u = (right - left) as f32 / (size[0] * step) as f32;
            let v = (bottom - top) as f32 / (size[1] * step) as f32;
            let mut mesh = Mesh::with_texture(texture);
            for (pos, uv) in [
                (screen(left, top), pos2(0.0, 0.0)),
                (screen(right, top), pos2(u, 0.0)),
                (screen(right, bottom), pos2(u, v)),
                (screen(left, bottom), pos2(0.0, v)),
            ] {
                mesh.vertices.push(Vertex {
                    pos,
                    uv,
                    color: what.tint,
                });
            }
            mesh.indices = vec![0, 1, 2, 0, 2, 3];
            drawn.push(Shape::mesh(mesh));
    }
    if held && waiting {
        ctx.request_repaint();
    }
    ctx.data_mut(|data| data.insert_temp(id, versions));
    held.then_some(drawn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turned_chunk_outside_the_view_is_not_on_it() {
        let view = Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 100.0));
        // A diamond off the corner: its box overlaps the view, it does not.
        let diamond = |x: f32, y: f32| {
            [pos2(x, y - 20.0), pos2(x + 20.0, y), pos2(x, y + 20.0), pos2(x - 20.0, y)]
        };
        assert!(!on_view(view, diamond(115.0, 115.0)));
        assert!(on_view(view, diamond(105.0, 105.0)));
    }

    #[test]
    fn pacing_follows_the_target_rate() {
        let (least, most) = SHARP_A_FRAME;
        assert_eq!(paced(most, 1.0 / 50.0, 60.0), least);
        assert_eq!(paced(least, 1.0 / 50.0, 30.0), most);
    }
}
