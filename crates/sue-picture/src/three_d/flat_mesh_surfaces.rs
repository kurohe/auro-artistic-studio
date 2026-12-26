//! Surfaces for the 3D renderer, drawn faceted: every triangle is one
//! color, set by how much it faces the light, with hard edges. Drawing
//! figures and imported models are drawn this way.

use std::sync::{Arc, Mutex, PoisonError};

use super::{Buffers, Camera, ShadowMap, View3D, cross, dot, normalized, sub};

/// A mesh the flat renderer draws.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Surface {
    /// Its points.
    pub positions: Vec<[f32; 3]>,
    /// Its triangles.
    pub indices: Vec<u32>,
    /// Each point's own color, red, green and blue from 0 to 1 (empty
    /// for plain clay).
    pub colors: Vec<[f32; 3]>,
    /// Where each point is on the picture laid over the surface, across
    /// and down from 0 to 1 (empty without one).
    pub uvs: Vec<[f32; 2]>,
    /// For each triangle, which of [`Self::textures`] is laid over it
    /// (`u32::MAX` for none; empty when no triangle has one).
    pub skins: Vec<u32>,
    /// The pictures laid over the surface.
    pub textures: Vec<Arc<Texture>>,
}

/// A picture laid over a surface.
#[derive(Clone, Debug, PartialEq)]
pub struct Texture {
    /// Width and height.
    pub size: [u32; 2],
    /// Red, green, blue and alpha for each pixel, rows from the top.
    pub rgba: Vec<u8>,
}

