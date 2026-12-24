use super::gather::{Layer, gather};
use super::rows::{RowSource, checker, pixel, pixel_plain};
use super::*;
use crate::doc::{self, NewPicture};
use sue_core::txn::SetProperty;
use sue_core::{Color, ReversibleTransaction};

fn picture() -> (Arena, EntityId, EntityId) {
    let mut arena = Arena::new();
    let (mut edit, picture) = doc::create(&NewPicture {
        name: "Test".to_owned(),
        width: 8,
        height: 4,
        dpi: 72.0,
        paper: Some(Color::srgb8(255, 255, 255)),
        timelapse: false,
    })
    .unwrap();
    edit.apply(&mut arena).unwrap();
    let layer = doc::layers(&arena, picture)
        .last()
        .map(|info| info.id)
        .unwrap();
    (arena, picture, layer)
}

fn paint(arena: &mut Arena, layer: EntityId, x: u32, y: u32, rgba: [u8; 4]) {
    let raster = doc::raster_mut(arena, layer).unwrap();
    let at = (y * raster.width() + x) as usize * 4;
    raster.bytes_mut().unwrap()[at..at + 4].copy_from_slice(&rgba);
}

#[test]
fn layers_stack_over_the_paper() {
    let (mut arena, picture, layer) = picture();
    paint(&mut arena, layer, 1, 1, [0, 0, 0, 128]);
    let all = render(&arena, picture, [0, 0, 8, 4], RenderOptions::default());
    assert_eq!(&all[..4], &[255, 255, 255, 255], "paper");
    let at = (8 + 1) * 4;
    assert_eq!(
        &all[at..at + 4],
        &[127, 127, 127, 255],
        "half black on white"
    );
    let clear = render(
        &arena,
        picture,
        [0, 0, 8, 4],
        RenderOptions {
            paper: false,
            drafts: true,
        },
    );
    assert_eq!(&clear[..4], &[0, 0, 0, 0]);
    assert_eq!(&clear[at..at + 4], &[0, 0, 0, 128]);
    // Multiply with white leaves the paper as it was.
    let mut mode = SetProperty::new(layer, picture::BLEND, "multiply");
    mode.apply(&mut arena).unwrap();
    paint(&mut arena, layer, 2, 2, [255, 255, 255, 255]);
    let multiplied = render(&arena, picture, [2, 2, 3, 3], RenderOptions::default());
    assert_eq!(multiplied, [255, 255, 255, 255]);
    let flat = flatten(&arena, picture, RenderOptions::default()).unwrap();
    assert_eq!((flat.width(), flat.height()), (8, 4));
}

#[test]
fn clipped_layers_show_only_over_the_layer_below() {
    let (mut arena, picture, base) = picture();
    let (mut spawn, top) =
        doc::add_raster_layer(&arena, picture, Some(base), "Shade".to_owned(), None).unwrap();
    spawn.apply(&mut arena).unwrap();
    let mut clip = SetProperty::new(top, picture::CLIP, true);
    clip.apply(&mut arena).unwrap();
    paint(&mut arena, base, 0, 0, [0, 0, 255, 255]);
    paint(&mut arena, top, 0, 0, [255, 0, 0, 255]);
    paint(&mut arena, top, 1, 0, [255, 0, 0, 255]);
    let row = render(
        &arena,
        picture,
        [0, 0, 2, 1],
        RenderOptions {
            paper: false,
            drafts: true,
        },
    );
    assert_eq!(&row[..4], &[255, 0, 0, 255], "red over the blue base");
    assert_eq!(&row[4..], &[0, 0, 0, 0], "nothing where the base is clear");
}

