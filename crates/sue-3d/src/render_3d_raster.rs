use super::*;

#[path = "flat_mesh_surfaces.rs"]
mod surface;
pub use surface::{Face, Surface, Texture, faces, frame_of_points, light_of, render_surface};

pub struct Buffers {
    /// Width and height.
    pub size: [u32; 2],
    /// How far away the surface is (infinite where there is none).
    pub depth: Vec<f32>,
    /// Its normal, facing the camera.
    pub normal: Vec<[f32; 3]>,
    /// How lit it is, 0 to 1.
    pub light: Vec<f32>,
    /// How much fog is in front of it, 0 to 1.
    pub fog: Vec<f32>,
    /// How much of the pixel the surface covers, 0 to 1, so edges are
    /// soft (empty when every covered pixel is covered whole).
    pub cover: Vec<f32>,
    /// How much guide line lies on the surface at the pixel (empty when
    /// the model has none).
    pub guide: Vec<f32>,
    /// How dark the model's shadow on the floor is at the pixel (empty
    /// without one).
    pub floor: Vec<f32>,
    /// The surface's own color at the pixel, red, green and blue from 0
    /// to 1 (empty for a model of plain clay).
    pub color: Vec<[f32; 3]>,
    /// The part of the canvas anything was drawn on, `[x0, y0, x1, y1]`:
    /// outside it every pixel is empty.
    pub region: [u32; 4],
}

impl Buffers {
    /// `true` where the model covers the pixel.
    #[must_use]
    pub fn covered(&self, index: usize) -> bool {
        self.depth[index].is_finite()
    }
}

/// How the camera of a 3D layer sees: where the model's middle is and how
/// it is scaled into the box the camera orbits, the camera's place and
/// axes, and its lens.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    middle: [f32; 3],
    scale: f32,
    eye: [f32; 3],
    right: [f32; 3],
    up: [f32; 3],
    forward: [f32; 3],
    focal: f32,
    size: [f32; 2],
}

impl Camera {
    /// The camera's right and up directions in the world.
    #[must_use]
    pub fn axes(&self) -> [[f32; 3]; 2] {
        [self.right, self.up]
    }

    /// The camera `view` makes on a `size` canvas for a model whose
    /// middle and largest extent are `frame`.
    #[must_use]
    pub fn new(view: &View3D, size: [u32; 2], frame: ([f32; 3], f32)) -> Self {
        let (middle, extent) = frame;
        let (yaw, pitch) = (view.yaw.to_radians(), view.pitch.to_radians());
        // Manga Perspective: a wider lens from nearer, so the middle keeps
        // its size and what comes toward the camera grows.
        let (fov, distance) = view.lens();
        let eye = [
            distance * pitch.cos() * yaw.sin(),
            distance * pitch.sin(),
            distance * pitch.cos() * yaw.cos(),
        ];
        let forward = normalized(sub([0.0; 3], eye));
        let right = normalized(cross(forward, [0.0, 1.0, 0.0]));
        let up = cross(right, forward);
        let eye =
            [0, 1, 2].map(|axis| eye[axis] - right[axis] * view.pan[0] + up[axis] * view.pan[1]);
        Self {
            middle,
            scale: 2.0 / extent.max(1e-6),
            eye,
            right,
            up,
            forward,
            focal: (size[1] as f32 / 2.0) / (fov.to_radians() / 2.0).tan(),
            size: [size[0] as f32, size[1] as f32],
        }
    }

    /// The camera for `mesh`, framed by its own bounds.
    #[must_use]
    pub fn fitting(mesh: &MeshBuffer3D, view: &View3D, size: [u32; 2]) -> Self {
        Self::new(view, size, frame_of(mesh))
    }

    /// `p` (model units) in the world the camera orbits, and in the
    /// camera's own axes (across, up, away).
    fn see(&self, p: [f32; 3]) -> ([f32; 3], [f32; 3]) {
        let world = [0, 1, 2].map(|axis| (p[axis] - self.middle[axis]) * self.scale);
        let rel = sub(world, self.eye);
        (
            world,
            [
                dot(rel, self.right),
                dot(rel, self.up),
                dot(rel, self.forward),
            ],
        )
    }

    /// Camera axes to canvas pixels, with the distance kept.
    fn screen(&self, c: [f32; 3]) -> [f32; 3] {
        [
            self.size[0] / 2.0 + c[0] / c[2] * self.focal,
            self.size[1] / 2.0 - c[1] / c[2] * self.focal,
            c[2],
        ]
    }

