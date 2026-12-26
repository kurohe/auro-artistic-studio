//! The New dialog: a canvas from presets, paper sizes and units, the
//! canvas presets someone registers, and each kind of work's own
//! settings (a comic's pages and borders, an animation's output frame
//! and timeline, a moving illustration's frames).

use egui::Ui;
use sue_core::txn::SetProperty;
use sue_core::{EntityId, Preset, PresetLibrary, Properties, Value};
use sue_wm::icons::Icon;
use sue_wm::ui::{FormGrid, Space, dropdown, form_grid, icon_button, segmented, text_field};
use sue_wm::{AppletContext, Theme};

use super::canvas::anchor_ui;
use super::fill::{Reads, check, number};
use super::{Outcome, bare, label, note, tip};
use crate::doc::{self, Edit, NewPicture};
use crate::studio::SuePaint;

#[path = "draw_new_project_dialog.rs"]
mod draw_new_project_dialog;
use draw_new_project_dialog::preset_row;
use draw_new_project_dialog::canvas_ui;
use draw_new_project_dialog::moving_ui;
use draw_new_project_dialog::template_ui;
#[cfg(test)]
pub(crate) use draw_new_project_dialog::playback_line;
use draw_new_project_dialog::output_frame_ui;
use draw_new_project_dialog::timeline_ui;

/// The frame round an overflow frame: its size, the point of it the output
/// frame keeps to (0 to 8, left to right and top down) and how far it is
/// moved from there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Overflow {
    pub size: [u32; 2],
    pub anchor: u8,
    pub offset: [i32; 2],
}

/// The part of a new canvas the New dialog marks as the output frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct OutputFrame {
    pub size: [u32; 2],
    /// Top, bottom, left and right.
    pub blank: [u32; 4],
    pub title_safe: bool,
    pub overflow: Option<Overflow>,
}

impl OutputFrame {
    /// The overflow frame, or the output frame with its blank space.
    pub(crate) fn canvas_size(&self) -> [u32; 2] {
        let [top, bottom, left, right] = self.blank;
        self.overflow.map_or(
            [
                self.size[0].saturating_add(left).saturating_add(right),
                self.size[1].saturating_add(top).saturating_add(bottom),
            ],
            |overflow| overflow.size,
        )
    }

    /// Where the output frame is on the canvas: x, y, width, height.
    pub(crate) fn rect(&self) -> [i64; 4] {
        let [width, height] = self.size.map(i64::from);
        let [x, y] = self.overflow.map_or(
            [i64::from(self.blank[2]), i64::from(self.blank[0])],
            |overflow| {
                let [outer_width, outer_height] = overflow.size.map(i64::from);
                [
                    (outer_width - width) * i64::from(overflow.anchor % 3) / 2
                        + i64::from(overflow.offset[0]),
                    (outer_height - height) * i64::from(overflow.anchor / 3) / 2
                        + i64::from(overflow.offset[1]),
                ]
            },
        );
        [x, y, width, height]
    }
}

/// A length unit of the New dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unit {
    Px,
    Cm,
    Mm,
    In,
    /// Points, 72 to the inch, as Clip Studio Paint's New offers them.
    Pt,
}

impl Unit {
    const ALL: [Self; 5] = [Self::Px, Self::Cm, Self::Mm, Self::In, Self::Pt];

    fn label(self) -> &'static str {
        match self {
            Self::Px => "px",
            Self::Cm => "cm",
            Self::Mm => "mm",
            Self::In => "in",
            Self::Pt => "pt",
        }
    }

    /// Units per inch (pixels per inch for `Px` come from the resolution).
    fn per_inch(self, dpi: f64) -> f64 {
        match self {
            Self::Px => dpi,
            Self::Cm => 2.54,
            Self::Mm => 25.4,
            Self::In => 1.0,
            Self::Pt => 72.0,
        }
    }

    /// The unit named `label`.
    fn from_label(label: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|unit| unit.label() == label)
    }
}

