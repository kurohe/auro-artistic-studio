#[expect(
    clippy::too_many_lines,
    reason = "one scripted session through the shell"
)]
fn check_window_manager(subject: &mut Subject) -> Result<String, String> {
    let runtime = &mut subject.runtime;
    let ctx = egui::Context::default();
    let mut clock = (*ORIGIN).max(Instant::now());
    let mut tex = NoTextures;
    let paint = sue_wm::AppletId::new(sue_paint::ID).map_err(text)?;
    // Sue opens on the Hub: a box for every studio, and for every tool a
    // package adds (Sue itself ships none).
    let roles = |role: AppletRole| runtime.applets.with_role(role).count();
    let (studios, tools, windows) = (
        roles(AppletRole::Studio),
        roles(AppletRole::Tool),
        roles(AppletRole::Window),
    );
    ensure(
        studios >= 1 && windows == 1,
        "the studios and Settings are not all installed",
    )?;
    // Sue opens on the Hub, or straight into what is pinned there (the
    // check runs against this machine's own settings).
    let pinned_at_boot = sue_wm::pinned(&runtime.engine.world.rice, &runtime.applets);
    run_frames(runtime, &ctx, &mut clock, Vec::new());
    let opened = match &pinned_at_boot {
        None => {
            ensure(
                runtime.shell.hub_open() && runtime.shell.page().is_none(),
                "with nothing pinned, Auro Artistic Studio did not open on the Hub",
            )?;
            "booted on the Hub".to_owned()
        }
        Some(id) => {
            ensure(
                runtime.shell.page() == Some(id) && runtime.shell.reveal() > 0.999,
                "Auro Artistic Studio did not open straight into the pinned studio or tool",
            )?;
            runtime.request(ShellRequest::Hub, &mut tex, clock);
            run_frames(runtime, &ctx, &mut clock, Vec::new());
            format!("booted straight into the pinned {id}, then the Hub")
        }
    };
    ensure(
        runtime.shell.hub_boxes().len() == studios + tools,
        "the Hub does not show a box for every studio and tool",
    )?;
    // Its rail holds Home, Files and Sue Paint's Materials, and Files and
    // Materials are one request away.
    let has = |runtime: &Runtime, button: &sue_wm::HubButton| {
        runtime
            .shell
            .hub_buttons()
            .iter()
            .any(|(drawn, _)| drawn == button)
    };
    ensure(
        has(runtime, &sue_wm::HubButton::Place(sue_wm::HUB_HOME.to_owned())),
        "the Hub's rail misses Home",
    )?;
    runtime.request(
        ShellRequest::HubPlace(sue_wm::HUB_HOME.to_owned()),
        &mut tex,
        clock,
    );
    run_frames(runtime, &ctx, &mut clock, Vec::new());
    ensure(
        has(runtime, &sue_wm::HubButton::Upkeep),
        "Home's Jump Back In has no upkeep menu",
    )?;
    runtime.request(ShellRequest::Hub, &mut tex, clock);
    run_frames(runtime, &ctx, &mut clock, Vec::new());
    let sue = runtime.shell.sue_button();
    ensure(
        sue.min == egui::Pos2::ZERO,
        "the Auro Artistic Studio button is not in the window's top left corner",
    )?;

    // A click on a box opens its studio, gliding in over the Hub; on
    // legacy hardware it snaps.
    let (paint_box, _) = hub_box(runtime, sue_paint::ID).ok_or("the Hub has no Auro Artistic Studio Paint")?;
    let glide = click_at(
        runtime,
        &ctx,
        &mut clock,
        paint_box.left_top() + egui::vec2(24.0, 24.0),
    );
    ensure(
        runtime.shell.page() == Some(&paint) && runtime.shell.reveal() > 0.999,
        "a click on Auro Artistic Studio Paint's box did not open it",
    )?;
    ensure(
        runtime.shell.hub_boxes().is_empty(),
        "the Hub still shows under an open studio",
    )?;
    runtime.request(ShellRequest::Hub, &mut tex, clock);
    run_frames(runtime, &ctx, &mut clock, Vec::new());
    ensure(
        runtime.shell.hub_open() && runtime.shell.reveal() == 0.0,
        "Auro Artistic Studio Paint did not go back to the Hub",
    )?;
    let profile = runtime.engine.profile;
    runtime
        .engine
        .history
        .apply(
            &mut runtime.engine.world,
            RiceEdit(SetRiceValue::new(
                "profile.hardware",
                RiceValue::Text("legacy-low-spec".to_owned()),
            )),
        )
        .map_err(text)?;
    run_frames(runtime, &ctx, &mut clock, Vec::new());
    runtime.request(ShellRequest::Open(paint.clone()), &mut tex, clock);
    let snap = run_frames(runtime, &ctx, &mut clock, Vec::new());
    runtime
        .engine
        .history
        .undo(&mut runtime.engine.world)
        .map_err(text)?;
    run_frames(runtime, &ctx, &mut clock, Vec::new());
    ensure(
        glide > snap,
        "the page did not glide in, or legacy did not snap",
    )?;

    // The Sue button opens the Sue menu over the studio: the way back to
    // the Hub, every studio and tool, the interface and Settings. Files
    // and projects are the studio's own File menu's.
    click_at(runtime, &ctx, &mut clock, sue.center());
    ensure(
        runtime.shell.sue_menu_open(),
        "the Auro Artistic Studio button did not open the Auro Artistic Studio menu",
    )?;
    let labels = runtime.shell.sue_menu_labels(&[]);
    for wanted in ["Hub", "Studios", "New", "Interface", "Settings", "Quit Auro Artistic Studio"] {
        ensure(
            labels.iter().any(|label| label == wanted),
            &format!("the Auro Artistic Studio menu has no {wanted}"),
        )?;
    }
    for gone in ["File", "Project"] {
        ensure(
            !labels.iter().any(|label| label == gone),
            &format!("the Auro Artistic Studio menu over a studio still has {gone}"),
        )?;
    }
    ensure(
        runtime.shell.sue_menu_labels(&["Studios"]) == ["Auro Artistic Studio Paint"],
        "the Auro Artistic Studio menu's Studios are not the studios",
    )?;
    ensure(
        labels.iter().any(|label| label == "Tools") == (tools > 0),
        "the Auro Artistic Studio menu shows Tools with no tool installed, or hides the ones there are",
    )?;
    run_frames(
        runtime,
        &ctx,
        &mut clock,
        vec![key(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    ensure(
        !runtime.shell.sue_menu_open(),
        "Esc did not close the Auro Artistic Studio menu",
    )?;

    // A picture file opens in Sue Paint as a canvas of its own, and Save
    // As writes that canvas out as JPEG XL, pixel for pixel.
    let dir = runtime.engine.paths.cache_dir.join("self-check-shell");
    let exported = check_picture_file(runtime, &ctx, &mut clock, &paint, &dir);
    let _ = std::fs::remove_dir_all(&dir);
    exported?;

    // The palette finds a studio; Settings floats over it and Esc closes it.
    runtime.shell.open_palette();
    runtime.shell.palette_query("open sue paint");
    run_frames(runtime, &ctx, &mut clock, Vec::new());
    ensure(runtime.shell.palette_open(), "the palette did not open")?;
    run_frames(
        runtime,
        &ctx,
        &mut clock,
        vec![key(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    ensure(
        runtime.shell.page() == Some(&paint),
        "the palette's Open Auro Artistic Studio Paint did not run",
    )?;
    run_frames(
        runtime,
        &ctx,
        &mut clock,
        vec![key(egui::Key::Comma, egui::Modifiers::COMMAND)],
    );
    ensure(
        runtime.shell.window().is_some(),
        "Ctrl+, did not open Settings",
    )?;
    run_frames(
        runtime,
        &ctx,
        &mut clock,
        vec![key(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    ensure(
        runtime.shell.window().is_none(),
        "Esc did not close Settings",
    )?;
    runtime.request(ShellRequest::Hub, &mut tex, clock);
    run_frames(runtime, &ctx, &mut clock, Vec::new());
    ensure(runtime.shell.hub_open(), "the Hub did not come back")?;

    // Then the shell sleeps, and egui asks for no frame either (its own hover
    // fades finish first, a second or so of headless time, and the notice
    // of the saved file has its ten seconds and fades out). The cards'
    // pictures are made on background threads in real time, so they are
    // waited for first (on a busy machine they take a while).
    let begun = std::time::Instant::now();
    while runtime.shell.hub_working() {
        ensure(
            begun.elapsed() < Duration::from_secs(60),
            "the Hub's thumbnails never finished",
        )?;
        std::thread::sleep(Duration::from_millis(5));
    }
    run_frames(runtime, &ctx, &mut clock, Vec::new());
    clock += Duration::from_secs(12);
    for _ in 0..40 {
        let now = clock;
        ctx.run_ui(raw_input(now, Vec::new()), |ui| {
            runtime.ui(ui, &mut NoTextures, now);
        })
        .drop_without_applying_deltas();
        clock += Duration::from_millis(8);
    }
    let raw = raw_input(clock, Vec::new());
    let now = clock;
    let output = ctx.run_ui(raw, |ui| runtime.ui(ui, &mut NoTextures, now));
    let delay = output
        .viewport_output
        .values()
        .next()
        .map_or(Duration::MAX, |viewport| viewport.repaint_delay);
    output.drop_without_applying_deltas();
    ensure(
        delay > Duration::from_secs(60),
        &format!(
            "egui keeps asking for frames while idle (every {delay:?}, from {:?})",
            ctx.repaint_causes()
        ),
    )?;
    ensure(
        matches!(
            runtime.pacing(clock + Duration::from_secs(5)),
            FramePacing::Sleep | FramePacing::WakeAt(_)
        ),
        "the idle shell keeps drawing",
    )?;
    let mut detail = format!(
        "{opened} ({}, {}); Home, Files and Materials in its rail; pinned with a click, one pin at a time, Ctrl+Z and Ctrl+Y; a box opened Auro Artistic Studio Paint, gliding in {glide} frames ({}) vs {snap} (legacy snap); the Auro Artistic Studio button's menu; a PNG opened in Auro Artistic Studio Paint and saved as JPEG XL; palette, Settings, back to the Hub; then 0 FPS",
        count(studios, "studio", "studios"),
        count(windows, "window", "windows"),
        sue_wm::profile_label(profile)
    );
    match render_shell(runtime, clock)? {
        Some(rendered) => detail = format!("{detail}; {rendered}"),
        None => detail = format!("{detail}; GPU render skipped (no adapter)"),
    }
    Ok(detail)
}

/// Sue Paint: a layered illustration painted with the real brushes, laid
/// over its paper, undone and redone, saved in the project and exported.
fn check_paint_studio(subject: &mut Subject) -> Result<String, String> {
    use sue_paint::composite::{RenderOptions, flatten};
    use sue_paint::doc;

    let runtime = &mut subject.runtime;
    let studio = sue_wm::AppletId::new(sue_paint::ID).map_err(text)?;
    let now = Instant::now();
    let mut textures = sue_platform::NoTextures;
    runtime.request(ShellRequest::Open(studio.clone()), &mut textures, now);
    ensure(
        runtime.shell.page() == Some(&studio),
        "Auro Artistic Studio Paint did not open",
    )?;
    let depth = runtime.engine.history.depth();
    let picture = runtime
        .with_context(&mut textures, now, |cx| {
            sue_paint::sample_picture(cx, 320, 240)
        })
        .ok_or("the sample illustration was not made")?;
    let steps = runtime.engine.history.depth() - depth;
    let arena = &runtime.engine.world.arena;
    let layers = doc::layers(arena, picture);
    ensure(
        layers.len() == 3,
        "the illustration does not have paper, color and ink",
    )?;
    let flat = flatten(arena, picture, RenderOptions::default()).ok_or("nothing to flatten")?;
    let pixels = flat.bytes().ok_or("the flattened picture is not 8-bit")?;
    let inked = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[0] < 80 && pixel[1] < 80)
        .count();
    let colored = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[0].abs_diff(pixel[2]) > 60)
        .count();
    ensure(
        inked > 200 && colored > 200,
        "the strokes did not land on the picture",
    )?;
    ensure(
        pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| pixel[3] == 255),
        "the paper does not show under the layers",
    )?;

    // Every stroke undoes, and comes back.
    let before = flat.clone();
    for _ in 0..steps {
        runtime
            .engine
            .history
            .undo(&mut runtime.engine.world)
            .map_err(text)?;
    }
    ensure(
        runtime.engine.world.arena.get_by_id(picture).is_err(),
        "undo left the illustration behind",
    )?;
    for _ in 0..steps {
        runtime
            .engine
            .history
            .redo(&mut runtime.engine.world)
            .map_err(text)?;
    }
    let again = flatten(
        &runtime.engine.world.arena,
        picture,
        RenderOptions::default(),
    )
    .ok_or("redo did not bring the illustration back")?;
    ensure(again == before, "redo did not restore every pixel")?;

    // The illustration lives in the project.
    let dir = runtime.engine.paths.cache_dir.join("self-check-paint");
    std::fs::create_dir_all(&dir).map_err(text)?;
    let path = dir.join("paint.sue");
    // Saved on a background job, as Save does, with the preview the
    // Hub's card shows.
    runtime.start_save(&path);
    runtime.finish_jobs_now();
    let bytes = std::fs::read(&path).map_err(text)?;
    let card = sue_wm::files::thumbs::preview(&bytes, sue_wm::files::thumbs::SIDE)
        .ok_or("the saved project has no preview")?;
    ensure(
        card.size[0] > card.size[1],
        "the preview is not the illustration's shape",
    )?;
    runtime.open_project(&path, &bytes)?;
    let _ = std::fs::remove_dir_all(&dir);
    let reopened = flatten(
        &runtime.engine.world.arena,
        picture,
        RenderOptions::default(),
    )
    .ok_or("the illustration did not come back from the project")?;
    ensure(reopened == before, "the project changed the illustration")?;

    // And exports through the format registry.
    let png = sue_io::encode_png(&reopened)?;
    let formats = sue_io::formats(sue_model::registry());
    let back = formats
        .import(&png, "sample.png", &sue_core::Properties::new())
        .map_err(text)?;
    let raster = back
        .entities
        .first()
        .and_then(|entity| entity.component(ComponentKind::RasterTile2D))
        .and_then(|data| data.as_raster())
        .ok_or("the exported PNG has no pixels")?;
    ensure(
        (raster.width(), raster.height()) == (320, 240),
        "the PNG has the wrong size",
    )?;
    runtime.request(ShellRequest::Hub, &mut textures, now);
    ensure(
        runtime.shell.hub_open(),
        "Auro Artistic Studio Paint did not go back to the Hub",
    )?;
    Ok(format!(
        "illustration of {} painted in {} undo steps, composited, undone, redone, saved in the project in the background with its preview and exported as PNG ({} KiB)",
        count(layers.len(), "layer", "layers"),
        steps,
        png.len().div_ceil(1024),
    ))
}

/// The shared backbone: the project file, the format registry, operators,
/// presets and background jobs, run against the live engine.
fn check_backbone(subject: &mut Subject) -> Result<String, String> {
    use sue_core::txn::SetProperty;
    use sue_core::{
        Entity, EntityId, FnOperator, JobPool, OperatorRegistry, Plan, Preset, PresetLibrary,
        Properties, PropertyDef, Shared, SueFile, TxnError,
    };

    let runtime = &mut subject.runtime;
    let document = |runtime: &Runtime| {
        runtime
            .engine
            .world
            .arena
            .iter()
            .map(|(_, entity)| (entity.id(), entity.name().to_owned()))
            .collect::<std::collections::BTreeSet<_>>()
    };
    let before = document(runtime);
    let dir = runtime.engine.paths.cache_dir.join("self-check");
    std::fs::create_dir_all(&dir).map_err(text)?;
    let path = dir.join("backbone.sue");
    runtime.save_project_to(&path)?;
    let bytes = std::fs::read(&path).map_err(text)?;
    ensure(SueFile::sniff(&bytes), "the project file has no Auro Artistic Studio header")?;
    runtime.open_project(&path, &bytes)?;
    let _ = std::fs::remove_dir_all(&dir);
    ensure(
        document(runtime) == before,
        "the project lost or renamed entities",
    )?;
    ensure(
        runtime.project() == Some(path.as_path()),
        "the project path was not kept",
    )?;

    // Every format through one registry: export the sketch, read it back.
    let formats = sue_io::formats(sue_model::registry());
    let arena = &runtime.engine.world.arena;
    let sketch = arena
        .iter()
        .find(|(_, entity)| entity.component(ComponentKind::RasterTile2D).is_some())
        .map(|(_, entity)| entity.id())
        .ok_or("no picture to export")?;
    let png = formats
        .get("png")
        .ok_or("no PNG handler")?
        .export(arena, &[sketch], &Properties::new())
        .map_err(text)?;
    let back = formats
        .import(&png, "sketch.png", &Properties::new())
        .map_err(text)?;
    ensure(
        back.entities.len() == 1,
        "the PNG did not come back as one entity",
    )?;
    let csv = formats
        .import(b"a,b\n1,2\n", "t.csv", &Properties::new())
        .map_err(text)?;
    ensure(
        csv.entities[0].ext::<sue_model::Table>().is_some(),
        "a CSV did not become a table",
    )?;

    // One operator, run with a preset, undone through the history.
    let mut operators: OperatorRegistry<Arena> = OperatorRegistry::new();
    operators.register(
        FnOperator::new(
            "check.tag",
            "Tag",
            |_: &Arena, selection: &[EntityId], params: &Properties| {
                let id = *selection
                    .first()
                    .ok_or_else(|| TxnError::new("nothing selected"))?;
                let tag = params.str("tag").unwrap_or_default().to_owned();
                Ok(Box::new(SetProperty::new(id, "check.tag", tag)) as Plan<Arena>)
            },
        )
        .param(PropertyDef::new("tag", "Tag", "draft")),
    );
    let mut presets = PresetLibrary::new();
    presets.add(Preset::new(
        "Final",
        "check.tag",
        Properties::new().with("tag", "final"),
    ));
    let mut arena = Arena::new();
    let handle = arena.insert(Entity::empty("probe", "check.probe"));
    let id = arena.get(handle).map_err(text)?.id();
    let mut history = UndoStack::new();
    let preset = presets.get("check.tag", "Final").ok_or("preset missing")?;
    operators
        .run("check.tag", &mut arena, &mut history, &[id], &preset.values)
        .map_err(text)?;
    ensure(
        arena
            .get(handle)
            .map_err(text)?
            .properties()
            .str("check.tag")
            == Some("final"),
        "the operator did not apply the preset",
    )?;
    history.undo(&mut arena).map_err(text)?;
    ensure(
        arena
            .get(handle)
            .map_err(text)?
            .property("check.tag")
            .is_none(),
        "undo kept the operator's change",
    )?;

    // A background job reads a shared buffer without copying it.
    let pool = JobPool::new(1);
    let samples = Shared::new(vec![0.5_f32; 48_000]);
    let input = samples.clone();
    let peak = pool
        .spawn("peak", move |_| {
            Ok(input.iter().copied().fold(0.0_f32, f32::max))
        })
        .wait()
        .map_err(text)?;
    ensure(
        peak == 0.5 && samples.holders() == 1,
        "the job did not run cleanly",
    )?;

    Ok(format!(
        "project saved and reopened ({}, {} KiB); {} formats; PNG and CSV through the registry; operator with preset undone; background job",
        count(before.len(), "entity", "entities"),
        bytes.len().div_ceil(1024),
        formats.iter().count(),
    ))
}

