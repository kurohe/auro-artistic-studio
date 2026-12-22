//! The Hub: its places, its cards and buttons, the Files place, pages
//! over it, what a run remembers.

use super::*;

#[test]
fn pages_slide_in_over_the_hub_and_back_out() {
    let (mut runtime, root) = runtime("page-motion");
    let ctx = egui::Context::default();
    let size = vec2(1440.0, 900.0);
    let start = Instant::now();
    frames(&mut runtime, &ctx, size, start, |_| Vec::new());
    assert!(runtime.shell.hub_open());
    let paint = AppletId::new(sue_paint::ID).unwrap();
    // New, Picture, Square Post: Sue Paint makes it and opens on it,
    // coming in over the Hub.
    runtime.request(
        ShellRequest::Create {
            applet: paint.clone(),
            key: "Square Post".to_owned(),
        },
        &mut NoTextures,
        start,
    );
    assert_eq!(runtime.shell.page(), Some(&paint));
    assert!(runtime.shell.reveal() < 0.01, "it starts on the Hub");
    let opening = frames(&mut runtime, &ctx, size, start, |_| Vec::new());
    assert!(opening > 10, "coming in takes a moment ({opening} frames)");
    assert!(runtime.shell.reveal() > 0.999);
    assert!(
        runtime
            .engine
            .world
            .arena
            .iter()
            .any(|(_, entity)| sue_model::picture::is_picture(entity)),
        "the picture was made"
    );

    runtime.request(ShellRequest::Hub, &mut NoTextures, start);
    assert!(runtime.shell.hub_open(), "leaving starts at once");
    let closing = frames(&mut runtime, &ctx, size, start, |_| Vec::new());
    assert!(closing > 10, "going out takes a moment ({closing})");
    assert!(runtime.shell.reveal() < 0.001);

    // With instant transitions the same trip takes a frame or two.
    runtime
        .engine
        .history
        .apply(
            &mut runtime.engine.world,
            RiceEdit(sue_rice::SetRiceValue::new(
                "motion.instant_transitions",
                sue_rice::RiceValue::Bool(true),
            )),
        )
        .unwrap();
    frames(&mut runtime, &ctx, size, start, |_| Vec::new());
    runtime.request(ShellRequest::Open(paint), &mut NoTextures, start);
    for frame in 0..2 {
        frame_with(
            &mut runtime,
            &ctx,
            start + Duration::from_millis(8 * frame),
            Vec::new(),
        );
    }
    assert!(
        runtime.shell.reveal() > 0.999,
        "instant transitions snap in a frame or two"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn runs_that_do_not_remember_leave_no_trace() {
    let (mut runtime, root) = runtime("no-trace");
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("story.sue");
    runtime.request(
        ShellRequest::Create {
            applet: AppletId::new(sue_paint::ID).unwrap(),
            key: "Square Post".to_owned(),
        },
        &mut NoTextures,
        Instant::now(),
    );
    runtime.save_project_to(&path).unwrap();
    runtime.shutdown();
    assert!(!runtime.engine.paths.data_dir.join("work").exists());
    let _ = std::fs::remove_dir_all(&root);
}

/// One frame with no input, `dt` seconds after the last; returns how long
/// egui asks to wait before the next.
fn idle_frame(
    runtime: &mut Runtime,
    ctx: &egui::Context,
    size: egui::Vec2,
    now: Instant,
) -> Duration {
    let time = ctx.input(|input| input.time) + 0.016;
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, size)),
        time: Some(time),
        ..egui::RawInput::default()
    };
    let output = ctx.run_ui(raw, |ui| runtime.ui(ui, &mut NoTextures, now));
    output
        .viewport_output
        .get(&egui::ViewportId::ROOT)
        .map_or(Duration::ZERO, |viewport| viewport.repaint_delay)
}

