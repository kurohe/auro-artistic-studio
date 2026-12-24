//! The controls for each filter.

use super::*;

// ----- Each filter's settings ----------------------------------------------------------

/// A filter's or correction's settings.
pub(super) fn filter_params(ui: &mut Ui, filter: &mut Filter, params: &mut Params<'_>, theme: &Theme) {
    // The forms a dialog edits: Level Correction with its channels and
    // Gradient Map with stops.
    *filter = filter.upgraded();
    match filter {
        Filter::BrightnessContrast {
            brightness,
            contrast,
        } => {
            number(
                ui,
                "brightness",
                &tr!("brightness"),
                brightness,
                -1.0..=1.0,
                2,
                theme,
            );
            number(
                ui,
                "contrast",
                &tr!("contrast"),
                contrast,
                -1.0..=1.0,
                2,
                theme,
            );
        }
        Filter::HueSaturation {
            hue,
            saturation,
            luminosity,
        } => {
            number(ui, "hue", &tr!("hue"), hue, -180.0..=180.0, 0, theme);
            number(
                ui,
                "saturation",
                &tr!("saturation"),
                saturation,
                -1.0..=1.0,
                2,
                theme,
            );
            number(
                ui,
                "luminosity",
                &tr!("luminosity"),
                luminosity,
                -1.0..=1.0,
                2,
                theme,
            );
        }
        Filter::Posterize { levels } => {
            whole(ui, "levels", &tr!("filter-levels"), levels, 2..=32, theme);
        }
        Filter::Binarize { threshold } => {
            number(
                ui,
                "threshold",
                &tr!("threshold"),
                threshold,
                0.0..=1.0,
                2,
                theme,
            );
        }
        Filter::GaussianBlur { radius } => {
            size(ui, "radius", &tr!("radius"), radius, 0.5..=100.0, theme);
        }
        Filter::Mosaic { size: block } => {
            whole(ui, "block", &tr!("block-size"), block, 2..=200, theme);
        }
        Filter::MotionBlur { angle, distance } => {
            number(ui, "angle", &tr!("angle"), angle, 0.0..=360.0, 0, theme);
            number(
                ui,
                "distance",
                &tr!("distance"),
                distance,
                1.0..=200.0,
                0,
                theme,
            );
        }
        Filter::RadialBlur { angle, center } => {
            number(ui, "angle", &tr!("angle"), angle, 1.0..=90.0, 0, theme);
            center_pad(ui, center, params, theme);
        }
        Filter::ZoomBlur { amount, center } => {
            number(ui, "amount", &tr!("amount"), amount, 0.0..=1.0, 2, theme);
            center_pad(ui, center, params, theme);
        }
        Filter::Fisheye { amount } | Filter::Retro { amount } => {
            number(ui, "amount", &tr!("amount"), amount, 0.0..=1.0, 2, theme);
        }
        Filter::Pinch { amount } => {
            number(ui, "amount", &tr!("amount"), amount, -1.0..=1.0, 2, theme);
        }
        Filter::Dust { size: dust } => {
            whole(ui, "dust", &tr!("dust-size"), dust, 1..=100, theme);
        }
        Filter::LineWidth { by } => {
            number(ui, "width", &tr!("width"), by, -10.0..=10.0, 1, theme);
        }
        Filter::Wave {
            amplitude,
            wavelength,
        }
        | Filter::Ripple {
            amplitude,
            wavelength,
        } => {
            number(
                ui,
                "amplitude",
                &tr!("amplitude"),
                amplitude,
                0.0..=50.0,
                1,
                theme,
            );
            number(
                ui,
                "wavelength",
                &tr!("wavelength"),
                wavelength,
                2.0..=400.0,
                0,
                theme,
            );
        }
        Filter::Twirl { angle } => {
            number(ui, "angle", &tr!("angle"), angle, -720.0..=720.0, 0, theme);
        }
        Filter::ZigZag { amplitude, folds } => {
            number(
                ui,
                "amplitude",
                &tr!("amplitude"),
                amplitude,
                0.0..=100.0,
                1,
                theme,
            );
            number(ui, "folds", &tr!("folds"), folds, 1.0..=20.0, 1, theme);
        }
        Filter::SmartSmooth {
            strength,
            remove_noise,
        } => smart_smoothing(ui, strength, remove_noise, theme),
        Filter::Quick { strength, .. } | Filter::JpegNoise { strength } => {
            number(
                ui,
                "strength",
                &tr!("strength"),
                strength,
                0.0..=1.0,
                2,
                theme,
            );
        }
        Filter::LensBlur { radius } => {
            whole(ui, "radius", &tr!("radius"), radius, 1..=64, theme);
        }
        Filter::Crystallize { size: cell } => {
            whole(ui, "cell", &tr!("cell-size"), cell, 2..=200, theme);
        }
        Filter::Polar { inverse } => {
            let mut way = u8::from(*inverse);
            let options = [tr!("rectangular-to-polar"), tr!("polar-to-rectangular")];
            if choice(ui, "polar", &options, &mut way, theme) {
                *inverse = way == 1;
            }
        }
        Filter::Aberration { shift } => {
            number(ui, "shift", &tr!("shift"), shift, 0.0..=40.0, 1, theme);
        }
        Filter::Glow {
            radius,
            strength,
            rgb,
        } => {
            number(
                ui,
                "glow-size",
                &tr!("glow-size"),
                radius,
                1.0..=200.0,
                0,
                theme,
            );
            number(
                ui,
                "glow-strength",
                &tr!("glow-strength"),
                strength,
                0.0..=2.0,
                2,
                theme,
            );
            color(ui, "glow-color", &tr!("filter-color"), rgb, theme);
        }
        Filter::DropShadow {
            dx,
            dy,
            blur,
            opacity,
            rgb,
        } => {
            number(
                ui,
                "across",
                &tr!("shadow-across"),
                dx,
                -200.0..=200.0,
                0,
                theme,
            );
            number(
                ui,
                "down",
                &tr!("shadow-down"),
                dy,
                -200.0..=200.0,
                0,
                theme,
            );
            number(
                ui,
                "soft",
                &tr!("shadow-softness"),
                blur,
                0.0..=100.0,
                0,
                theme,
            );
            number(ui, "opacity", &tr!("opacity"), opacity, 0.0..=1.0, 2, theme);
            color(ui, "shadow-color", &tr!("filter-color"), rgb, theme);
        }
        Filter::Inflate { size: round, depth } => {
            number(
                ui,
                "inflate-size",
                &tr!("inflate-size"),
                round,
                1.0..=100.0,
                0,
                theme,
            );
            number(
                ui,
                "inflate-depth",
                &tr!("inflate-depth"),
                depth,
                0.0..=1.0,
                2,
                theme,
            );
        }
        Filter::PerlinNoise {
            scale,
            amplitude,
            attenuation,
            repetition,
            offset,
        } => {
            size(ui, "scale", &tr!("scale"), scale, 2.0..=500.0, theme);
            number(
                ui,
                "amplitude",
                &tr!("amplitude"),
                amplitude,
                0.0..=2.0,
                2,
                theme,
            );
            number(
                ui,
                "attenuation",
                &tr!("attenuation"),
                attenuation,
                0.0..=1.0,
                2,
                theme,
            );
            whole(
                ui,
                "repetition",
                &tr!("repetition"),
                repetition,
                1..=8,
                theme,
            );
            number(
                ui,
                "offset-x",
                &tr!("offset-x"),
                &mut offset[0],
                -2000.0..=2000.0,
                0,
                theme,
            );
            number(
                ui,
                "offset-y",
                &tr!("offset-y"),
                &mut offset[1],
                -2000.0..=2000.0,
                0,
                theme,
            );
        }
        Filter::Unsharp {
            radius,
            amount,
            threshold,
        } => {
            number(ui, "radius", &tr!("radius"), radius, 0.5..=50.0, 1, theme);
            number(ui, "amount", &tr!("amount"), amount, 0.0..=5.0, 2, theme);
            number(
                ui,
                "threshold",
                &tr!("threshold"),
                threshold,
                0.0..=1.0,
                2,
                theme,
            );
        }
        Filter::LineExtraction {
            sensitivity,
            black,
            smooth,
        } => {
            number(
                ui,
                "sensitivity",
                &tr!("edge-sensitivity"),
                sensitivity,
                0.0..=1.0,
                2,
                theme,
            );
            number(ui, "black", &tr!("black-area"), black, 0.0..=1.0, 2, theme);
            number(
                ui,
                "smoothing",
                &tr!("smoothing"),
                smooth,
                0.5..=8.0,
                1,
                theme,
            );
        }
        Filter::Noise { amount } => {
            number(ui, "amount", &tr!("amount"), amount, 0.0..=1.0, 2, theme);
        }
        Filter::Sharpen { amount } => {
            number(ui, "amount", &tr!("amount"), amount, 0.0..=3.0, 2, theme);
        }
        Filter::ToneCurve {
            rgb,
            red,
            green,
            blue,
            channel,
        } => {
            let channels = channel_names();
            choice(ui, "curve-channel", &channels, channel, theme);
            let curve = match channel {
                1 => red,
                2 => green,
                3 => blue,
                _ => rgb,
            };
            let side = Density::of(ui).control_height() * 6.0;
            curve_ui(ui, ("tone-curve", *channel), curve, side, theme);
        }
        Filter::ChannelLevels { sets, channel } => {
            let channels = channel_names();
            choice(ui, "levels-channel", &channels, channel, theme);
            let set = &mut sets[usize::from((*channel).min(3))];
            heading(ui, &tr!("input"), theme);
            number(
                ui,
                "in-shadow",
                &tr!("shadow"),
                &mut set[0],
                0.0..=0.99,
                2,
                theme,
            );
            number(
                ui,
                "in-gamma",
                &tr!("gamma"),
                &mut set[2],
                0.1..=10.0,
                2,
                theme,
            );
            number(
                ui,
                "in-highlight",
                &tr!("highlight"),
                &mut set[1],
                0.01..=1.0,
                2,
                theme,
            );
            heading(ui, &tr!("output"), theme);
            number(
                ui,
                "out-shadow",
                &tr!("shadow"),
                &mut set[3],
                0.0..=1.0,
                2,
                theme,
            );
            number(
                ui,
                "out-highlight",
                &tr!("highlight"),
                &mut set[4],
                0.0..=1.0,
                2,
                theme,
            );
            let reset = tr!("reset-channel");
            let response = ui::button("sue-paint-levels-reset", &reset)
                .ghost()
                .enabled(*set != LEVELS_SAME)
                .show(ui, theme);
            if response.clicked() {
                *set = LEVELS_SAME;
            }
            ui::tooltip(response, &Tip::new(&reset), theme);
        }
        Filter::ColorBalance { shifts, range } => {
            let ranges = [tr!("shadow"), tr!("midtone"), tr!("highlight")];
            choice(ui, "balance-range", &ranges, range, theme);
            let shift = &mut shifts[usize::from((*range).min(2))];
            number(
                ui,
                "cyan-red",
                &tr!("cyan-to-red"),
                &mut shift[0],
                -1.0..=1.0,
                2,
                theme,
            );
            number(
                ui,
                "magenta-green",
                &tr!("magenta-to-green"),
                &mut shift[1],
                -1.0..=1.0,
                2,
                theme,
            );
            number(
                ui,
                "yellow-blue",
                &tr!("yellow-to-blue"),
                &mut shift[2],
                -1.0..=1.0,
                2,
                theme,
            );
        }
        Filter::Gradient { map } => gradient_ui(ui, map, params, theme),
        Filter::FocusLines {
            count,
            gap,
            width,
            jitter,
            seed,
            ..
        } => {
            whole(ui, "lines", &tr!("filter-lines"), count, 8..=600, theme);
            number(ui, "gap", &tr!("clear-middle"), gap, 0.0..=0.95, 2, theme);
            size(ui, "width", &tr!("width-px"), width, 0.5..=40.0, theme);
            number(
                ui,
                "jitter",
                &tr!("length-variation"),
                jitter,
                0.0..=1.0,
                2,
                theme,
            );
            whole(ui, "seed", &tr!("scatter"), seed, 1..=999, theme);
        }
        Filter::SpeedLines {
            count,
            angle,
            width,
            jitter,
            seed,
            ..
        } => {
            whole(ui, "lines", &tr!("filter-lines"), count, 4..=600, theme);
            number(ui, "angle", &tr!("angle"), angle, -180.0..=180.0, 0, theme);
            size(ui, "width", &tr!("width-px"), width, 0.5..=40.0, theme);
            number(
                ui,
                "jitter",
                &tr!("length-variation"),
                jitter,
                0.0..=1.0,
                2,
                theme,
            );
            whole(ui, "seed", &tr!("scatter"), seed, 1..=999, theme);
        }
        Filter::Tone {
            density,
            cell,
            angle,
            ..
        } => {
            let mut percent = *density * 100.0;
            if number(
                ui,
                "density",
                &tr!("density-percent"),
                &mut percent,
                1.0..=90.0,
                0,
                theme,
            ) {
                *density = percent / 100.0;
            }
            number(
                ui,
                "cell",
                &tr!("dot-spacing-px"),
                cell,
                3.0..=60.0,
                1,
                theme,
            );
            number(ui, "angle", &tr!("angle"), angle, 0.0..=90.0, 0, theme);
        }
        Filter::CurvedSurface { amount, axis } => {
            number(ui, "amount", &tr!("amount"), amount, -1.0..=1.0, 2, theme);
            let ways = [
                tr!("curved-ball"),
                tr!("curved-across"),
                tr!("curved-up-down"),
            ];
            choice(ui, "curved-axis", &ways, axis, theme);
        }
        Filter::Artistic {
            process,
            line_width,
            simplicity,
            density,
            line_opacity,
            antialias,
            blending,
            color_blur,
            colors,
        } => {
            let ways = [
                tr!("artistic-colors-and-lines"),
                tr!("artistic-lines"),
                tr!("artistic-colors"),
            ];
            choice(ui, "artistic-process", &ways, process, theme);
            let lines = *process != 2;
            let colored = *process != 1;
            ui.add_enabled_ui(lines, |ui| {
                heading(ui, &tr!("artistic-line"), theme);
                number(
                    ui,
                    "line-width",
                    &tr!("line-thickness"),
                    line_width,
                    1.0..=10.0,
                    1,
                    theme,
                );
                number(
                    ui,
                    "simplicity",
                    &tr!("line-simplicity"),
                    simplicity,
                    0.0..=1.0,
                    2,
                    theme,
                );
                number(
                    ui,
                    "density",
                    &tr!("line-density"),
                    density,
                    0.0..=1.0,
                    2,
                    theme,
                );
                number(
                    ui,
                    "line-opacity",
                    &tr!("artistic-line-opacity"),
                    line_opacity,
                    0.0..=1.0,
                    2,
                    theme,
                );
                check(
                    ui,
                    "antialias",
                    &tr!("line-anti-aliasing"),
                    antialias,
                    theme,
                );
            });
            ui.add_enabled_ui(colored, |ui| {
                heading(ui, &tr!("artistic-color"), theme);
                number(
                    ui,
                    "blending",
                    &tr!("color-blending"),
                    blending,
                    0.0..=1.0,
                    2,
                    theme,
                );
                number(
                    ui,
                    "color-blur",
                    &tr!("color-blur"),
                    color_blur,
                    0.0..=20.0,
                    1,
                    theme,
                );
                whole(
                    ui,
                    "colors",
                    &tr!("number-of-colors"),
                    colors,
                    2..=32,
                    theme,
                );
            });
        }
        Filter::Levels { .. }
        | Filter::GradientMap { .. }
        | Filter::Invert
        | Filter::Smooth
        | Filter::Clouds { .. }
        | Filter::Recolor { .. }
        | Filter::BrightnessToOpacity { .. } => {}
    }
}

