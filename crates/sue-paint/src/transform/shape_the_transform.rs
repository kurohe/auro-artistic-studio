//! The geometry of a transform.

use super::*;

/// [`place`], sampling the piece as `interpolation` says.
#[must_use]
#[allow(clippy::too_many_arguments, reason = "place and how it samples")]
pub fn place_with(
    rest: &[u8],
    width: u32,
    height: u32,
    piece: &[u8],
    size: [u32; 2],
    quad: &Quad,
    interpolation: Interpolation,
) -> Vec<u8> {
    let mut out = rest.to_vec();
    let Some(back) = invert(&square_to_quad(quad)) else {
        return out;
    };
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for [x, y] in quad {
        (x0, y0, x1, y1) = (x0.min(*x), y0.min(*y), x1.max(*x), y1.max(*y));
    }
    // Which side of the horizon the quad is on: pixels on the other side
    // map backwards and must not draw.
    let w_of = |x: f64, y: f64| back[6] * x + back[7] * y + back[8];
    let mid = middle(quad);
    let side = w_of(f64::from(mid[0]), f64::from(mid[1])).signum();
    // One source pixel of margin, so the edge fades instead of cutting.
    let (mu, mv) = (
        1.0 / f64::from(size[0].max(1)),
        1.0 / f64::from(size[1].max(1)),
    );
    let clamp = |value: f32, top: u32| (value.max(0.0) as u32).min(top);
    let (ys, ye) = (clamp(y0.floor(), height), clamp(y1.ceil() + 1.0, height));
    let (xs, xe) = (clamp(x0.floor(), width), clamp(x1.ceil() + 1.0, width));
    if ys >= ye || xs >= xe {
        return out;
    }
    let row_bytes = width as usize * 4;
    let rows = (ye - ys) as usize;
    // One band of rows per thread: every pixel reads only the piece.
    let threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(rows.div_ceil(16))
        .max(1);
    let per = rows.div_ceil(threads);
    let paint = |first: u32, band: &mut [u8]| {
        for (dy, row) in band.chunks_mut(row_bytes).enumerate() {
            let y = first + dy as u32;
            for x in xs..xe {
                let (px, py) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
                if w_of(px, py) * side <= 0.0 {
                    continue;
                }
                let [u, v] = apply(&back, [px, py]);
                if !(-mu..=1.0 + mu).contains(&u) || !(-mv..=1.0 + mv).contains(&v) {
                    continue;
                }
                let source = interpolation.sample(
                    piece,
                    size[0],
                    size[1],
                    (u * f64::from(size[0])) as f32,
                    (v * f64::from(size[1])) as f32,
                );
                let a = f32::from(source[3]) / 255.0;
                if a <= 0.0 {
                    continue;
                }
                let at = x as usize * 4;
                let under = f32::from(row[at + 3]) / 255.0;
                let alpha = a + under * (1.0 - a);
                for channel in 0..3 {
                    let mixed = f32::from(source[channel]) * a
                        + f32::from(row[at + channel]) * under * (1.0 - a);
                    row[at + channel] = (mixed / alpha).round().clamp(0.0, 255.0) as u8;
                }
                row[at + 3] = (alpha * 255.0).round() as u8;
            }
        }
    };
    let band = &mut out[ys as usize * row_bytes..ye as usize * row_bytes];
    std::thread::scope(|scope| {
        for (n, chunk) in band.chunks_mut(per * row_bytes).enumerate() {
            let first = ys + (n * per) as u32;
            let paint = &paint;
            scope.spawn(move || paint(first, chunk));
        }
    });
    out
}

impl TransformSession {
    pub(super) fn box_size(&self) -> [f32; 2] {
        [self.rect[2] - self.rect[0], self.rect[3] - self.rect[1]]
    }

    /// The box as it stands, in picture pixels.
    pub(crate) fn quad(&self) -> Quad {
        if self.free {
            self.corners
        } else {
            let [w, h] = self.box_size();
            rotated(self.center, w, h, self.scale, self.angle)
        }
    }

