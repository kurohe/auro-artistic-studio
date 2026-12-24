/// 00:10:49 and 00:13:54: Layer Property's tone offers the Ellipse,
/// Heart and Flower dots, each drawn its own way, and Noise with its size
/// and factor, which change how the noise looks.
#[test]
fn fg_001049_fg_001354_tone_dot_shapes_and_noise() {
    let _english = sue_lang::scope(sue_lang::ENGLISH);
    let mut driver = open("tone");
    let layer = new_layer(&mut driver);
    fill_with(&mut driver, layer, |_, _| [150, 150, 150, 255]);
    run(&mut driver, "window.layer_property");
    let tone = control(&mut driver, "Tone");
    click(&mut driver, tone.center());
    let mut looks = Vec::new();
    for (index, shape) in [(0, "Circle"), (7, "Ellipse"), (8, "Heart"), (9, "Flower")] {
        choose(&mut driver, "Dot shape", index, shape);
        looks.push(tone_look(&driver));
    }
    for i in 0..looks.len() {
        for j in i + 1..looks.len() {
            assert_ne!(looks[i], looks[j], "shapes {i} and {j} differ");
        }
    }
    choose(&mut driver, "Dot shape", 5, "Noise");
    assert!(shows(&mut driver, "Noise size"), "{:?}", driver.texts);
    assert!(shows(&mut driver, "Noise factor"));
    let fine = tone_look(&driver);
    set(&mut driver, "Noise size", "6");
    let coarse = tone_look(&driver);
    assert_ne!(fine, coarse, "the size changes the grain");
    set(&mut driver, "Noise factor", "0");
    let veil = tone_look(&driver);
    let distinct: std::collections::BTreeSet<u8> = veil.iter().copied().collect();
    assert!(distinct.len() <= 3, "no factor: an even veil: {distinct:?}");
}

// ----- 00:24:07: Selection pen hardness, density, stabilization --------------

/// 00:24:07: the Selection pen shows Blur edge, Brush density and
/// Stabilization; at 50 % density it selects half.
#[test]
fn fg_002407_selection_pen_blur_edge_density_and_stabilization() {
    let _english = sue_lang::scope(sue_lang::ENGLISH);
    let mut driver = open("selection-pen");
    pick(&mut driver, "selection", "Selection pen");
    detail(&mut driver, "Correction");
    assert!(shows(&mut driver, "Stabilization"), "{:?}", driver.texts);
    detail(&mut driver, "Ink");
    assert!(shows(&mut driver, "Brush density"), "{:?}", driver.texts);
    detail(&mut driver, "Brush Tip");
    assert!(shows(&mut driver, "Blur edge"), "{:?}", driver.texts);
    detail(&mut driver, "Ink");
    set(&mut driver, "Brush density", "50");
    close_detail(&mut driver);
    let m = middle(&driver);
    stroke(&mut driver, m + vec2(-80.0, 0.0), m + vec2(80.0, 0.0));
    // The selection, cut to a layer: half of a filled layer comes along.
    let layer = new_layer(&mut driver);
    run(&mut driver, "edit.fill");
    let at = under(&driver, m);
    let alpha = pixel(&driver, layer, at)[3];
    assert!(
        (110..=145).contains(&alpha),
        "half selected, half filled: {alpha}"
    );
}

// ----- 00:16:15, FGV-12: Save all settings as default ------------------------

// ----- 00:45:18, 00:45:55, FG-11, FGV-48: Register Material and its tip ------

/// 00:45:18, FG-11 and FGV-48: Register Material asks for the save place,
/// tags, brush tip and paper use, scaling ratio, tiling and layer order;
/// 00:45:55: the brush tip it made is found in Sub Tool Detail's tip
/// picker by a tag and becomes the brush's tip, and the Texture row
/// offers it as a paper.
#[test]
fn fg_004518_fg_004555_fg11_fgv48_register_material_and_pick_its_tip_by_tag() {
    let _english = sue_lang::scope(sue_lang::ENGLISH);
    let mut driver = open("register");
    let layer = new_layer(&mut driver);
    fill_with(&mut driver, layer, |x, y| {
        if x < 40 && y < 40 && (x + y) % 7 < 3 {
            [20, 90, 30, 255]
        } else {
            [0, 0, 0, 0]
        }
    });
    run(&mut driver, "edit.material.image");
    widgets(&mut driver);
    for row in [
        "Save location",
        "Tags",
        "Use for brush tip shape",
        "Use for paper texture",
        "Scaling ratio",
        "Tiling",
        "Layer order",
    ] {
        assert!(shows(&mut driver, row), "{row}: {:?}", driver.texts);
    }
    let name = control(&mut driver, "Material name");
    super::paint_anim::type_into(&mut driver, name, "Leafy");
    let tags = control(&mut driver, "Tags");
    super::paint_anim::type_into(&mut driver, tags, "foliage, green");
    driver.click_text("Use for brush tip shape");
    driver.click_text("Use for paper texture");
    driver.click_text("Tiling");
    choose(
        &mut driver,
        "Layer order",
        1,
        "At the top of the Layer palette",
    );
    driver.click_text("OK");
    driver.settle(6);
    let files: Vec<std::path::PathBuf> = walk(&driver.root);
    assert!(
        files.iter().any(|p| p.ends_with("Leafy.suematerial")),
        "its settings kept: {files:?}"
    );
    assert!(
        files
            .iter()
            .any(|p| p.ends_with("tips/Leafy.png") || p.ends_with("tips\\Leafy.png")),
        "kept with the brush tips too: {files:?}"
    );
    // 00:45:55: picked by its tag.
    pick(&mut driver, "brush", "Oil paint");
    detail(&mut driver, "Brush Tip");
    driver.click_text("Material");
    let field = control(&mut driver, "Search tips");
    super::paint_anim::type_into(&mut driver, field, "foliage");
    click_last(&mut driver, "Leafy (foliage, green)");
    widgets(&mut driver);
    assert!(
        driver.texts.iter().any(|(text, _)| text == "Leafy"),
        "the tip is the material: {:?}",
        driver.texts
    );
    // The paper: offered in the Texture row.
    detail(&mut driver, "Texture");
    let texture = control(&mut driver, "Texture");
    click(&mut driver, texture.center());
    driver.settle(3);
    assert!(
        driver.texts.iter().any(|(text, _)| text == "Leafy"),
        "a paper too: {:?}",
        driver.texts
    );
    driver.step(vec![key(Key::Escape, Modifiers::NONE)]);
    close_detail(&mut driver);
}

/// Every file under `dir`.
fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                out.extend(walk(&path));
            } else {
                out.push(path);
            }
        }
    }
    out
}
