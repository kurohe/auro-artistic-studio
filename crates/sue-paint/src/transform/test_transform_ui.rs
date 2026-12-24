/// The maths and the pixel work: quads, drags, the lattice, lifting,
/// placing and sampling.
mod engine {
    use super::super::*;
    use crate::select::Selection;

    fn close(a: [f32; 2], b: [f32; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
    }

    #[test]
    fn quads_map_the_square_corner_to_corner() {
        let quad: Quad = [[10.0, 10.0], [50.0, 0.0], [60.0, 60.0], [0.0, 40.0]];
        for (corner, uv) in [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]
            .iter()
            .enumerate()
        {
            assert!(close(on_quad(&quad, *uv), quad[corner]), "corner {corner}");
        }
        // A turned rectangle is a parallelogram, mapped affinely.
        let turned = rotated(
            [50.0, 50.0],
            40.0,
            20.0,
            [1.0, 1.0],
            std::f32::consts::FRAC_PI_2,
        );
        assert!(close(turned[0], [60.0, 30.0]));
        assert!(close(on_quad(&turned, [0.5, 0.5]), [50.0, 50.0]));
    }

    #[test]
    fn a_lifted_piece_scales_into_its_new_place() {
        let (width, height) = (40, 40);
        let mut pixels = vec![0; (width * height * 4) as usize];
        for y in 10..20 {
            for x in 10..20 {
                pixels[((y * width + x) * 4) as usize..][..4]
                    .copy_from_slice(&[200, 30, 30, 255]);
            }
        }
        let (rect, piece, rest) = lift(&pixels, width, height, None).unwrap();
        assert_eq!(rect, [10, 10, 20, 20]);
        assert!(
            rest.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 0),
            "lifted off"
        );
        // Twice as big, from 5 to 25.
        let quad = rotated([15.0, 15.0], 10.0, 10.0, [2.0, 2.0], 0.0);
        let out = place(&rest, width, height, &piece, [10, 10], &quad);
        let alpha = |x: u32, y: u32| out[((y * width + x) * 4 + 3) as usize];
        assert_eq!(alpha(6, 6), 255);
        assert_eq!(alpha(23, 23), 255);
        assert_eq!(alpha(3, 3), 0);
        assert_eq!(
            &out[((15 * width + 15) * 4) as usize..][..3],
            &[200, 30, 30]
        );
        // With a selection only the selected part lifts.
        let mut selection = Selection::new(width, height);
        selection.rect([10, 10, 15, 20], crate::select::Op::Replace);
        let (rect, _, rest) = lift(&pixels, width, height, Some(&selection)).unwrap();
        assert_eq!(rect, [10, 10, 15, 20]);
        assert_eq!(
            rest[((12 * width + 17) * 4 + 3) as usize],
            255,
            "the rest stays"
        );
        assert!(lift(&[0; 64], 4, 4, None).is_none(), "nothing to lift");
    }

    fn near(a: [f32; 2], b: [f32; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
    }

    const BOX: Quad = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];

    #[test]
    fn transform_modes_are_data_with_stable_names() {
        assert_eq!(Mode::ALL.len(), 7);
        for mode in Mode::ALL {
            assert_eq!(Mode::from_id(mode.id()), Some(mode));
            assert!(!mode.label().is_empty());
        }
        assert!(Mode::Free.frees_corners() && !Mode::ScaleRotate.frees_corners());
    }