    /// The rotation centre now, in picture pixels.
    pub(crate) fn pivot_point(&self) -> [f32; 2] {
        self.pivot.on(&self.quad()).unwrap_or(self.pivot_at)
    }

    /// Mirrors the box: left to right when `horizontal`, else top to
    /// bottom, across its own middle.
    pub(crate) fn flip(&mut self, horizontal: bool) {
        if self.free {
            let middle = middle(&self.corners);
            let axis = usize::from(!horizontal);
            for corner in &mut self.corners {
                corner[axis] = 2.0 * middle[axis] - corner[axis];
            }
        } else if horizontal {
            self.scale[0] = -self.scale[0];
        } else {
            self.scale[1] = -self.scale[1];
        }
    }

    /// Turns the box a quarter around the rotation centre, clockwise
    /// when `clockwise`.
    pub(crate) fn quarter_turn(&mut self, clockwise: bool) {
        let quarter = if clockwise {
            std::f32::consts::FRAC_PI_2
        } else {
            -std::f32::consts::FRAC_PI_2
        };
        let pivot = self.pivot_point();
        self.turn_about(pivot, quarter, self.center, self.angle, self.quad());
    }

    /// Turned by `by` around `pivot` from how it was (`center`, `angle`,
    /// `quad`).
    pub(super) fn turn_about(&mut self, pivot: [f32; 2], by: f32, center: [f32; 2], angle: f32, quad: Quad) {
        if self.free {
            self.corners = turned(&quad, pivot, by);
        } else {
            let (sin, cos) = by.sin_cos();
            let (dx, dy) = (center[0] - pivot[0], center[1] - pivot[1]);
            self.center = [
                pivot[0] + dx * cos - dy * sin,
                pivot[1] + dx * sin + dy * cos,
            ];
            self.angle = angle + by;
        }
    }

    /// Judges how the ghost keeps up: while dragging, a frame time over
    /// the target halves its resolution once more; letting go brings the
    /// full resolution back.
    pub(super) fn tune(&mut self, frame_ms: f32, dragging: bool) {
        if !dragging {
            (self.quality, self.cost, self.calm) = (0, TARGET_MS, 0);
            return;
        }
        self.cost = self.cost * 0.8 + frame_ms.min(100.0) * 0.2;
        self.calm += 1;
        if self.calm >= 6 && self.cost > TARGET_MS * 1.1 && self.quality < MOST_QUALITY_LOSS {
            self.quality += 1;
            self.calm = 0;
            // The change itself costs a frame; do not judge by it.
            self.cost = TARGET_MS;
        }
    }

    /// Back to where it started.
    pub(crate) fn reset(&mut self) {
        let [x0, y0, x1, y1] = self.rect;
        self.center = [(x0 + x1) / 2.0, (y0 + y1) / 2.0];
        self.scale = [1.0, 1.0];
        self.angle = 0.0;
        self.corners = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
        self.free = self.mode.frees_corners();
        if let Some(mesh) = &mut self.mesh {
            mesh.to.clone_from(&mesh.from);
        }
    }

    /// The lattice's points where they are now, if it is a mesh.
    pub(super) fn points(&self) -> Option<Vec<[f32; 2]>> {
        self.mesh.as_ref().map(|mesh| mesh.to.clone())
    }

    /// The pixels of part `index` as the box puts them, sampled as
    /// `interpolation` says.
    pub(super) fn render(&self, index: usize, keep_original: bool, interpolation: Interpolation) -> Vec<u8> {
        let part = &self.parts[index];
        let [w, h] = part.size;
        if let Some(mesh) = &self.mesh {
            let [ox, oy] = part.offset.map(|value| value as f32);
            let shift = |points: &[[f32; 2]]| -> Vec<[f32; 2]> {
                points.iter().map(|[x, y]| [x - ox, y - oy]).collect()
            };
            let local = Lattice {
                columns: mesh.columns,
                rows: mesh.rows,
                from: shift(&mesh.from),
                to: shift(&mesh.to),
            };
            let bent = local.apply(&self.alone[index], w, h);
            return over(part.base(keep_original), &bent);
        }
        let local = self.local_quad(index);
        place_with(
            part.base(keep_original),
            w,
            h,
            &part.piece,
            part.piece_size(),
            &local,
            interpolation,
        )
    }

