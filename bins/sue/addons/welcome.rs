//! Welcome to Sue: the Start panel of Home.
//!
//! The profile picture sits on the right and grows to the panel's full
//! height, keeping its shape. The banner fills the rest of the width,
//! cropped from the middle to cover it. "Welcome to Sue", Open and New are
//! drawn over the banner. The pictures are PNG files in Sue's config folder
//! (`~/.config/sue/assets/banner.png` and `profile.png`), read when Sue
//! starts; without them this is the plain row it always was. Delete this
//! file and the Start panel is empty.

use egui::{
    Align, Align2, Color32, ColorImage, Context, Layout, Rect, Sense, TextureHandle, TextureId,
    TextureOptions, Ui, UiBuilder, pos2, vec2,
};
use zune_core::bytestream::ZCursor;
use zune_core::colorspace::ColorSpace;
use zune_core::options::DecoderOptions;

use sue_addon::{AddonCx, AddonPlace, HubAddon, ShellButton};
use sue_wm::HubHost;
use sue_wm::icons::Icon;
use sue_wm::ui::{Density, Space, TextRole, button};

/// Text from the language database's `wm` namespace.
macro_rules! tr {
    ($($arg:tt)*) => { sue_lang::tr!("wm", $($arg)*) };
}

/// How tall the panel is when it has pictures but no room says otherwise
/// (a phone's scrolling column).
const COLUMN_HEIGHT: f32 = 160.0;
/// The tallest the panel grows.
const MAX_HEIGHT: f32 = 360.0;
/// Space between the panel's edge and the words and buttons.
const PAD: f32 = 16.0;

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

#[derive(Default)]
struct Welcome {
    loaded: bool,
    banner: Option<Art>,
    profile: Option<Art>,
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
    let texture = ctx.load_texture(format!("sue-welcome-{name}"), image, TextureOptions::LINEAR);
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

impl HubAddon<HubHost> for Welcome {
    fn id(&self) -> &str {
        "welcome"
    }

    fn title(&self) -> String {
        tr!("hub-welcome")
    }

    fn icon(&self) -> Option<Icon> {
        Some(Icon::Home)
    }

    fn place(&self) -> AddonPlace {
        AddonPlace::StartPanel
    }

    fn ui(&mut self, ui: &mut Ui, cx: &mut AddonCx<'_, HubHost>) {
        if !self.loaded {
            self.loaded = true;
            self.banner = load_art(ui.ctx(), "banner.png");
            self.profile = load_art(ui.ctx(), "profile.png");
        }
        let theme = cx.theme;
        let plain = Density::of(ui)
            .icon_button()
            .max(theme.text_size(TextRole::Display) * 1.4);
        let height = if self.banner.is_none() && self.profile.is_none() {
            plain
        } else if ui.available_height().is_finite() {
            ui.available_height().clamp(plain, MAX_HEIGHT)
        } else {
            COLUMN_HEIGHT
        };
        let (whole, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let painter = ui.painter().with_clip_rect(whole);

        // The profile, on the right: the full height, its own shape (or
        // smaller, if that would take more than half the width).
        let mut banner_right = whole.right();
        if let Some(profile) = &self.profile {
            let mut side = vec2(height * profile.aspect, height);
            let most = whole.width() / 2.0;
            if side.x > most {
                side *= most / side.x;
            }
            let rect = Rect::from_min_size(pos2(whole.right() - side.x, whole.top()), side);
            painter.image(
                profile.id(),
                rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            banner_right = rect.left();
        }

        // The banner, on the rest, cropped to fit; a veil keeps the words
        // readable on any picture.
        let strip = Rect::from_min_max(whole.min, pos2(banner_right, whole.bottom()));
        let mut words = theme.text;
        if let Some(banner) = &self.banner {
            painter.image(banner.id(), strip, cover(banner.aspect, strip), Color32::WHITE);
            painter.rect_filled(strip, 0.0, Color32::from_black_alpha(90));
            words = Color32::WHITE;
        }

        painter.text(
            pos2(strip.left() + PAD, strip.center().y),
            Align2::LEFT_CENTER,
            self.title(),
            theme.text_font(TextRole::Display),
            words,
        );

        let inner = Rect::from_min_max(
            pos2(strip.left() + PAD, strip.top()),
            pos2(strip.right() - PAD, strip.bottom()),
        );
        let mut buttons = ui.new_child(
            UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::right_to_left(Align::Center)),
        );
        buttons.spacing_mut().item_spacing.x = theme.space(Space::S4);
        let open = button("sue-hub-open", &tr!("hub-open"))
            .icon(Icon::FileOpen)
            .hint(&tr!("hub-open-hint"))
            .show(&mut buttons, theme);
        let new = button("sue-hub-new", &tr!("hub-new"))
            .primary()
            .icon(Icon::Plus)
            .hint(&tr!("hub-new-hint"))
            .show(&mut buttons, theme);

        if open.clicked() {
            cx.command("file.open");
        }
        // In reading order: New (with its menu), then Open.
        cx.shell_button(ShellButton::New, new);
        cx.shell_button(ShellButton::Open, open);
    }
}

/// Registers the Start panel (the `sue` build calls this).
pub fn register() {
    sue_addon::register::<HubHost>(Box::new(Welcome::default()));
}
