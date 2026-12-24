/// 00:52:33: one button per folder of the Material palette, each showing
/// it open at that folder, and the same in Window, Material Folders.
#[test]
fn step_00_52_33_one_material_palette_button_per_folder() {
    let mut paint = PaintDriver::new("p6-material-folders");
    let window = menu_commands("Window");
    let kinds = sue_paint::materials::MaterialKinds::builtin();
    for kind in kinds.iter() {
        let command = format!("material.folder.{}", kind.id);
        assert!(window.contains(&command), "{command}");
    }
    let balloons = material_folder(&mut paint, "Balloons");
    let names_of = |thumbs: &[(String, egui::Rect)]| -> Vec<String> {
        thumbs.iter().map(|(name, _)| name.clone()).collect()
    };
    assert!(names_of(&balloons).contains(&"Round balloon".to_owned()));
    assert!(!names_of(&balloons).contains(&"Dot gradation".to_owned()));
    let tones = material_folder(&mut paint, "Patterns");
    assert!(names_of(&tones).contains(&"Dot gradation".to_owned()));
    assert!(names_of(&tones).contains(&"Line gradation".to_owned()));
    assert_eq!(names_of(&tones).len(), 2, "the two gradations are the only patterns");
    assert!(!names_of(&tones).contains(&"Round balloon".to_owned()));
    // From the Window menu: the palette at Effect lines.
    paint.command("material.folder.sue_paint.effect");
    paint.settle(6);
    let seen = names(&mut paint);
    assert!(seen.contains(&"Focus lines".to_owned()), "{seen:?}");
    assert!(!seen.contains(&"Dot gradation".to_owned()));
}

/// 00:54:01 and 00:54:15: monochrome patterns and manga materials (effect
/// lines, balloons, frames) of Sue Paint's own making, put on the canvas
/// from the Material palette.
#[test]
fn step_00_54_01_monochrome_patterns_and_manga_materials_of_sue_paints_own() {
    let mut paint = PaintDriver::new("p6-manga-materials");
    let library = sue_paint::materials::library(None);
    let of = |kind: &str| library.iter().filter(|m| m.kind == kind).count();
    assert_eq!(of(sue_paint::materials::PATTERN), 2, "the two gradations");
    assert!(of(sue_paint::materials::EFFECT) >= 5, "effect lines");
    assert!(of(sue_paint::materials::BALLOON) >= 5, "balloons");
    let size = |paint: &PaintDriver| {
        paint
            .runtime
            .engine
            .world
            .arena
            .get_by_id(picture(paint))
            .ok()
            .and_then(sue_model::picture::size)
            .unwrap()
    };
    let [w, h] = size(&paint);
    let alpha = |paint: &PaintDriver, layer, x: u32, y: u32| {
        pixels(paint, layer)[((y * w + x) * 4 + 3) as usize]
    };
    // Focus lines: over the canvas, the middle left clear.
    let effects = material_folder(&mut paint, "Effect lines");
    let count = layers(&paint).len();
    let stack = layers(&paint);
    let to = middle(&paint);
    undo_pair(
        &mut paint,
        "focus lines dropped on the canvas",
        |paint| {
            paint.drag(
                thumb(&effects, "Focus lines").center(),
                to,
                egui::PointerButton::Primary,
            );
        },
        |paint| layers(paint).len() == count + 1,
    );
    let lines = added(&paint, &stack);
    assert_eq!(alpha(&paint, lines, w / 2, h / 2), 0, "the middle is clear");
    let edge: u32 = (0..w).map(|x| u32::from(alpha(&paint, lines, x, 2))).sum();
    assert!(edge > 255 * w / 20, "lines reach the edge: {edge}");
    // A balloon: white inside, its outline in the drawing color.
    let balloons = material_folder(&mut paint, "Balloons");
    let count = layers(&paint).len();
    let stack = layers(&paint);
    undo_pair(
        &mut paint,
        "a balloon dropped on the canvas",
        |paint| {
            paint.drag(
                thumb(&balloons, "Round balloon").center(),
                to,
                egui::PointerButton::Primary,
            );
        },
        |paint| layers(paint).len() == count + 1,
    );
    let balloon = added(&paint, &stack);
    let bytes = pixels(&paint, balloon);
    let opaque: Vec<&[u8; 4]> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[3] == 255)
        .collect();
    assert!(
        opaque.iter().any(|pixel| pixel[..3] == [255, 255, 255]),
        "white paper"
    );
    assert!(opaque.iter().any(|pixel| pixel[0] < 40), "a dark outline");
    // A monochrome pattern covers the canvas in the drawing color.
    let patterns = material_folder(&mut paint, "Patterns");
    let count = layers(&paint).len();
    let stack = layers(&paint);
    undo_pair(
        &mut paint,
        "a pattern dropped on the canvas",
        |paint| {
            paint.drag(
                thumb(&patterns, "Herringbone").center(),
                to,
                egui::PointerButton::Primary,
            );
        },
        |paint| layers(paint).len() == count + 1,
    );
    // Its ink reaches every corner of the canvas, in the drawing color
    // (black), and leaves room between its lines.
    let pattern = added(&paint, &stack);
    let bytes = pixels(&paint, pattern);
    let inked: Vec<&[u8; 4]> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[3] > 128)
        .collect();
    let share = inked.len() as f32 / (bytes.len() / 4) as f32;
    assert!((0.05..0.8).contains(&share), "lines and room: {share}");
    assert!(
        inked.iter().all(|pixel| pixel[..3] == [0, 0, 0]),
        "black ink"
    );
    for (x, y) in [(0, 0), (w - 24, 0), (0, h - 24), (w - 24, h - 24)] {
        let corner: u32 = (0..24)
            .flat_map(|dy| (0..24).map(move |dx| (x + dx, y + dy)))
            .map(|(x, y)| u32::from(alpha(&paint, pattern, x, y)))
            .sum();
        assert!(corner > 0, "ink at the corner {x}, {y}");
    }
}