    #[test]
    fn each_mode_drags_a_corner_its_own_way() {
        let pivot = middle(&BOX);
        assert_eq!(pivot, [5.0, 5.0]);
        // Free and Distort: that corner alone.
        let free = drag_corner(&BOX, Mode::Free, 2, [14.0, 12.0], pivot, false);
        assert_eq!(free[2], [14.0, 12.0]);
        assert_eq!(&free[..2], &BOX[..2]);
        // Scale about the far corner, freely or keeping the shape.
        let scaled = drag_corner(&BOX, Mode::Scale, 2, [20.0, 15.0], BOX[0], false);
        assert!(near(scaled[2], [20.0, 15.0]) && near(scaled[0], [0.0, 0.0]));
        let kept = drag_corner(&BOX, Mode::Scale, 2, [20.0, 15.0], BOX[0], true);
        assert!(near(kept[2], [20.0, 20.0]), "{kept:?}");
        // Rotate: a quarter turn of a corner turns the box about the pivot.
        let turned_box = drag_corner(&BOX, Mode::Rotate, 1, [10.0, 10.0], pivot, false);
        assert!(near(turned_box[0], [10.0, 0.0]), "{turned_box:?}");
        // Skew: the top edge slides along itself.
        let skewed = drag_corner(&BOX, Mode::Skew, 0, [3.0, 4.0], pivot, false);
        assert!(near(skewed[0], [3.0, 0.0]) && near(skewed[1], [13.0, 0.0]));
        assert_eq!(&skewed[2..], &BOX[2..]);
        // Perspective: the corner and the one across its edge mirror.
        let perspective = drag_corner(&BOX, Mode::Perspective, 0, [2.0, 0.0], pivot, false);
        assert!(near(perspective[0], [2.0, 0.0]) && near(perspective[1], [8.0, 0.0]));
    }

    #[test]
    fn a_turned_piece_keeps_its_edge_and_stays_inside_its_quad() {
        let (width, height) = (24, 24);
        let piece = vec![255_u8; 6 * 6 * 4];
        let rest = vec![0_u8; (width * height * 4) as usize];
        let quad = rotated([12.0, 12.0], 6.0, 6.0, [2.0, 2.0], 0.5);
        let out = place(&rest, width, height, &piece, [6, 6], &quad);
        let alpha = |x: u32, y: u32| out[((y * width + x) * 4 + 3) as usize];
        assert_eq!(alpha(12, 12), 255);
        assert_eq!(alpha(0, 0), 0);
        assert_eq!(alpha(23, 0), 0);
    }

    #[test]
    fn the_rotation_centre_can_be_moved() {
        // Turned about its middle, the middle stays; about a corner, the
        // corner stays and the middle goes round it.
        let about_middle = turned(&BOX, [5.0, 5.0], std::f32::consts::FRAC_PI_2);
        assert!(near(middle(&about_middle), [5.0, 5.0]));
        let about_corner = turned(&BOX, [0.0, 0.0], std::f32::consts::FRAC_PI_2);
        assert!(near(about_corner[0], [0.0, 0.0]));
        assert!(near(middle(&about_corner), [-5.0, 5.0]));
        // A drag snapped to 45 degree steps.
        let step = std::f32::consts::FRAC_PI_4;
        let angle = drag_angle([0.0, 0.0], [10.0, 0.0], [10.0, 6.0], step);
        assert!((angle - step).abs() < 1e-5);
        let free = drag_angle([0.0, 0.0], [10.0, 0.0], [10.0, 6.0], 0.0);
        assert!((free - 0.540_42).abs() < 1e-4);
    }

    #[test]
    fn a_lattice_of_any_grid_bends_the_piece() {
        // An 8 by 8 square in a 32 by 32 picture.
        let (width, height) = (32_u32, 32_u32);
        let mut source = vec![0_u8; (width * height * 4) as usize];
        for y in 8..16 {
            for x in 8..16 {
                source[((y * width + x) * 4) as usize..][..4].copy_from_slice(&[0, 0, 0, 255]);
            }
        }
        let mut lattice = Lattice::over([0.0, 0.0, 32.0, 32.0], 5, 3);
        assert_eq!((lattice.columns, lattice.rows), (5, 3));
        assert_eq!(lattice.from.len(), 15);
        assert_eq!(lattice.from[4], [32.0, 0.0]);
        assert_eq!(lattice.apply(&source, width, height), source, "untouched");
        assert_eq!(
            Lattice::over([0.0, 0.0, 1.0, 1.0], 1, 99).columns,
            2,
            "clamped"
        );
        // Every point moved right by 8: the whole piece moves.
        for row in 0..3 {
            for column in 0..5 {
                let [x, y] = lattice.from[row * 5 + column];
                assert!(lattice.drag(column, row, [x + 8.0, y]));
            }
        }
        assert!(!lattice.drag(5, 0, [0.0, 0.0]));
        let moved = lattice.apply(&source, width, height);
        let alpha = |pixels: &[u8], x: u32, y: u32| pixels[((y * width + x) * 4 + 3) as usize];
        assert_eq!(alpha(&moved, 20, 12), 255);
        assert_eq!(alpha(&moved, 10, 12), 0);
        // One middle point dragged bends the piece near it only.
        let mut bend = Lattice::over([0.0, 0.0, 32.0, 32.0], 5, 3);
        bend.drag(1, 1, [8.0, 22.0]);
        let bent = bend.apply(&source, width, height);
        assert_ne!(bent, source);
        assert_eq!(alpha(&source, 12, 17), 0);
        assert_eq!(alpha(&bent, 12, 17), 255, "the bottom edge came down");
        assert_eq!(alpha(&bent, 12, 10), 255, "the top stays");
    }