/// Paper sizes of the size list: name, pixels and resolution.
pub(crate) const SIZES: [(&str, u32, u32, f64); 11] = [
    ("Custom", 0, 0, 0.0),
    ("A4", 2894, 4093, 350.0),
    ("A5", 2039, 2894, 350.0),
    ("B5", 2508, 3541, 350.0),
    ("US Letter", 2550, 3300, 300.0),
    ("Postcard", 1378, 2039, 350.0),
    ("HD 1280 x 720", 1280, 720, 72.0),
    ("Full HD 1920 x 1080", 1920, 1080, 72.0),
    ("4K 3840 x 2160", 3840, 2160, 72.0),
    ("Square 2048", 2048, 2048, 72.0),
    ("Icon 512", 512, 512, 72.0),
];

/// The operator new-canvas presets belong to.
pub(crate) const NEW_PRESET_TARGET: &str = "paint.new";

/// The built-in new-canvas presets, as backbone presets any feature can
/// read.
pub(crate) fn new_presets() -> PresetLibrary {
    let mut library = PresetLibrary::new();
    for (name, width, height, dpi, paper) in [
        (tr!("illustration"), 1600_i64, 1200_i64, 72.0, true),
        (tr!("print-a4-350-dpi"), 2894, 4093, 350.0, true),
        (tr!("screen-full-hd"), 1920, 1080, 72.0, true),
        (tr!("square-post"), 2048, 2048, 72.0, true),
        (tr!("transparent-sprite"), 512, 512, 72.0, false),
        (tr!("webtoon-800-x-12800"), 800, 12800, 72.0, true),
    ] {
        library.add(Preset::new(
            name,
            NEW_PRESET_TARGET,
            Properties::new()
                .with("width", width)
                .with("height", height)
                .with("dpi", dpi)
                .with("paper", paper),
        ));
    }
    library
}

/// One of the animation presets of New: an output frame, its resolution,
/// the blank space round it and the frame rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AnimationPreset {
    pub size: [u32; 2],
    pub dpi: u32,
    /// Blank space round the frame: a tenth of each side, or none.
    pub blank: bool,
    pub fps: u32,
}

impl AnimationPreset {
    /// What the list shows.
    pub(crate) fn name(&self) -> String {
        let [width, height] = self.size;
        if self.blank {
            tr!(
                "animation-preset-blank",
                width = width.to_string(),
                height = height.to_string(),
                dpi = self.dpi.to_string()
            )
        } else {
            tr!(
                "animation-preset-plain",
                width = width.to_string(),
                height = height.to_string(),
                dpi = self.dpi.to_string()
            )
        }
    }

    /// The blank space round the frame: top, bottom, left, right.
    pub(crate) fn blank_space(&self) -> [u32; 4] {
        if self.blank {
            let [width, height] = self.size;
            [height / 10, height / 10, width / 10, width / 10]
        } else {
            [0; 4]
        }
    }
}

/// The animation presets of New, as Clip Studio Paint lists them: three
/// screen sizes with blank space round the frame for camera work, and
/// two for phones and posts without.
pub(crate) fn animation_presets() -> [AnimationPreset; 5] {
    let preset = |width, height, dpi, blank, fps| AnimationPreset {
        size: [width, height],
        dpi,
        blank,
        fps,
    };
    [
        preset(720, 540, 144, true, 24),
        preset(1280, 720, 144, true, 24),
        preset(1920, 1080, 192, true, 24),
        preset(1080, 1920, 72, false, 30),
        preset(1080, 1080, 72, false, 30),
    ]
}

/// What a new work is (the New dialog's Project row).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Project {
    /// One picture.
    #[default]
    Illustration,
    /// One tall picture to scroll down (Webtoon).
    Webtoon,
    /// A story of pages.
    Comic,
    /// A story of pages sized for a printed fanzine.
    Fanzine,
    /// A story of pages with every comic setting shown.
    ComicAll,
    /// A picture with a timeline.
    Animation,
}

impl Project {
    /// Every project, in the order of Clip Studio Paint's Project row.
    pub(crate) const ALL: [Self; 6] = [
        Self::Illustration,
        Self::Webtoon,
        Self::Comic,
        Self::Fanzine,
        Self::ComicAll,
        Self::Animation,
    ];

