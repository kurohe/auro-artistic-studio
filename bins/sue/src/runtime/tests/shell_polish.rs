//! The shell's polish left by Phase 3 (P4-19): notices that stay few,
//! never cover a modal dialog and sit above a phone's tab bar, and a Hub
//! Home that is finished and inviting before there is any work in it.

use super::*;
use sue_wm::HubButton;

/// Where the Hub drew `button` in the last frame.
fn button(runtime: &Runtime, button: &HubButton) -> Option<egui::Rect> {
    runtime
        .shell
        .hub_buttons()
        .iter()
        .find(|(drawn, _)| drawn == button)
        .map(|(_, rect)| *rect)
}

/// The kinds of work Start Something New offers, by studio.
fn starts(runtime: &Runtime) -> Vec<(String, String, egui::Rect)> {
    runtime
        .shell
        .hub_buttons()
        .iter()
        .filter_map(|(drawn, rect)| match drawn {
            HubButton::Start(applet, key) => Some((applet.as_str().to_owned(), key.clone(), *rect)),
            _ => None,
        })
        .collect()
}

/// One frame 16 ms after the last one, with `events`.
fn step(runtime: &mut Runtime, ctx: &egui::Context, size: egui::Vec2, events: Vec<egui::Event>) {
    let time = ctx.input(|input| input.time) + 0.016;
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, size)),
        time: Some(time),
        events,
        ..egui::RawInput::default()
    };
    ctx.run_ui(raw, |ui| runtime.ui(ui, &mut NoTextures, Instant::now()))
        .drop_without_applying_deltas();
}

/// One frame `seconds` after the last one, with no input.
fn later(runtime: &mut Runtime, ctx: &egui::Context, size: egui::Vec2, seconds: f64) {
    let time = ctx.input(|input| input.time) + seconds;
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, size)),
        time: Some(time),
        ..egui::RawInput::default()
    };
    ctx.run_ui(raw, |ui| runtime.ui(ui, &mut NoTextures, Instant::now()))
        .drop_without_applying_deltas();
}

#[test]
fn an_empty_home_offers_work_to_start_and_what_is_good_to_know() {
    let (mut runtime, root) = runtime("polish-home");
    let ctx = egui::Context::default();
    let size = vec2(1440.0, 900.0);
    let start = Instant::now();
    frames(&mut runtime, &ctx, size, start, |_| Vec::new());
    assert!(runtime.shell.hub_open());
    assert!(button(&runtime, &HubButton::AllFiles).is_none(), "no work");

    // Start Something New: kinds of work from every studio, in turn.
    let offered = starts(&runtime);
    assert!(offered.len() >= 4, "{offered:?}");
    for studio in [sue_paint::ID] {
        assert!(
            offered.iter().any(|(applet, ..)| applet == studio),
            "{studio} offers a kind of work: {offered:?}"
        );
    }
    // A row per studio, in the order of the studio cards.
    assert_eq!(offered[0].0, sue_paint::ID);
    assert!(
        offered.iter().all(|(_, key, _)| key != "custom"),
        "what asks first stays in New's menu"
    );
    // Good to Know: three tiles, each a button.
    let tips = [
        HubButton::FindCommands,
        HubButton::OpenFiles,
        HubButton::MakeItYours,
    ]
    .map(|tip| button(&runtime, &tip).unwrap_or_else(|| panic!("{tip:?} on Home")));
    // The page is used down to its lower part: no blank half page.
    let page = runtime.shell.page_rect();
    let lowest = tips.iter().map(|rect| rect.bottom()).fold(0.0, f32::max);
    assert!(
        lowest > page.top() + page.height() * 0.6,
        "{lowest} in {page:?}"
    );
    assert!(lowest <= page.bottom(), "and fits on it: {lowest}");
    // The tiles keep to the page's column and do not overlap.
    let work = button(&runtime, &HubButton::Work(sue_wm::WorkShelf::Recent)).unwrap();
    for (_, _, rect) in &offered {
        assert!(rect.bottom() <= work.top(), "Start comes before Your Work");
    }
    assert!(tips.iter().all(|tip| tip.top() >= work.bottom()));

    // Find Any Command opens the command palette; Make Sue Yours opens
    // Settings.
    frames(&mut runtime, &ctx, size, start, click_at(tips[0].center()));
    assert!(runtime.shell.palette_open());
    runtime.shell.dismiss_overlays();
    frames(&mut runtime, &ctx, size, start, |_| Vec::new());
    let yours = button(&runtime, &HubButton::MakeItYours).unwrap();
    frames(&mut runtime, &ctx, size, start, click_at(yours.center()));
    assert_eq!(
        runtime.shell.window().map(AppletId::as_str),
        Some(crate::settings::ID)
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_kind_of_work_on_home_starts_it_in_its_studio_with_one_click() {
    let (mut runtime, root) = runtime("polish-start");
    let ctx = egui::Context::default();
    let size = vec2(1440.0, 900.0);
    let start = Instant::now();
    frames(&mut runtime, &ctx, size, start, |_| Vec::new());
    let (_, key, rect) = starts(&runtime)
        .into_iter()
        .find(|(applet, ..)| applet == sue_paint::ID)
        .expect("a kind of picture");
    let paint = AppletId::new(sue_paint::ID).unwrap();
    let before = runtime
        .applets
        .get(&paint)
        .map(|applet| applet.window_title(&runtime.engine.world.arena));
    frames(&mut runtime, &ctx, size, start, click_at(rect.center()));
    assert_eq!(
        runtime.shell.page().map(AppletId::as_str),
        Some(sue_paint::ID),
        "{key} opens Sue Paint"
    );
    let after = runtime
        .applets
        .get(&paint)
        .and_then(|applet| applet.window_title(&runtime.engine.world.arena));
    assert!(
        after.as_deref().is_some_and(|title| title.contains(&key)),
        "a new {key} is open: {after:?} (was {before:?})"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn home_with_work_to_jump_back_into_leaves_the_first_run_tiles_out() {
    let (mut runtime, root) = runtime("polish-jump");
    std::fs::create_dir_all(&root).unwrap();
    let ctx = egui::Context::default();
    let size = vec2(1440.0, 900.0);
    let start = Instant::now();
    let photo = root.join("photo.png");
    std::fs::write(
        &photo,
        sue_io::encode_png_rgba(2, 2, &[120_u8; 16]).unwrap(),
    )
    .unwrap();
    runtime.request(ShellRequest::OpenFile(photo), &mut NoTextures, start);
    runtime.request(ShellRequest::Hub, &mut NoTextures, start);
    frames(&mut runtime, &ctx, size, start, |_| Vec::new());
    assert!(runtime.shell.hub_open());
    assert!(button(&runtime, &HubButton::AllFiles).is_some());
    assert!(starts(&runtime).is_empty());
    assert!(button(&runtime, &HubButton::FindCommands).is_none());
    let _ = std::fs::remove_dir_all(&root);
}
