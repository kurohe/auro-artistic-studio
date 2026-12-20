//! The Pixtor's pixels while a stroke is drawn: its line cut into pixels
//! on the canvas's own grid, one picture pixel to one pixel of the
//! picture, with the same rule that stamped the ghost pixels (a pixel is on
//! when its center is within the stroke). Zooming only scales them.
//!
//! The pixels are kept in tiles of [`TILE`] pixels square, made when the
//! stroke first touches them, so no texture is larger than a tile. A refit
//! of the stroke's tail only redraws the pixels that changed. Lifting the
//! pen drops them: the stroke is then written to the layer (`draw.rs`).

use std::collections::HashMap;

use egui::epaint::{Mesh, Vertex};
use egui::{Color32, ColorImage, Context, Painter, Pos2, Shape, TextureFilter, TextureHandle, TextureOptions, pos2};
use sue_draw::{Coverage, FittedLine, IRect};

/// The side of a tile, in picture pixels.
const TILE: i32 = 256;

/// The bytes of a tile: RGBA, a pixel each.
const TILE_BYTES: usize = (TILE * TILE * 4) as usize;

/// One tile of pixels, and its texture once it has been shown.
struct Tile {
    rgba: Vec<u8>,
    texture: Option<TextureHandle>,
    /// The pixels changed since they were sent to the texture.
    dirty: bool,
}

/// Pixels in tiles, in picture coordinates.
#[derive(Default)]
struct Raster {
    tiles: HashMap<(i32, i32), Tile>,
}

impl Raster {
    /// Every pixel back to transparent (the textures go with the tiles).
    fn clear(&mut self) {
        self.tiles.clear();
    }

    fn tile(&mut self, tx: i32, ty: i32) -> &mut Tile {
        self.tiles
            .entry((tx, ty))
            .or_insert_with(|| Tile { rgba: vec![0; TILE_BYTES], texture: None, dirty: true })
    }

    /// Turns on the pixels `cov` has on (above one half, which is all of a
    /// pixel line's) in `color`, over what is there. `shift` takes the
    /// pixels of `cov` (layer pixels) to the picture, and `clip` is the
    /// picture.
    fn blit(&mut self, cov: &Coverage, shift: [i32; 2], color: [u8; 3], clip: IRect) {
        let r = cov.rect();
        for y in r.y0..r.y1 {
            for x in r.x0..r.x1 {
                if cov.get(x, y) <= 0.5 {
                    continue;
                }
                let (px, py) = (x + shift[0], y + shift[1]);
                if !clip.contains(px, py) {
                    continue;
                }
                let tile = self.tile(px.div_euclid(TILE), py.div_euclid(TILE));
                let at = ((py.rem_euclid(TILE) * TILE + px.rem_euclid(TILE)) * 4) as usize;
                tile.rgba[at..at + 4].copy_from_slice(&[color[0], color[1], color[2], 255]);
                tile.dirty = true;
            }
        }
    }

    /// Turns off every pixel inside `rect`.
    fn erase(&mut self, rect: IRect) {
        if rect.is_empty() {
            return;
        }
        for ty in rect.y0.div_euclid(TILE)..=(rect.y1 - 1).div_euclid(TILE) {
            for tx in rect.x0.div_euclid(TILE)..=(rect.x1 - 1).div_euclid(TILE) {
                let Some(tile) = self.tiles.get_mut(&(tx, ty)) else {
                    continue;
                };
                let lx0 = (rect.x0.max(tx * TILE) - tx * TILE) as usize;
                let lx1 = (rect.x1.min((tx + 1) * TILE) - tx * TILE) as usize;
                let ly0 = (rect.y0.max(ty * TILE) - ty * TILE) as usize;
                let ly1 = (rect.y1.min((ty + 1) * TILE) - ty * TILE) as usize;
                for ly in ly0..ly1 {
                    let row = ly * TILE as usize;
                    tile.rgba[(row + lx0) * 4..(row + lx1) * 4].fill(0);
                }
                tile.dirty = true;
            }
        }
    }

