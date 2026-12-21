//! The Pixtor's Texture box: a square preview of a picture, picked in the
//! file dialog or dropped on the box.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::{Color32, ColorImage, Pos2, Rect, Sense, TextureHandle, TextureOptions, Ui, Vec2};
use sue_wm::AppletContext;

use super::SuePaint;
use super::assets::{FILE_OBJECT_TYPES, decode_file};
use crate::panels::tool_property::{Category, Rows};

/// The longest side a picture may have; more would not fit a texture on
/// every GPU.
const MAX_SIDE: u32 = 2048;

/// The pixels of the picture in the box, as strokes read them.
#[derive(Debug)]
pub(crate) struct TextureTile {
    side: usize,
    /// Straight-alpha RGBA, `side` by `side`.
    rgba: Vec<u8>,
}

impl TextureTile {
    /// How many pixels a side is.
    pub(crate) fn side(&self) -> usize {
        self.side
    }

    /// The picture at `(x, y)`, each `0..1` across the tile and tiled both
    /// ways, blended between the four nearest pixels. Gives straight
    /// `[r, g, b]` in `0..255` and alpha in `0..1`.
    pub(crate) fn sample(&self, x: f32, y: f32) -> [f32; 4] {
        let side = self.side as i64;
        let (fx, fy) = (
            x.rem_euclid(1.0) * self.side as f32 - 0.5,
            y.rem_euclid(1.0) * self.side as f32 - 0.5,
        );
        let (ix, iy) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - ix, fy - iy);
        let (ix, iy) = (ix as i64, iy as i64);
        // Premultiplied, so a clear pixel's color does not bleed in.
        let mut sum = [0.0_f32; 4];
        for (dx, dy, weight) in [
            (0, 0, (1.0 - tx) * (1.0 - ty)),
            (1, 0, tx * (1.0 - ty)),
            (0, 1, (1.0 - tx) * ty),
            (1, 1, tx * ty),
        ] {
            let (px, py) = ((ix + dx).rem_euclid(side), (iy + dy).rem_euclid(side));
            let at = (py as usize * self.side + px as usize) * 4;
            let alpha = f32::from(self.rgba[at + 3]) / 255.0;
            for c in 0..3 {
                sum[c] += f32::from(self.rgba[at + c]) * alpha * weight;
            }
            sum[3] += alpha * weight;
        }
        if sum[3] <= 1e-6 {
            return [0.0; 4];
        }
        [sum[0] / sum[3], sum[1] / sum[3], sum[2] / sum[3], sum[3]]
    }
}

/// The picture in the box.
struct Picture {
    image: ColorImage,
    tile: Arc<TextureTile>,
    /// Made when first shown.
    shown: Option<TextureHandle>,
}

/// What the Texture box holds and asks for.
#[derive(Default)]
pub(crate) struct TextureBox {
    picture: Option<Picture>,
    /// The box was clicked: the file dialog is to be asked for.
    browse: bool,
    /// A file dropped on the box in the main window, which the shell hands
    /// to Sue Paint after this frame.
    claimed: Option<PathBuf>,
    /// A file is being dragged over the box: some systems report no
    /// pointer in the frame it drops.
    hot: bool,
    /// A file dropped on the box in a window of its own.
    dropped: Option<PathBuf>,
}

impl std::fmt::Debug for TextureBox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextureBox").finish_non_exhaustive()
    }
}

impl TextureBox {
    /// `true` once for the file that was dropped on the box.
    pub(super) fn take_drop(&mut self, path: &Path) -> bool {
        // The shell may hand the path back in another spelling.
        self.claimed
            .take_if(|claimed| claimed == path || claimed.file_name() == path.file_name())
            .is_some()
    }

    /// The picture for strokes to lay on top of themselves, if any.
    pub(crate) fn tile(&self) -> Option<Arc<TextureTile>> {
        self.picture.as_ref().map(|picture| picture.tile.clone())
    }

