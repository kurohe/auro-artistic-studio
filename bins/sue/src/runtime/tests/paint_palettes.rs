//! Sue Paint: the strip, palettes, docks and workspaces.

use super::*;

/// The icons of the strip beside the canvas open the palette they
/// stand for. The grip that drags an icon out of the strip senses
/// drags only, and must be registered under the icon: a drag-only
/// widget above a click-sensing one makes egui drop the click
/// (`hit_test_on_close`), which left the whole strip dead to clicks.
#[test]
fn sue_paint_strip_icons_open_their_palettes() {
    let (mut runtime, root) = runtime("paint-strip");
    let ctx = egui::Context::default();
    let size = vec2(1440.0, 900.0);
    let start = Instant::now();
    frames(&mut runtime, &ctx, size, start, |_| Vec::new());
    runtime.request(
        ShellRequest::Open(AppletId::new(sue_paint::ID).unwrap()),
        &mut NoTextures,
        start,
    );
    frames(&mut runtime, &ctx, size, start, |_| Vec::new());
    // A picture so the studio has a canvas between its palettes.
    runtime.with_context(&mut NoTextures, start, |cx| {
        sue_paint::sample_picture(cx, 320, 240)
    });
    frames(&mut runtime, &ctx, size, start, |_| Vec::new());
    let page = runtime.shell.page_rect();
    let mut now = start;
    let mut step = |runtime: &mut Runtime, events: Vec<egui::Event>| -> Vec<(String, Pos2)> {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, size)),
            events,
            time: Some(ctx.input(|input| input.time) + 0.016),
            ..egui::RawInput::default()
        };
        now += Duration::from_millis(16);
        let output = ctx.run_ui(raw, |ui| runtime.ui(ui, &mut NoTextures, now));
        let texts = texts_of(&output);
        output.drop_without_applying_deltas();
        texts
    };
    // Where a strip icon is: the strip runs down the right edge, its
    // icons start under the command bar (38 high), inset 4, 26 across
    // and 32 apart.
    let icon = |index: usize| {
        Pos2::new(
            page.right() - sue_wm::dock::STRIP + 4.0 + 13.0,
            page.top() + 38.0 + sue_wm::dock::COLUMN_BAR + 6.0 + 13.0 + index as f32 * 32.0,
        )
    };
    // A palette is open when its own title is drawn beside the strip;
    // the icon's tooltip sits in the strip itself.
    let open = |texts: &[(String, Pos2)], name: &str| {
        texts
            .iter()
            .any(|(text, at)| text == name && at.x < page.right() - sue_wm::dock::STRIP - 40.0)
    };
    let press = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let mut texts = step(&mut runtime, Vec::new());
    for _ in 0..4 {
        texts = step(&mut runtime, Vec::new());
    }
    // Material, then History, each opened by its icon and closed by it again.
    for (index, name) in [(0_usize, "Material"), (3, "History")] {
        assert!(
            !open(&texts, name),
            "{name} is open before its icon is clicked"
        );
        let at = icon(index);
        step(&mut runtime, vec![egui::Event::PointerMoved(at)]);
        step(&mut runtime, vec![press(at, true)]);
        step(&mut runtime, vec![press(at, false)]);
        for _ in 0..4 {
            texts = step(&mut runtime, Vec::new());
        }
        assert!(
            open(&texts, name),
            "clicking the {name} icon at {at:?} did not open its palette"
        );
        step(&mut runtime, vec![press(at, true)]);
        step(&mut runtime, vec![press(at, false)]);
        for _ in 0..4 {
            texts = step(&mut runtime, Vec::new());
        }
        assert!(
            !open(&texts, name),
            "clicking the {name} icon again did not close its palette"
        );
    }
    // The icon still drags its palette out: a press and a pull.
    let at = icon(7);
    step(&mut runtime, vec![egui::Event::PointerMoved(at)]);
    step(&mut runtime, vec![press(at, true)]);
    let to = Pos2::new(page.center().x, page.center().y);
    for index in 1..=20 {
        let at = at + (to - at) * (index as f32 / 20.0);
        step(&mut runtime, vec![egui::Event::PointerMoved(at)]);
    }
    step(&mut runtime, vec![press(to, false)]);
    for _ in 0..4 {
        texts = step(&mut runtime, Vec::new());
    }
    assert!(
        open(&texts, "Information"),
        "dragging the Info icon did not float its palette over the canvas"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn sue_paint_docks_at_the_top_keeps_a_default_workspace_and_resets_to_it() {
    let mut paint = PaintDriver::new("paint-dock-top");
    let texts = paint.settle(1);
    let top = paint.page_top();
    let whole = egui::Rect::from_min_max(Pos2::new(0.0, top + 1.0), Pos2::new(1440.0, 900.0));
    let title = |texts: &[(String, egui::Rect)]| {
        texts
            .iter()
            .filter(|(text, rect)| text == "Layer" && whole.contains(rect.center()))
            .map(|(_, rect)| *rect)
            .min_by(|a, b| a.top().total_cmp(&b.top()))
            .expect("the Layer palette's title")
    };
    let before = title(&texts);
    assert!(
        before.left() > 1000.0 && before.top() > top + 200.0,
        "{before:?}"
    );
    // The Layer palette's title dragged to the top edge of the canvas:
    // it docks in the top row, beside the command bar.
    let to = Pos2::new(720.0, top + 38.0 + 14.0);
    let texts = paint.drag(before.center(), to, egui::PointerButton::Primary);
    let docked = title(&texts);
    assert!(
        docked.top() < top + 38.0 + 30.0 && docked.top() > top,
        "the Layer palette went into the top row: {before:?} then {docked:?}"
    );

    // Use Current Workspace as Default, then move it away.
    paint.command("window.workspace.default");
    paint.settle(2);
    assert!(
        paint
            .runtime
            .shell
            .message()
            .is_none_or(|(_, error)| !error),
        "{:?}",
        paint.runtime.shell.message()
    );
    assert!(paint.root.join("data").exists() || paint.root.exists());
    let texts = paint.drag(
        docked.center(),
        Pos2::new(150.0, 640.0),
        egui::PointerButton::Primary,
    );
    let moved = title(&texts);
    assert!(
        moved.left() < 400.0 && moved.top() > top + 200.0,
        "{moved:?}"
    );

    // Reset to Default: back as the default says, in the top row.
    paint.command("window.workspace.reset");
    let texts = paint.settle(10);
    let reset = title(&texts);
    assert!(
        reset.top() < top + 38.0 + 30.0,
        "back to the default workspace: {moved:?} then {reset:?}"
    );
    // Reset again, already there: Sue Paint's own default layout.
    paint.command("window.workspace.reset");
    let texts = paint.settle(10);
    let factory = title(&texts);
    assert!(
        factory.left() > 1000.0 && factory.top() > top + 200.0,
        "back to Sue Paint's own layout: {factory:?}"
    );
}

/// The leftmost place `text` is drawn at or below `top`.
fn below(paint: &PaintDriver, text: &str, top: f32) -> Option<egui::Rect> {
    paint
        .texts
        .iter()
        .filter(|(found, rect)| found == text && rect.top() >= top)
        .map(|(_, rect)| *rect)
        .min_by(|a, b| a.left().total_cmp(&b.left()))
}

#[test]
fn sue_paint_hides_every_palette_and_shows_them_back_as_they_were() {
    let mut paint = PaintDriver::fresh("paint-hide-all");
    let top = paint.page_top() + 40.0;
    paint.settle(4);
    let before: Vec<String> = paint
        .texts
        .iter()
        .filter(|(_, rect)| rect.top() >= top)
        .map(|(text, _)| text.clone())
        .collect();
    assert!(before.iter().any(|text| text == "Layer"));
    paint.command("window.hide_all");
    paint.settle(6);
    for name in [
        "Layer",
        "Sub Tool",
        "Tool Property",
        "Navigator",
        "Color Wheel",
    ] {
        assert!(below(&paint, name, top).is_none(), "{name} hidden");
    }
    paint.click_text("Window");
    assert!(
        paint.rect_of("Show All Palettes").is_some(),
        "{:?}",
        paint.texts
    );
    paint.click_text("Show All Palettes");
    paint.settle(6);
    let after: Vec<String> = paint
        .texts
        .iter()
        .filter(|(_, rect)| rect.top() >= top)
        .map(|(text, _)| text.clone())
        .collect();
    for name in [
        "Layer",
        "Sub Tool",
        "Tool Property",
        "Navigator",
        "Color Wheel",
    ] {
        assert!(after.iter().any(|text| text == name), "{name} back");
    }
    paint.click_text("Window");
    assert!(paint.rect_of("Hide All Palettes").is_some());
}

/// Every palette that can show in Sue Paint's dock, by key and name.
const PALETTES: [(&str, &str); 19] = [
    ("sub_tool", "Sub Tool"),
    ("tool_property", "Tool Property"),
    ("brush_grid", "Brush Size"),
    ("brush_size", "Tool Sliders"),
    ("color", "Color Wheel"),
    ("color_slider", "Color Slider"),
    ("color_set", "Color Set"),
    ("color_history", "Color History"),
    ("navigator", "Navigator"),
    ("sub_view", "Sub View"),
    ("item_bank", "Item Bank"),
    ("info", "Information"),
    ("layer_property", "Layer Property"),
    ("layer", "Layer"),
    ("history", "History"),
    ("auto_action", "Auto Action"),
    ("animation_cels", "Animation Cels"),
    ("material", "Material"),
    ("timeline", "Timeline"),
];

/// What is wrong with the palettes' names in the dock as `paint` drew
/// them last: a palette named twice (its tab and a title of its own), a
/// tab whose name is cut short or runs out of its tab.
fn name_faults(paint: &PaintDriver) -> Vec<String> {
    let top = paint.page_top() + 40.0;
    let mut faults = Vec::new();
    for (key, name) in PALETTES {
        let Some(tab) = sue_wm::dock::tab_place(&paint.ctx, key) else {
            continue;
        };
        // Named more than once around its header: the dock's tab and a
        // title of the palette's own.
        let drawn: Vec<egui::Rect> = paint
            .texts
            .iter()
            .filter(|(text, rect)| {
                text == name
                    && rect.top() >= top
                    && (rect.center().y - tab.center().y).abs() < tab.height() * 1.5
                    && (rect.center().x - tab.center().x).abs() < 400.0
            })
            .map(|(_, rect)| *rect)
            .collect();
        if drawn.len() > 1 {
            faults.push(format!("{name} is named {} times: {drawn:?}", drawn.len()));
        }
        // What the tab shows: its whole name inside it, or its icon alone;
        // never its name cut short.
        for (text, rect) in &paint.texts {
            if !tab.contains(rect.center()) {
                continue;
            }
            let cut = text.ends_with('\u{2026}')
                || (text != name && !text.is_empty() && name.starts_with(text.as_str()));
            if cut {
                faults.push(format!("the {name} tab shows {text:?}"));
            } else if text == name
                && (rect.left() < tab.left() - 0.5 || rect.right() > tab.right() + 0.5)
            {
                faults.push(format!("{name} runs out of its tab: {rect:?} in {tab:?}"));
            }
        }
    }
    faults
}

/// Where the button `index` of a floating palette's header is (roll up,
/// dock again, close), as the last frame drew it.
fn float_button(paint: &PaintDriver, key: &str, index: usize) -> Pos2 {
    paint
        .ctx
        .data(|data| {
            data.get_temp::<egui::Rect>(egui::Id::unique(("sue-paint-float-button", key, index)))
        })
        .expect("the header's buttons")
        .center()
}

/// A click at `at`, and the frames after.
fn click(paint: &mut PaintDriver, at: Pos2) {
    let press = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    paint.step(vec![egui::Event::PointerMoved(at)]);
    paint.step(vec![press(true)]);
    paint.step(vec![press(false)]);
    paint.settle(4);
}

/// Where the dock's chrome button `name` (such as `close-side-left`) was
/// drawn by the last frame.
fn chrome_button(paint: &PaintDriver, name: &str) -> egui::Rect {
    paint
        .ctx
        .data(|data| {
            data.get_temp::<(u64, egui::Rect)>(egui::Id::unique(("sue-paint-chrome-place", name)))
        })
        .unwrap_or_else(|| panic!("the {name} button"))
        .1
}

/// The buttons at the top of a side are the shared icon buttons: each
/// names itself on hover, and hiding the side and showing it again
/// brings its palettes back where they were.
#[test]
fn sue_paint_side_buttons_name_themselves_and_hide_and_show_a_side() {
    let mut paint = PaintDriver::fresh("paint-side-buttons");
    paint.settle(2);
    let top = paint.page_top() + 40.0;
    let before = below(&paint, "Sub Tool", top).expect("Sub Tool at the left");
    assert!(before.right() < 400.0, "{before:?}");
    let hide = chrome_button(&paint, "close-side-left");
    paint.step(vec![egui::Event::PointerMoved(hide.center())]);
    paint.settle(60);
    assert!(
        paint.rect_of("Hide palettes").is_some(),
        "its name on hover: {:?}",
        paint.texts
    );
    click(&mut paint, hide.center());
    assert!(
        below(&paint, "Sub Tool", top).is_none(),
        "the left side is hidden"
    );
    let open = chrome_button(&paint, "open-side-left");
    click(&mut paint, open.center());
    let after = below(&paint, "Sub Tool", top).expect("shown again");
    assert!(
        (after.center() - before.center()).length() < 2.0,
        "{before:?} then {after:?}"
    );
}