impl Texture {
    /// The color at `(u, v)` (across and down; the picture repeats
    /// beyond 0 to 1), blended between its nearest pixels.
    #[must_use]
    pub fn at(&self, u: f32, v: f32) -> [f32; 3] {
        let [w, h] = self.size.map(|value| value as usize);
        if w == 0 || h == 0 || self.rgba.len() < w * h * 4 {
            return [1.0; 3];
        }
        let x = (u - u.floor()) * w as f32 - 0.5;
        let y = (v - v.floor()) * h as f32 - 0.5;
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let pixel = |x: f32, y: f32| {
            let x = (x as i64).rem_euclid(w as i64) as usize;
            let y = (y as i64).rem_euclid(h as i64) as usize;
            let at = (y * w + x) * 4;
            [0, 1, 2].map(|k| f32::from(self.rgba[at + k]) / 255.0)
        };
        let (a, b, c, d) = (
            pixel(x0, y0),
            pixel(x0 + 1.0, y0),
            pixel(x0, y0 + 1.0),
            pixel(x0 + 1.0, y0 + 1.0),
        );
        [0, 1, 2].map(|k| {
            (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy
        })
    }
}

/// The middle and largest extent of `points` (a box 2 wide when empty).
#[must_use]
pub fn frame_of_points(points: &[[f32; 3]]) -> ([f32; 3], f32) {
    let (mut min, mut max) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for p in points {
        for axis in 0..3 {
            min[axis] = min[axis].min(p[axis]);
            max[axis] = max[axis].max(p[axis]);
        }
    }
    if !min[0].is_finite() {
        return ([0.0; 3], 2.0);
    }
    let middle = [0, 1, 2].map(|axis| (min[axis] + max[axis]) / 2.0);
    let extent = (0..3)
        .map(|axis| max[axis] - min[axis])
        .fold(0.0_f32, f32::max);
    (middle, extent)
}

/// The direction the light of `view` comes from.
#[must_use]
pub fn light_of(view: &View3D) -> [f32; 3] {
    let angle = (view.light + if view.follow_light { view.yaw } else { 0.0 }).to_radians();
    let height = view.light_height.to_radians();
    normalized([
        angle.sin() * height.cos(),
        height.sin(),
        angle.cos() * height.cos(),
    ])
}

/// Runs `work(first_row, band)` on `data` (`width` values a row) cut
/// into bands of rows, on the shared workers (the compositor's), each
/// worker taking the next band not yet begun so uneven bands even out.
pub(crate) fn in_bands<T: Send>(
    data: &mut [T],
    width: usize,
    work: impl Fn(usize, &mut [T]) + Sync,
) {
    if data.is_empty() || width == 0 {
        return;
    }
    let height = data.len() / width;
    // Enough bands that every worker has several to take.
    let rows = height
        .div_ceil(crate::composite::workers().max(1) * 8)
        .max(4);
    let bands: Vec<Mutex<&mut [T]>> = data.chunks_mut(width * rows).map(Mutex::new).collect();
    let _ = crate::composite::each_index(bands.len(), |index| {
        let mut band = bands[index].lock().unwrap_or_else(PoisonError::into_inner);
        work(index * rows, &mut band);
    });
}

/// A 5 by 5 box blur of `values` (`width` across), each value the mean
/// of those round it that lie inside, worked as a pass across and a pass
/// down, both in bands on the shared workers.
fn box_blur(values: &[f32], width: usize) -> Vec<f32> {
    if values.is_empty() || width == 0 {
        return values.to_vec();
    }
    let height = values.len() / width;
    let mut across = vec![0.0_f32; values.len()];
    in_bands(&mut across, width, |first, band| {
        for (row, line) in band.chunks_mut(width).enumerate() {
            let source = &values[(first + row) * width..(first + row + 1) * width];
            for (x, out) in line.iter_mut().enumerate() {
                let (from, to) = (x.saturating_sub(2), (x + 3).min(width));
                *out = source[from..to].iter().sum::<f32>();
            }
        }
    });
    let mut out = vec![0.0_f32; values.len()];
    in_bands(&mut out, width, |first, band| {
        for (row, line) in band.chunks_mut(width).enumerate() {
            let y = first + row;
            let (from, to) = (y.saturating_sub(2), (y + 3).min(height));
            for (x, value) in line.iter_mut().enumerate() {
                let count = ((x + 3).min(width) - x.saturating_sub(2)) * (to - from);
                let sum: f32 = (from..to).map(|sy| across[sy * width + x]).sum();
                *value = sum / count as f32;
            }
        }
    });
    out
}

/// One triangle, ready to fill.
pub struct Face {
    /// Its corners on the canvas, with their distances.
    pub p: [[f32; 3]; 3],
    area: f32,
    rect: [usize; 4],
    normal: [f32; 3],
    /// How lit it is, 0 to 1.
    pub light: f32,
    /// How much fog is in front of it.
    pub fog: f32,
    /// Its own color.
    pub color: [f32; 3],
}

/// The faces of `surface` as `view` sees them, with its points (in the
/// world and as the camera sees them) and the height of its foot.
#[must_use]
#[allow(clippy::type_complexity)]
pub fn faces(
    surface: &Surface,
    view: &View3D,
    size: [u32; 2],
    frame: ([f32; 3], f32),
) -> (Vec<Face>, Vec<([f32; 3], [f32; 3])>, f32) {
    let (w, h) = (size[0] as usize, size[1] as usize);
    let points = surface.positions.len();
    let tinted = surface.colors.len() == points;
    let pictured = surface.uvs.len() == points && !surface.textures.is_empty();
    let lens = Camera::new(view, size, frame);
    let sun = light_of(view);
    let seen: Vec<([f32; 3], [f32; 3])> = surface.positions.iter().map(|p| lens.see(*p)).collect();
    let (low, high) = seen
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), (p, _)| {
            (low.min(p[1]), high.max(p[1]))
        });
    let fog_top = low + (high - low) * view.fog_height;
    // Everything about a face is worked out once, before any pixel.
    let faces: Vec<Face> = surface
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .enumerate()
        .filter_map(|(face, t)| {
            let ids = t.map(|i| i as usize);
            if ids.iter().any(|&i| seen[i].1[2] <= 0.05) {
                return None;
            }
            let [a, b, c] = ids.map(|i| seen[i].0);
            let p = ids.map(|i| lens.screen(seen[i].1));
            let [pa, pb, pc] = p;
            let area = (pb[0] - pa[0]) * (pc[1] - pa[1]) - (pb[1] - pa[1]) * (pc[0] - pa[0]);
            let rect = [
                pa[0].min(pb[0]).min(pc[0]).floor().max(0.0) as usize,
                pa[1].min(pb[1]).min(pc[1]).floor().max(0.0) as usize,
                (pa[0].max(pb[0]).max(pc[0]).ceil().max(0.0) as usize).min(w),
                (pa[1].max(pb[1]).max(pc[1]).ceil().max(0.0) as usize).min(h),
            ];
            if area.abs() < 1e-6 || rect[0] >= rect[2] || rect[1] >= rect[3] {
                return None;
            }
            let mut normal = normalized(cross(sub(b, a), sub(c, a)));
            if dot(normal, sub(lens.eye, a)) < 0.0 {
                normal = normal.map(|value| -value);
            }
            let light = (view.ambient
                + (1.0 - view.ambient) * view.intensity * dot(normal, sun).max(0.0))
            .clamp(0.0, 1.0);
            let mean = |k: usize, of: &[[f32; 3]]| ids.iter().map(|&i| of[i][k]).sum::<f32>() / 3.0;
            let mut color = [1.0; 3];
            if tinted {
                color = [0, 1, 2].map(|k| mean(k, &surface.colors));
            }
            if pictured
                && let Some(texture) = surface
                    .skins
                    .get(face)
                    .or(surface.skins.is_empty().then_some(&0))
                    .and_then(|skin| surface.textures.get(*skin as usize))
            {
                let [u, v] =
                    [0, 1].map(|k| ids.iter().map(|&i| surface.uvs[i][k]).sum::<f32>() / 3.0);
                let texel = texture.at(u, v);
                color = [0, 1, 2].map(|k| color[k] * texel[k]);
            }
            let middle = (a[1] + b[1] + c[1]) / 3.0;
            let fog = if view.fog <= 0.0 || fog_top <= low {
                0.0
            } else {
                (view.fog * ((fog_top - middle) / (fog_top - low)).clamp(0.0, 1.0)).clamp(0.0, 1.0)
            };
            Some(Face { p, area, rect, normal, light, fog, color })
        })
        .collect();
    (faces, seen, low)
}