    /// Where part `index`'s piece lands, as a quad in the layer's pixels.
    pub(super) fn local_quad(&self, index: usize) -> Quad {
        let part = &self.parts[index];
        let quad = self.quad();
        let [bx0, by0, _, _] = self.rect;
        let [bw, bh] = self.box_size().map(|value| value.max(1.0));
        let [px0, py0, px1, py1] = part.picture_rect();
        let uv = |x: f32, y: f32| [(x - bx0) / bw, (y - by0) / bh];
        let [ox, oy] = part.offset.map(|value| value as f32);
        [uv(px0, py0), uv(px1, py0), uv(px1, py1), uv(px0, py1)].map(|at| {
            let [x, y] = on_quad(&quad, at);
            [x - ox, y - oy]
        })
    }

}

/// `top` (straight RGBA8) laid over `under`, the same size.
pub(super) fn over(under: &[u8], top: &[u8]) -> Vec<u8> {
    let mut out = under.to_vec();
    for (pixel, source) in out
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(top.as_chunks::<4>().0)
    {
        let a = f32::from(source[3]) / 255.0;
        if a <= 0.0 {
            continue;
        }
        let below = f32::from(pixel[3]) / 255.0;
        let alpha = a + below * (1.0 - a);
        for channel in 0..3 {
            let mixed =
                f32::from(source[channel]) * a + f32::from(pixel[channel]) * below * (1.0 - a);
            pixel[channel] = (mixed / alpha).round().clamp(0.0, 255.0) as u8;
        }
        pixel[3] = (alpha * 255.0).round() as u8;
    }
    out
}

/// `v` turned by `angle` radians.
pub(super) fn turn([x, y]: [f32; 2], angle: f32) -> [f32; 2] {
    let (sin, cos) = angle.sin_cos();
    [x * cos - y * sin, x * sin + y * cos]
}

impl SuePaint {
    /// The layers a transform changes: the current layer, or the raster
    /// layers of the current folder, and those of the layers picked with
    /// it (Ctrl+click in the Layer palette). A layer that cannot be drawn
    /// on (locked, hidden, vector, text) is left as it is.
    pub(super) fn transform_targets(&self, cx: &AppletContext<'_>) -> Result<Vec<doc::LayerInfo>, String> {
        let arena = &cx.world.arena;
        let Some(picture) = self.picture() else {
            return Err(tr!("pick-layer-draw-first"));
        };
        let current = self.layer_info(arena).ok_or(tr!("pick-layer-draw-first"))?;
        let mut ids = vec![current.id];
        if let Some(doc) = self.doc() {
            for id in &doc.picked {
                if !ids.contains(id) {
                    ids.push(*id);
                }
            }
        }
        let mut wanted = Vec::new();
        for id in ids {
            if doc::is_folder(arena, id) {
                wanted.extend(doc::members(arena, picture, id));
            } else {
                wanted.push(id);
            }
        }
        if wanted.len() == 1 && wanted[0] == current.id {
            // One layer: say why it cannot be, as a stroke would.
            return self.paintable(arena).map(|info| vec![info]);
        }
        let layers = doc::layers(arena, picture);
        let found: Vec<doc::LayerInfo> = layers
            .into_iter()
            .filter(|info| wanted.contains(&info.id))
            .filter(|info| {
                info.kind == sue_model::picture::LayerKind::Raster
                    && !info.locked
                    && info.style.visible
                    && doc::raster(arena, info.id)
                        .is_some_and(|raster| raster.format() == sue_core::PixelFormat::Rgba8)
            })
            .collect();
        if found.is_empty() {
            return Err(tr!("nothing-to-transform-here"));
        }
        // The current layer first, the rest in stacking order.
        let mut ordered: Vec<doc::LayerInfo> = Vec::with_capacity(found.len());
        let (first, others): (Vec<_>, Vec<_>) =
            found.into_iter().partition(|info| info.id == current.id);
        ordered.extend(first);
        ordered.extend(others);
        Ok(ordered)
    }