#[test]
fn the_fast_path_composites_exactly_as_the_full_one() {
    let (mut arena, picture, base) = picture();
    let (mut spawn, top) =
        doc::add_raster_layer(&arena, picture, Some(base), "Top".to_owned(), None).unwrap();
    spawn.apply(&mut arena).unwrap();
    let (mut spawn, clipped) =
        doc::add_raster_layer(&arena, picture, Some(top), "Clipped".to_owned(), None).unwrap();
    spawn.apply(&mut arena).unwrap();
    SetProperty::new(clipped, picture::CLIP, true)
        .apply(&mut arena)
        .unwrap();
    SetProperty::new(top, picture::OPACITY, 0.6)
        .apply(&mut arena)
        .unwrap();
    for (i, layer) in [base, top, clipped].into_iter().enumerate() {
        for x in 0..8 {
            for y in 0..4 {
                if !(x + y + i as u32).is_multiple_of(3) {
                    let v = (x * 31 + y * 17 + i as u32 * 50) as u8;
                    paint(&mut arena, layer, x, y, [v, 255 - v, 90, 60 + v / 2]);
                }
            }
        }
    }
    let layers = gather(&arena, picture, RenderOptions::default());
    assert!(layers.iter().all(Layer::plain));
    for y in 0..4 {
        let rows: Vec<RowSource<'_>> = layers.iter().map(|layer| layer.row(y)).collect();
        for x in 0..8 {
            assert_eq!(
                pixel_plain(&layers, &rows, x, y),
                pixel(&layers, x, y),
                "{x},{y}"
            );
        }
    }
}

#[test]
fn painting_through_the_layer_cache_shows_what_a_full_composite_does() {
    let (mut arena, picture, base) = picture();
    let mut below = Some(base);
    let mut ids = vec![base];
    for name in ["Middle", "Top", "Clipped"] {
        let (mut spawn, id) =
            doc::add_raster_layer(&arena, picture, below, name.to_owned(), None).unwrap();
        spawn.apply(&mut arena).unwrap();
        ids.push(id);
        below = Some(id);
    }
    SetProperty::new(ids[3], picture::CLIP, true)
        .apply(&mut arena)
        .unwrap();
    SetProperty::new(ids[2], picture::OPACITY, 0.7)
        .apply(&mut arena)
        .unwrap();
    for (i, layer) in ids.iter().enumerate() {
        for x in 0..8 {
            for y in 0..4 {
                if !(x * 3 + y + i as u32).is_multiple_of(4) {
                    let v = (x * 29 + y * 13 + i as u32 * 61) as u8;
                    paint(&mut arena, *layer, x, y, [v, 200 - v / 2, 70, 90 + v / 3]);
                }
            }
        }
    }
    // What the screen should show: the full composite over the
    // checkerboard, give or take a step for the kept bytes.
    let check = |compositor: &Compositor, arena: &Arena| {
        let full = render(arena, picture, [0, 0, 8, 4], RenderOptions::default());
        for y in 0..4 {
            for x in 0..8 {
                let at = ((y * 8 + x) * 4) as usize;
                let want = &full[at..at + 4];
                let alpha = f32::from(want[3]) / 255.0;
                let under = checker(x, y);
                let got = compositor.pixel(x, y).unwrap();
                for channel in 0..3 {
                    let shown = (f32::from(want[channel]) / 255.0 * alpha
                        + under * (1.0 - alpha))
                        * 255.0;
                    let diff = (f32::from(got[channel]) - shown.round()).abs();
                    assert!(
                        diff <= 2.0,
                        "{x},{y} channel {channel}: {got:?} vs {want:?}"
                    );
                }
            }
        }
    };
    // Painting the middle layer (over it a clipped pair: not plain),
    // the top one (plain over it) and the base.
    for painted in [ids[1], ids[2], ids[0]] {
        let mut compositor = Compositor::new(picture);
        compositor.sync(&arena);
        for round in 0..3 {
            paint(&mut arena, painted, round * 2, 1, [10, 250, 10, 255]);
            compositor.refresh_rects(&arena, &[[0, 0, 8, 4]], Some(painted));
            assert!(compositor.focus.is_some(), "the stacks are kept");
            check(&compositor, &arena);
        }
        // Anything else changing drops the kept stacks, so the screen
        // follows it.
        let other = if painted == ids[0] { ids[1] } else { ids[0] };
        paint(&mut arena, other, 7, 3, [0, 0, 0, 255]);
        compositor.refresh_rects(&arena, &[[0, 0, 8, 4]], Some(painted));
        check(&compositor, &arena);
    }
}