/// RGB, then red, green and blue.
pub(super) fn channel_names() -> [String; 4] {
    [tr!("rgb"), tr!("red"), tr!("green"), tr!("blue")]
}

/// Smart Smoothing: Weak, Medium or Strong, and Remove noise.
pub(super) fn smart_smoothing(ui: &mut Ui, strength: &mut f32, remove_noise: &mut bool, theme: &Theme) {
    let mut level = SMART_LEVELS
        .iter()
        .enumerate()
        .min_by(|a, b| (a.1 - *strength).abs().total_cmp(&(b.1 - *strength).abs()))
        .map_or(1, |(index, _)| index as u8);
    heading(ui, &tr!("intensity"), theme);
    let levels = [tr!("weak"), tr!("medium"), tr!("strong")];
    if choice(ui, "smart-level", &levels, &mut level, theme) {
        *strength = SMART_LEVELS[usize::from(level.min(2))];
    }
    check(
        ui,
        "remove-noise",
        &tr!("remove-noise"),
        remove_noise,
        theme,
    );
}

/// A response curve, drawn by Sue's shared curve editor.
pub(super) fn curve_ui(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    curve: &mut sue_model::Response,
    side: f32,
    theme: &Theme,
) -> bool {
    widgets::response_curve(
        ui,
        id,
        curve,
        side,
        widgets::CurveLabels {
            input: tr!("input"),
            low: "0".to_owned(),
            high: "255".to_owned(),
            output: tr!("output"),
        },
        theme,
    )
}

