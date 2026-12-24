use super::*;

fn covered(buffers: &Buffers) -> usize {
    (0..buffers.depth.len())
        .filter(|at| buffers.covered(*at))
        .count()
}

#[test]
fn shapes_render_with_outlines_and_folds() {
    let size = [120, 90];
    let cube = shape(0).to_mesh();
    assert_eq!(cube.indices().len(), 36, "twelve triangles");
    let view = View3D::default();
    let buffers = render_buffers(&cube, &view, size);
    let area = covered(&buffers);
    assert!(area > 1500 && area < 120 * 90 / 2, "{area}");
    assert!(buffers.covered(60 + 45 * 120), "the middle");
    assert!(!buffers.covered(0), "the corner is clear");
    // Closer is bigger.
    let near = render_buffers(
        &cube,
        &View3D {
            distance: 2.2,
            ..view
        },
        size,
    );
    assert!(covered(&near) > area);
    // Lines: the outline and the cube's edges, not its flat faces.
    let line = lines(&buffers, 1.0, 40.0);
    let inked = line.iter().filter(|value| **value > 0.0).count();
    assert!(inked > 150 && inked < area / 2, "{inked}");
    // Each style draws.
    for style in 0..3 {
        let drawn = draw(&buffers, &View3D { style, ..view }).unwrap();
        let alpha = |x: u32, y: u32| drawn.bytes().unwrap()[((y * 120 + x) * 4 + 3) as usize];
        assert_eq!(alpha(0, 0), 0);
        if style != 1 {
            assert_eq!(alpha(60, 45), 255, "shaded inside");
        }
    }
    // A sphere has an outline but no folds inside.
    let sphere = render_buffers(&shape(1).to_mesh(), &view, size);
    let line = lines(&sphere, 1.0, 40.0);
    let middle = (40..50).flat_map(|y| (55..65).map(move |x| y * 120 + x));
    assert!(
        middle.clone().all(|at| line[at] == 0.0),
        "smooth in the middle"
    );
    assert!(line.iter().any(|value| *value > 0.0));
    for (kind, name) in SHAPES.iter().enumerate() {
        assert!(!shape(kind).to_mesh().indices().is_empty(), "{name}");
    }
}

#[test]
fn shadows_fall_and_lines_take_their_color() {
    // A cube standing on a wide floor, lit from above.
    let mut geometry = shape(0);
    let floor: Vec<u32> = [
        [-4.0, -1.0, -4.0],
        [-4.0, -1.0, 4.0],
        [4.0, -1.0, 4.0],
        [4.0, -1.0, -4.0],
    ]
    .iter()
    .map(|point| geometry.add_point(*point))
    .collect();
    geometry.add_prim(PrimKind::Polygon, &floor).unwrap();
    let mesh = geometry.to_mesh();
    let view = View3D {
        pitch: 40.0,
        distance: 3.0,
        light: 180.0,
        style: 0,
        ..View3D::default()
    };
    let size = [160, 120];
    let mean = |buffers: &Buffers| {
        let lit: Vec<f32> = (0..buffers.light.len())
            .filter(|at| buffers.covered(*at))
            .map(|at| buffers.light[at])
            .collect();
        lit.iter().sum::<f32>() / lit.len() as f32
    };
    let open = render_buffers(&mesh, &view, size);
    let shaded = render_buffers(
        &mesh,
        &View3D {
            shadows: true,
            ..view
        },
        size,
    );
    assert_eq!(covered(&open), covered(&shaded), "the same model");
    assert!(mean(&shaded) < mean(&open) - 0.005, "a shadow fell");
    let ambient = render_buffers(
        &mesh,
        &View3D {
            ambient: 1.0,
            ..view
        },
        size,
    );
    assert!(
        ambient
            .light
            .iter()
            .all(|light| *light == 0.0 || *light == 1.0)
    );
    // Red lines at half opacity.
    let drawn = draw(
        &open,
        &View3D {
            style: 1,
            line_color: [255, 0, 0],
            line_opacity: 0.5,
            ..view
        },
    )
    .unwrap();
    let bytes = drawn.bytes().unwrap();
    let inked: Vec<&[u8]> = bytes.chunks(4).filter(|pixel| pixel[3] > 0).collect();
    assert!(!inked.is_empty());
    assert!(
        inked
            .iter()
            .all(|pixel| pixel[0] == 255 && pixel[1] == 0 && pixel[3] <= 128)
    );
}