#[test]
fn empty_tiles_are_passed_over_exactly_as_clear_pixels() {
    let mut arena = Arena::new();
    let (mut edit, picture) = doc::create(&NewPicture {
        name: "Tiles".to_owned(),
        width: 200,
        height: 150,
        dpi: 72.0,
        paper: Some(Color::srgb8(255, 255, 255)),
        timelapse: false,
    })
    .unwrap();
    edit.apply(&mut arena).unwrap();
    let base = doc::layers(&arena, picture).last().unwrap().id;
    let mut ids = vec![base];
    let mut below = Some(base);
    for name in ["Empty base", "Clipped", "Corner"] {
        let (mut spawn, id) =
            doc::add_raster_layer(&arena, picture, below, name.to_owned(), None).unwrap();
        spawn.apply(&mut arena).unwrap();
        ids.push(id);
        below = Some(id);
    }
    // A clipped layer over a base that is empty in most tiles: there it
    // must show nothing.
    SetProperty::new(ids[2], picture::CLIP, true)
        .apply(&mut arena)
        .unwrap();
    for x in 0..200 {
        for y in 0..150 {
            paint(&mut arena, ids[2], x, y, [200, 30, 30, 255]);
            if (x + y) % 5 == 0 {
                paint(&mut arena, base, x, y, [10, 10, 200, 120]);
            }
        }
    }
    for x in 70..90 {
        for y in 70..80 {
            paint(&mut arena, ids[1], x, y, [0, 200, 0, 255]);
        }
    }
    for x in 150..200 {
        for y in 0..20 {
            paint(&mut arena, ids[3], x, y, [0, 0, 0, 90]);
        }
    }
    let mut compositor = Compositor::new(picture);
    compositor.sync(&arena);
    assert!(
        compositor.occupancy.len() >= 4,
        "the layers' tiles are known"
    );
    let full = render(&arena, picture, [0, 0, 200, 150], RenderOptions::default());
    for y in 0..150 {
        for x in 0..200 {
            let at = ((y * 200 + x) * 4) as usize;
            let want = &full[at..at + 4];
            let alpha = f32::from(want[3]) / 255.0;
            let under = checker(x, y);
            let shown: Vec<u8> = (0..3)
                .map(|c| {
                    ((f32::from(want[c]) / 255.0 * alpha + under * (1.0 - alpha))
                        .clamp(0.0, 1.0)
                        * 255.0)
                        .round() as u8
                })
                .collect();
            assert_eq!(&compositor.pixel(x, y).unwrap()[..3], &shown[..], "{x},{y}");
        }
    }
}

#[test]
fn the_compositor_follows_the_arena() {
    let (mut arena, picture, layer) = picture();
    let mut compositor = Compositor::new(picture);
    assert!(compositor.sync(&arena));
    assert!(!compositor.sync(&arena), "nothing changed");
    let (_, size, first) = compositor.display();
    assert_eq!(size, [8, 4]);
    paint(&mut arena, layer, 3, 2, [0, 0, 0, 255]);
    compositor.refresh(&arena, [3, 2, 4, 3]);
    assert_eq!(compositor.pixel(3, 2), Some([0, 0, 0, 255]));
    assert!(!compositor.sync(&arena), "the refresh saw the edit");
    // A texture at the first version takes just the refreshed pixel.
    assert_eq!(compositor.changed_since(first), Some(vec![[3, 2, 4, 3]]));
    assert_eq!(
        compositor.changed_since(compositor.display().2),
        Some(Vec::new())
    );
    compositor.refresh(&arena, [0, 0, 1, 1]);
    assert_eq!(
        compositor.changed_since(first),
        Some(vec![[3, 2, 4, 3], [0, 0, 1, 1]])
    );
    // Several pieces at once: each is composited, and only they.
    paint(&mut arena, layer, 6, 0, [0, 0, 0, 255]);
    paint(&mut arena, layer, 1, 3, [0, 0, 0, 255]);
    let before = compositor.display().2;
    compositor.refresh_rects(&arena, &[[6, 0, 7, 1], [1, 3, 2, 4]], None);
    assert_eq!(compositor.pixel(6, 0), Some([0, 0, 0, 255]));
    assert_eq!(compositor.pixel(1, 3), Some([0, 0, 0, 255]));
    assert_eq!(
        compositor.changed_since(before),
        Some(vec![[6, 0, 7, 1], [1, 3, 2, 4]])
    );
    for _ in 0..70 {
        compositor.refresh(&arena, [0, 0, 1, 1]);
    }
    assert_eq!(compositor.changed_since(first), None, "too long ago");
    // Another compositor's versions never pass for this one's.
    let other = Compositor::new(picture);
    assert_eq!(compositor.changed_since(other.display().2), None);
    assert_eq!(other.changed_since(compositor.display().2), None);
    let mut hide = SetProperty::new(layer, picture::VISIBLE, false);
    hide.apply(&mut arena).unwrap();
    assert!(compositor.sync(&arena), "a hidden layer recomposites");
    assert_eq!(compositor.pixel(3, 2), Some([255, 255, 255, 255]));
    assert!(compositor.display().2 > first);
    let (thumb, thumb_size) = thumbnail(&arena, layer, [16, 16]).unwrap();
    assert_eq!(thumb_size, [16, 8]);
    assert_eq!(thumb.len(), 16 * 8 * 4);
    let (small, small_size) = preview(&arena, picture, [4, 4]).unwrap();
    assert_eq!(small_size, [4, 2]);
    assert_eq!(&small[..4], &[255, 255, 255, 255], "the paper, opaque");
    let before = signature(&arena, picture);
    paint(&mut arena, layer, 0, 0, [1, 1, 1, 255]);
    assert_ne!(signature(&arena, picture), before);
}