    /// Sends the tiles that changed to their textures. Pixels are scaled
    /// up as pixels (nearest) and down smoothly.
    fn upload(&mut self, ctx: &Context) {
        let mut options = TextureOptions::NEAREST;
        options.minification = TextureFilter::Linear;
        for tile in self.tiles.values_mut().filter(|t| t.dirty) {
            let image = ColorImage::from_rgba_unmultiplied([TILE as usize, TILE as usize], &tile.rgba);
            match tile.texture.as_mut() {
                Some(texture) => texture.set(image, options),
                None => tile.texture = Some(ctx.load_texture("sue-paint-pixtor", image, options)),
            }
            tile.dirty = false;
        }
    }

    /// Draws the tiles that touch `visible` (picture pixels). `screen`
    /// takes a picture point to the screen, so a rotated or flipped view
    /// is a rotated or flipped tile.
    fn paint(&self, painter: &Painter, screen: &impl Fn([f32; 2]) -> Pos2, visible: IRect) {
        for (&(tx, ty), tile) in &self.tiles {
            let Some(texture) = &tile.texture else {
                continue;
            };
            let area = IRect::new(tx * TILE, ty * TILE, (tx + 1) * TILE, (ty + 1) * TILE);
            if area.intersect(visible).is_empty() {
                continue;
            }
            let (x0, y0, x1, y1) = (area.x0 as f32, area.y0 as f32, area.x1 as f32, area.y1 as f32);
            let mut mesh = Mesh::with_texture(texture.id());
            for (at, uv) in [
                ([x0, y0], pos2(0.0, 0.0)),
                ([x1, y0], pos2(1.0, 0.0)),
                ([x1, y1], pos2(1.0, 1.0)),
                ([x0, y1], pos2(0.0, 1.0)),
            ] {
                mesh.vertices.push(Vertex { pos: screen(at), uv, color: Color32::WHITE });
            }
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            painter.add(Shape::mesh(mesh));
        }
    }
}

/// Cuts the part of `line` inside `layer_rect` (layer pixels) into pixels
/// and writes them to `raster` at `offset`, inside the picture. With
/// `erase` the pixels there are cleared first (a redraw of a dirty
/// rectangle).
fn rasterize(
    raster: &mut Raster,
    line: &FittedLine,
    offset: [i64; 2],
    color: [u8; 3],
    size: [u32; 2],
    layer_rect: IRect,
    erase: bool,
) {
    let (ox, oy) = (offset[0] as i32, offset[1] as i32);
    let picture = IRect::new(0, 0, size[0] as i32, size[1] as i32);
    let shifted = IRect::new(layer_rect.x0 + ox, layer_rect.y0 + oy, layer_rect.x1 + ox, layer_rect.y1 + oy);
    let area = shifted.intersect(picture);
    if area.is_empty() {
        return;
    }
    if erase {
        raster.erase(area);
    }
    let rect = IRect::new(area.x0 - ox, area.y0 - oy, area.x1 - ox, area.y1 - oy);
    let mut cov = Coverage::new(rect);
    line.render(rect, &mut cov);
    raster.blit(&cov, [ox, oy], color, picture);
}

/// The pixels of the stroke being drawn. When it is lifted they go: the
/// stroke is in the layer's raster then.
#[derive(Default)]
pub(crate) struct PixtorPixels {
    live: Raster,
}

impl std::fmt::Debug for PixtorPixels {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PixtorPixels").finish_non_exhaustive()
    }
}

impl PixtorPixels {
    /// A stroke is pressed: the live pixels start empty.
    pub(super) fn start_live(&mut self) {
        self.live.clear();
    }

    /// The stroke being drawn changed inside `dirty` (layer pixels): that
    /// rectangle is cleared and cut again from the line. Nothing else is
    /// touched.
    pub(super) fn draw_live(
        &mut self,
        line: &FittedLine,
        offset: [i64; 2],
        color: [u8; 3],
        size: [u32; 2],
        dirty: IRect,
    ) {
        rasterize(&mut self.live, line, offset, color, size, dirty, true);
    }

    /// The stroke is lifted: the live pixels go.
    pub(super) fn end_live(&mut self) {
        self.live.clear();
    }

    /// Before a frame: what changed goes to the textures.
    pub(super) fn sync(&mut self, ctx: &Context) {
        self.live.upload(ctx);
    }

    /// Draws the pixels (picture pixels `visible` are on screen).
    pub(super) fn paint(&self, painter: &Painter, screen: &impl Fn([f32; 2]) -> Pos2, visible: IRect) {
        self.live.paint(painter, screen, visible);
    }
}