    /// The box, as the Texture row.
    pub(crate) fn row(&mut self, ui: &mut Ui, rows: &mut Rows<'_>) {
        rows.row(ui, "texture", Category::BrushTip, |ui, _, enabled| {
            ui.label(tr!("texture"));
            let side = ui.available_width().min(160.0);
            let sense = if enabled { Sense::click() } else { Sense::hover() };
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), sense);
            if response.on_hover_text(tr!("texture-box-hint")).clicked() {
                self.browse = true;
            }
            if enabled {
                self.watch_drop(ui, rect);
            }
            self.paint(ui, rect);
        });
    }

    /// Notes a file dropped on `rect` this frame.
    fn watch_drop(&mut self, ui: &Ui, rect: Rect) {
        let (path, over, dragging) = ui.input(|input| {
            let path = input
                .raw
                .dropped_files
                .first()
                .map(|file| file.path().to_path_buf())
                .filter(|path| !path.as_os_str().is_empty());
            let over = input
                .pointer
                .hover_pos()
                .or_else(|| input.pointer.latest_pos())
                .is_some_and(|at| rect.contains(at));
            (path, over, !input.raw.hovered_files.is_empty())
        });
        if dragging {
            self.hot = over;
        }
        let hot = std::mem::take(&mut self.hot);
        let Some(path) = path.filter(|_| over || hot) else {
            if dragging {
                self.hot = over;
            }
            return;
        };
        if ui.ctx().viewport_id() == egui::ViewportId::ROOT {
            self.claimed = Some(path);
        } else {
            self.dropped = Some(path);
        }
    }

    /// The picture in `rect`, or what to do when empty.
    fn paint(&mut self, ui: &Ui, rect: Rect) {
        let painter = ui.painter_at(rect);
        let visuals = ui.visuals();
        painter.rect_filled(rect, 2.0, visuals.extreme_bg_color);
        painter.rect_stroke(rect, 2.0, visuals.widgets.noninteractive.bg_stroke, egui::StrokeKind::Inside);
        let Some(picture) = &mut self.picture else {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "+",
                egui::FontId::proportional(rect.width() * 0.25),
                visuals.weak_text_color(),
            );
            return;
        };
        let texture = picture.shown.get_or_insert_with(|| {
            ui.ctx()
                .load_texture("sue-paint-texture-box", picture.image.clone(), TextureOptions::LINEAR)
        });
        let inner = rect.shrink(4.0);
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        painter.image(texture.id(), inner, uv, Color32::WHITE);
    }
}

impl SuePaint {
    /// Once a frame: asks for the file dialog, and takes a file dropped on
    /// the box in a window of its own.
    pub(crate) fn texture_box_upkeep(&mut self, cx: &mut AppletContext<'_>) {
        if let Some(path) = self.texture_box.dropped.take() {
            self.set_texture(cx, &path);
        }
        if std::mem::take(&mut self.texture_box.browse) {
            cx.request(sue_wm::ShellRequest::PickFile(
                sue_wm::FilePick::open(Some(super::me_id()), "pixtor-texture", &tr!("texture"))
                    .extensions(&FILE_OBJECT_TYPES)
                    .starting_in(self.last_dir.clone()),
            ));
        }
    }

    /// Puts the picture at `path` in the box. A
    /// picture that is not square leaves the box as it was.
    pub(super) fn set_texture(&mut self, cx: &mut AppletContext<'_>, path: &Path) {
        if let Some(dir) = path.parent() {
            self.last_dir = Some(dir.to_path_buf());
        }
        let tile = match sue_platform::fs::read(path)
            .map_err(|error| tr!("cannot-read", path = path.display(), error = error))
            .and_then(|bytes| decode_file(path, &bytes))
        {
            Ok(tile) => super::to_rgba(&tile),
            Err(error) => {
                cx.fail(error);
                return;
            }
        };
        let (width, height) = (tile.width(), tile.height());
        if width != height || width > MAX_SIDE {
            cx.fail(tr!("texture-not-square"));
            return;
        }
        let Some(rgba) = tile.bytes() else {
            return;
        };
        let size = [width as usize, height as usize];
        self.texture_box.picture = Some(Picture {
            image: ColorImage::from_rgba_unmultiplied(size, rgba),
            tile: Arc::new(TextureTile { side: width as usize, rgba: rgba.to_vec() }),
            shown: None,
        });
    }
}