    /// The model point the canvas pixel `pixel` shows, as far from the
    /// camera as model point `like` is: where a drag of `like` across the
    /// screen takes it.
    #[must_use]
    pub fn unproject(&self, pixel: [f32; 2], like: [f32; 3]) -> [f32; 3] {
        let depth = self.see(like).1[2].max(0.05);
        let across = (pixel[0] - self.size[0] / 2.0) / self.focal * depth;
        let up = -(pixel[1] - self.size[1] / 2.0) / self.focal * depth;
        [0, 1, 2].map(|axis| {
            let world = self.eye[axis]
                + self.right[axis] * across
                + self.up[axis] * up
                + self.forward[axis] * depth;
            world / self.scale + self.middle[axis]
        })
    }

    /// Where model point `p` shows on the canvas, in pixels; `None` behind
    /// the camera.
    #[must_use]
    pub fn project(&self, p: [f32; 3]) -> Option<[f32; 2]> {
        let (_, c) = self.see(p);
        (c[2] > 0.05).then(|| {
            let s = self.screen(c);
            [s[0], s[1]]
        })
    }
}

/// The middle and largest extent of `mesh`, which a camera frames it by.
#[must_use]
pub fn frame_of(mesh: &MeshBuffer3D) -> ([f32; 3], f32) {
    frame_of_points(mesh.positions())
}

/// The model `mesh` as `view` sees it on a `size` canvas, framed by its
/// own bounds, with no floor shadow.
#[must_use]
pub fn render_buffers(mesh: &MeshBuffer3D, view: &View3D, size: [u32; 2]) -> Buffers {
    let view = View3D {
        floor: false,
        ..*view
    };
    let surface = Surface {
        positions: mesh.positions().to_vec(),
        indices: mesh.indices().to_vec(),
        ..Surface::default()
    };
    render_surface(&surface, &view, size, frame_of(mesh))
}

/// The model as the light sees it, straight down its rays: the nearest
/// surface to the light across a grid, so a point further along a ray is
/// in shadow.
struct ShadowMap {
    across: [f32; 3],
    up: [f32; 3],
    toward: [f32; 3],
    min: [f32; 2],
    cell: f32,
    nearest: Vec<f32>,
    bias: f32,
}

impl ShadowMap {
    const SIZE: usize = 512;

    /// The map of triangles `indices` over `worlds` (points in the world
    /// the camera orbits), seen from the light at `toward`.
    fn from_points(worlds: &[[f32; 3]], indices: &[u32], toward: [f32; 3]) -> Self {
        let mut across = cross(toward, [0.0, 1.0, 0.0]);
        if dot(across, across) < 1e-6 {
            across = [1.0, 0.0, 0.0];
        }
        let across = normalized(across);
        let up = cross(across, toward);
        let flat = |p: [f32; 3]| [dot(p, across), dot(p, up), dot(p, toward)];
        let (mut min, mut max) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
        let (mut near, mut far) = (f32::NEG_INFINITY, f32::INFINITY);
        for p in worlds {
            let q = flat(*p);
            for axis in 0..2 {
                min[axis] = min[axis].min(q[axis]);
                max[axis] = max[axis].max(q[axis]);
            }
            near = near.max(q[2]);
            far = far.min(q[2]);
        }
        let cell = ((max[0] - min[0]).max(max[1] - min[1]) / (Self::SIZE - 1) as f32).max(1e-6);
        let mut map = Self {
            across,
            up,
            toward,
            min,
            cell,
            nearest: vec![f32::NEG_INFINITY; Self::SIZE * Self::SIZE],
            bias: (near - far).max(1e-3) * 0.01 + cell * 1.5,
        };
        let n = Self::SIZE as f32;
        // Each triangle on the map's grid, with the cells it may cover.
        let flats: Vec<([[f32; 3]; 3], f32, [usize; 4])> = indices
            .as_chunks::<3>()
            .0
            .iter()
            .filter_map(|triangle| {
                let [a, b, c] = [0, 1, 2].map(|k| {
                    let q = flat(worlds[triangle[k] as usize]);
                    [(q[0] - min[0]) / cell, (q[1] - min[1]) / cell, q[2]]
                });
                let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                if area.abs() < 1e-9 {
                    return None;
                }
                let x0 = a[0].min(b[0]).min(c[0]).floor().clamp(0.0, n) as usize;
                let x1 = (a[0].max(b[0]).max(c[0]).ceil() + 1.0).clamp(0.0, n) as usize;
                let y0 = a[1].min(b[1]).min(c[1]).floor().clamp(0.0, n) as usize;
                let y1 = (a[1].max(b[1]).max(c[1]).ceil() + 1.0).clamp(0.0, n) as usize;
                Some(([a, b, c], area, [x0, y0, x1, y1]))
            })
            .collect();
        // Band by band of the map's rows on the shared workers.
        surface::in_bands(&mut map.nearest, Self::SIZE, |first, band| {
            let last = first + band.len() / Self::SIZE;
            for ([a, b, c], area, [x0, y0, x1, y1]) in &flats {
                for y in (*y0).max(first)..(*y1).min(last) {
                    for x in *x0..*x1 {
                        let (px, py) = (x as f32, y as f32);
                        let wa = ((b[0] - px) * (c[1] - py) - (b[1] - py) * (c[0] - px)) / area;
                        let wb = ((c[0] - px) * (a[1] - py) - (c[1] - py) * (a[0] - px)) / area;
                        let wc = 1.0 - wa - wb;
                        if wa < -1e-4 || wb < -1e-4 || wc < -1e-4 {
                            continue;
                        }
                        let height = wa * a[2] + wb * b[2] + wc * c[2];
                        let at = (y - first) * Self::SIZE + x;
                        band[at] = band[at].max(height);
                    }
                }
            }
        });
        map
    }

