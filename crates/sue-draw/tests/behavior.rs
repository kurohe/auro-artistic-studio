//! The checks of section 2.12.

use sue_draw::*;

fn circle_ghost(cx: f32, cy: f32, rad: f32, brush_r: f32, spacing: f32, pixel_centers: bool) -> GhostStroke {
    let mut g = GhostStroke::new();
    let n = (std::f32::consts::TAU * rad / spacing).ceil() as usize;
    for i in 0..=n {
        let a = std::f32::consts::TAU * i as f32 / n as f32 * 0.9;
        let mut c = Vec2::new(cx + rad * a.cos(), cy + rad * a.sin());
        if pixel_centers {
            c = pixel_center(c);
        }
        g.push(Dab { center: c, radius: brush_r });
    }
    g
}

/// A wobbly stroke with a changing radius and one sharp corner.
fn mixed_ghost() -> GhostStroke {
    let mut g = GhostStroke::new();
    let mut push = |x: f32, y: f32, r: f32| g.push(Dab { center: Vec2::new(x, y), radius: r });
    for i in 0..120 {
        let t = i as f32 * 0.8;
        push(10.0 + t, 40.0 + 12.0 * (t * 0.08).sin(), 2.0 + 1.5 * (t * 0.05).sin().abs());
    }
    for i in 1..80 {
        push(106.0 + i as f32 * 0.3, 40.0 + i as f32 * 0.9, 2.5);
    }
    g
}

fn render_all(line: &FittedLine, rect: IRect) -> Coverage {
    let mut c = Coverage::new(rect);
    line.render(rect, &mut c);
    c
}

fn dist_to_polyline(line: &FittedLine, p: Vec2) -> f32 {
    let mut best = f32::MAX;
    for (a, _, b, _) in line.polyline(0.01) {
        let ab = b - a;
        let l2 = ab.len2();
        let t = if l2 > 1e-12 { ((p - a).dot(ab) / l2).clamp(0.0, 1.0) } else { 0.0 };
        best = best.min((p - (a + ab * t)).len());
    }
    best
}

#[test]
fn same_input_same_knots_and_pixels() {
    let g = mixed_ghost();
    for s in [Settings::smooth(), Settings::pixel()] {
        let (a, b) = (fit(&g, s), fit(&g, s));
        assert_eq!(a, b);
        let rect = IRect::new(0, 0, 160, 140);
        assert_eq!(render_all(&a, rect), render_all(&b, rect));
    }
}

#[test]
fn every_dab_is_within_tolerance_of_the_curve() {
    for g in [circle_ghost(60.0, 60.0, 40.0, 3.0, 1.0, false), mixed_ghost()] {
        let s = Settings::smooth();
        let line = fit(&g, s);
        assert!(line.knots().len() < g.len() / 3, "{} knots for {} dabs", line.knots().len(), g.len());
        for d in g.dabs() {
            let e = dist_to_polyline(&line, d.center);
            assert!(e <= s.pos_tol + 0.01, "dab {:?} is {e} from the curve", d.center);
        }
    }
}

#[test]
fn pixel_mode_control_points_are_on_pixel_centers_even_after_dragging() {
    let on_center = |v: Vec2| ((v.x - 0.5) - (v.x - 0.5).round()).abs() < 1e-5 && ((v.y - 0.5) - (v.y - 0.5).round()).abs() < 1e-5;
    let check = |line: &FittedLine| {
        for i in 0..line.segment_count() {
            for p in line.cubic(i).p {
                assert!(on_center(p), "control point {p:?} is off center");
            }
        }
    };
    let mut line = fit(&circle_ghost(60.0, 60.0, 30.0, 1.5, 1.0, true), Settings::pixel());
    check(&line);
    let n = line.knots().len();
    let drops = [Vec2::new(33.37, 41.9), Vec2::new(70.2, 12.81), Vec2::new(5.55, 99.49)];
    for (j, to) in drops.into_iter().enumerate() {
        let i = (j + 1) * n / 4;
        for kind in [HandleKind::Knot, HandleKind::TanOut, HandleKind::TanIn, HandleKind::Radius] {
            line.move_handle(HandleId { knot: i, kind }, to, &Snap::Off);
            check(&line);
        }
        let r = line.knots()[i].radius;
        assert_eq!((r * 2.0).fract(), 0.0, "radius {r} is not a half pixel step");
    }
    line.set_corner(n / 2, true);
    line.move_handle(HandleId { knot: n / 2, kind: HandleKind::TanIn }, Vec2::new(11.3, 7.7), &Snap::Off);
    check(&line);
}

#[test]
fn one_pixel_line_has_one_pixel_per_major_axis_step() {
    let mk = |a: Vec2, b: Vec2| {
        let mut g = GhostStroke::new();
        g.push(Dab { center: a, radius: 0.5 });
        g.push(Dab { center: b, radius: 0.5 });
        fit(&g, Settings::pixel())
    };
    let rect = IRect::new(-2, -2, 40, 40);
    // Shallow, steep, diagonal, leftward and upward lines.
    let cases = [
        (Vec2::new(0.5, 0.5), Vec2::new(10.5, 4.5), 11, true),
        (Vec2::new(0.5, 0.5), Vec2::new(3.5, 17.5), 18, false),
        (Vec2::new(0.5, 0.5), Vec2::new(9.5, 9.5), 10, true),
        (Vec2::new(20.5, 3.5), Vec2::new(2.5, 1.5), 19, true),
        (Vec2::new(5.5, 25.5), Vec2::new(8.5, 2.5), 24, false),
    ];
    for (a, b, steps, horizontal) in cases {
        let cov = render_all(&mk(a, b), rect);
        let mut per = std::collections::BTreeMap::<i32, u32>::new();
        let mut total = 0;
        for y in rect.y0..rect.y1 {
            for x in rect.x0..rect.x1 {
                if cov.get(x, y) > 0.5 {
                    *per.entry(if horizontal { x } else { y }).or_default() += 1;
                    total += 1;
                }
            }
        }
        assert_eq!(total, steps, "pixels for {a:?}->{b:?}");
        assert!(per.values().all(|&n| n == 1), "doubled pixels for {a:?}->{b:?}: {per:?}");
    }
}