#[test]
fn the_light_can_follow_the_camera_and_fog_rises_from_the_foot() {
    let size = [120, 90];
    let ball = shape(1).to_mesh();
    // Where the brightest light falls on the screen, across.
    let bright_x = |view: &View3D| {
        let buffers = render_buffers(&ball, view, size);
        let (index, _) = buffers
            .light
            .iter()
            .enumerate()
            .filter(|(at, _)| buffers.covered(*at))
            .fold(
                (0, -1.0),
                |best, (at, light)| {
                    if *light > best.1 { (at, *light) } else { best }
                },
            );
        (index % 120) as i64
    };
    let still = View3D {
        follow_light: false,
        ..View3D::default()
    };
    let turned = |view: View3D| View3D {
        yaw: view.yaw + 90.0,
        ..view
    };
    // Fixed: the lit side moves on the screen as the camera goes round.
    assert!((bright_x(&still) - bright_x(&turned(still))).abs() > 15);
    // Following: it stays where it was.
    let carried = View3D {
        follow_light: true,
        ..still
    };
    assert!((bright_x(&carried) - bright_x(&turned(carried))).abs() <= 3);
    // Fog: thick at the foot, none at the top, and it whitens there.
    let foggy = View3D {
        fog: 1.0,
        fog_height: 0.6,
        style: 0,
        ..View3D::default()
    };
    let buffers = render_buffers(&ball, &foggy, size);
    let rows: Vec<usize> = (0..120 * 90).filter(|at| buffers.covered(*at)).collect();
    let (top, bottom) = (rows[0], rows[rows.len() - 1]);
    assert!(
        buffers.fog[bottom] > 0.5,
        "the foot: {}",
        buffers.fog[bottom]
    );
    assert!(buffers.fog[top] < 0.05, "the top: {}", buffers.fog[top]);
    let drawn = draw(&buffers, &foggy).unwrap();
    let clear = draw(
        &render_buffers(&ball, &View3D { fog: 0.0, ..foggy }, size),
        &foggy,
    )
    .unwrap();
    assert!(drawn.bytes().unwrap()[bottom * 4] > clear.bytes().unwrap()[bottom * 4]);
}

#[test]
fn camera_presets_look_from_each_side() {
    let view = View3D {
        pan: [0.3, 0.2],
        ..View3D::default()
    };
    let front = view.preset(0);
    assert_eq!((front.yaw, front.pitch, front.pan), (0.0, 0.0, [0.0; 2]));
    assert_eq!(view.preset(1).yaw, 180.0);
    assert_eq!(view.preset(4).pitch, 89.0);
    assert_eq!(view.preset(5).pitch, -89.0);
    assert_eq!(view.preset(3).distance, view.distance, "the rest kept");
    // Every view is a property, and comes back.
    let mut arena = Arena::new();
    let layer = Entity::empty("3D", CLASS);
    let id = layer.id();
    arena.insert_keep_id(layer).unwrap();
    let look = View3D {
        shadows: true,
        line_color: [10, 20, 30],
        intensity: 1.5,
        ..front
    };
    for mut set in look.edits(id) {
        sue_core::ReversibleTransaction::apply(&mut set, &mut arena).unwrap();
    }
    assert_eq!(View3D::of(arena.get_by_id(id).unwrap()), look);
}

#[test]
fn a_3d_layer_shows_its_model_and_turns_as_one_step() {
    let mut arena = Arena::new();
    let (mut edit, picture_id) = crate::doc::create(&crate::doc::NewPicture {
        width: 100,
        height: 80,
        ..crate::doc::NewPicture::default()
    })
    .unwrap();
    sue_core::ReversibleTransaction::apply(&mut edit, &mut arena).unwrap();
    let model = Entity::empty("Cube", sue_model::class::MODEL).with_ext(shape(0));
    let model_id = model.id();
    let below = crate::doc::layers(&arena, picture_id)
        .last()
        .map(|info| info.id);
    let (mut edit, layer) = new_layer(&arena, picture_id, below, "Cube", model).unwrap();
    sue_core::ReversibleTransaction::apply(&mut edit, &mut arena).unwrap();
    assert!(is_3d(&arena, layer));
    assert_eq!(model_of(&arena, layer), Some(model_id));
    let before = crate::doc::raster(&arena, layer)
        .unwrap()
        .bytes()
        .unwrap()
        .to_vec();
    assert!(before.chunks(4).any(|pixel| pixel[3] > 0), "the cube shows");
    let turned = View3D {
        yaw: 80.0,
        ..View3D::of(arena.get_by_id(layer).unwrap())
    };
    let mut turn = set_view(&arena, layer, &turned, "Turn Camera").unwrap();
    sue_core::ReversibleTransaction::apply(&mut turn, &mut arena).unwrap();
    assert_eq!(View3D::of(arena.get_by_id(layer).unwrap()).yaw, 80.0);
    assert_ne!(
        crate::doc::raster(&arena, layer).unwrap().bytes().unwrap(),
        &before[..]
    );
    sue_core::ReversibleTransaction::revert(&mut turn, &mut arena).unwrap();
    assert_eq!(
        crate::doc::raster(&arena, layer).unwrap().bytes().unwrap(),
        &before[..],
        "undone"
    );
}