    /// 1 where the light reaches world point `p`, 0 in shadow, softened
    /// over the four nearest cells.
    fn lit(&self, p: [f32; 3]) -> f32 {
        let x = (dot(p, self.across) - self.min[0]) / self.cell;
        let y = (dot(p, self.up) - self.min[1]) / self.cell;
        let height = dot(p, self.toward);
        let mut light = 0.0;
        for (dx, dy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            let (cx, cy) = ((x + dx - 0.5).round(), (y + dy - 0.5).round());
            let inside = cx >= 0.0 && cy >= 0.0 && cx < Self::SIZE as f32 && cy < Self::SIZE as f32;
            let blocked =
                inside && self.nearest[cy as usize * Self::SIZE + cx as usize] > height + self.bias;
            if !blocked {
                light += 0.25;
            }
        }
        light
    }
}

/// How much line covers each pixel: where the model's outline is, where the
/// depth jumps, and where the surface folds more than `crease` degrees,
/// `width` pixels wide.
#[must_use]
pub fn lines(buffers: &Buffers, width: f32, crease: f32) -> Vec<f32> {
    let [w, h] = buffers.size.map(|value| value as usize);
    let fold = crease.to_radians().cos();
    let mut edge = vec![0.0_f32; w * h];
    // Lines lie on the drawn part and the pixel round it, and grow from
    // there by their width.
    let [rx0, ry0, rx1, ry1] = buffers.region.map(|value| value as usize);
    if rx1 <= rx0 || ry1 <= ry0 {
        return edge;
    }
    let (ex0, ey0) = (rx0.saturating_sub(1), ry0.saturating_sub(1));
    let (ex1, ey1) = ((rx1 + 1).min(w), (ry1 + 1).min(h));
    for y in ey0..ey1 {
        for x in ex0..ex1 {
            let at = y * w + x;
            for (nx, ny) in [(x + 1, y), (x, y + 1)] {
                if nx >= w || ny >= h {
                    continue;
                }
                let next = ny * w + nx;
                let (here, there) = (buffers.covered(at), buffers.covered(next));
                let line = match (here, there) {
                    (true, true) => {
                        let (a, b) = (buffers.depth[at], buffers.depth[next]);
                        (a - b).abs() > 0.04 * a.min(b)
                            || dot(buffers.normal[at], buffers.normal[next]) < fold
                    }
                    (true, false) | (false, true) => true,
                    _ => false,
                };
                if line {
                    // On the nearer side, so outlines sit on the model.
                    let mark = if !there || (here && buffers.depth[at] <= buffers.depth[next]) {
                        at
                    } else {
                        next
                    };
                    edge[mark] = 1.0;
                }
            }
        }
    }
    if width <= 1.0 {
        return edge;
    }
    let grow = width.ceil() as usize + 2;
    let rect = [
        ex0.saturating_sub(grow),
        ey0.saturating_sub(grow),
        (ex1 + grow).min(w),
        (ey1 + grow).min(h),
    ];
    let grown = grow_edge(
        |x, y| {
            if x < 0 || y < 0 || x >= w as i64 || y >= h as i64 {
                0.0
            } else {
                edge[y as usize * w + x as usize]
            }
        },
        rect.map(|value| value as u32),
        (width - 1.0) / 2.0,
        [w, h],
    );
    let mut out = vec![0.0_f32; w * h];
    for y in rect[1]..rect[3] {
        for x in rect[0]..rect[2] {
            out[y * w + x] = grown.at(x as u32, y as u32);
        }
    }
    out
}

/// Expanded edge coverage, indexed in canvas coordinates.
struct GrownEdge {
    values: Vec<f32>,
    width: usize,
}