/// A blur's centre: the layer small, the centre marked on it; a click or
/// a drag puts it there. The numbers beside it type it.
pub(super) fn center_pad(ui: &mut Ui, center: &mut [f32; 2], params: &mut Params<'_>, theme: &Theme) {
    heading(ui, &tr!("blur-center"), theme);
    let side = Density::of(ui).control_height() * 4.0;
    ui.horizontal(|ui| {
        let (rect, response) =
            ui.allocate_exact_size(egui::Vec2::splat(side), Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        let radius = theme.radius(Radius::Sm);
        painter.rect_filled(rect, radius, theme.surface(1));
        // The layer, fitted in the pad.
        let mut picture = rect;
        if let Some((pixels, [width, height])) = params.layer
            && width > 0
            && height > 0
        {
            let fit = side / width.max(height) as f32;
            picture = Rect::from_center_size(
                rect.center(),
                egui::Vec2::from([width, height].map(|side| side as f32 * fit)),
            );
            if params.pad.0.is_empty() {
                params
                    .pad
                    .0
                    .push(small_texture(ui.ctx(), pixels, [width, height], side));
            }
            if let Some(texture) = params.pad.0.first() {
                pad_picture(&painter, texture, picture);
            }
        }
        let name = tr!("blur-center");
        if (response.clicked() || response.dragged())
            && let Some(at) = response.interact_pointer_pos()
        {
            center[0] = ((at.x - picture.left()) / picture.width().max(1.0)).clamp(0.0, 1.0);
            center[1] = ((at.y - picture.top()) / picture.height().max(1.0)).clamp(0.0, 1.0);
        }
        // The mark: a ring and a cross in the text color, over a halo of
        // the panel so it reads on any picture.
        let mark = pos2(
            picture.left() + picture.width() * center[0],
            picture.top() + picture.height() * center[1],
        );
        let (reach, span) = (theme.space(Space::S3), theme.space(Space::S5));
        let ink = theme.focus_stroke();
        let halo = egui::Stroke::new(ink.width + theme.selected_stroke().width, theme.panel);
        let ink = egui::Stroke::new(ink.width, theme.text);
        for stroke in [halo, ink] {
            painter.dot_stroke(mark, reach, stroke);
            let (across, down) = (egui::Vec2::X * span, egui::Vec2::Y * span);
            painter.line_segment([mark - across, mark + across], stroke);
            painter.line_segment([mark - down, mark + down], stroke);
        }
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
        ui::focus_ring(ui, &response, radius, theme);
        ui::tooltip(
            response,
            &Tip::new(&name).help(&tr!("blur-center-help")),
            theme,
        );
    });
    let mut across = center[0] * 100.0;
    if number(
        ui,
        "center-x",
        &tr!("center-x"),
        &mut across,
        0.0..=100.0,
        0,
        theme,
    ) {
        center[0] = across / 100.0;
    }
    let mut down = center[1] * 100.0;
    if number(
        ui,
        "center-y",
        &tr!("center-y"),
        &mut down,
        0.0..=100.0,
        0,
        theme,
    ) {
        center[1] = down / 100.0;
    }
}

/// The pad's small copy of the layer, drawn in `rect`.
pub(super) fn pad_picture(painter: &egui::Painter, texture: &egui::TextureHandle, rect: Rect) {
    painter.image(
        texture.id(),
        rect,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );
}

/// `pixels` small, over white, as a texture at most `side` points wide.
pub(super) fn small_texture(
    ctx: &egui::Context,
    pixels: &[u8],
    [width, height]: [u32; 2],
    side: f32,
) -> egui::TextureHandle {
    let scale = (side * 2.0 / width.max(height).max(1) as f32).min(1.0);
    let (tw, th) = (
        ((width as f32 * scale) as u32).max(1),
        ((height as f32 * scale) as u32).max(1),
    );
    let mut small = vec![0_u8; (tw * th * 4) as usize];
    for y in 0..th {
        for x in 0..tw {
            let (sx, sy) = (
                ((x as f32 + 0.5) / scale) as u32,
                ((y as f32 + 0.5) / scale) as u32,
            );
            let from = ((sy.min(height - 1) * width + sx.min(width - 1)) * 4) as usize;
            let to = ((y * tw + x) * 4) as usize;
            if let Some(pixel) = pixels.get(from..from + 4) {
                let a = u16::from(pixel[3]);
                for channel in 0..3 {
                    small[to + channel] =
                        ((u16::from(pixel[channel]) * a + 255 * (255 - a)) / 255) as u8;
                }
                small[to + 3] = 255;
            }
        }
    }
    ctx.load_texture(
        "sue-paint-filter-pad",
        egui::ColorImage::from_rgba_unmultiplied([tw as usize, th as usize], &small),
        egui::TextureOptions::LINEAR,
    )
}