    /// Starts a transform in `mode`, or Mesh Transformation with `mesh`.
    pub(crate) fn start_transform_in(
        &mut self,
        cx: &mut AppletContext<'_>,
        mode: Mode,
        mesh: bool,
    ) {
        if self.transform.is_some() || self.warp.is_some() {
            return;
        }
        // A 3D layer becomes a flat plane of pixels first: drawn again
        // from its model, it would lose the transform.
        if let (Some(picture), Some(layer)) = (self.picture(), self.layer())
            && crate::three::is_3d(&cx.world.arena, layer)
        {
            match doc::rasterize(&cx.world.arena, picture, layer) {
                Ok((edit, id)) => {
                    if !Self::apply(cx, edit) {
                        return;
                    }
                    if let Some(doc) = self.doc_mut() {
                        doc.layer = Some(id);
                        doc.picked.retain(|picked| *picked != layer);
                    }
                }
                Err(error) => return cx.fail(error),
            }
        }
        let targets = match self.transform_targets(cx) {
            Ok(targets) => targets,
            Err(error) => {
                cx.fail(error);
                return;
            }
        };
        let selection = self.doc().and_then(|doc| doc.selection.clone());
        let mut parts = Vec::new();
        for info in targets {
            let Some(raster) = doc::raster(&cx.world.arena, info.id) else {
                continue;
            };
            let Some(before) = raster.bytes().map(<[u8]>::to_vec) else {
                continue;
            };
            let size = [raster.width(), raster.height()];
            let shifted = selection
                .as_ref()
                .map(|selection| selection.shifted(info.style.offset));
            let Some((rect, piece, rest)) = lift(&before, size[0], size[1], shifted.as_ref())
            else {
                continue;
            };
            parts.push(Part {
                layer: info.id,
                size,
                before,
                rest,
                piece,
                rect,
                offset: info.style.offset,
            });
        }
        if parts.is_empty() {
            cx.notify(tr!("nothing-to-transform-here"));
            return;
        }
        let mut rect = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for part in &parts {
            let [x0, y0, x1, y1] = part.picture_rect();
            rect = [
                rect[0].min(x0),
                rect[1].min(y0),
                rect[2].max(x1),
                rect[3].max(y1),
            ];
        }
        let alone = if mesh {
            parts
                .iter()
                .map(|part| {
                    let mut only = vec![0; part.before.len()];
                    let [w, _] = part.size;
                    let [x0, y0, x1, y1] = part.rect;
                    let pw = (x1 - x0) as usize;
                    for y in y0..y1 {
                        let to = ((y * w + x0) * 4) as usize;
                        let from = ((y - y0) as usize * pw) * 4;
                        only[to..to + pw * 4].copy_from_slice(&part.piece[from..from + pw * 4]);
                    }
                    only
                })
                .collect()
        } else {
            Vec::new()
        };
        let [columns, rows] = self.transform_prefs.mesh;
        let mut session = TransformSession {
            parts,
            rect,
            mode,
            free: mode.frees_corners(),
            center: [0.0; 2],
            scale: [1.0, 1.0],
            angle: 0.0,
            corners: [[0.0; 2]; 4],
            pivot: self.transform_prefs.pivot,
            pivot_at: [(rect[0] + rect[2]) / 2.0, (rect[1] + rect[3]) / 2.0],
            mesh: mesh.then(|| Lattice::over(rect, columns, rows)),
            shown: None,
            selected: selection.is_some(),
            asked: None,
            prepared: None,
            cache: Vec::new(),
            lod: 0,
            quality: 0,
            cost: TARGET_MS,
            calm: 0,
            alone,
        };
        if session.pivot == Pivot::Free {
            session.pivot = Pivot::Middle;
        }
        session.reset();
        // Every way of sampling shows an untouched box as it was.
        let interpolation = self.transform_prefs.interpolation;
        session.shown = Some((session.quad(), session.points(), false, interpolation));
        self.transform = Some(session);
    }

}

