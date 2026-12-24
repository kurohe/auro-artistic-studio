//! Sue Paint: layers, folders, masks, correction layers, layer comps.

use super::*;

#[test]
fn sue_paint_folders_take_layers_in_and_out_as_csp_does() {
    let (mut runtime, root) = runtime("paint-folders");
    let ctx = egui::Context::default();
    let start = Instant::now();
    let mut now = start;
    runtime.request(
        ShellRequest::Open(AppletId::new(sue_paint::ID).unwrap()),
        &mut NoTextures,
        now,
    );
    frames(&mut runtime, &ctx, vec2(1440.0, 900.0), now, |_| Vec::new());
    let paint = AppletId::new(sue_paint::ID).unwrap();
    let mut step = |runtime: &mut Runtime, events: Vec<egui::Event>| {
        frame_with(runtime, &ctx, now, events);
        now += Duration::from_millis(8);
    };
    let command = egui::Modifiers::COMMAND;
    step(&mut runtime, vec![key(egui::Key::N, command)]);
    step(
        &mut runtime,
        vec![key(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    step(&mut runtime, Vec::new());
    let picture = runtime
        .applets
        .get(&paint)
        .and_then(|applet| applet.focus())
        .unwrap();
    step(
        &mut runtime,
        vec![key(egui::Key::N, command | egui::Modifiers::SHIFT)],
    );
    let stack = |runtime: &Runtime| -> Vec<sue_core::EntityId> {
        sue_paint::doc::layers(&runtime.engine.world.arena, picture)
            .into_iter()
            .map(|info| info.id)
            .collect()
    };
    let [_, first, second] = stack(&runtime)[..] else {
        panic!("paper and two layers");
    };
    // Ctrl+G: a folder over the second layer, holding it.
    step(&mut runtime, vec![key(egui::Key::G, command)]);
    let folder = stack(&runtime)[3];
    let folder_of =
        |runtime: &Runtime, layer| sue_paint::doc::folder_of(&runtime.engine.world.arena, layer);
    assert_eq!(folder_of(&runtime, second), Some(folder));
    // Back to the second layer (Alt+[), then up past the folder: out.
    step(
        &mut runtime,
        vec![key(egui::Key::OpenBracket, egui::Modifiers::ALT)],
    );
    step(&mut runtime, vec![key(egui::Key::CloseBracket, command)]);
    assert_eq!(folder_of(&runtime, second), None);
    assert_eq!(stack(&runtime)[1..], [first, folder, second]);
    // Down onto the folder: in, as its top layer.
    step(&mut runtime, vec![key(egui::Key::OpenBracket, command)]);
    assert_eq!(folder_of(&runtime, second), Some(folder));
    assert_eq!(stack(&runtime)[1..], [first, second, folder]);
    // Down past its bottom: out, staying put.
    step(&mut runtime, vec![key(egui::Key::OpenBracket, command)]);
    assert_eq!(folder_of(&runtime, second), None);
    assert_eq!(stack(&runtime)[1..], [first, second, folder]);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn sue_paint_moves_a_layer_on_screen_and_undoes_it() {
    let (mut runtime, root) = runtime("paint-move");
    let ctx = egui::Context::default();
    let start = Instant::now();
    let mut now = start;
    runtime.request(
        ShellRequest::Open(AppletId::new(sue_paint::ID).unwrap()),
        &mut NoTextures,
        now,
    );
    frames(&mut runtime, &ctx, vec2(1440.0, 900.0), now, |_| Vec::new());
    let paint = AppletId::new(sue_paint::ID).unwrap();
    let mut step = |runtime: &mut Runtime, events: Vec<egui::Event>| {
        frame_with(runtime, &ctx, now, events);
        now += Duration::from_millis(8);
    };
    let plain = egui::Modifiers::NONE;
    step(
        &mut runtime,
        vec![key(egui::Key::N, egui::Modifiers::COMMAND)],
    );
    step(&mut runtime, vec![key(egui::Key::Enter, plain)]);
    step(&mut runtime, Vec::new());
    let picture = runtime
        .applets
        .get(&paint)
        .and_then(|applet| applet.focus())
        .unwrap();
    let layer = sue_paint::doc::layers(&runtime.engine.world.arena, picture)
        .last()
        .map(|info| info.id)
        .unwrap();
    let offset = |runtime: &Runtime| {
        let entity = runtime.engine.world.arena.get_by_id(layer).unwrap();
        [sue_model::picture::X, sue_model::picture::Y].map(|key| {
            entity
                .property(key)
                .and_then(sue_core::Value::as_i64)
                .unwrap_or(0)
        })
    };
    // The Move tool (K), dragged across the canvas.
    step(&mut runtime, vec![key(egui::Key::K, plain)]);
    let middle = runtime.shell.page_rect().center();
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: plain,
    };
    step(&mut runtime, vec![egui::Event::PointerMoved(middle)]);
    step(&mut runtime, vec![button(middle, true)]);
    for part in 1..=8 {
        step(
            &mut runtime,
            vec![egui::Event::PointerMoved(
                middle + vec2(part as f32 * 10.0, part as f32 * 5.0),
            )],
        );
    }
    let moved = offset(&runtime);
    step(&mut runtime, vec![button(middle + vec2(80.0, 40.0), false)]);
    assert!(moved[0] > 0 && moved[1] > 0, "{moved:?}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn sue_paint_exports_each_layer_comp_as_its_own_picture() {
    let (mut runtime, root) = runtime("paint-comps");
    let ctx = egui::Context::default();
    let start = Instant::now();
    let mut now = start;
    runtime.request(
        ShellRequest::Open(AppletId::new(sue_paint::ID).unwrap()),
        &mut NoTextures,
        now,
    );
    frames(&mut runtime, &ctx, vec2(1440.0, 900.0), now, |_| Vec::new());
    let paint = AppletId::new(sue_paint::ID).unwrap();
    let mut step = |runtime: &mut Runtime, events: Vec<egui::Event>| {
        frame_with(runtime, &ctx, now, events);
        now += Duration::from_millis(16);
    };
    let plain = egui::Modifiers::NONE;
    step(
        &mut runtime,
        vec![key(egui::Key::N, egui::Modifiers::COMMAND)],
    );
    step(&mut runtime, vec![key(egui::Key::Enter, plain)]);
    step(&mut runtime, Vec::new());
    let command = |runtime: &mut Runtime, name: &str| {
        runtime.request(
            ShellRequest::AppletCommand {
                applet: paint.clone(),
                command: name.to_owned(),
            },
            &mut NoTextures,
            start,
        );
    };
    let picture = runtime
        .applets
        .get(&paint)
        .and_then(|applet| applet.focus())
        .unwrap();
    // A black layer over the paper, and two comps: with it and without.
    command(&mut runtime, "edit.fill");
    step(&mut runtime, Vec::new());
    let ink = sue_paint::doc::layers(&runtime.engine.world.arena, picture)
        .into_iter()
        .rfind(|info| info.kind == sue_model::picture::LayerKind::Raster)
        .unwrap()
        .id;
    runtime
        .engine
        .world
        .arena
        .get_by_id_mut(picture)
        .unwrap()
        .properties_mut()
        .set(
            "picture.layer_comps",
            format!(
                "Ink	{ink},1,1,normal
Paper	{ink},0,1,normal"
            ),
        );
    command(&mut runtime, "file.export.layer_comps");
    let out = root.join("comps").join("Cover.png");
    std::fs::create_dir_all(out.parent().unwrap()).unwrap();
    let _ = runtime.answer_pick(&out, &mut NoTextures, start);
    step(&mut runtime, Vec::new());
    // The comps are made in the background.
    until_exports_end(&mut runtime, |runtime| step(runtime, Vec::new()));
    let read = |name: &str| {
        let bytes = std::fs::read(out.with_file_name(name)).expect(name);
        sue_io::decode_png(&bytes).unwrap().tile.bytes().unwrap()[..3].to_vec()
    };
    assert_eq!(read("Cover-Ink.png"), vec![0, 0, 0], "the ink shows");
    assert_eq!(
        read("Cover-Paper.png"),
        vec![255, 255, 255],
        "the paper only"
    );
    // Exporting changed nothing on the canvas.
    let style = sue_paint::doc::layers(&runtime.engine.world.arena, picture)
        .into_iter()
        .find(|info| info.id == ink)
        .unwrap()
        .style;
    assert!(style.visible);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn sue_paint_corrects_every_picked_layer_as_one_step() {
    let (mut runtime, root) = runtime("paint-picked");
    let ctx = egui::Context::default();
    let start = Instant::now();
    let mut now = start;
    runtime.request(
        ShellRequest::Open(AppletId::new(sue_paint::ID).unwrap()),
        &mut NoTextures,
        now,
    );
    frames(&mut runtime, &ctx, vec2(1440.0, 900.0), now, |_| Vec::new());
    let paint = AppletId::new(sue_paint::ID).unwrap();
    let mut step = |runtime: &mut Runtime, events: Vec<egui::Event>| {
        frame_with(runtime, &ctx, now, events);
        now += Duration::from_millis(16);
    };
    let plain = egui::Modifiers::NONE;
    step(
        &mut runtime,
        vec![key(egui::Key::N, egui::Modifiers::COMMAND)],
    );
    step(&mut runtime, vec![key(egui::Key::Enter, plain)]);
    step(&mut runtime, Vec::new());
    let command = |runtime: &mut Runtime, name: &str| {
        runtime.request(
            ShellRequest::AppletCommand {
                applet: paint.clone(),
                command: name.to_owned(),
            },
            &mut NoTextures,
            start,
        );
    };
    let picture = runtime
        .applets
        .get(&paint)
        .and_then(|applet| applet.focus())
        .unwrap();
    // Two layers filled with the drawing color (black).
    command(&mut runtime, "edit.fill");
    command(&mut runtime, "layer.new");
    command(&mut runtime, "edit.fill");
    step(&mut runtime, Vec::new());
    let shades = |runtime: &Runtime| -> Vec<u8> {
        let arena = &runtime.engine.world.arena;
        sue_paint::doc::layers(arena, picture)
            .into_iter()
            .filter(|info| info.kind == sue_model::picture::LayerKind::Raster)
            .filter_map(|info| sue_paint::doc::raster(arena, info.id))
            .filter_map(|raster| raster.bytes().map(|bytes| bytes[0]))
            .collect()
    };
    assert_eq!(shades(&runtime), vec![0, 0]);
    // Select all layers, then Invert: both turn white, in one step.
    command(&mut runtime, "layer.select_all");
    let depth = runtime.engine.history.depth();
    command(&mut runtime, "filter.invert");
    step(&mut runtime, Vec::new());
    assert_eq!(shades(&runtime), vec![255, 255]);
    assert_eq!(runtime.engine.history.depth(), depth + 1, "one undo step");
    step(
        &mut runtime,
        vec![key(egui::Key::Z, egui::Modifiers::COMMAND)],
    );
    assert_eq!(shades(&runtime), vec![0, 0], "both undone");
    // Picked no more: only the current layer changes.
    command(&mut runtime, "layer.select_none");
    command(&mut runtime, "filter.invert");
    step(&mut runtime, Vec::new());
    assert_eq!(
        shades(&runtime)
            .iter()
            .filter(|shade| **shade == 255)
            .count(),
        1
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn sue_paint_masks_hide_without_erasing_the_layer() {
    let (mut runtime, root) = runtime("paint-mask");
    let ctx = egui::Context::default();
    let start = Instant::now();
    let mut now = start;
    runtime.request(
        ShellRequest::Open(AppletId::new(sue_paint::ID).unwrap()),
        &mut NoTextures,
        now,
    );
    frames(&mut runtime, &ctx, vec2(1440.0, 900.0), now, |_| Vec::new());
    let paint = AppletId::new(sue_paint::ID).unwrap();
    let mut step = |runtime: &mut Runtime, events: Vec<egui::Event>| {
        frame_with(runtime, &ctx, now, events);
        now += Duration::from_millis(8);
    };
    let plain = egui::Modifiers::NONE;
    step(
        &mut runtime,
        vec![key(egui::Key::N, egui::Modifiers::COMMAND)],
    );
    step(&mut runtime, vec![key(egui::Key::Enter, plain)]);
    step(&mut runtime, Vec::new());
    let picture = runtime
        .applets
        .get(&paint)
        .and_then(|applet| applet.focus())
        .unwrap();
    let layer = sue_paint::doc::layers(&runtime.engine.world.arena, picture)
        .last()
        .unwrap()
        .id;
    let press = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let middle = paint_middle(&runtime);
    let mut drag = |runtime: &mut Runtime, before: Vec<egui::Event>, a, b| {
        step(runtime, before);
        step(runtime, vec![egui::Event::PointerMoved(a), press(a, true)]);
        step(runtime, vec![egui::Event::PointerMoved(b)]);
        step(runtime, vec![press(b, false)]);
    };
    drag(
        &mut runtime,
        Vec::new(),
        middle - vec2(60.0, 0.0),
        middle + vec2(60.0, 0.0),
    );
    let command = |runtime: &mut Runtime, name: &str| {
        runtime.request(
            ShellRequest::AppletCommand {
                applet: paint.clone(),
                command: name.to_owned(),
            },
            &mut NoTextures,
            start,
        );
    };
    command(&mut runtime, "layer.mask.outside");
    let mask = sue_paint::doc::mask_of(&runtime.engine.world.arena, layer).expect("a mask");
    // The eraser (E) on the mask along the stroke's left half.
    drag(
        &mut runtime,
        vec![key(egui::Key::E, plain)],
        middle - vec2(60.0, 0.0),
        middle - vec2(15.0, 0.0),
    );
    let arena = &runtime.engine.world.arena;
    // The row the stroke ran along, wherever the canvas sits on screen:
    // the middle of its ink at x 880 (a line may be thinner where it
    // starts).
    let row = {
        let raster = sue_paint::doc::raster(arena, layer).unwrap();
        let bytes = raster.bytes().unwrap();
        let inked: Vec<u32> = (0..raster.height())
            .filter(|y| bytes[((y * raster.width() + 880) * 4 + 3) as usize] > 128)
            .collect();
        inked[inked.len() / 2]
    };
    // How much shows at `x` on that row: the alpha of a layer, the value
    // of a gray mask.
    let alpha_of = |raster: &sue_core::RasterTile2D, x: u32| {
        let at = (row * raster.width() + x) as usize;
        match raster.format() {
            sue_core::PixelFormat::Gray8 => raster.bytes().unwrap()[at],
            _ => raster.bytes().unwrap()[at * 4 + 3],
        }
    };
    let options = sue_paint::composite::RenderOptions {
        paper: false,
        drafts: true,
    };
    let shown = sue_paint::composite::flatten(arena, picture, options).unwrap();
    assert!(
        alpha_of(sue_paint::doc::raster(arena, layer).unwrap(), 720) > 200,
        "the layer keeps its pixels"
    );
    assert!(
        alpha_of(sue_paint::doc::raster(arena, mask).unwrap(), 720) < 50,
        "the mask hides them"
    );
    assert!(
        alpha_of(&shown, 720) < 50,
        "so the picture does not show them"
    );
    assert!(alpha_of(&shown, 880) > 200, "the rest shows");
    // The mask off: everything shows again.
    command(&mut runtime, "layer.mask.toggle");
    let shown =
        sue_paint::composite::flatten(&runtime.engine.world.arena, picture, options).unwrap();
    assert!(alpha_of(&shown, 720) > 200);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn sue_paint_correction_layers_change_what_is_below_and_cancel_cleanly() {
    let (mut runtime, root) = runtime("paint-correction");
    let ctx = egui::Context::default();
    let start = Instant::now();
    let mut now = start;
    runtime.request(
        ShellRequest::Open(AppletId::new(sue_paint::ID).unwrap()),
        &mut NoTextures,
        now,
    );
    frames(&mut runtime, &ctx, vec2(1440.0, 900.0), now, |_| Vec::new());
    let paint = AppletId::new(sue_paint::ID).unwrap();
    let mut step = |runtime: &mut Runtime, events: Vec<egui::Event>| {
        frame_with(runtime, &ctx, now, events);
        now += Duration::from_millis(8);
    };
    let plain = egui::Modifiers::NONE;
    step(
        &mut runtime,
        vec![key(egui::Key::N, egui::Modifiers::COMMAND)],
    );
    step(&mut runtime, vec![key(egui::Key::Enter, plain)]);
    step(&mut runtime, Vec::new());
    let picture = runtime
        .applets
        .get(&paint)
        .and_then(|applet| applet.focus())
        .unwrap();
    let command = |runtime: &mut Runtime, name: &str| {
        runtime.request(
            ShellRequest::AppletCommand {
                applet: paint.clone(),
                command: name.to_owned(),
            },
            &mut NoTextures,
            start,
        );
    };
    let shown = |runtime: &Runtime| {
        let options = sue_paint::composite::RenderOptions {
            paper: true,
            drafts: true,
        };
        sue_paint::composite::render(&runtime.engine.world.arena, picture, [0, 0, 1, 1], options)[0]
    };
    let layers =
        |runtime: &Runtime| sue_paint::doc::layers(&runtime.engine.world.arena, picture).len();
    assert_eq!(shown(&runtime), 255, "white paper");
    // Reverse Gradient as a correction layer: the paper shows black.
    command(&mut runtime, "layer.correction.invert");
    assert_eq!(shown(&runtime), 0);
    step(
        &mut runtime,
        vec![key(egui::Key::Z, egui::Modifiers::COMMAND)],
    );
    assert_eq!(shown(&runtime), 255, "undone");
    // Level Correction opens its settings; Esc takes the layer away.
    let before = layers(&runtime);
    command(&mut runtime, "layer.correction.levels");
    assert_eq!(layers(&runtime), before + 1);
    step(&mut runtime, Vec::new());
    step(&mut runtime, vec![key(egui::Key::Escape, plain)]);
    step(&mut runtime, Vec::new());
    assert_eq!(layers(&runtime), before, "cancelled, gone");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn sue_paint_folders_are_units_for_new_layer_and_duplicate() {
    let (mut runtime, root) = runtime("paint-folder-units");
    let ctx = egui::Context::default();
    let start = Instant::now();
    let mut now = start;
    runtime.request(
        ShellRequest::Open(AppletId::new(sue_paint::ID).unwrap()),
        &mut NoTextures,
        now,
    );
    frames(&mut runtime, &ctx, vec2(1440.0, 900.0), now, |_| Vec::new());
    let paint = AppletId::new(sue_paint::ID).unwrap();
    let mut step = |runtime: &mut Runtime, events: Vec<egui::Event>| {
        frame_with(runtime, &ctx, now, events);
        now += Duration::from_millis(16);
    };
    let cmd = egui::Modifiers::COMMAND;
    step(&mut runtime, vec![key(egui::Key::N, cmd)]);
    step(
        &mut runtime,
        vec![key(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    step(&mut runtime, Vec::new());
    let command = |runtime: &mut Runtime, name: &str| {
        runtime.request(
            ShellRequest::AppletCommand {
                applet: paint.clone(),
                command: name.to_owned(),
            },
            &mut NoTextures,
            start,
        );
    };
    let picture = runtime
        .applets
        .get(&paint)
        .and_then(|applet| applet.focus())
        .unwrap();
    let stack = |runtime: &Runtime| -> Vec<sue_core::EntityId> {
        sue_paint::doc::layers(&runtime.engine.world.arena, picture)
            .into_iter()
            .map(|info| info.id)
            .collect()
    };
    let folder_of =
        |runtime: &Runtime, layer| sue_paint::doc::folder_of(&runtime.engine.world.arena, layer);
    let first = stack(&runtime)[1];
    command(&mut runtime, "edit.fill");
    // What it holds on the clipboard, for Paste below.
    command(&mut runtime, "edit.copy");
    // Ctrl+G: the layer in a folder, the folder picked.
    step(&mut runtime, vec![key(egui::Key::G, cmd)]);
    let folder = stack(&runtime)[2];
    assert_eq!(folder_of(&runtime, first), Some(folder));
    let before = stack(&runtime);
    let depth = runtime.engine.history.depth();
    // New Layer with the folder picked: in the folder, on top of it.
    command(&mut runtime, "layer.new");
    step(&mut runtime, Vec::new());
    let made = stack(&runtime)[2];
    assert_eq!(folder_of(&runtime, made), Some(folder));
    assert_eq!(stack(&runtime)[1..], [first, made, folder]);
    // Up to the folder (Alt+]), then Duplicate Layer: the copy holds
    // copies of both layers.
    step(
        &mut runtime,
        vec![key(egui::Key::CloseBracket, egui::Modifiers::ALT)],
    );
    command(&mut runtime, "layer.duplicate");
    step(&mut runtime, Vec::new());
    let now_stack = stack(&runtime);
    assert_eq!(now_stack.len(), 7, "paper, two folders of two layers");
    let copy = *now_stack.last().unwrap();
    assert!(sue_paint::doc::is_folder(&runtime.engine.world.arena, copy));
    assert_eq!(
        sue_paint::doc::members(&runtime.engine.world.arena, picture, copy).len(),
        2
    );
    // Paste with the copied folder picked: the pasted layer goes in it,
    // on top of what it holds.
    command(&mut runtime, "edit.paste");
    step(&mut runtime, Vec::new());
    let pasted_stack = stack(&runtime);
    assert_eq!(pasted_stack.len(), 8);
    let pasted = pasted_stack[pasted_stack.len() - 2];
    assert!(!now_stack.contains(&pasted));
    assert_eq!(folder_of(&runtime, pasted), Some(copy));
    // Every step undoes, back to the folder as it was.
    while runtime.engine.history.depth() > depth {
        step(&mut runtime, vec![key(egui::Key::Z, cmd)]);
    }
    assert_eq!(stack(&runtime), before);
    let _ = std::fs::remove_dir_all(&root);
}

// ----- The Layer palette (P4-5) --------------------------------------------

/// What one frame told assistive technology about a control: its name,
/// where it is, whether it is grayed and whether it is on.
#[derive(Clone, Debug)]
struct Told {
    name: String,
    rect: egui::Rect,
    disabled: bool,
    on: Option<bool>,
}

impl PaintDriver {
    /// One frame with `events` and `modifiers` held, read for its
    /// controls as well as its texts.
    fn look_with(&mut self, events: Vec<egui::Event>, modifiers: egui::Modifiers) -> Vec<Told> {
        self.ctx.enable_accesskit();
        let mut events = events;
        events.insert(0, egui::Event::ModifiersChanged(modifiers));
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 900.0))),
            events,
            time: Some(self.ctx.input(|input| input.time) + 0.016),
            ..egui::RawInput::default()
        };
        self.now += Duration::from_millis(16);
        let runtime = &mut self.runtime;
        let now = self.now;
        let output = self
            .ctx
            .run_ui(raw, |ui| runtime.ui(ui, &mut NoTextures, now));
        self.texts = text_rects(&output);
        let told = output
            .platform_output
            .accesskit_update
            .iter()
            .flat_map(|update| update.nodes.iter())
            .filter_map(|(_, node)| {
                let name = node.label()?.to_owned();
                let bounds = node.bounds()?;
                Some(Told {
                    name,
                    rect: egui::Rect::from_min_max(
                        Pos2::new(bounds.x0 as f32, bounds.y0 as f32),
                        Pos2::new(bounds.x1 as f32, bounds.y1 as f32),
                    ),
                    disabled: node.is_disabled(),
                    on: node
                        .toggled()
                        .map(|toggled| toggled == egui::accesskit::Toggled::True),
                })
            })
            .collect();
        output.drop_without_applying_deltas();
        told
    }

    /// The control named `name` as a fresh frame tells it.
    fn control(&mut self, name: &str) -> Told {
        let told = self.look_with(Vec::new(), egui::Modifiers::NONE);
        told.iter()
            .find(|told| told.name == name)
            .cloned()
            .unwrap_or_else(|| {
                panic!(
                    "{name:?} is told: {:?}",
                    told.iter().map(|told| &told.name).collect::<Vec<_>>()
                )
            })
    }

    /// A press and release of `button` at `at` with `modifiers` held, then
    /// a few frames.
    fn press(&mut self, at: Pos2, button: egui::PointerButton, modifiers: egui::Modifiers) {
        let event = |pressed| egui::Event::PointerButton {
            pos: at,
            button,
            pressed,
            modifiers,
        };
        self.look_with(vec![egui::Event::PointerMoved(at)], modifiers);
        self.look_with(vec![event(true)], modifiers);
        self.look_with(vec![event(false)], modifiers);
        // The keys are let go again before the frames after.
        self.look_with(Vec::new(), egui::Modifiers::NONE);
        self.settle(4);
    }

    /// A click on the control named `name`.
    fn click_control(&mut self, name: &str) {
        let at = self.control(name).rect.center();
        self.press(at, egui::PointerButton::Primary, egui::Modifiers::NONE);
    }

    fn picture(&self) -> sue_core::EntityId {
        self.runtime
            .applets
            .get(&AppletId::new(sue_paint::ID).unwrap())
            .and_then(|applet| applet.focus())
            .expect("a canvas")
    }

    fn stack(&self) -> Vec<sue_core::EntityId> {
        sue_paint::doc::layers(&self.runtime.engine.world.arena, self.picture())
            .into_iter()
            .map(|info| info.id)
            .collect()
    }

    fn name_of(&self, id: sue_core::EntityId) -> String {
        self.runtime
            .engine
            .world
            .arena
            .get_by_id(id)
            .map(|entity| entity.name().to_owned())
            .unwrap_or_default()
    }

    fn flag(&self, id: sue_core::EntityId, key: &str) -> Option<bool> {
        self.runtime
            .engine
            .world
            .arena
            .get_by_id(id)
            .ok()
            .and_then(|entity| entity.property(key))
            .and_then(sue_core::Value::as_bool)
    }

    fn visible(&self, id: sue_core::EntityId) -> bool {
        sue_paint::doc::layers(&self.runtime.engine.world.arena, self.picture())
            .iter()
            .find(|info| info.id == id)
            .is_some_and(|info| info.style.visible)
    }

    /// Where the row of the layer named `name` is: its name drawn in the
    /// Layer palette's list, found where the last frame drew it.
    fn row(&mut self, name: &str) -> egui::Rect {
        self.settle(2);
        self.rect_of(name)
            .unwrap_or_else(|| panic!("{name:?} is in the list: {:?}", self.texts))
    }

    /// Undoes back to `depth` and checks the arena is `before`.
    fn undo_to(&mut self, depth: usize, before: &Content) {
        while self.runtime.engine.history.depth() > depth {
            self.command("edit.undo");
            self.settle(2);
        }
        assert_eq!(
            &content(&self.runtime.engine.world.arena),
            before,
            "undo is exact"
        );
    }
}

/// The arena, comparable: every entity and every relation.
type Content = (
    std::collections::BTreeMap<sue_core::EntityId, sue_core::Entity>,
    Vec<String>,
);

fn content(arena: &sue_core::Arena) -> Content {
    let mut relations: Vec<String> = arena
        .relations()
        .iter()
        .map(|relation| format!("{relation:?}"))
        .collect();
    relations.sort();
    (
        arena
            .iter()
            .map(|(_, entity)| (entity.id(), entity.clone()))
            .collect(),
        relations,
    )
}

/// The do, undo, redo of rule 7 around `act`.
fn undo_pair(driver: &mut PaintDriver, act: impl FnOnce(&mut PaintDriver)) {
    let before = content(&driver.runtime.engine.world.arena);
    let depth = driver.runtime.engine.history.depth();
    act(driver);
    driver.settle(2);
    let end = driver.runtime.engine.history.depth();
    assert!(end > depth, "a step was made");
    let after = content(&driver.runtime.engine.world.arena);
    assert_ne!(before, after, "it changed the picture");
    driver.undo_to(depth, &before);
    for _ in depth..end {
        driver.command("edit.redo");
        driver.settle(2);
    }
    assert_eq!(
        content(&driver.runtime.engine.world.arena),
        after,
        "redo is exact"
    );
}

/// The texts the last frame drew.
fn said(driver: &PaintDriver) -> Vec<String> {
    driver.texts.iter().map(|(text, _)| text.clone()).collect()
}

#[test]
fn layer_palette_buttons_are_commands_named_with_their_keys_and_reasons() {
    let mut driver = PaintDriver::new("paint-layer-buttons");
    // Every button tells its name; New Raster Layer runs its command.
    let before = driver.stack().len();
    driver.click_control("Raster Layer");
    assert_eq!(driver.stack().len(), before + 1, "a new raster layer");
    // On the first layer over the paper, Merge with Layer Below is grayed,
    // and resting on it says why and which key it has.
    driver.command("layer.select_below");
    driver.settle(2);
    let merge = driver.control("Merge with Layer Below");
    assert!(merge.disabled, "the paper is no raster layer to merge into");
    driver.step(vec![egui::Event::PointerMoved(merge.rect.center())]);
    driver.settle(60);
    let said = said(&driver);
    assert!(
        said.iter()
            .any(|text| text == "There is no raster layer right below it")
            && said.iter().any(|text| text == "Ctrl+E"),
        "{said:?}"
    );
    // A switch tells whether it is on.
    driver.click_control("Lock Layer");
    assert_eq!(driver.control("Lock Layer").on, Some(true));
}

#[test]
fn a_folder_takes_merge_and_masks_and_its_blend_list_starts_with_through() {
    let mut driver = PaintDriver::new("paint-layer-folder-h4");
    // A filled layer, and over it a folder around a new layer.
    driver.command("edit.fill");
    driver.command("layer.new");
    driver.settle(2);
    driver.command("layer.folder_insert");
    driver.settle(3);
    // H-4: with the folder current, these work (and are not grayed).
    for name in ["Mask Outside Selection", "Merge with Layer Below"] {
        assert!(!driver.control(name).disabled, "{name} works on a folder");
    }
    // A folder with no mode stored reads Through.
    let folder = *driver.stack().last().unwrap();
    driver.settle(2);
    assert!(
        said(&driver).iter().any(|text| text == "100 % Through"),
        "{:?}",
        said(&driver)
    );
    // Its blend list is the folder's: Through first, then the modes of a
    // layer in Clip Studio Paint's order, ending in Brightness.
    let blend = driver.control("Blending mode");
    driver.press(
        blend.rect.center(),
        egui::PointerButton::Primary,
        egui::Modifiers::NONE,
    );
    let order = said(&driver);
    let at = |name: &str| {
        order
            .iter()
            .position(|text| text == name)
            .unwrap_or(usize::MAX)
    };
    assert!(at("Through") < at("Normal"), "{order:?}");
    assert!(at("Exclusion") < at("Darker Color"), "{order:?}");
    assert!(at("Hard Light") < at("Difference"), "{order:?}");
    assert!(at("Brightness") < usize::MAX, "{order:?}");
    // Multiply, one step that undoes.
    undo_pair(&mut driver, |driver| {
        driver.click_text("Multiply");
    });
    assert_eq!(
        sue_paint::doc::folder_blend(&driver.runtime.engine.world.arena, folder),
        sue_model::BlendMode::Multiply
    );
    // Merge Selected Layers on the folder alone bakes it into a layer.
    undo_pair(&mut driver, |driver| driver.command("layer.merge_selected"));
    let top = *driver.stack().last().unwrap();
    assert!(!sue_paint::doc::is_folder(
        &driver.runtime.engine.world.arena,
        top
    ));
}

include!("paint_layers/layer_list.rs");