// E. 3D.

fn model_bytes(paint: &PaintDriver, layer: sue_core::EntityId) -> Vec<u8> {
    let arena = &paint.runtime.engine.world.arena;
    let mut out = sue_core::codec::Writer::new();
    arena
        .get_by_id(sue_paint::three::model_of(arena, layer).unwrap())
        .unwrap()
        .encode(&mut out);
    out.into_bytes()
}

/// 00:58:39: a pose dragged from the Material palette onto a drawing
/// figure on the canvas poses that figure, though another layer is the
/// current one; let go where no figure is, it makes one in that pose.
#[test]
fn step_00_58_39_drag_a_pose_onto_a_3d_model() {
    let mut paint = PaintDriver::new("p6-pose-drag");
    paint.command("layer.new.figure");
    paint.settle(6);
    let figure = layers(&paint).last().unwrap().id;
    assert!(sue_paint::three::is_3d(
        &paint.runtime.engine.world.arena,
        figure
    ));
    // The figure shows in the middle of the canvas.
    let [w, h] = paint
        .runtime
        .engine
        .world
        .arena
        .get_by_id(picture(&paint))
        .ok()
        .and_then(sue_model::picture::size)
        .unwrap();
    let raster = pixels(&paint, figure);
    assert!(
        raster[(((h / 2) * w + w / 2) * 4 + 3) as usize] > 0,
        "the figure covers the middle"
    );
    // Another layer is the current one.
    let above = new_layer(&mut paint);
    let poses = material_folder(&mut paint, "Poses");
    let count = layers(&paint).len();
    let start = model_bytes(&paint, figure);
    let to = middle(&paint);
    let t_pose = thumb(&poses, "T-pose");
    undo_pair(
        &mut paint,
        "T-pose dropped onto the figure",
        |paint| {
            paint.drag(t_pose.center(), to, egui::PointerButton::Primary);
        },
        |paint| model_bytes(paint, figure) != start,
    );
    assert_eq!(layers(&paint).len(), count, "no layer was added");
    let arena = &paint.runtime.engine.world.arena;
    let model = arena
        .get_by_id(sue_paint::three::model_of(arena, figure).unwrap())
        .unwrap();
    assert_eq!(
        sue_paint::figure::Pose::of(model),
        sue_paint::figure::Body::of(model).preset(1),
        "in the T-pose"
    );
    assert!(pixels(&paint, above).iter().all(|byte| *byte == 0));
    // Let go on empty canvas: a new figure in that pose.
    let corner = middle(&paint) + vec2(-300.0, -200.0);
    undo_pair(
        &mut paint,
        "a pose dropped where no figure is",
        |paint| {
            paint.drag(t_pose.center(), corner, egui::PointerButton::Primary);
        },
        |paint| layers(paint).len() == count + 1,
    );
}

/// 00:58:56 to 00:59:19: 3D backgrounds and small objects of Sue Paint's
/// own, each put on the canvas as a 3D layer. (Characters with physics
/// are Clip Studio's downloaded character models: excluded, as the
/// owner excluded material downloads.)
#[test]
fn step_00_58_56_3d_backgrounds_and_small_objects() {
    let mut paint = PaintDriver::new("p6-3d-materials");
    for (folder, name) in [("3D backgrounds", "Room"), ("3D objects", "Chair")] {
        let thumbs = material_folder(&mut paint, folder);
        assert!(thumbs.len() >= 5, "{folder}: {thumbs:?}");
        let count = layers(&paint).len();
        let stack = layers(&paint);
        let to = middle(&paint);
        undo_pair(
            &mut paint,
            name,
            |paint| {
                paint.drag(
                    thumb(&thumbs, name).center(),
                    to,
                    egui::PointerButton::Primary,
                );
            },
            |paint| layers(paint).len() == count + 1,
        );
        // The layer it made (not the one made before it).
        let layer = added(&paint, &stack);
        assert_eq!(
            layers(&paint)
                .iter()
                .find(|info| info.id == layer)
                .map(|info| info.name.clone()),
            Some(name.to_owned())
        );
        let arena = &paint.runtime.engine.world.arena;
        assert!(
            sue_paint::three::is_3d(arena, layer),
            "{name} is a 3D layer"
        );
        assert!(ink(&paint, layer) > 0, "{name} shows");
        // A background is seen from inside, where a person would stand:
        // it fills the canvas (a room has walls, a floor and a ceiling all
        // round); an object stands in the middle with room round it.
        let shown = pixels(&paint, layer);
        let covered = shown
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel[3] > 0)
            .count() as f32
            / (shown.len() / 4) as f32;
        if folder == "3D backgrounds" {
            assert!(covered > 0.95, "{name} fills the canvas: {covered}");
        } else {
            assert!(covered < 0.5, "{name} stands in the middle: {covered}");
        }
    }
}
