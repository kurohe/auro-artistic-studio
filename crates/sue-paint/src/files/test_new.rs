use super::*;

#[test]
fn presets_and_paper_sizes_fill_the_dialog() {
    let library = new_presets();
    let mut dialog = NewDialog::new(&NewPicture::default());
    assert_eq!(dialog.spec(), NewPicture::default());
    let sprite = library
        .get(NEW_PRESET_TARGET, "Transparent Sprite")
        .unwrap();
    dialog.apply_preset(sprite);
    let spec = dialog.spec();
    assert_eq!((spec.width, spec.height, spec.paper), (512, 512, None));
    assert!(library.for_target(NEW_PRESET_TARGET).count() >= 5);
    for (name, width, height, dpi) in SIZES.iter().skip(1) {
        assert!(*width > 0 && *height > 0 && *dpi > 0.0, "{name}");
    }
    // A4 at 350 dpi is 210 mm wide.
    let a4 = SIZES[1];
    let mm = f64::from(a4.1) / a4.3 * Unit::Mm.per_inch(a4.3);
    assert!((mm - 210.0).abs() < 0.5, "{mm}");
    dialog.name = "  ".to_owned();
    assert_eq!(dialog.spec().name, "Illustration");
}

#[test]
fn a_preset_keeps_the_paper_color_and_timelapse() {
    let mut new = NewDialog::new(&NewPicture::default());
    new.paper_color = [250, 240, 200];
    new.timelapse = true;
    let kept = CanvasPreset::from_line(&new.to_preset("Warm".to_owned()).to_line()).unwrap();
    let mut back = NewDialog::new(&NewPicture::default());
    back.apply_preset(&kept.preset());
    assert_eq!(back.paper_color, [250, 240, 200]);
    assert!(back.timelapse);
}

#[test]
fn points_are_a_unit_of_new_at_72_to_the_inch() {
    assert_eq!(Unit::from_label("pt"), Some(Unit::Pt));
    // An inch at 350 dpi is 350 pixels and 72 points.
    let pixels = 350.0;
    let points = pixels / 350.0 * Unit::Pt.per_inch(350.0);
    assert!((points - 72.0).abs() < 1e-9);
}

#[test]
fn registered_canvas_presets_keep_as_lines() {
    let preset = CanvasPreset {
        name: "Poster	wide".to_owned(),
        width: 3000,
        height: 2000,
        dpi: 300.0,
        paper: false,
        more: Vec::new(),
    };
    let back = CanvasPreset::from_line(preset.to_line().trim_end()).unwrap();
    assert_eq!(back.name, "Poster wide");
    assert_eq!(
        (back.width, back.height, back.dpi, back.paper),
        (3000, 2000, 300.0, false)
    );
    let mut new = NewDialog::new(&NewPicture::default());
    new.apply_preset(&back.preset());
    assert_eq!((new.width, new.height, new.paper), (3000, 2000, false));
    assert_eq!(CanvasPreset::from_line("no tabs here"), None);
    // A line an older Sue wrote reads the same.
    let old = CanvasPreset::from_line("Old\t640\t480\t72\t1").unwrap();
    assert_eq!((old.width, old.more.len()), (640, 0));
}

#[test]
fn a_preset_keeps_the_kind_of_work_and_its_settings() {
    let mut new = NewDialog::new(&NewPicture::default());
    new.choose(Project::Animation);
    new.unit = Unit::Mm;
    new.expression = Expression::Gray;
    new.fps = 12;
    new.frames = 48;
    let line = new.to_preset("Cut".to_owned()).to_line();
    let preset = CanvasPreset::from_line(line.trim_end()).unwrap().preset();
    let mut back = NewDialog::new(&NewPicture::default());
    back.apply_preset(&preset);
    assert_eq!(back.project, Project::Animation);
    assert_eq!(back.unit, Unit::Mm);
    assert_eq!(back.expression, Expression::Gray);
    assert_eq!((back.fps, back.frames), (12, 48));
    assert_eq!(back.blank, [108, 108, 192, 192]);
    assert_eq!(back.canvas_size(), [2304, 1296]);
}

#[test]
fn the_animation_presets_carry_dpi_blank_space_and_frame_rate() {
    let presets = animation_presets();
    assert_eq!(presets.len(), 5);
    let mut new = NewDialog::new(&NewPicture::default());
    new.choose(Project::Animation);
    // The 1920 x 1080 one at 192 dpi gives a 2304 x 1296 canvas.
    new.apply_animation(&presets[2]);
    assert_eq!(new.dpi, 192.0);
    assert_eq!(new.blank, [108, 108, 192, 192]);
    assert_eq!(new.spec().width, 2304);
    assert_eq!(new.spec().height, 1296);
    assert_eq!(new.fps, 24);
    assert_eq!(new.preset.as_deref(), Some(presets[2].name().as_str()));
    // The square one has no blank space and plays at 30.
    new.apply_animation(&presets[4]);
    assert_eq!(new.canvas_size(), [1080, 1080]);
    assert_eq!(new.fps, 30);
    // An overflow frame sets the canvas instead.
    new.overflow = Some(([1500, 1200], 4));
    assert_eq!(new.canvas_size(), [1500, 1200]);
    assert_eq!(new.output_frame().unwrap().rect(), [210, 60, 1080, 1080]);
    // Offset Y moves the output frame down from its reference point.
    new.overflow_offset = [0, 8];
    assert_eq!(new.output_frame().unwrap().rect(), [210, 68, 1080, 1080]);
}

#[test]
fn the_playback_time_reads_in_seconds_and_frames() {
    assert_eq!(playback_line(120, 24), "5 s 0 f (120 frames)");
    assert_eq!(playback_line(30, 24), "1 s 6 f (30 frames)");
}