// ----- The ghost preview ---------------------------------------------------
//
// The ghost drawn while a box is dragged: the pieces as textures at a
// resolution the zoom and the frame time allow, and the mesh through the
// box that shows them. No pixel work while dragging.

/// One texture for `piece` (`width` by `height`, straight RGBA8) halved
/// `lod` times, with a clear pixel all round it: a mesh that reaches past
/// the piece (a lattice dragged out) then shows nothing there.
pub(super) fn piece_texture(
    ctx: &egui::Context,
    name: String,
    piece: &[u8],
    width: u32,
    height: u32,
    lod: u32,
    options: egui::TextureOptions,
) -> (egui::TextureHandle, [usize; 2]) {
    let (size, pixels) = shrunk(piece, width, height, lod);
    let (pw, ph) = (size[0] + 2, size[1] + 2);
    let mut padded = vec![0_u8; pw * ph * 4];
    for y in 0..size[1] {
        let to = ((y + 1) * pw + 1) * 4;
        let from = y * size[0] * 4;
        padded[to..to + size[0] * 4].copy_from_slice(&pixels[from..from + size[0] * 4]);
    }
    let image = egui::ColorImage::from_rgba_unmultiplied([pw, ph], &padded);
    (ctx.load_texture(name, image, options), size)
}

/// Part `index`'s piece as a ghost: a textured mesh through the box (or
/// through the lattice), in screen points. A box with free corners is cut
/// into a grid, because two triangles would bend a perspective wrongly; a
/// turned and scaled rectangle is a parallelogram, which two triangles
/// draw exactly.
pub(super) fn piece_mesh(
    session: &TransformSession,
    index: usize,
    quad: &Quad,
    screen: &dyn Fn([f32; 2]) -> Pos2,
) -> Option<egui::Mesh> {
    let (_, textures) = session
        .cache
        .iter()
        .find(|(level, _)| *level == session.lod)?;
    let (texture, size) = textures.0.get(index)?;
    let mut mesh = egui::Mesh::with_texture(texture.id());
    let tint = egui::Color32::from_white_alpha((GHOST_ALPHA * 255.0).round() as u8);
    let part = &session.parts[index];
    let [px0, py0, px1, py1] = part.picture_rect();
    let (pw, ph) = ((px1 - px0).max(1.0), (py1 - py0).max(1.0));
    // The point (s, t) of the piece, 0 to 1 each way, in the texture.
    let uv = |s: f32, t: f32| {
        pos2(
            (s * size[0] as f32 + 1.0) / (size[0] as f32 + 2.0),
            (t * size[1] as f32 + 1.0) / (size[1] as f32 + 2.0),
        )
    };
    if let Some(lattice) = &session.mesh {
        for (from, to) in lattice.from.iter().zip(&lattice.to) {
            mesh.vertices.push(egui::epaint::Vertex {
                pos: screen(*to),
                uv: uv((from[0] - px0) / pw, (from[1] - py0) / ph),
                color: tint,
            });
        }
        let columns = lattice.columns as u32;
        for row in 0..lattice.rows as u32 - 1 {
            for column in 0..columns - 1 {
                let a = row * columns + column;
                mesh.indices
                    .extend([a, a + 1, a + columns + 1, a, a + columns + 1, a + columns]);
            }
        }
        return Some(mesh);
    }
    let cells: usize = if session.free { 16 } else { 1 };
    let [bx0, by0, _, _] = session.rect;
    let [bw, bh] = session.box_size().map(|value| value.max(1.0));
    for j in 0..=cells {
        for i in 0..=cells {
            let (s, t) = (i as f32 / cells as f32, j as f32 / cells as f32);
            let (x, y) = (px0 + pw * s, py0 + ph * t);
            let at = on_quad(quad, [(x - bx0) / bw, (y - by0) / bh]);
            mesh.vertices.push(egui::epaint::Vertex {
                pos: screen(at),
                uv: uv(s, t),
                color: tint,
            });
        }
    }
    let row = cells as u32 + 1;
    for j in 0..cells as u32 {
        for i in 0..cells as u32 {
            let a = j * row + i;
            mesh.indices
                .extend([a, a + 1, a + row + 1, a, a + row + 1, a + row]);
        }
    }
    Some(mesh)
}

