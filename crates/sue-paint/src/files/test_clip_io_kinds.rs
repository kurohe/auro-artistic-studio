//! The layers that are more than pixels and the picture's own parts
//! (comps, rulers, the timeline), taken from Sue to a `.clip` and back,
//! on pictures made here only.

use sue_core::{Arena, Color, EntityId, ReversibleTransaction, Time};
use sue_model::{Sequence, picture};

use super::*;
use crate::anim::{self, motion};
use crate::doc::{self, NewPicture};
use crate::camera;

fn apply(arena: &mut Arena, mut edit: impl ReversibleTransaction<Arena>) {
    edit.apply(arena).expect("the edit applies");
}

/// Where each named layer of `picture` is.
fn named(arena: &Arena, picture: EntityId, name: &str) -> EntityId {
    doc::layers(arena, picture)
        .into_iter()
        .find(|info| info.name == name)
        .unwrap_or_else(|| panic!("a layer named {name}"))
        .id
}

fn opened(bytes: &[u8]) -> (Arena, EntityId, Report) {
    let mut arena = Arena::new();
    let (opened, report) = open(&arena, bytes, "Opened", "Open").unwrap();
    let Opened::Layers(edit, picture) = opened else {
        panic!("opened from a copy of Auro Artistic Studio's project");
    };
    apply(&mut arena, edit);
    (arena, picture, report)
}

/// A disc of `rgba` at `center`, `radius` across, painted on `layer`.
fn disc(arena: &mut Arena, layer: EntityId, center: [f32; 2], radius: f32, rgba: [u8; 4]) {
    let raster = doc::raster_mut(arena, layer).unwrap();
    let (width, height) = (raster.width(), raster.height());
    let bytes = raster.bytes_mut().unwrap();
    for y in 0..height {
        for x in 0..width {
            let (dx, dy) = (x as f32 + 0.5 - center[0], y as f32 + 0.5 - center[1]);
            let cover = (radius - dx.hypot(dy) + 0.5).clamp(0.0, 1.0);
            if cover > 0.0 {
                let at = ((y * width + x) * 4) as usize;
                let alpha = (f32::from(rgba[3]) * cover).round() as u8;
                bytes[at..at + 4].copy_from_slice(&[rgba[0], rgba[1], rgba[2], alpha]);
            }
        }
    }
}

/// A white picture `width` by `height` with one raster layer named
/// `Sketch` holding a dark disc.
fn base(arena: &mut Arena, width: u32, height: u32) -> EntityId {
    let (edit, picture) = doc::create(&NewPicture {
        width,
        height,
        paper: Some(Color::srgb8(255, 255, 255)),
        ..NewPicture::default()
    })
    .unwrap();
    apply(arena, edit);
    let (spawn, sketch) =
        doc::add_raster_layer(arena, picture, None, "Sketch".to_owned(), None).unwrap();
    apply(arena, spawn);
    disc(
        arena,
        sketch,
        [width as f32 * 0.35, height as f32 * 0.5],
        60.0,
        [40, 40, 40, 255],
    );
    picture
}

/// The bouncing ball the beginners' animation tutorial draws, as its
/// steps leave the file: 24 frames at 24 a second, an animation folder
/// of five cels (the ball high, falling, squashed on the ground, rising,
/// high again), the sketch under it, and the camera moving in a little.
fn a_bouncing_ball(arena: &mut Arena) -> EntityId {
    let picture = base(arena, 640, 360);
    apply(
        arena,
        doc::set(named(arena, picture, "Sketch"), picture::OPACITY, 0.3),
    );
    let edit = anim::new_timeline(arena, picture, 24, 24);
    apply(arena, edit);
    let sequence = anim::timeline(arena, picture).unwrap().clone();
    let folder = anim::track_folder(&sequence.tracks[0]).unwrap();
    for (frame, height, squash) in [
        (0, 60.0, 1.0),
        (4, 160.0, 1.0),
        (8, 300.0, 0.6),
        (12, 160.0, 1.0),
        (16, 60.0, 1.0),
    ] {
        let (edit, cel) = anim::new_cel(arena, picture, folder, frame).unwrap();
        apply(arena, edit);
        let radius: f32 = 36.0;
        let raster = doc::raster_mut(arena, cel).unwrap();
        let (width, rows) = (raster.width(), raster.height());
        let bytes = raster.bytes_mut().unwrap();
        for y in 0..rows {
            for x in 0..width {
                let dx = (x as f32 + 0.5 - 320.0) * squash;
                let dy = (y as f32 + 0.5 - height) / squash;
                let cover = (radius - dx.hypot(dy) + 0.5).clamp(0.0, 1.0);
                if cover > 0.0 {
                    let at = ((y * width + x) * 4) as usize;
                    bytes[at..at + 4].copy_from_slice(&[
                        220,
                        60,
                        40,
                        (255.0 * cover).round() as u8,
                    ]);
                }
            }
        }
    }
    let (edit, camera_id) = camera::new_camera(arena, picture, None);
    apply(arena, edit);
    apply(arena, doc::set(camera_id, camera::X, 320.0));
    apply(arena, doc::set(camera_id, camera::Y, 180.0));
    let rate = anim::timeline(arena, picture).unwrap().rate;
    for (frame, scale) in [(0, 1.0), (23, 1.2)] {
        apply(
            arena,
            camera::key_value(
                arena,
                camera_id,
                camera::SCALE,
                Time::from_frames(frame, rate),
                scale,
                motion::Ease::Linear,
            ),
        );
    }
    picture
}

#[test]
fn the_bouncing_ball_of_the_tutorial_converts_both_ways() {
    let mut arena = Arena::new();
    let picture = a_bouncing_ball(&mut arena);
    let (bytes, wrote) = encode_with_report(&arena, picture).unwrap();
    assert!(
        wrote.names(Outcome::LeftOut).is_empty(),
        "{}",
        wrote.summary()
    );
    let (back, again, report) = opened(&bytes);
    assert!(report.exact(), "{}", report.summary());
    let theirs = anim::timeline(&back, again).unwrap();
    let ours = anim::timeline(&arena, picture).unwrap();
    let frames = |arena: &Arena, sequence: &Sequence| -> Vec<(u32, Option<String>)> {
        anim::keys(&sequence.tracks[anim::folders(sequence)[0]], sequence.rate)
            .into_iter()
            .map(|(frame, cel)| {
                (
                    frame,
                    cel.map(|cel| arena.get_by_id(cel).unwrap().name().to_owned()),
                )
            })
            .collect()
    };
    assert_eq!(frames(&back, theirs), frames(&arena, ours));
    assert_eq!(frames(&back, theirs).len(), 5);
}

// ----- Clip Studio's own storage (P6) ------------------------------------------------
