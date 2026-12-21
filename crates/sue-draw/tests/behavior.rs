//! Checks of the fitter.

use sue_draw::*;

fn circle_ghost(cx: f32, cy: f32, rad: f32, brush_r: f32, spacing: f32) -> Vec<Dab> {
    let mut g = Vec::new();
    let n = (std::f32::consts::TAU * rad / spacing).ceil() as usize;
    for i in 0..=n {
        let a = std::f32::consts::TAU * i as f32 / n as f32 * 0.9;
        let c = Vec2::new(cx + rad * a.cos(), cy + rad * a.sin());
        g.push(Dab { center: c, radius: brush_r });
    }
    g
}

/// A wobbly stroke with a changing radius and one sharp corner.
fn mixed_ghost() -> Vec<Dab> {
    let mut g = Vec::new();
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

fn fit(dabs: &[Dab]) -> FittedLine {
    let mut fitter = Fitter::new(Settings::smooth());
    for dab in dabs {
        fitter.push(*dab);
    }
    fitter.finish();
    fitter.line().clone()
}

#[test]
fn same_input_same_knots() {
    assert_eq!(fit(&mixed_ghost()), fit(&mixed_ghost()));
}

#[test]
fn every_dab_is_within_tolerance_of_the_curve() {
    for g in [circle_ghost(60.0, 60.0, 40.0, 3.0, 1.0), mixed_ghost()] {
        let s = Settings::smooth();
        let line = fit(&g);
        assert!(line.knots().len() < g.len() / 3, "{} knots for {} dabs", line.knots().len(), g.len());
        for d in &g {
            let e = dist_to_polyline(&line, d.center);
            assert!(e <= s.pos_tol + 0.01, "dab {:?} is {e} from the curve", d.center);
        }
    }
}

#[test]
fn only_the_open_tail_is_refitted_while_drawing() {
    let mut f = Fitter::new(Settings::smooth());
    let mut prev: Vec<Knot> = Vec::new();
    for d in mixed_ghost() {
        f.push(d);
        let now = f.line().knots();
        let keep = prev.len().saturating_sub(4);
        assert_eq!(&prev[..keep], &now[..keep]);
        prev = now.to_vec();
    }
}
