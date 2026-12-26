use super::*;

#[test]
fn the_video_takes_the_shape_asked_and_fits_the_drawing_on_white() {
    let wide = Export {
        side: 1280,
        aspect: Aspect::Wide,
        ..Export::default()
    };
    assert_eq!(wide.size([600, 800]), [1280, 720]);
    let tall = Export {
        aspect: Aspect::Tall,
        ..wide
    };
    assert_eq!(tall.size([600, 800]), [720, 1280]);
    let square = Export {
        aspect: Aspect::Square,
        ..wide
    };
    assert_eq!(square.size([600, 800]), [1280, 1280]);
    let portrait = Export {
        aspect: Aspect::Portrait,
        ..wide
    };
    assert_eq!(portrait.size([600, 800]), [1024, 1280]);
    // A short side that is not whole goes to the nearest even one.
    let odd = Export { side: 1080, ..wide };
    assert_eq!(odd.size([600, 800]), [1080, 608]);
    assert_eq!(Export { side: 1080, ..tall }.size([1, 1]), [608, 1080]);
    assert_eq!(
        Export {
            side: 1080,
            ..portrait
        }
        .size([1, 1]),
        [864, 1080]
    );
    // The canvas's own: a small canvas stays its size, sides even.
    assert_eq!(Export::default().size([301, 201]), [300, 200]);
    assert_eq!(Aspect::ALL.len(), 6);
    assert!(Aspect::ALL.iter().all(|aspect| !aspect.label().is_empty()));
    // A tall drawing in a wide video: white at its sides, the drawing
    // in the middle.
    let tile =
        RasterTile2D::from_bytes(2, 4, PixelFormat::Rgba8, [0, 0, 0, 255].repeat(8)).unwrap();
    let boxed = letterbox(&tile, [16, 8]);
    let px = |x: u32, y: u32| {
        let at = ((y * 16 + x) * 4) as usize;
        boxed.bytes().unwrap()[at]
    };
    assert_eq!(px(0, 4), 255, "white at the side");
    assert_eq!(px(8, 4), 0, "the drawing in the middle");
}

#[test]
fn a_plan_is_made_from_the_frames_it_was_given() {
    let dir = std::env::temp_dir().join(format!("sue-timelapse-plan-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for index in 0..5 {
        capture(&dir, index, &[128, 128, 128, 255].repeat(16 * 16), [16, 16]).unwrap();
    }
    let taken = frames(&dir);
    let plan = Plan::new(
        &taken,
        Export {
            side: 16,
            seconds: None,
            ..Export::default()
        },
    )
    .unwrap();
    // A frame kept after the plan was made is not in it.
    capture(&dir, 5, &[0, 0, 0, 255].repeat(16 * 16), [16, 16]).unwrap();
    assert_eq!(plan.chosen.len(), 5);
    assert_eq!(shown(5, 1), 5);
    assert_eq!(shown(5, 2), 3, "0, 2, 4");
    assert_eq!(shown(6, 4), 3, "0, 4 and the last, 5");
    assert_eq!(shown(0, 3), 0);
    assert_eq!(
        pace(
            5,
            Export {
                seconds: None,
                ..Export::default()
            }
        ),
        (30, 1)
    );
    assert_eq!(pace(7200, Export::default()), (60, 5));
    assert_eq!(plan.len(), 5 + 30);
    assert!((plan.seconds() - 35.0 / 30.0).abs() < 1e-9);
    assert_eq!(plan.source(plan.len() - 1), 4, "the last frame holds");
    assert!(plan.frame(34).unwrap().bytes().unwrap()[0] > 100);
    assert!(Plan::new(&[], Export::default()).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_video_fitted_to_a_length_lasts_that_length_however_few_the_frames() {
    let thirty = Export::default();
    assert_eq!(thirty.seconds, Some(30.0));
    for count in [
        1_usize, 2, 3, 7, 45, 290, 291, 900, 1_740, 1_741, 7_200, 20_000,
    ] {
        let timing = Timing::new(count, thirty);
        let length = timing.seconds();
        assert!(
            (length - 30.0).abs() < 1e-9,
            "{count} frames: {length} s, not 30"
        );
        assert_eq!(timing.picks.first(), Some(&0), "{count}: the first frame");
        assert_eq!(timing.picks.last(), Some(&(count - 1)), "{count}: the last");
        assert!(
            (FIT_FPS..=60).contains(&timing.fps),
            "{count}: {}",
            timing.fps
        );
        // Every pick shows for at least a frame, in order.
        let mut before = 0;
        for end in &timing.ends {
            assert!(*end > before, "{count}: a pick with no frame");
            before = *end;
        }
        // The last second shows the finished picture.
        let last_second = timing.len() - timing.fps as usize;
        assert_eq!(timing.kept_at(29.5), count - 1, "{count}");
        assert_eq!(
            timing.pick_at(last_second),
            timing.picks.len() - 1,
            "{count}"
        );
        // The drawing before it: held evenly, no pick more than one
        // video frame longer than another.
        let spans: Vec<usize> = timing
            .ends
            .iter()
            .scan(0, |at, end| {
                let span = end - *at;
                *at = *end;
                Some(span)
            })
            .collect();
        let drawing = &spans[..spans.len() - 1];
        if let (Some(least), Some(most)) = (drawing.iter().min(), drawing.iter().max()) {
            assert!(
                most - least <= 1,
                "{count}: held unevenly {least} to {most}"
            );
        }
    }
    // Three frames over 30 seconds: each of the first two shows for
    // nearly 15 seconds of the 29 before the last second, not 4 s.
    let few = Timing::new(3, thirty);
    assert_eq!(few.fps, FIT_FPS);
    assert_eq!(few.ends, vec![96, 193, 300]);
    assert_eq!(few.kept_at(0.0), 0);
    assert_eq!(few.kept_at(12.0), 1);
    assert_eq!(few.kept_at(20.0), 2);
    // Many frames skip some at 60 a second.
    let many = Timing::new(7_200, thirty);
    assert_eq!((many.fps, many.step), (60, 5));
    assert_eq!(pace(7_200, thirty), (60, 5));
    // Not fitted: every frame at 30 a second, the last held a second.
    let all = Timing::new(
        3,
        Export {
            seconds: None,
            ..thirty
        },
    );
    assert_eq!((all.fps, all.ends.clone()), (30, vec![1, 2, 33]));
    assert!(Timing::new(0, thirty).is_empty());
    assert_eq!(Timing::new(0, thirty).kept_at(1.0), 0);
    // A plan of three kept frames fitted to 30 s is a 30 s video.
    let paths: Vec<PathBuf> = (0..3)
        .map(|index| PathBuf::from(format!("{index}.jpg")))
        .collect();
    let plan = Plan::sized(&paths, thirty, [100, 100]);
    assert_eq!((plan.len(), plan.fps), (300, FIT_FPS));
    assert!((plan.seconds() - 30.0).abs() < 1e-9);
    assert_eq!(plan.source(150), 1);
    assert_eq!(plan.source(299), 2);
}