/// A stroke for the tests: opaque red over the layer pixels of `rect`.
#[derive(Debug)]
struct Red {
    layer: EntityId,
    rect: [i64; 4],
}

impl LiveStroke for Red {
    fn layer(&self) -> EntityId {
        self.layer
    }

    fn bounds(&self) -> Option<[i64; 4]> {
        Some(self.rect)
    }

    fn over(&self, x: i64, y: i64, under: [f32; 4]) -> [f32; 4] {
        let [x0, y0, x1, y1] = self.rect;
        if x >= x0 && x < x1 && y >= y0 && y < y1 {
            [1.0, 0.0, 0.0, 1.0]
        } else {
            under
        }
    }
}

#[test]
fn a_live_stroke_shows_over_its_layer_until_it_is_let_go() {
    let (mut arena, picture, layer) = picture();
    // The layer sits one pixel right: the stroke follows it.
    SetProperty::new(layer, picture::X, 1_i64)
        .apply(&mut arena)
        .unwrap();
    let mut compositor = Compositor::new(picture);
    compositor.sync(&arena);
    let white = compositor.pixel(2, 1).unwrap();
    assert_eq!(white, [255, 255, 255, 255]);
    let stroke: std::sync::Arc<dyn LiveStroke> = std::sync::Arc::new(Red {
        layer,
        rect: [1, 1, 3, 2],
    });
    compositor.set_live(&arena, Some(stroke));
    assert_eq!(compositor.pixel(2, 1), Some([255, 0, 0, 255]));
    assert_eq!(compositor.pixel(3, 1), Some([255, 0, 0, 255]));
    assert_eq!(compositor.pixel(1, 1), Some(white), "left of the stroke");
    // A refresh of what a stroke changed, and a full one, show it too.
    compositor.refresh_rects(&arena, &[[0, 0, 8, 4]], Some(layer));
    assert_eq!(compositor.pixel(2, 1), Some([255, 0, 0, 255]));
    paint(&mut arena, layer, 6, 3, [0, 0, 0, 255]);
    assert!(compositor.sync(&arena));
    assert_eq!(compositor.pixel(3, 1), Some([255, 0, 0, 255]));
    assert!(compositor.live().is_some());
    // Given up: the layer as it is shows again, and nothing stays.
    compositor.set_live(&arena, None);
    assert_eq!(compositor.pixel(2, 1), Some(white));
    assert!(compositor.live().is_none());
    // Exports never show a stroke that is not in the layer.
    let all = render(&arena, picture, [2, 1, 3, 2], RenderOptions::default());
    assert_eq!(all, vec![255, 255, 255, 255]);
}

#[test]
fn work_is_split_in_order_over_the_shared_threads() {
    let items: Vec<u32> = (0..100).collect();
    assert_eq!(
        split(&items, |item| item * 2),
        (0..100).map(|item| item * 2).collect::<Vec<_>>()
    );
    assert!(split(&[] as &[u32], |item| *item).is_empty());
    // Sharing a pool of as many threads as compositing takes already
    // changes nothing for the other tests running beside this one.
    let pool = sue_core::JobPool::new(workers());
    share_pool(&pool);
    assert_eq!(workers(), pool.threads());
}