    pub(crate) fn icon(self) -> Icon {
        match self {
            Self::Illustration => Icon::DocIllustration,
            Self::Webtoon => Icon::DocWebtoon,
            Self::Comic => Icon::DocComic,
            Self::Fanzine => Icon::DocPrintBook,
            Self::ComicAll => Icon::DocComicSettings,
            Self::Animation => Icon::DocAnimation,
        }
    }

    pub(crate) fn label(self) -> String {
        match self {
            Self::Illustration => tr!("illustration"),
            Self::Webtoon => tr!("webtoon"),
            Self::Comic => tr!("comic"),
            Self::Fanzine => tr!("printing-of-fanzine"),
            Self::ComicAll => tr!("show-all-comic-settings"),
            Self::Animation => tr!("animation"),
        }
    }

    /// A story of pages.
    pub(crate) fn is_comic(self) -> bool {
        matches!(self, Self::Comic | Self::Fanzine | Self::ComicAll)
    }

    /// The name a preset keeps it under.
    fn key(self) -> &'static str {
        match self {
            Self::Illustration => "illustration",
            Self::Webtoon => "webtoon",
            Self::Comic => "comic",
            Self::Fanzine => "fanzine",
            Self::ComicAll => "comic_all",
            Self::Animation => "animation",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|project| project.key() == key)
    }
}

/// The basic expression color of a new work: what its layers show as.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Expression {
    #[default]
    Color,
    Gray,
    Monochrome,
}

impl Expression {
    pub(crate) const ALL: [Self; 3] = [Self::Color, Self::Gray, Self::Monochrome];

    /// Its index in `crate::effects::EXPRESSIONS`, as layers store it.
    pub(crate) fn index(self) -> u8 {
        match self {
            Self::Color => 0,
            Self::Gray => 1,
            Self::Monochrome => 2,
        }
    }

    fn from_index(index: u8) -> Self {
        Self::ALL
            .into_iter()
            .find(|expression| expression.index() == index)
            .unwrap_or_default()
    }

    fn label(self) -> String {
        match self {
            Self::Color => tr!("color-2"),
            Self::Gray => tr!("gray"),
            Self::Monochrome => tr!("monochrome"),
        }
    }
}

/// How the length of an animation is shown and typed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum TimeUnit {
    /// A count of frames, the first numbered 1.
    #[default]
    Frames,
    /// Seconds and the frames past the last whole second.
    SecondsFrames,
}

/// The picture's property that holds its basic expression color
/// (`Int`, an index of `crate::effects::EXPRESSIONS`): layers made in it
/// later start with it.
pub(crate) const BASIC_EXPRESSION: &str = "paint.expression";
/// Whether a monochrome work draws black (`Bool`).
pub(crate) const MONO_BLACK: &str = "paint.mono.black";
/// Whether a monochrome work draws white (`Bool`).
pub(crate) const MONO_WHITE: &str = "paint.mono.white";
/// The tone frequency a monochrome work's tones start with, in lines an
/// inch (`Float`).
pub(crate) const TONE_FREQUENCY: &str = "paint.tone.frequency";