impl GrownEdge {
    fn at(&self, x: u32, y: u32) -> f32 {
        self.values[y as usize * self.width + x as usize]
    }
}

/// Expand edge coverage by a circular pixel radius.
fn grow_edge(
    sample: impl Fn(i64, i64) -> f32,
    rect: [u32; 4],
    radius: f32,
    size: [usize; 2],
) -> GrownEdge {
    let (x0, y0, x1, y1) = (rect[0] as usize, rect[1] as usize, rect[2] as usize, rect[3] as usize);
    let mut values = vec![0.0; size[0] * size[1]];
    let reach = radius.ceil() as i64;
    for y in y0..y1 {
        for x in x0..x1 {
            let mut value = 0.0_f32;
            for dy in -reach..=reach {
                for dx in -reach..=reach {
                    if (dx * dx + dy * dy) as f32 <= radius * radius + 1.0 {
                        value = value.max(sample(x as i64 + dx, y as i64 + dy));
                    }
                }
            }
            values[y * size[0] + x] = value;
        }
    }
    GrownEdge { values, width: size[0] }
}

/// The layer's pixels: the model shaded in gray, as lines, or both, on
/// clear.
#[must_use]
pub fn draw(buffers: &Buffers, view: &View3D) -> Option<RasterTile2D> {
    let [w, h] = buffers.size;
    let line = (view.style > 0).then(|| lines(buffers, view.line_width, view.crease));
    let color = view.line_color.map(|c| f32::from(c) / 255.0);
    // An empty pixel: clear, in the lines' color.
    let clear = [
        view.line_color[0],
        view.line_color[1],
        view.line_color[2],
        0,
    ];
    let mut pixels = if clear == [0; 4] {
        vec![0_u8; (w * h * 4) as usize]
    } else {
        clear.repeat((w * h) as usize)
    };
    // Only the drawn part (and the lines' reach round it) has anything
    // else; it is worked in bands on the shared workers.
    let reach = if line.is_some() {
        view.line_width.ceil().max(0.0) as u32 + 3
    } else {
        0
    };
    let [x0, y0, x1, y1] = buffers.region;
    let (x0, y0) = (
        x0.saturating_sub(reach) as usize,
        y0.saturating_sub(reach) as usize,
    );
    let (x1, y1) = ((x1 + reach).min(w) as usize, (y1 + reach).min(h) as usize);
    let w = w as usize;
    if x1 > x0 && y1 > y0 {
        surface::in_bands(&mut pixels[y0 * w * 4..y1 * w * 4], w * 4, |first, band| {
            for (row, out) in band.chunks_mut(w * 4).enumerate() {
                let y = y0 + first + row;
                for x in x0..x1 {
                    let at = y * w + x;
                    // Fog whitens what is behind it, lines too.
                    let fog = buffers.fog.get(at).copied().unwrap_or(0.0);
                    let ink = line.as_ref().map_or(0.0, |line| line[at])
                        * view.line_opacity
                        * (1.0 - fog);
                    let (rgb, alpha) = if view.style != 1 && buffers.covered(at) {
                        // Guide lines lie on the surface, a darker gray.
                        let guide = buffers.guide.get(at).copied().unwrap_or(0.0);
                        let lit = buffers.light[at] * (1.0 - 0.6 * guide);
                        // The surface's own color under the light (plain
                        // clay is white, so it shows the light alone).
                        let own = buffers.color.get(at).copied().unwrap_or([1.0; 3]);
                        let shade = own.map(|c| {
                            let c = c * lit;
                            c + (1.0 - c) * fog
                        });
                        // A soft edge: the pixel shows as much as the
                        // model covers.
                        let cover = buffers.cover.get(at).copied().unwrap_or(1.0);
                        (
                            [0, 1, 2].map(|k| shade[k] + (color[k] - shade[k]) * ink),
                            cover + (1.0 - cover) * ink,
                        )
                    } else {
                        // The model's shadow on the floor, where the model
                        // is not.
                        let floor = buffers.floor.get(at).copied().unwrap_or(0.0) * 0.38;
                        let alpha = ink + (1.0 - ink) * floor;
                        if alpha <= 0.0 {
                            (color, 0.0)
                        } else {
                            (color.map(|c| c * ink / alpha), alpha)
                        }
                    };
                    out[x * 4..x * 4 + 4].copy_from_slice(&[
                        (rgb[0] * 255.0).round() as u8,
                        (rgb[1] * 255.0).round() as u8,
                        (rgb[2] * 255.0).round() as u8,
                        (alpha * 255.0).round() as u8,
                    ]);
                }
            }
        });
    }
    RasterTile2D::from_bytes(w as u32, h, PixelFormat::Rgba8, pixels).ok()
}
