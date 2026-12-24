#[test]
fn sue_paint_light_table_box_scales_turns_and_flips_its_layers() {
    // AB-8, ABV-17: the Light table tool's box with corner handles and a
    // turning handle on a stalk, scale, turn and flip, each one step.
    let mut driver = PaintDriver::new("paint-light-box");
    let middle = paint_middle(&driver.runtime);
    driver.command("layer.new");
    driver.settle(2);
    filled_box(
        &mut driver,
        middle - vec2(40.0, 20.0),
        middle + vec2(40.0, 20.0),
    );
    driver.command("select.none");
    let reference = top(&driver);
    driver.new_timeline();
    driver.command("anim.cel.new");
    driver.settle(2);
    driver.command("layer.select_below");
    driver.command("anim.light_table.register_general");
    driver.command("anim.light_table.tool");
    driver.settle(4);
    let place = |driver: &PaintDriver| {
        sue_paint::anim::Place::of(arena(driver).get_by_id(reference).unwrap())
    };
    // The box is around the drawing: its bottom right corner outward.
    let corner = mark(&driver, "light.corner.2");
    assert!(
        corner.x > middle.x + 20.0 && corner.y > middle.y + 10.0,
        "{corner:?}"
    );
    undo_pair(&mut driver, "Light table scale", |driver| {
        drag_with(
            driver,
            corner,
            corner + vec2(40.0, 20.0),
            egui::Modifiers::NONE,
        );
    });
    assert!(place(&driver).scale > 1.2, "{:?}", place(&driver));
    let top_left = mark(&driver, "light.corner.0");
    assert!(
        top_left.distance(middle - vec2(40.0, 20.0)) < 6.0,
        "the far corner stayed: {top_left:?}"
    );
    // The stalk turns it.
    let stalk = mark(&driver, "light.stalk");
    undo_pair(&mut driver, "Light table turn", |driver| {
        drag_with(
            driver,
            stalk,
            stalk + vec2(80.0, 40.0),
            egui::Modifiers::NONE,
        );
    });
    assert!(place(&driver).degrees.abs() > 10.0, "{:?}", place(&driver));
    // Flip, from the box's launcher.
    undo_pair(&mut driver, "Light table flip", |driver| {
        click_button(driver, "launcher.light.flip");
    });
    assert!(place(&driver).flip);
    // Reset, from the same launcher: back where it was.
    click_button(&mut driver, "anim.light_table.reset");
    assert!(place(&driver).is_still(), "{:?}", place(&driver));
    // Alt and a drag puts the centre of rotation on the top left corner,
    // which changes nothing in the document; a turn then keeps that
    // corner.
    let corner = mark(&driver, "light.corner.0");
    let (before, steps) = (bytes(&driver), depth(&driver));
    let centre = mark(&driver, "light.centre");
    drag_with(
        &mut driver,
        centre + vec2(6.0, 4.0),
        corner,
        egui::Modifiers::ALT,
    );
    assert_eq!(bytes(&driver), before, "moving the centre is no edit");
    assert_eq!(depth(&driver), steps);
    assert!(mark(&driver, "light.centre").distance(corner) < 2.0);
    let stalk = mark(&driver, "light.stalk");
    undo_pair(&mut driver, "Light table turn about the corner", |driver| {
        drag_with(
            driver,
            stalk,
            stalk + vec2(80.0, 40.0),
            egui::Modifiers::NONE,
        );
    });
    assert!(place(&driver).degrees.abs() > 10.0, "{:?}", place(&driver));
    // Turned about it: the corner and the centre stay where they were.
    let shown = mark(&driver, "light.corner.0");
    assert!(
        shown.distance(corner) < 3.0,
        "the corner stayed: {shown:?} {corner:?}"
    );
    let centre = mark(&driver, "light.centre");
    assert!(
        centre.distance(corner) < 3.0,
        "the centre stayed on it: {centre:?} {corner:?}"
    );
}

#[test]
fn sue_paint_object_handles_key_a_layer_with_keyframes() {
    // AB-1: with keyframes on a layer, the Object tool's box round its
    // drawing moves, scales and turns it, each a key at the frame shown
    // in one undo step. (Turning keyframes on has no menu item yet, P4-7
    // adds it; the model's edit is applied here as that item will.)
    let mut driver = PaintDriver::new("paint-keyed-object");
    let middle = paint_middle(&driver.runtime);
    filled_box(
        &mut driver,
        middle - vec2(40.0, 20.0),
        middle + vec2(40.0, 20.0),
    );
    driver.command("select.none");
    driver.settle(2);
    let layer = layers(&driver)
        .into_iter()
        .find(|layer| drawn(&driver, *layer).is_some())
        .expect("the drawn layer");
    let mut on = sue_paint::anim::motion::enable_keyframes(layer, true);
    sue_core::ReversibleTransaction::apply(&mut on, &mut driver.runtime.engine.world.arena)
        .unwrap();
    driver.command("tool.operation");
    driver.settle(4);
    let size =
        sue_model::picture::size(arena(&driver).get_by_id(picture(&driver)).unwrap()).unwrap();
    let pose = |driver: &PaintDriver| {
        // No timeline: frames go at Sue Paint's 24 a second.
        let rate = sue_core::Rate::new(24, 1);
        sue_paint::anim::motion::pose(
            arena(driver),
            layer,
            sue_paint::camera::time_of(0, rate),
            size,
        )
        .unwrap()
    };
    let inside = mark(&driver, "keyed.middle") + vec2(10.0, 5.0);
    undo_pair(&mut driver, "Object move key", |driver| {
        drag_with(
            driver,
            inside,
            inside + vec2(60.0, 0.0),
            egui::Modifiers::SHIFT,
        );
    });
    let moved = pose(&driver);
    assert!(moved.position[0] > 50.0, "moved across: {moved:?}");
    assert!(moved.position[1].abs() < 0.5, "Shift kept it level");
    let corner = mark(&driver, "keyed.corner.2");
    undo_pair(&mut driver, "Object scale key", |driver| {
        drag_with(
            driver,
            corner,
            corner + vec2(40.0, 20.0),
            egui::Modifiers::NONE,
        );
    });
    assert!(pose(&driver).scale > 1.2, "{:?}", pose(&driver));
    let stalk = mark(&driver, "keyed.stalk");
    undo_pair(&mut driver, "Object turn key", |driver| {
        drag_with(
            driver,
            stalk,
            stalk + vec2(80.0, 30.0),
            egui::Modifiers::NONE,
        );
    });
    assert!(pose(&driver).rotation.abs() > 10.0, "{:?}", pose(&driver));
    assert!(
        !sue_paint::anim::motion::key_times(arena(&driver), layer).is_empty(),
        "keyed"
    );
}