/// The New dialog's fields.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct NewDialog {
    pub project: Project,
    /// Frames of an animation (its playback time).
    pub frames: u32,
    /// Frames a second of an animation.
    pub fps: u32,
    pub name: String,
    /// The canvas, or for an animation the output frame.
    pub width: u32,
    pub height: u32,
    pub dpi: f64,
    pub unit: Unit,
    pub paper: bool,
    pub paper_color: [u8; 3],
    pub size: usize,
    pub preset: Option<String>,
    /// Record timelapse from the start.
    pub timelapse: bool,
    /// Presets made with Register preset.
    pub own: Vec<CanvasPreset>,
    /// Register (true) or Delete (false) the preset shown, once the
    /// dialog can keep it.
    pub preset_action: Option<bool>,
    /// The basic expression color.
    pub expression: Expression,
    /// A monochrome work draws black, white, or both.
    pub mono_black: bool,
    pub mono_white: bool,
    /// The tone frequency of a monochrome work, in lines an inch.
    pub frequency: f64,
    /// An illustration that moves: it gets a timeline.
    pub moving: bool,
    /// An animation's blank space round the output frame: top, bottom,
    /// left, right, in pixels.
    pub blank: [u32; 4],
    /// Show the title-safe area.
    pub title_safe: bool,
    /// The overflow frame, when on: its size and the point of it the
    /// output frame keeps to.
    pub overflow: Option<([u32; 2], u8)>,
    /// How far the output frame is moved from that point, in pixels:
    /// right and down.
    pub overflow_offset: [i32; 2],
    /// The timeline's name, scene, shot and division line.
    pub timeline: String,
    pub scene: u32,
    pub shot: u32,
    pub division: u32,
    pub time_unit: TimeUnit,
    /// Start from a template: its layers go onto the new canvas.
    pub template: bool,
    /// Which of `templates` is chosen.
    pub template_pick: usize,
    /// Every template, by library key and name, as the dialog shows them.
    pub templates: Vec<(String, String)>,
}

/// A canvas preset someone registered in the New dialog: its size,
/// resolution and paper, and what else the dialog held when it was
/// registered (the kind of work, the unit, the expression color, an
/// animation's frame and timeline, a comic's pages).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CanvasPreset {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub dpi: f64,
    pub paper: bool,
    /// The rest, as `key=value` pairs in the order they were kept.
    pub more: Vec<(String, String)>,
}

impl CanvasPreset {
    /// One line: name, width, height, dpi and paper, tab separated, then
    /// a `key=value` field for each of the rest. A line from an older
    /// Sue has the first five only and reads the same.
    pub(crate) fn to_line(&self) -> String {
        let mut line = format!(
            "{}\t{}\t{}\t{}\t{}",
            self.name.replace(['\t', '\n'], " "),
            self.width,
            self.height,
            self.dpi,
            u8::from(self.paper)
        );
        for (key, value) in &self.more {
            line.push('\t');
            line.push_str(&format!(
                "{}={}",
                key.replace(['\t', '\n', '='], " "),
                value.replace(['\t', '\n'], " ")
            ));
        }
        line.push('\n');
        line
    }

    /// A preset read back from [`Self::to_line`].
    pub(crate) fn from_line(line: &str) -> Option<Self> {
        let mut parts = line.split('\t');
        let name = parts.next()?.trim().to_owned();
        let width = parts.next()?.trim().parse().ok()?;
        let height = parts.next()?.trim().parse().ok()?;
        let dpi = parts.next()?.trim().parse().ok()?;
        let paper = parts.next()?.trim() == "1";
        let more = parts
            .filter_map(|part| {
                let (key, value) = part.split_once('=')?;
                Some((key.trim().to_owned(), value.trim().to_owned()))
            })
            .collect();
        (!name.is_empty()).then_some(Self {
            name,
            width,
            height,
            dpi,
            paper,
            more,
        })
    }

    /// As a backbone preset for the New dialog: every field a value.
    pub(crate) fn preset(&self) -> Preset {
        let mut values = Properties::new()
            .with("width", i64::from(self.width))
            .with("height", i64::from(self.height))
            .with("dpi", self.dpi)
            .with("paper", self.paper);
        for (key, value) in &self.more {
            values = values.with(key.as_str(), value.clone());
        }
        Preset::new(self.name.clone(), NEW_PRESET_TARGET, values)
    }
}

impl NewDialog {
    /// Chooses `project`, with the canvas Clip Studio Paint starts it at.
    pub(crate) fn choose(&mut self, project: Project) {
        if project == self.project {
            return;
        }
        self.project = project;
        self.preset = None;
        self.size = 0;
        let (width, height, dpi, name) = match project {
            Project::Illustration => (1600, 1200, 72.0, tr!("illustration")),
            Project::Webtoon => (690, 20_000, 350.0, tr!("webtoon")),
            // B5 and A5 at 600 and 350 dots an inch.
            Project::Comic | Project::ComicAll => (4299, 6070, 600.0, tr!("comic")),
            Project::Fanzine => (2039, 2894, 350.0, tr!("comic")),
            Project::Animation => (1920, 1080, 72.0, tr!("animation")),
        };
        self.width = width;
        self.height = height;
        self.dpi = dpi;
        self.name = name;
        if project == Project::Animation {
            // The 1920 x 1080 preset with blank space, as an animation
            // starts in Clip Studio Paint, five seconds long.
            self.apply_animation(&animation_presets()[2]);
            self.frames = self.fps * 5;
        } else {
            self.blank = [0; 4];
            self.overflow = None;
        }
    }