/// `surface` as `view` sees it on a `size` canvas, framed by `frame`:
/// one tone for each triangle, from how much it faces the light.
#[must_use]
pub fn render_surface(
    surface: &Surface,
    view: &View3D,
    size: [u32; 2],
    frame: ([f32; 3], f32),
) -> Buffers {
    let (w, h) = (size[0] as usize, size[1] as usize);
    let mut buffers = Buffers {
        size,
        depth: vec![f32::INFINITY; w * h],
        normal: vec![[0.0; 3]; w * h],
        light: vec![0.0; w * h],
        fog: vec![0.0; w * h],
        cover: Vec::new(),
        guide: Vec::new(),
        floor: Vec::new(),
        color: Vec::new(),
        region: [0; 4],
    };
    let points = surface.positions.len();
    if points == 0 || w == 0 || h == 0 {
        return buffers;
    }
    let tinted = surface.colors.len() == points;
    let pictured = surface.uvs.len() == points && !surface.textures.is_empty();
    if tinted || pictured {
        buffers.color = vec![[1.0; 3]; w * h];
    }
    let (faces, seen, low) = faces(surface, view, size, frame);
    let lens = Camera::new(view, size, frame);
    let sun = light_of(view);
    // The nearest face at each pixel, found band by band on all workers.
    let mut nearest = vec![(f32::INFINITY, u32::MAX); w * h];
    in_bands(&mut nearest, w, |first, band| {
        let last = first + band.len() / w;
        for (index, face) in faces.iter().enumerate() {
            let [pa, pb, pc] = face.p;
            let [x0, y0, x1, y1] = face.rect;
            for y in y0.max(first)..y1.min(last) {
                for x in x0..x1 {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let wa = ((pb[0] - px) * (pc[1] - py) - (pb[1] - py) * (pc[0] - px)) / face.area;
                    let wb = ((pc[0] - px) * (pa[1] - py) - (pc[1] - py) * (pa[0] - px)) / face.area;
                    let wc = 1.0 - wa - wb;
                    if wa < 0.0 || wb < 0.0 || wc < 0.0 {
                        continue;
                    }
                    let depth = 1.0 / (wa / pa[2] + wb / pb[2] + wc / pc[2]);
                    let held = &mut band[(y - first) * w + x];
                    if depth < held.0 {
                        *held = (depth, index as u32);
                    }
                }
            }
        }
    });
    for (at, &(depth, index)) in nearest.iter().enumerate() {
        if let Some(face) = faces.get(index as usize) {
            buffers.depth[at] = depth;
            buffers.normal[at] = face.normal;
            buffers.light[at] = face.light;
            buffers.fog[at] = face.fog;
            if let Some(out) = buffers.color.get_mut(at) {
                *out = face.color;
            }
        }
    }
    let region = faces.iter().map(|face| face.rect).reduce(|a, b| {
        [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
    });
    if let Some(region) = region {
        buffers.region = region.map(|value| value as u32);
    }
    if view.floor {
        let worlds: Vec<[f32; 3]> = seen.iter().map(|(p, _)| *p).collect();
        let shadow = ShadowMap::from_points(&worlds, &surface.indices, sun);
        buffers.floor = floor_shadow(&lens, &shadow, low, [w, h], &buffers);
        buffers.region = [0, 0, size[0], size[1]];
    }
    buffers
}

/// How dark the model's shadow lies on the floor (the height of its
/// lowest point) at each pixel the model does not cover, softened.
fn floor_shadow(
    lens: &Camera,
    shadow: &ShadowMap,
    floor: f32,
    [w, h]: [usize; 2],
    buffers: &Buffers,
) -> Vec<f32> {
    let mut dark = vec![0.0_f32; w * h];
    in_bands(&mut dark, w, |first, band| {
        for (at, value) in band.iter_mut().enumerate() {
            let (x, y) = (at % w, first + at / w);
            // The ray through the pixel, to the floor.
            let (cx, cy) = (
                (x as f32 + 0.5 - lens.size[0] / 2.0) / lens.focal,
                -(y as f32 + 0.5 - lens.size[1] / 2.0) / lens.focal,
            );
            let ray = [0, 1, 2]
                .map(|axis| lens.forward[axis] + lens.right[axis] * cx + lens.up[axis] * cy);
            if ray[1].abs() < 1e-6 {
                continue;
            }
            let t = (floor - lens.eye[1]) / ray[1];
            if t <= 0.0 {
                continue;
            }
            let hit = [0, 1, 2].map(|axis| lens.eye[axis] + ray[axis] * t);
            let depth = t * dot(ray, lens.forward);
            if depth < buffers.depth[y * w + x] {
                *value = 1.0 - shadow.lit([hit[0], hit[1] + 0.002, hit[2]]);
            }
        }
    });
    // Softened a little, so the shadow's edge is not a stair.
    box_blur(&dark, w)
}