/// The level of detail for a view at `scale` screen pixels per picture
/// pixel: how many times the piece can be halved before it would show
/// smaller than its pixels (Krita's `scaleToLod`).
pub(super) fn scale_to_lod(scale: f32, most: u32) -> u32 {
    if scale >= 1.0 || scale <= 0.0 {
        0
    } else {
        ((1.0 / scale).log2().floor() as u32).min(most)
    }
}

/// `piece` (straight RGBA8, `width` by `height`) shrunk to `1 / 2^lod`
/// by averaging over premultiplied colour, so clear pixels add no tint.
pub(super) fn shrunk(piece: &[u8], width: u32, height: u32, lod: u32) -> ([usize; 2], Vec<u8>) {
    if lod == 0 {
        return ([width as usize, height as usize], piece.to_vec());
    }
    let f = 1_u32 << lod;
    let (nw, nh) = (width.div_ceil(f).max(1), height.div_ceil(f).max(1));
    let mut out = vec![0_u8; (nw * nh * 4) as usize];
    for ny in 0..nh {
        for nx in 0..nw {
            let (mut r, mut g, mut b, mut a, mut n) = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32);
            for y in (ny * f)..((ny + 1) * f).min(height) {
                for x in (nx * f)..((nx + 1) * f).min(width) {
                    let at = ((y * width + x) * 4) as usize;
                    let alpha = f32::from(piece[at + 3]);
                    r += f32::from(piece[at]) * alpha;
                    g += f32::from(piece[at + 1]) * alpha;
                    b += f32::from(piece[at + 2]) * alpha;
                    a += alpha;
                    n += 1.0;
                }
            }
            let to = ((ny * nw + nx) * 4) as usize;
            if a > 0.0 {
                out[to] = (r / a).round().clamp(0.0, 255.0) as u8;
                out[to + 1] = (g / a).round().clamp(0.0, 255.0) as u8;
                out[to + 2] = (b / a).round().clamp(0.0, 255.0) as u8;
                out[to + 3] = (a / n).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    ([nw as usize, nh as usize], out)
}

impl SuePaint {
    /// The ghost's set-up, every frame but cheap once done: the pieces as
    /// textures at the resolution the zoom and the frame time allow (made
    /// once for each), and the layers without the pieces (written once,
    /// and again only when Keep original image changes).
    pub(super) fn prepare_gpu(&mut self, ctx: &egui::Context, cx: &mut AppletContext<'_>, zoom: f32) {
        let keep = self.transform_prefs.keep_original;
        let sampling = self.transform_prefs.interpolation;
        let Some(session) = self.transform.as_mut() else {
            return;
        };
        // The level follows the zoom and how far the ghost has had to
        // drop, and is raised until every piece fits the largest texture.
        let side = ctx.input(|input| input.max_texture_side) as u32;
        let mut lod = scale_to_lod(zoom, 4) + session.quality;
        for part in &session.parts {
            let [w, h] = part.piece_size();
            while lod < 12 && (w.div_ceil(1 << lod) > side || h.div_ceil(1 << lod) > side) {
                lod += 1;
            }
        }
        let before = session.prepared;
        if before.is_none_or(|(_, was)| was != sampling) {
            session.cache.clear();
        }
        if !session.cache.iter().any(|(level, _)| *level == lod) {
            // Bicubic has no sampler on the GPU: the ghost is smooth, and
            // the real thing is done properly when the transform is kept.
            let options = if sampling == Interpolation::Nearest {
                egui::TextureOptions::NEAREST
            } else {
                egui::TextureOptions::LINEAR
            };
            let textures = Textures(
                session
                    .parts
                    .iter()
                    .enumerate()
                    .map(|(index, part)| {
                        let [w, h] = part.piece_size();
                        piece_texture(
                            ctx,
                            format!("sue-paint-transform-piece-{index}-{lod}"),
                            &part.piece,
                            w,
                            h,
                            lod,
                            options,
                        )
                    })
                    .collect(),
            );
            session.cache.push((lod, textures));
            if session.cache.len() > 4 {
                session.cache.remove(0);
            }
        }
        session.lod = lod;
        if before.is_none_or(|(was, _)| was != keep) {
            for part in &session.parts {
                if let Some(bytes) = doc::raster_mut(&mut cx.world.arena, part.layer)
                    .and_then(RasterTile2D::bytes_mut)
                    .filter(|bytes| bytes.len() == part.before.len())
                {
                    bytes.copy_from_slice(part.base(keep));
                }
            }
            if let Some(doc) = self.docs.get_mut(self.active) {
                doc.compositor
                    .refresh(&cx.world.arena, [0, 0, u32::MAX, u32::MAX]);
            }
        }
        if let Some(session) = self.transform.as_mut() {
            session.prepared = Some((keep, sampling));
        }
    }

    /// Nothing to redraw while the box is dragged: the canvas keeps
    /// showing the layers without the pieces, and the pieces are a ghost
    /// drawn over it by [`Self::transform_ui`]. The pixels are made once,
    /// when the transform is kept.
    pub(crate) fn transform_preview(&mut self, _cx: &mut AppletContext<'_>) {}

    /// A press while transforming: grabs the rotation centre, a lattice
    /// point, a handle, the inside or the outside.
    pub(crate) fn transform_press(
        &mut self,
        pos: Pos2,
        view: View,
        viewport: Rect,
        size: [u32; 2],
    ) {
        let Some(session) = self.transform.as_ref() else {
            return;
        };
        let reach = crate::canvas::marks::GRAB_REACH;
        let quad = session.quad();
        let screen = |p: [f32; 2]| view.to_screen(viewport, size, pos2(p[0], p[1]));
        let near = |p: [f32; 2]| screen(p).distance(pos) <= reach;
        let p = view.to_picture(viewport, size, pos);
        let at = [p.x, p.y];
        let pivot = session.pivot_point();
        let handle = if let Some(mesh) = &session.mesh {
            mesh.to
                .iter()
                .position(|point| near(*point))
                .map_or(Handle::Move, Handle::Point)
        } else if session.mode != Mode::Rotate && (0..4).any(|corner| near(quad[corner])) {
            Handle::Corner((0..4).find(|&corner| near(quad[corner])).unwrap_or(0))
        } else if screen(pivot).distance(pos) <= reach / 2.0 && !session.mode.frees_corners() {
            Handle::Pivot
        } else if let Some(edge) = (0..4).find(|&edge| {
            let (a, b) = (quad[edge], quad[(edge + 1) % 4]);
            session.mode != Mode::Rotate && near([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0])
        }) {
            Handle::Edge(edge)
        } else if (crate::manga::signed_distance(&quad, at) <= 0.0 && session.mode != Mode::Rotate)
            || (session.mode.frees_corners() && session.mode != Mode::Free)
        {
            Handle::Move
        } else {
            Handle::Rotate
        };
        self.begin_drag(handle, at);
    }

    /// A drag of `handle` begins at `at` (picture pixels), without asking
    /// where a press landed: what a press calls once it knows the handle,
    /// and what Move layer calls to carry the pieces along.
    pub(crate) fn begin_drag(&mut self, handle: Handle, at: [f32; 2]) {
        let Some(session) = self.transform.as_ref() else {
            return;
        };
        let pivot = session.pivot_point();
        let grab = match handle {
            Handle::Pivot => pivot,
            Handle::Point(index) => session.mesh.as_ref().map_or(at, |mesh| mesh.to[index]),
            _ => pivot,
        };
        self.gesture = Some(Gesture::Transform {
            handle,
            start: at,
            quad: session.quad(),
            center: session.center,
            scale: session.scale,
            angle: session.angle,
            grab,
            points: session.points().unwrap_or_default(),
        });
    }
}