    pub(crate) fn new(spec: &NewPicture) -> Self {
        Self {
            project: Project::Illustration,
            frames: 24,
            fps: 24,
            name: spec.name.clone(),
            width: spec.width,
            height: spec.height,
            dpi: spec.dpi,
            unit: Unit::Px,
            paper: spec.paper.is_some(),
            paper_color: spec
                .paper
                .map_or([255, 255, 255], |color| crate::color::bytes(color.rgb)),
            size: 0,
            preset: None,
            timelapse: false,
            own: Vec::new(),
            preset_action: None,
            expression: Expression::Color,
            mono_black: true,
            mono_white: true,
            frequency: 60.0,
            moving: false,
            blank: [0; 4],
            title_safe: false,
            overflow: None,
            overflow_offset: [0, 0],
            timeline: tr!("timeline-1"),
            scene: 1,
            shot: 1,
            division: 6,
            time_unit: TimeUnit::Frames,
            template: false,
            template_pick: 0,
            templates: Vec::new(),
        }
    }

    /// The size of the canvas: an animation's output frame with its blank
    /// space (or its overflow frame), else the size typed.
    pub(crate) fn canvas_size(&self) -> [u32; 2] {
        match self.output_frame() {
            Some(frame) => frame.canvas_size(),
            None => [self.width, self.height],
        }
    }

    /// An animation's output frame, as its timeline keeps it.
    pub(crate) fn output_frame(&self) -> Option<OutputFrame> {
        (self.project == Project::Animation).then(|| OutputFrame {
            size: [self.width, self.height],
            blank: self.blank,
            title_safe: self.title_safe,
            overflow: self.overflow.map(|(size, anchor)| Overflow {
                size,
                anchor,
                offset: self.overflow_offset,
            }),
        })
    }

    pub(crate) fn spec(&self) -> NewPicture {
        let [width, height] = self.canvas_size();
        NewPicture {
            name: if self.name.trim().is_empty() {
                tr!("illustration")
            } else {
                self.name.trim().to_owned()
            },
            width: width.clamp(1, doc::MAX_SIDE),
            height: height.clamp(1, doc::MAX_SIDE),
            dpi: self.dpi,
            // A new canvas is clear: no paper, whatever an old preset held.
            paper: None,
            timelapse: self.timelapse,
        }
    }

    /// Picks an animation preset: its frame, resolution, blank space and
    /// frame rate.
    pub(crate) fn apply_animation(&mut self, preset: &AnimationPreset) {
        [self.width, self.height] = preset.size;
        self.dpi = f64::from(preset.dpi);
        self.blank = preset.blank_space();
        self.fps = preset.fps;
        self.overflow = None;
        self.preset = Some(preset.name());
        self.size = 0;
    }