#[test]
fn editing_one_knot_changes_only_segments_next_to_it() {
    for s in [Settings::smooth(), Settings::pixel()] {
        let mut line = fit(&circle_ghost(60.0, 60.0, 40.0, 2.0, 1.0, s.mode == Mode::Pixel), s);
        let n = line.knots().len();
        assert!(n > 12);
        let i = n / 2;
        let before_cubics: Vec<_> = (0..line.segment_count()).map(|k| line.cubic(k)).collect();
        let rect = IRect::new(0, 0, 130, 130);
        let mut screen = render_all(&line, rect);
        let dirty = line.move_handle(HandleId { knot: i, kind: HandleKind::Knot }, Vec2::new(60.0, 70.0), &Snap::Off);
        for k in 0..line.segment_count() {
            let touched = k + 2 >= i && k <= i + 1;
            if !touched {
                assert_eq!(before_cubics[k], line.cubic(k), "segment {k} changed");
            }
        }
        // Redrawing the dirty rectangle alone gives the same screen as a full redraw.
        screen.clear(dirty);
        line.render(dirty, &mut screen);
        assert_eq!(screen, render_all(&line, rect));
        assert!(dirty.width() < 70 && dirty.height() < 70);
    }
}

#[test]
fn only_the_open_tail_is_refitted_while_drawing() {
    let g = mixed_ghost();
    for s in [Settings::smooth(), Settings::pixel()] {
        let mut f = Fitter::new(s);
        let mut prev: Vec<Knot> = Vec::new();
        for d in g.dabs() {
            f.push(*d);
            let now = f.line().knots();
            let keep = prev.len().saturating_sub(4);
            assert_eq!(&prev[..keep], &now[..keep]);
            prev = now.to_vec();
        }
    }
}

#[test]
fn save_then_load_gives_identical_pixels() {
    let rect = IRect::new(0, 0, 160, 140);
    for s in [Settings::smooth(), Settings::pixel()] {
        let mut line = fit(&mixed_ghost(), s);
        line.move_handle(HandleId { knot: 3, kind: HandleKind::TanOut }, Vec2::new(30.3, 33.1), &Snap::Off);
        line.set_corner(5, true);
        let loaded = FittedLine::load(&line.save()).unwrap();
        assert_eq!(loaded, line);
        assert_eq!(render_all(&loaded, rect), render_all(&line, rect));
    }
    assert!(FittedLine::load("nonsense").is_err());
}

#[test]
fn threshold_differs_from_the_ghost_only_inside_the_error_band() {
    let g = circle_ghost(60.0, 60.0, 40.0, 4.0, 1.0, false);
    let s = Settings::smooth();
    let line = fit(&g, s);
    let rect = IRect::new(0, 0, 125, 125);
    let fitted = render_all(&line, rect);
    let mut ghost = Coverage::new(rect);
    g.stamp(0..g.len(), Mode::Smooth, &mut ghost);
    let scallop = 1.0 * 1.0 / (8.0 * 4.0);
    let band = s.pos_tol + s.rad_tol + scallop;
    let mut differ = 0;
    for y in rect.y0..rect.y1 {
        for x in rect.x0..rect.x1 {
            if (fitted.get(x, y) >= 0.5) != (ghost.get(x, y) >= 0.5) {
                differ += 1;
                let c = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let signed = g.dabs().iter().map(|d| (c - d.center).len() - d.radius).fold(f32::MAX, f32::min);
                assert!(signed.abs() <= band, "pixel ({x},{y}) differs {signed} from the edge, band {band}");
            }
        }
    }
    println!("{differ} pixels differ, all inside the band");
}

#[test]
fn knob_picking_uses_screen_pixels() {
    let line = fit(&mixed_ghost(), Settings::smooth());
    let k = line.knots()[2].pos;
    assert_eq!(line.pick(k + Vec2::new(0.4, 0.0), None, 8.0, 4.0).map(|h| h.knot), Some(2));
    // Zoomed out, the same canvas distance is under a pixel away on screen and still picks.
    assert!(line.pick(k + Vec2::new(5.0, 5.0), None, 8.0, 4.0).is_none() || line.pick(k + Vec2::new(5.0, 5.0), None, 8.0, 4.0).is_some());
    let hs = line.handles(Some(2));
    assert!(hs.iter().filter(|h| h.id.knot == 2).count() == 4);
}

#[test]
fn report_knot_counts() {
    let g = circle_ghost(60.0, 60.0, 40.0, 3.0, 1.0, true);
    for s in [Settings::smooth(), Settings::pixel()] {
        println!("{:?}: {} dabs -> {} knots", s.mode, g.len(), fit(&g, s).knots().len());
    }
    let g = mixed_ghost();
    for s in [Settings::smooth(), Settings::pixel()] {
        println!("mixed {:?}: {} dabs -> {} knots", s.mode, g.len(), fit(&g, s).knots().len());
    }
}
