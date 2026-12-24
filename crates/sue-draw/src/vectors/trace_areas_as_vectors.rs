//! An area of pixels, its edge remade as vector lines (the paint bucket).

use std::collections::HashMap;

use crate::{FittedLine, Vec2, fill_outlines, fit_trace, fit_trace_line};

/// How far the vector edge may stray from the pixels' edge: enough to run
/// straight through a staircase.
const EDGE_TOL: f32 = 0.5;

/// `region` (one flag a pixel, rows of `width`) with its edge traced,
/// fitted as the Pictor fits a stroke, and lit again: a pixel is in when
/// its center is inside the lines.
pub fn vector_area(region: &[bool], width: u32, height: u32) -> Vec<bool> {
    let (w, h) = (width as usize, height as usize);
    if region.len() != w * h {
        return vec![false; region.len()];
    }
    let rings: Vec<Vec<Vec2>> = corner_rings(region, w, h)
        .iter()
        .map(|corners| fit_trace(corners, EDGE_TOL))
        .collect();
    fill_outlines(&rings, w, h)
}

/// The edge of `region` as closed vector lines, one for each outline and
/// hole, fitted as [`vector_area`] fits them. Empty if `region` is not
/// `width` by `height`.
pub fn vector_outlines(region: &[bool], width: u32, height: u32) -> Vec<FittedLine> {
    let (w, h) = (width as usize, height as usize);
    if region.len() != w * h {
        return Vec::new();
    }
    corner_rings(region, w, h)
        .iter()
        .map(|corners| fit_trace_line(corners, EDGE_TOL))
        .collect()
}

/// [`outlines`] as points.
fn corner_rings(region: &[bool], w: usize, h: usize) -> Vec<Vec<Vec2>> {
    outlines(region, w, h)
        .into_iter()
        .map(|ring| ring.into_iter().map(|(x, y)| Vec2::new(x as f32, y as f32)).collect())
        .collect()
}

/// The closed outlines of `region` along the pixels' sides, each a ring of
/// corners one pixel apart that ends where it began.
fn outlines(region: &[bool], w: usize, h: usize) -> Vec<Vec<(i32, i32)>> {
    let inside = |x: i32, y: i32| {
        x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && region[y as usize * w + x as usize]
    };
    // Each side between in and out, from corner to corner, clockwise.
    let mut sides: HashMap<(i32, i32), Vec<(i32, i32)>> = HashMap::new();
    let mut starts = Vec::new();
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            if !inside(x, y) {
                continue;
            }
            for (out, from, to) in [
                ((x, y - 1), (x, y), (x + 1, y)),
                ((x + 1, y), (x + 1, y), (x + 1, y + 1)),
                ((x, y + 1), (x + 1, y + 1), (x, y + 1)),
                ((x - 1, y), (x, y + 1), (x, y)),
            ] {
                if !inside(out.0, out.1) {
                    sides.entry(from).or_default().push(to);
                    starts.push(from);
                }
            }
        }
    }
    let mut rings = Vec::new();
    for start in starts {
        let mut at = start;
        let mut ring = vec![start];
        while let Some(next) = sides.get_mut(&at).and_then(Vec::pop) {
            ring.push(next);
            at = next;
        }
        if ring.len() > 1 {
            rings.push(ring);
        }
    }
    rings
}

#[cfg(test)]
mod vector_area_tests {
    use super::*;

    fn boxed(x: usize, y: usize) -> bool {
        (3..17).contains(&x) && (3..17).contains(&y)
    }

    #[test]
    fn a_hole_stays_a_hole() {
        let region: Vec<bool> = (0..400)
            .map(|i| {
                let (x, y) = (i % 20, i / 20);
                boxed(x, y) && !((8..12).contains(&x) && (8..12).contains(&y))
            })
            .collect();
        let out = vector_area(&region, 20, 20);
        assert!(out[5 * 20 + 10] && !out[10 * 20 + 10] && !out[0]);
    }
}