    pub(crate) fn apply_preset(&mut self, preset: &Preset) {
        let int = |key| {
            preset
                .values
                .get(key)
                .and_then(Value::as_i64)
                .and_then(|value| u32::try_from(value).ok())
        };
        let text = |key| preset.values.get(key).and_then(Value::as_str);
        // A preset kept with its kind of work brings it back first, so
        // the rest lands on the right fields.
        if let Some(project) = text("project").and_then(Project::from_key) {
            self.choose(project);
        }
        if let Some(width) = int("width") {
            self.width = width;
        }
        if let Some(height) = int("height") {
            self.height = height;
        }
        if let Some(dpi) = preset.values.f64("dpi") {
            self.dpi = dpi;
        }
        if let Some(paper) = preset.values.get("paper").and_then(Value::as_bool) {
            self.paper = paper;
        }
        let number = |key| text(key).and_then(|value| value.parse::<u32>().ok());
        if let Some(unit) = text("unit").and_then(Unit::from_label) {
            self.unit = unit;
        }
        if let Some(expression) = number("expression") {
            self.expression = Expression::from_index(expression.min(2) as u8);
        }
        if let Some(fps) = number("fps") {
            self.fps = fps.clamp(1, 120);
        }
        if let Some(frames) = number("frames") {
            self.frames = frames.max(1);
        }
        if let Some(blank) = text("blank") {
            let values: Vec<u32> = blank.split(',').filter_map(|v| v.parse().ok()).collect();
            if let [top, bottom, left, right] = values.as_slice() {
                self.blank = [*top, *bottom, *left, *right];
            }
        }
        if let Some(moving) = text("moving") {
            self.moving = moving == "1";
        }
        if let Some(color) = text("paper_color")
            .and_then(|hex| u32::from_str_radix(hex.trim_start_matches('#'), 16).ok())
        {
            let [_, r, g, b] = color.to_be_bytes();
            self.paper_color = [r, g, b];
        }
        if let Some(timelapse) = text("timelapse") {
            self.timelapse = timelapse == "1";
        }
        self.preset = Some(preset.name.clone());
        self.size = 0;
    }

    /// The preset Register preset keeps: the size, resolution and paper,
    /// and the rest of what the dialog holds now.
    pub(crate) fn to_preset(&self, name: String) -> CanvasPreset {
        let mut more = vec![
            ("project".to_owned(), self.project.key().to_owned()),
            ("unit".to_owned(), self.unit.label().to_owned()),
            ("expression".to_owned(), self.expression.index().to_string()),
        ];
        if self.project == Project::Animation || self.moving {
            more.push(("fps".to_owned(), self.fps.to_string()));
            more.push(("frames".to_owned(), self.frames.to_string()));
        }
        if self.project == Project::Animation {
            let [top, bottom, left, right] = self.blank;
            more.push(("blank".to_owned(), format!("{top},{bottom},{left},{right}")));
        }
        if self.moving {
            more.push(("moving".to_owned(), "1".to_owned()));
        }
        // Tip 45: the paper color and Record timelapse are kept too.
        let [r, g, b] = self.paper_color;
        more.push(("paper_color".to_owned(), format!("#{r:02x}{g:02x}{b:02x}")));
        more.push(("timelapse".to_owned(), u8::from(self.timelapse).to_string()));
        CanvasPreset {
            name,
            width: self.width,
            height: self.height,
            dpi: self.dpi,
            paper: self.paper,
            more,
        }
    }
}

impl SuePaint {
    /// Register preset (or, with `register` false, Delete preset) in the
    /// New dialog: what the dialog holds kept by name for next time.
    pub(super) fn canvas_preset(
        &mut self,
        cx: &mut AppletContext<'_>,
        new: &mut NewDialog,
        register: bool,
    ) {
        if register {
            let taken = |name: &str| {
                self.canvas_presets.iter().any(|preset| preset.name == name)
                    || new_presets().get(NEW_PRESET_TARGET, name).is_some()
            };
            let name = (1..)
                .map(|number| {
                    tr!(
                        "canvas-preset-name",
                        width = new.width.to_string(),
                        height = new.height.to_string(),
                        number = number
                    )
                })
                .find(|name| !taken(name))
                .unwrap_or_default();
            self.canvas_presets.push(new.to_preset(name.clone()));
            new.preset = Some(name);
        } else if let Some(name) = new.preset.take() {
            self.canvas_presets.retain(|preset| preset.name != name);
        }
        new.own.clone_from(&self.canvas_presets);
        self.save_extras(cx);
    }
}