#[test]
fn an_object_is_placed_turned_sized_and_put_on_the_ground_as_one_step() {
    let mut arena = Arena::new();
    let (mut edit, picture_id) = crate::doc::create(&crate::doc::NewPicture {
        width: 100,
        height: 80,
        ..crate::doc::NewPicture::default()
    })
    .unwrap();
    sue_core::ReversibleTransaction::apply(&mut edit, &mut arena).unwrap();
    let model = Entity::empty("Cube", sue_model::class::MODEL).with_ext(shape(0));
    let model_id = model.id();
    let (mut edit, layer) = new_layer(&arena, picture_id, None, "Cube", model).unwrap();
    sue_core::ReversibleTransaction::apply(&mut edit, &mut arena).unwrap();
    let pixels = |arena: &Arena| {
        crate::doc::raster(arena, layer)
            .unwrap()
            .bytes()
            .unwrap()
            .to_vec()
    };
    let ink = |bytes: &[u8]| bytes.chunks(4).filter(|p| p[3] > 0).count();
    let before = pixels(&arena);
    let props_before = arena.get_by_id(model_id).unwrap().properties().clone();
    // Placing as made changes nothing it draws.
    let same = set_placement(&arena, layer, &Placement::default(), "Place").unwrap();
    let mut same = same;
    sue_core::ReversibleTransaction::apply(&mut same, &mut arena).unwrap();
    assert_eq!(pixels(&arena), before, "as made draws as before");
    sue_core::ReversibleTransaction::revert(&mut same, &mut arena).unwrap();
    // Half the size draws less; the camera does not follow it.
    let small = Placement {
        scale: 0.5,
        ..Placement::default()
    };
    let mut shrink = set_placement(&arena, layer, &small, "Object Scale").unwrap();
    sue_core::ReversibleTransaction::apply(&mut shrink, &mut arena).unwrap();
    assert!(ink(&pixels(&arena)) * 2 < ink(&before), "smaller");
    assert_eq!(Placement::of(arena.get_by_id(model_id).unwrap()), small);
    sue_core::ReversibleTransaction::revert(&mut shrink, &mut arena).unwrap();
    assert_eq!(pixels(&arena), before, "undone");
    assert_eq!(
        arena.get_by_id(model_id).unwrap().properties(),
        &props_before,
        "no property left behind"
    );
    sue_core::ReversibleTransaction::apply(&mut shrink, &mut arena).unwrap();
    assert_eq!(
        Placement::of(arena.get_by_id(model_id).unwrap()),
        small,
        "redone"
    );
    // A turn about up moves a corner; Put on the ground lifts the cube
    // so its lowest corner touches height 0.
    let turned = Placement {
        turn: [45.0, 30.0, 0.0],
        ..small
    };
    let corner = turned.apply([1.0, 1.0, 1.0]);
    assert!((corner[1] - small.apply([1.0, 1.0, 1.0])[1]).abs() > 0.05);
    let model = arena.get_by_id(model_id).unwrap();
    let low = lowest(model, &turned).unwrap();
    assert!(low < 0.0, "the turned cube reaches below the ground: {low}");
    let grounded = Placement {
        position: [0.0, -low, 0.0],
        ..turned
    };
    assert!(lowest(model, &grounded).unwrap().abs() < 1e-4);
    // Kept on the model, and read back clamped.
    let wild = Entity::empty("Cube", sue_model::class::MODEL)
        .with_property(OBJECT_SCALE, Value::from(500.0))
        .with_property(OBJECT_X, Value::from(f64::NAN));
    let read = Placement::of(&wild);
    assert_eq!(read.scale, 20.0);
    assert_eq!(read.position[0], 0.0);
}

#[test]
fn manga_perspective_keeps_the_middle_and_grows_what_comes_near() {
    let size = [200, 200];
    let frame = ([0.0, 0.0, 0.0], 2.0);
    let plain = View3D {
        yaw: 0.0,
        pitch: 0.0,
        ..View3D::default()
    };
    let manga = View3D {
        manga: 1.0,
        ..plain
    };
    let (fov, distance) = manga.lens();
    assert_eq!(fov, View3D::MANGA_FOV);
    assert!(distance < plain.distance, "nearer");
    let half = |degrees: f32| (degrees.to_radians() / 2.0).tan();
    assert!((distance * half(fov) - plain.distance * half(plain.fov)).abs() < 1e-4);
    assert_eq!(plain.lens(), (plain.fov, plain.distance), "off: as set");
    let see = |view: &View3D, p: [f32; 3]| Camera::new(view, size, frame).project(p).unwrap();
    // A point on the middle's plane shows where it did.
    let side = [0.5, 0.0, 0.0];
    assert!((see(&plain, side)[0] - see(&manga, side)[0]).abs() < 0.5);
    // A point toward the camera shows further out.
    let near = [0.5, 0.0, 0.8];
    let spread = |view: &View3D| see(view, near)[0] - 100.0;
    assert!(spread(&manga) > spread(&plain) * 1.2, "foreshortened");
    // Kept as a property.
    let mut arena = Arena::new();
    let layer = Entity::empty("3D", CLASS);
    let id = layer.id();
    arena.insert_keep_id(layer).unwrap();
    for mut set in (View3D {
        manga: 0.4,
        ..plain
    })
    .edits(id)
    {
        sue_core::ReversibleTransaction::apply(&mut set, &mut arena).unwrap();
    }
    assert!((View3D::of(arena.get_by_id(id).unwrap()).manga - 0.4).abs() < 1e-6);
}
