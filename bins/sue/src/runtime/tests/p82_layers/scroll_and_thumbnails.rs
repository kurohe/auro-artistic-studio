#[test]
fn rename_lock_and_a_typed_opacity_keep_the_list_where_it_was_scrolled() {
    let mut driver = studio("p82-scrolled");
    // Scrolled into the middle of the list.
    let row = scroll_to(&mut driver, "L30");
    click(&mut driver, grip(&row, 0.5), egui::Modifiers::NONE);
    let before = places(&mut driver);
    let id = named(&driver, "L30");
    assert!(
        !before.iter().any(|(name, _)| name == "L60"),
        "the list is scrolled: {before:?}"
    );
    // Rename by a double click, typed over, Enter.
    let at = grip(&row, 0.5);
    for pressed in [true, false, true, false] {
        driver.step(vec![button(at, pressed, egui::Modifiers::NONE)]);
    }
    driver.settle(4);
    driver.step(vec![egui::Event::Text("Ink".to_owned())]);
    driver.step(vec![key(egui::Key::Enter, egui::Modifiers::NONE)]);
    driver.settle(4);
    let name = |driver: &PaintDriver| arena(driver).get_by_id(id).unwrap().name().to_owned();
    assert_eq!(name(&driver), "Ink", "{}", report(&mut driver));
    let renamed: Vec<(String, i32)> = before
        .iter()
        .map(|(name, top)| {
            let name = if name == "L30" { "Ink" } else { name.as_str() };
            (name.to_owned(), *top)
        })
        .collect();
    assert_eq!(places(&mut driver), renamed, "the list did not move");
    driver.command("edit.undo");
    driver.settle(3);
    assert_eq!(name(&driver), "L30");
    assert_eq!(places(&mut driver), before, "nor on undo");
    assert_eq!(picked(&mut driver), ["L30"], "and the layer stays picked");
    // Lock, from the palette's button.
    let steps = depth(&driver);
    let lock = look(&mut driver)
        .told
        .iter()
        .find(|(name, _, _)| name == "Lock Layer")
        .map(|(_, rect, _)| rect.center())
        .expect("the Lock Layer button");
    click(&mut driver, lock, egui::Modifiers::NONE);
    let locked = |driver: &PaintDriver| {
        arena(driver)
            .get_by_id(id)
            .unwrap()
            .property(picture::LOCKED)
            .and_then(sue_core::Value::as_bool)
            .unwrap_or(false)
    };
    assert!(locked(&driver), "L30 is locked");
    assert_eq!(depth(&driver), steps + 1);
    assert_eq!(places(&mut driver), before, "the list did not move");
    driver.command("edit.undo");
    driver.settle(3);
    assert!(!locked(&driver));
    // Opacity typed as a number: the field at the right of the slider.
    let field = look(&mut driver)
        .told
        .iter()
        .filter(|(name, _, _)| name == "Opacity")
        .map(|(_, rect, _)| *rect)
        .max_by(|a, b| a.left().total_cmp(&b.left()))
        .expect("the opacity field");
    let steps = depth(&driver);
    click(&mut driver, field.center(), egui::Modifiers::NONE);
    driver.step(vec![key(egui::Key::A, egui::Modifiers::COMMAND)]);
    driver.step(vec![egui::Event::Text("37".to_owned())]);
    driver.step(vec![key(egui::Key::Enter, egui::Modifiers::NONE)]);
    driver.settle(4);
    let opacity = |driver: &PaintDriver| {
        picture::LayerStyle::of(arena(driver).get_by_id(id).unwrap()).opacity
    };
    assert!(
        (opacity(&driver) - 0.37).abs() < 0.005,
        "typed 37: {}",
        opacity(&driver)
    );
    assert_eq!(depth(&driver), steps + 1, "one step");
    assert_eq!(places(&mut driver), before, "the list did not move");
    driver.command("edit.undo");
    driver.settle(3);
    assert!((opacity(&driver) - 1.0).abs() < 0.005, "undo: opaque again");
    assert_eq!(places(&mut driver), before);
    assert_eq!(picked(&mut driver), ["L30"]);
}

/// A few frames whose thumbnails are kept.
fn thumbs(driver: &mut PaintDriver) -> std::collections::BTreeMap<u64, u64> {
    let mut kept = Thumbs::default();
    for _ in 0..3 {
        frame(driver, Vec::new(), egui::Modifiers::NONE, &mut kept);
    }
    kept.0
}

#[test]
fn thumbnails_follow_a_stroke_and_its_undo() {
    let mut driver = studio("p82-thumbs");
    let row = scroll_to(&mut driver, "L60");
    click(&mut driver, grip(&row, 0.5), egui::Modifiers::NONE);
    let before = thumbs(&mut driver);
    assert!(before.len() >= 4, "the rows in sight have thumbnails");
    // Strokes side by side on L60, the layer being edited: enough paint
    // for a small picture of the layer to show it.
    let steps = depth(&driver);
    let middle = paint_middle(&driver.runtime);
    for line in 0..24 {
        let from = middle + vec2(-80.0, -40.0 + 3.0 * line as f32);
        let to = from + vec2(160.0, 0.0);
        let press = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        driver.step(vec![egui::Event::PointerMoved(from)]);
        driver.step(vec![press(from, true)]);
        for step in 1..=4 {
            let at = from + (to - from) * (step as f32 / 4.0);
            driver.step(vec![egui::Event::PointerMoved(at)]);
        }
        driver.step(vec![press(to, false)]);
        driver.settle(2);
    }
    driver.settle(8);
    let strokes = depth(&driver) - steps;
    assert!(strokes >= 20, "the strokes were drawn: {strokes}");
    let painted = thumbs(&mut driver);
    let changed: Vec<u64> = before
        .iter()
        .filter(|(key, pixels)| painted.get(*key) != Some(*pixels))
        .map(|(key, _)| *key)
        .collect();
    assert_eq!(
        changed.len(),
        1,
        "the painted layer's thumbnail shows the strokes, and only its"
    );
    for _ in 0..strokes {
        driver.command("edit.undo");
        driver.settle(1);
    }
    driver.settle(4);
    assert_eq!(depth(&driver), steps);
    assert_eq!(
        thumbs(&mut driver),
        before,
        "undone, it shows the layer as it was"
    );
}