/// A length in pixels, edited in `unit`. Returns `true` if it changed.
fn length_field(
    ui: &mut Ui,
    salt: &str,
    pixels: &mut u32,
    unit: Unit,
    dpi: f64,
    name: &str,
    theme: &Theme,
) -> bool {
    let per_inch = unit.per_inch(dpi);
    let suffix = format!(" {}", unit.label());
    let mut value = if unit == Unit::Px {
        f64::from(*pixels)
    } else {
        f64::from(*pixels) / dpi.max(1.0) * per_inch
    };
    let reads = Reads {
        range: 0.0..=f64::from(doc::MAX_SIDE),
        decimals: if unit == Unit::Px { 0 } else { 2 },
        suffix: &suffix,
    };
    if !number(ui, salt, &mut value, &reads, name, theme) {
        return false;
    }
    let typed = if unit == Unit::Px {
        value
    } else {
        value / per_inch * dpi
    };
    *pixels = (typed.round() as u32).clamp(1, doc::MAX_SIDE);
    true
}

/// A whole number in a form row. Returns whether it changed.
fn count_field(
    ui: &mut Ui,
    salt: &str,
    value: &mut u32,
    range: std::ops::RangeInclusive<u32>,
    suffix: &str,
    name: &str,
    theme: &Theme,
) -> bool {
    let mut typed = f64::from(*value);
    let reads = Reads {
        range: f64::from(*range.start())..=f64::from(*range.end()),
        decimals: 0,
        suffix,
    };
    if number(ui, salt, &mut typed, &reads, name, theme) {
        *value = typed.round() as u32;
        return true;
    }
    false
}

/// The Project row: one button per kind of work, the chosen one held.
fn project_row(ui: &mut Ui, new: &mut NewDialog, theme: &Theme) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = theme.space(Space::S1);
        for project in Project::ALL {
            let name = project.label();
            let response = icon_button(
                ("sue-paint-new-project", project.key()),
                project.icon(),
                &name,
            )
            .selected(new.project == project)
            .show(ui, theme);
            if response.clicked() {
                new.choose(project);
            }
        }
        // The kind of work chosen, in words: the icons alone do not say.
        ui.add_space(theme.space(Space::S2));
        label(ui, &new.project.label(), theme);
    });
}

/// The New dialog's body, laid out as Clip Studio Paint's: the Project
/// row, the file name and preset, the Canvas, then the project's own
/// settings and Record timelapse at the bottom. OK, Cancel and Register
/// preset are in the footer.
pub(super) fn new_ui(ui: &mut Ui, new: &mut NewDialog, theme: &Theme) -> Outcome {
    let animation = new.project == Project::Animation;
    form_grid(ui, "sue-paint-new-top", theme, |form| {
        form.row(&bare(tr!("project")), |ui| project_row(ui, new, theme));
        let name = bare(tr!("file-name"));
        form.row(&name, |ui| {
            let response = text_field("sue-paint-new-name", &mut new.name)
                .label(&name)
                .show(ui, theme);
            tip(response, &name, "", theme);
        });
        form.row(&bare(tr!("preset")), |ui| preset_row(ui, new, theme));
    });
    if animation {
        ui.columns(2, |columns| {
            output_frame_ui(&mut columns[0], new, theme);
            timeline_ui(&mut columns[1], new, theme);
        });
    } else {
        // One form for the canvas and the project's own settings, so
        // their controls stand in one column.
        form_grid(ui, "sue-paint-new-canvas", theme, |form| {
            canvas_ui(form, new, theme);
            moving_ui(form, new, theme);
            template_ui(form, new, theme);
        });
    }
    let [width, height] = new.canvas_size();
    note(
        ui,
        &tr!(
            "x-px-mb-per-layer",
            width = width,
            height = height,
            value = sue_lang::number(f64::from(width) * f64::from(height) * 4.0 / 1_048_576.0, 1)
        ),
        theme,
    );
    form_grid(ui, "sue-paint-new-timelapse", theme, |form| {
        form.wide(|ui| {
            let name = bare(tr!("record-timelapse"));
            check(
                ui,
                "sue-paint-new-timelapse",
                &mut new.timelapse,
                &name,
                "",
                theme,
            );
        });
    });
    Outcome::Open
}

/// How much of the output frame the title-safe area takes, per side.
const TITLE_SAFE: f32 = 0.8;

#[cfg(test)]
#[path = "test_new.rs"]
mod tests;