    #[test]
    fn each_interpolation_samples_its_own_way() {
        // A 2 by 2 checker of black and white, scaled up eight times.
        let mut piece = vec![0_u8; 16];
        for (index, value) in [0_u8, 255, 255, 0].into_iter().enumerate() {
            piece[index * 4..index * 4 + 4].copy_from_slice(&[value, value, value, 255]);
        }
        let (width, height) = (16, 16);
        let rest = vec![0_u8; (width * height * 4) as usize];
        let quad = rotated([8.0, 8.0], 2.0, 2.0, [8.0, 8.0], 0.0);
        let shades = |interpolation: Interpolation| {
            let out = place_with(&rest, width, height, &piece, [2, 2], &quad, interpolation);
            let mut seen: Vec<u8> = (0..width * height)
                .map(|index| out[(index * 4) as usize])
                .collect();
            seen.sort_unstable();
            seen.dedup();
            seen
        };
        // Hard edges: only the two colors there were.
        assert_eq!(shades(Interpolation::Nearest), vec![0, 255]);
        // Smooth and bicubic blend between them.
        assert!(shades(Interpolation::Smooth).len() > 4);
        assert!(shades(Interpolation::Bicubic).len() > 4);
        // Bicubic keeps more contrast near a pixel's middle than bilinear.
        let at = |interpolation: Interpolation| {
            let out = place_with(&rest, width, height, &piece, [2, 2], &quad, interpolation);
            out[((5 * width + 5) * 4) as usize]
        };
        assert!(at(Interpolation::Bicubic) <= at(Interpolation::Smooth));
        for choice in Interpolation::ALL {
            assert_eq!(Interpolation::of_id(choice.id()), Some(choice));
        }
    }
}

/// The box, its handles, the modes, the lattice and `over`.
mod ui {
    use super::super::over;
    use super::super::*;
    use crate::studio::{Gesture, SuePaint};
    use crate::transform_ui::{Lattice, Mode, Quad};
    use egui::{Modifiers, pos2};

    fn session(mode: Mode) -> TransformSession {
        let mut session = TransformSession {
            parts: Vec::new(),
            rect: [10.0, 10.0, 30.0, 20.0],
            mode,
            free: false,
            center: [0.0; 2],
            scale: [1.0, 1.0],
            angle: 0.0,
            corners: [[0.0; 2]; 4],
            pivot: Pivot::Middle,
            pivot_at: [20.0, 15.0],
            mesh: None,
            shown: None,
            selected: false,
            asked: None,
            prepared: None,
            cache: Vec::new(),
            lod: 0,
            quality: 0,
            cost: TARGET_MS,
            calm: 0,
            alone: Vec::new(),
        };
        session.reset();
        session
    }

    fn grab(paint: &mut SuePaint, handle: Handle, start: [f32; 2]) {
        let session = paint.transform.as_ref().unwrap();
        paint.gesture = Some(Gesture::Transform {
            handle,
            start,
            quad: session.quad(),
            center: session.center,
            scale: session.scale,
            angle: session.angle,
            grab: match handle {
                Handle::Point(index) => session.mesh.as_ref().unwrap().to[index],
                _ => session.pivot_point(),
            },
            points: session.points().unwrap_or_default(),
        });
    }

