//! The wallpaper: the picture behind Sue's windows, in the gaps around them.
//!
//! It covers the page. The picture is a PNG at `~/.config/sue/assets/wallpaper.png`,
//! read when Sue starts; without it the page is the plain surface. Delete
//! this file and the page is plain.

use egui::{
    Color32, ColorImage, Context, Rect, TextureHandle, TextureId, TextureOptions, Ui, pos2,
};
use sue_addon::{AddonCx, AddonPlace, HubAddon};
use sue_wm::HubHost;
use zune_core::bytestream::ZCursor;
use zune_core::colorspace::ColorSpace;
use zune_core::options::DecoderOptions;

/// A picture on the GPU and its width over its height.
struct Art {
    texture: TextureHandle,
    aspect: f32,
}


impl Art {
    fn id(&self) -> TextureId {
        self.texture.id()
    }
}


/// A PNG as RGBA, or `None` if it is not one Sue can read.
fn decode_png(bytes: &[u8], max_side: usize) -> Option<ColorImage> {
    let options = DecoderOptions::default().png_set_strip_to_8bit(true);
    let mut decoder = zune_png::PngDecoder::new_with_options(ZCursor::new(bytes), options);
    decoder.decode_headers().ok()?;
    let (width, height) = decoder.dimensions()?;
    let channels = decoder
        .colorspace()
        .unwrap_or(ColorSpace::RGBA)
        .num_components();
    let samples = decoder.decode().ok()?.u8()?;
    let rgba: Vec<u8> = match channels {
        4 => samples,
        3 => samples
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&[r, g, b]| [r, g, b, 255])
            .collect(),
        2 => samples
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[gray, alpha]| [gray, gray, gray, alpha])
            .collect(),
        _ => samples
            .iter()
            .flat_map(|&gray| [gray, gray, gray, 255])
            .collect(),
    };
    if rgba.len() != width * height * 4 || width == 0 || height == 0 {
        return None;
    }
    // A picture bigger than the GPU takes is thinned by whole steps.
    let step = width.max(height).div_ceil(max_side.max(1));
    if step <= 1 {
        return Some(ColorImage::from_rgba_unmultiplied([width, height], &rgba));
    }
    let (small_w, small_h) = (width / step, height / step);
    let mut small = Vec::with_capacity(small_w * small_h * 4);
    for y in 0..small_h {
        for x in 0..small_w {
            let at = ((y * step) * width + x * step) * 4;
            small.extend_from_slice(&rgba[at..at + 4]);
        }
    }
    Some(ColorImage::from_rgba_unmultiplied([small_w, small_h], &small))
}


/// `name` from Sue's config folder, as a texture.
fn load_art(ctx: &Context, name: &str) -> Option<Art> {
    let folder = sue_platform::PlatformPaths::detect().ok()?.config_dir.join("assets");
    let bytes = std::fs::read(folder.join(name)).ok()?;
    let max_side = ctx.input(|input| input.max_texture_side);
    let image = decode_png(&bytes, max_side)?;
    let aspect = image.size[0] as f32 / image.size[1] as f32;
    let texture = ctx.load_texture(format!("sue-wallpaper-{name}"), image, TextureOptions::LINEAR);
    Some(Art { texture, aspect })
}


/// The part of a picture (as 0 to 1 coordinates) that covers `target`
/// when the picture is scaled to fill it: the middle, the rest cropped.
fn cover(aspect: f32, target: Rect) -> Rect {
    let wanted = target.width() / target.height().max(1.0);
    if aspect > wanted {
        let shown = wanted / aspect;
        Rect::from_min_max(pos2((1.0 - shown) / 2.0, 0.0), pos2((1.0 + shown) / 2.0, 1.0))
    } else {
        let shown = aspect / wanted;
        Rect::from_min_max(pos2(0.0, (1.0 - shown) / 2.0), pos2(1.0, (1.0 + shown) / 2.0))
    }
}


#[derive(Default)]
struct Wallpaper {
    loaded: bool,
    picture: Option<Art>,
}

impl HubAddon<HubHost> for Wallpaper {
    fn id(&self) -> &str {
        "wallpaper"
    }

    fn title(&self) -> String {
        String::from("Wallpaper")
    }

    fn place(&self) -> AddonPlace {
        AddonPlace::Background
    }

    fn ui(&mut self, ui: &mut Ui, _cx: &mut AddonCx<'_, HubHost>) {
        if !self.loaded {
            self.loaded = true;
            self.picture = load_art(ui.ctx(), "wallpaper.png");
        }
        let Some(art) = &self.picture else {
            return;
        };
        let page = ui.max_rect();
        ui.painter()
            .image(art.id(), page, cover(art.aspect, page), Color32::WHITE);
    }
}

/// Registers the wallpaper (the `sue` build calls this).
pub fn register() {
    sue_addon::register::<HubHost>(Box::new(Wallpaper::default()));
}