    fn close(a: [f32; 2], b: [f32; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
    }

    #[test]
    fn handles_scale_stretch_turn_and_bend_the_box() {
        let mut paint = SuePaint {
            transform: Some(session(Mode::ScaleRotate)),
            ..SuePaint::default()
        };
        // The bottom right corner out to twice the size: the top left stays.
        grab(&mut paint, Handle::Corner(2), [30.0, 20.0]);
        paint.transform_drag([50.0, 30.0], Modifiers::NONE);
        let quad = paint.transform.as_ref().unwrap().quad();
        assert!(close(quad[0], [10.0, 10.0]) && close(quad[2], [50.0, 30.0]));
        // With Shift, the aspect is free.
        paint.transform = Some(session(Mode::ScaleRotate));
        grab(&mut paint, Handle::Corner(2), [30.0, 20.0]);
        paint.transform_drag([50.0, 20.0], Modifiers::SHIFT);
        assert_eq!(paint.transform.as_ref().unwrap().scale, [2.0, 1.0]);
        // With Keep aspect ratio off, a plain drag is free and Shift keeps.
        paint.transform_prefs.keep_aspect = false;
        paint.transform = Some(session(Mode::ScaleRotate));
        grab(&mut paint, Handle::Corner(2), [30.0, 20.0]);
        paint.transform_drag([50.0, 20.0], Modifiers::NONE);
        assert_eq!(paint.transform.as_ref().unwrap().scale, [2.0, 1.0]);
        paint.transform_prefs.keep_aspect = true;
        // Outside the box turns it around its middle.
        paint.transform = Some(session(Mode::ScaleRotate));
        grab(&mut paint, Handle::Rotate, [40.0, 15.0]);
        paint.transform_drag([20.0, 35.0], Modifiers::NONE);
        let angle = paint.transform.as_ref().unwrap().angle;
        assert!(
            (angle - std::f32::consts::FRAC_PI_2).abs() < 1e-3,
            "{angle}"
        );
        // The launcher's flips mirror the box; a quarter turn turns it.
        let mut flipped = session(Mode::ScaleRotate);
        flipped.flip(true);
        assert!(
            (flipped.quad()[0][0] - 30.0).abs() < 1e-3,
            "the left edge went right"
        );
        flipped.flip(true);
        assert_eq!(flipped.scale, [1.0, 1.0]);
        let mut turned = session(Mode::ScaleRotate);
        turned.quarter_turn(true);
        assert!((turned.angle - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        let mut free = session(Mode::Free);
        free.flip(false);
        assert!(
            (free.corners[0][1] - 20.0).abs() < 1e-3,
            "the top went down"
        );
        // Free Transform moves one corner alone.
        paint.transform = Some(session(Mode::Free));
        grab(&mut paint, Handle::Corner(1), [30.0, 10.0]);
        paint.transform_drag([40.0, 0.0], Modifiers::NONE);
        let quad = paint.transform.as_ref().unwrap().quad();
        assert_eq!(quad[1], [40.0, 0.0]);
        assert_eq!(quad[0], [10.0, 10.0]);
    }

    #[test]
    fn ctrl_on_a_corner_distorts_in_scale_rotate() {
        let mut paint = SuePaint {
            transform: Some(session(Mode::ScaleRotate)),
            ..SuePaint::default()
        };
        grab(&mut paint, Handle::Corner(2), [30.0, 20.0]);
        paint.transform_drag([36.0, 28.0], Modifiers::COMMAND);
        let distorted = paint.transform.as_ref().unwrap();
        assert!(distorted.free, "the corners are free now");
        let quad = distorted.quad();
        assert_eq!(quad[2], [36.0, 28.0]);
        assert_eq!(quad[0], [10.0, 10.0]);
        assert_eq!(quad[1], [30.0, 10.0]);
    }

    #[test]
    fn the_rotation_centre_moves_and_the_box_turns_round_it() {
        let mut paint = SuePaint {
            transform: Some(session(Mode::ScaleRotate)),
            ..SuePaint::default()
        };
        // Its middle at first; dragged onto the top left corner.
        assert_eq!(
            paint.transform.as_ref().unwrap().pivot_point(),
            [20.0, 15.0]
        );
        grab(&mut paint, Handle::Pivot, [20.0, 15.0]);
        paint.transform_drag([10.0, 10.0], Modifiers::NONE);
        let moved = paint.transform.as_ref().unwrap();
        assert_eq!(moved.pivot, Pivot::Free);
        assert_eq!(moved.pivot_point(), [10.0, 10.0]);
        // A quarter turn about it keeps that corner where it is.
        grab(&mut paint, Handle::Rotate, [30.0, 10.0]);
        paint.transform_drag([10.0, 30.0], Modifiers::NONE);
        let quad = paint.transform.as_ref().unwrap().quad();
        assert!(close(quad[0], [10.0, 10.0]), "{quad:?}");
        assert!(close(quad[1], [10.0, 30.0]), "{quad:?}");
        // A named point of the box: the bottom right corner.
        let mut corner = session(Mode::ScaleRotate);
        corner.pivot = Pivot::Point(2, 2);
        assert!(close(corner.pivot_point(), [30.0, 20.0]));
        corner.quarter_turn(true);
        assert!(close(corner.quad()[2], [30.0, 20.0]), "{:?}", corner.quad());
        // Shift turns in steps of 15 degrees.
        paint.transform = Some(session(Mode::ScaleRotate));
        grab(&mut paint, Handle::Rotate, [40.0, 15.0]);
        paint.transform_drag([40.0, 20.0], Modifiers::SHIFT);
        let angle = paint.transform.as_ref().unwrap().angle;
        assert!(
            (angle.to_degrees() - 15.0).abs() < 1e-3,
            "{}",
            angle.to_degrees()
        );
    }

    #[test]
    fn a_dragged_centre_moves_with_a_distorted_box() {
        let mut paint = SuePaint {
            transform: Some(session(Mode::ScaleRotate)),
            ..SuePaint::default()
        };
        grab(&mut paint, Handle::Pivot, [20.0, 15.0]);
        paint.transform_drag([12.0, 12.0], Modifiers::NONE);
        grab(&mut paint, Handle::Corner(2), [30.0, 20.0]);
        paint.transform_drag([36.0, 28.0], Modifiers::COMMAND);
        assert!(paint.transform.as_ref().unwrap().free);
        // Moved whole by (5, 3): the centre goes along.
        grab(&mut paint, Handle::Move, [20.0, 15.0]);
        paint.transform_drag([25.0, 18.0], Modifiers::NONE);
        let moved = paint.transform.as_ref().unwrap();
        assert!(
            close(moved.pivot_point(), [17.0, 15.0]),
            "{:?}",
            moved.pivot_point()
        );
        assert!(close(moved.quad()[0], [15.0, 13.0]), "{:?}", moved.quad());
    }

    #[test]
    fn each_mode_drags_its_corner_its_own_way() {
        let mut paint = SuePaint {
            transform: Some(session(Mode::Skew)),
            ..SuePaint::default()
        };
        // Skew: the top edge slides along itself.
        grab(&mut paint, Handle::Corner(0), [10.0, 10.0]);
        paint.transform_drag([14.0, 13.0], Modifiers::NONE);
        let quad = paint.transform.as_ref().unwrap().quad();
        assert!(
            close(quad[0], [14.0, 10.0]) && close(quad[1], [34.0, 10.0]),
            "{quad:?}"
        );
        // Perspective: the corners of the top edge move apart.
        paint.transform = Some(session(Mode::Perspective));
        grab(&mut paint, Handle::Corner(0), [10.0, 10.0]);
        paint.transform_drag([6.0, 10.0], Modifiers::NONE);
        let quad = paint.transform.as_ref().unwrap().quad();
        assert!(
            close(quad[0], [6.0, 10.0]) && close(quad[1], [34.0, 10.0]),
            "{quad:?}"
        );
        // Rotate: a corner turns the box about its middle.
        paint.transform = Some(session(Mode::Rotate));
        grab(&mut paint, Handle::Corner(1), [30.0, 10.0]);
        paint.transform_drag([30.0, 20.0], Modifiers::NONE);
        assert!(paint.transform.as_ref().unwrap().angle.abs() > 0.1);
        // Mode names come from the commands.
        assert_eq!(mode_of("edit.transform.skew"), Mode::Skew);
        assert_eq!(mode_of("edit.transform.scale"), Mode::ScaleRotate);
    }

    #[test]
    fn a_mesh_of_any_grid_moves_point_by_point() {
        let mut mesh = session(Mode::ScaleRotate);
        mesh.mesh = Some(Lattice::over(mesh.rect, 5, 3));
        let mut paint = SuePaint {
            transform: Some(mesh),
            ..SuePaint::default()
        };
        assert_eq!(
            paint.transform.as_ref().unwrap().points().unwrap().len(),
            15
        );
        grab(&mut paint, Handle::Point(7), [20.0, 15.0]);
        paint.transform_drag([22.0, 19.0], Modifiers::NONE);
        let points = paint.transform.as_ref().unwrap().points().unwrap();
        assert_eq!(points[7], [22.0, 19.0]);
        assert_eq!(points[0], [10.0, 10.0]);
        // Inside, away from the points, moves them all.
        grab(&mut paint, Handle::Move, [12.0, 12.0]);
        paint.transform_drag([13.0, 12.0], Modifiers::NONE);
        let moved = paint.transform.as_ref().unwrap().points().unwrap();
        assert_eq!(moved[0], [11.0, 10.0]);
        paint.transform.as_mut().unwrap().reset();
        assert_eq!(
            paint.transform.as_ref().unwrap().points().unwrap()[7],
            [20.0, 15.0]
        );
    }

    #[test]
    fn frames_are_grabbed_by_their_handles_and_scale_about_the_other_side() {
        let quad = [
            pos2(0.0, 0.0),
            pos2(100.0, 0.0),
            pos2(100.0, 50.0),
            pos2(0.0, 50.0),
        ];
        let (from, stalk) = stalk_of(&quad, 30.0);
        assert_eq!(from, pos2(50.0, 0.0));
        assert!((stalk.y + 30.0).abs() < 1e-3, "up from the top: {stalk:?}");
        assert_eq!(frame_grip(&quad, stalk, stalk, false), FrameGrip::Turn);
        assert_eq!(
            frame_grip(&quad, stalk, pos2(99.0, 49.0), false),
            FrameGrip::Corner(2)
        );
        assert_eq!(
            frame_grip(&quad, stalk, pos2(100.0, 26.0), false),
            FrameGrip::Edge(1)
        );
        assert_eq!(
            frame_grip(&quad, stalk, pos2(30.0, 30.0), true),
            FrameGrip::Inside
        );
        assert_eq!(
            frame_grip(&quad, stalk, pos2(300.0, 30.0), true),
            FrameGrip::Turn
        );
        assert_eq!(
            frame_grip(&quad, stalk, pos2(300.0, 30.0), false),
            FrameGrip::Inside
        );
        let box_: Quad = [[0.0, 0.0], [100.0, 0.0], [100.0, 50.0], [0.0, 50.0]];
        let (held, anchor) = grip_points(&box_, FrameGrip::Corner(2), false).unwrap();
        assert_eq!((held, anchor), ([100.0, 50.0], [0.0, 0.0]));
        assert!((scale_ratio(anchor, held, [200.0, 100.0]) - 2.0).abs() < 1e-5);
        let (_, middle) = grip_points(&box_, FrameGrip::Edge(1), true).unwrap();
        assert_eq!(middle, [50.0, 25.0]);
        assert_eq!(constrained([5.0, 2.0], true), [5.0, 0.0]);
        assert_eq!(constrained([1.0, -3.0], true), [0.0, -3.0]);
        assert_eq!(constrained([1.0, -3.0], false), [1.0, -3.0]);
    }

    #[test]
    fn laying_over_mixes_straight_alpha() {
        let under = [0, 0, 255, 255, 0, 0, 0, 0];
        let top = [255, 0, 0, 255, 255, 0, 0, 0];
        assert_eq!(over(&under, &top), [255, 0, 0, 255, 0, 0, 0, 0]);
        let half = [255, 0, 0, 128, 0, 0, 0, 0];
        let mixed = over(&under, &half);
        assert_eq!(mixed[3], 255);
        assert!(mixed[0] > 120 && mixed[2] > 120);
    }
}
