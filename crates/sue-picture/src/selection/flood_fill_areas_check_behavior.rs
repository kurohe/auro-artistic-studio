#[test]
fn paint_unpainted_area_fills_only_the_gaps() {
    let size = [4u32, 1u32];
    // Painted, a gap, a line on another layer, a gap outside the lasso.
    let layer = [0, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    let reference = [0, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0, 255, 0, 0, 0, 0];
    let lasso = [255, 255, 255, 0];
    assert_eq!(
        super::unpainted(&layer, &reference, size, &lasso),
        vec![0, 255, 0, 0]
    );
}

#[test]
fn close_and_fill_fills_only_what_lines_close_off() {
    // Two rings drawn on 40 x 20: a closed one at the left, one with a
    // gap at the right; the lasso takes in the whole picture but its
    // border row.
    let size = [40u32, 20u32];
    let mut reference = vec![0u8; 40 * 20 * 4];
    let mut ink = |x: u32, y: u32| reference[((y * 40 + x) * 4 + 3) as usize] = 255;
    for i in 3..15 {
        ink(3, i);
        ink(14, i);
        ink(i, 3);
        ink(i, 14);
        ink(23, i);
        ink(36, i);
        ink(i + 20, 3);
        if i != 8 {
            ink(i + 20, 14);
        }
    }
    let lasso: Vec<u8> = (0..40 * 20)
        .map(|index| {
            let (x, y) = (index % 40, index / 40);
            if x > 0 && y > 0 && x < 39 && y < 19 {
                255
            } else {
                0
            }
        })
        .collect();
    let filled = super::enclosed(&reference, size, &lasso);
    let at = |x: usize, y: usize| filled[y * 40 + x];
    assert_eq!(at(8, 8), 255, "inside the closed ring");
    assert_eq!(at(3, 8), 255, "a pixel under its line");
    assert_eq!(at(1, 1), 0, "outside every ring");
    assert_eq!(at(30, 8), 0, "the ring with a gap stays open");
}

use super::*;

#[test]
fn close_gap_keeps_a_fill_inside_a_broken_line() {
    // A ring of black line with a three pixel break on its right.
    let (width, height) = (40_u32, 40_u32);
    let mut pixels = vec![0_u8; (width * height * 4) as usize];
    for y in 0..height {
        for x in 0..width {
            let (dx, dy) = (x as f32 - 20.0, y as f32 - 20.0);
            let ring = (dx.hypot(dy) - 12.0).abs() < 1.5;
            let gap = x > 30 && (19..22).contains(&y);
            if ring && !gap {
                pixels[((y * width + x) * 4) as usize..][..4].copy_from_slice(&[0, 0, 0, 255]);
            }
        }
    }
    let inside = [20, 20];
    let leaked = flood(&pixels, [width, height], inside, 0.1);
    assert_eq!(
        leaked[(2 * width + 2) as usize],
        255,
        "without close gap it leaks out"
    );
    let held = flood_closing(&pixels, [width, height], inside, 0.1, gap_radius(2), 0);
    assert_eq!(
        held[(2 * width + 2) as usize],
        0,
        "with it the fill stays inside"
    );
    assert_eq!(held[(20 * width + 20) as usize], 255);
    assert_eq!(
        held[(20 * width + 30) as usize],
        255,
        "and reaches the line"
    );
    // Area scaling spreads under the line.
    let spread = flood_closing(&pixels, [width, height], inside, 0.1, gap_radius(2), 2);
    let count = |mask: &[u8]| mask.iter().filter(|value| **value != 0).count();
    assert!(count(&spread) > count(&held));
}

/// A 6 by 4 picture split by a black vertical line at x = 2.
fn walled() -> Vec<u8> {
    let mut pixels = Vec::new();
    for _y in 0..4 {
        for x in 0..6 {
            pixels.extend(if x == 2 { [0, 0, 0, 255] } else { [0, 0, 0, 0] });
        }
    }
    pixels
}

#[test]
fn floods_stop_at_lines_and_tuck_under_them() {
    let pixels = walled();
    let mask = flood(&pixels, [6, 4], [0, 0], 0.0);
    let row: Vec<u8> = mask[..6].to_vec();
    assert_eq!(row, [255, 255, 255, 0, 0, 0], "left side plus one pixel");
    let right = flood(&pixels, [6, 4], [5, 3], 0.0);
    assert_eq!(&right[18..24], &[0, 0, 255, 255, 255, 255]);
    assert!(flood(&pixels, [6, 4], [9, 9], 0.0).iter().all(|v| *v == 0));
    let all = flood(&pixels, [6, 4], [0, 0], 1.0);
    assert!(
        all.iter().all(|v| *v == 255),
        "full tolerance takes everything"
    );
}

#[test]
fn masked_fills_paint_inside() {
    let mut pixels = vec![0_u8; 4 * 4 * 4];
    let mut mask = vec![0_u8; 16];
    mask[5] = 255;
    paint_mask(
        &mut pixels,
        [4, 4],
        [0, 0],
        &mask,
        [4, 4],
        [1.0, 0.0, 0.0],
        1.0,
        false,
    );
    assert_eq!(&pixels[5 * 4..6 * 4], &[255, 0, 0, 255]);
    assert_eq!(&pixels[..4], &[0, 0, 0, 0]);
}

#[test]
fn advanced_fill_fills_targets_closed_areas_and_scales() {
    // A 20 by 20 clear layer with a black ring (an open gap of two
    // pixels on its right) around 8 by 8 clear pixels.
    let size = [20_u32, 20];
    let mut layer = vec![0_u8; 20 * 20 * 4];
    for y in 4..16_u32 {
        for x in 4..16_u32 {
            let ring = x == 4 || x == 15 || y == 4 || y == 15;
            let gap = x == 15 && (9..11).contains(&y);
            if ring && !gap {
                let at = ((y * 20 + x) * 4) as usize;
                layer[at..at + 4].copy_from_slice(&[0, 0, 0, 255]);
            }
        }
    }
    let all = vec![255_u8; 400];
    let at = |x: u32, y: u32| (y * 20 + x) as usize;
    let mut area = AdvancedArea {
        anti_alias: false,
        ..AdvancedArea::default()
    };
    // All: everything in the selection.
    assert!(
        advanced_mask(&layer, size, &all, &area)
            .iter()
            .all(|c| *c == 255)
    );
    // Only black: just the ring.
    area.target = Target::Black;
    let ring = advanced_mask(&layer, size, &all, &area);
    assert_eq!(ring[at(4, 4)], 255);
    assert_eq!(ring[at(8, 8)], 0);
    // Closed areas of clear: the gap lets it out, until Close gap holds it.
    area.target = Target::Transparent;
    area.closed = true;
    let leaking = advanced_mask(&layer, size, &all, &area);
    assert_eq!(leaking[at(8, 8)], 0, "the ring is open");
    area.gap = 2;
    let held = advanced_mask(&layer, size, &all, &area);
    assert_eq!(held[at(8, 8)], 255, "the gap is closed");
    assert_eq!(held[at(1, 1)], 0, "outside stays empty");
    // Area scaling grows it under the ring, not past the selection.
    area.scaling = 1;
    let grown = advanced_mask(&layer, size, &all, &area);
    assert_eq!(grown[at(4, 8)], 255);
    let mut half = vec![255_u8; 400];
    for y in 0..20 {
        for x in 10..20 {
            half[at(x, y)] = 0;
        }
    }
    area = AdvancedArea {
        anti_alias: false,
        ..AdvancedArea::default()
    };
    let left = advanced_mask(&layer, size, &half, &area);
    assert_eq!(left[at(2, 2)], 255);
    assert_eq!(left[at(12, 2)], 0, "only the selection");
}

/// A clear 40 by 40 picture with a black square outline, 2 pixels
/// thick, from 10 to 29, and a separate clear area beyond it.
fn boxed() -> (Vec<u8>, [u32; 2]) {
    let (width, height) = (40_u32, 40_u32);
    let mut pixels = vec![0_u8; (width * height * 4) as usize];
    for y in 10..30 {
        for x in 10..30 {
            let edge = !(12..28).contains(&x) || !(12..28).contains(&y);
            if edge {
                let at = ((y * width + x) * 4) as usize;
                pixels[at..at + 4].copy_from_slice(&[0, 0, 0, 255]);
            }
        }
    }
    (pixels, [width, height])
}

fn count(mask: &[u8]) -> usize {
    mask.iter().filter(|value| **value != 0).count()
}

#[test]
fn area_scaling_spreads_under_lines_or_keeps_back_from_them() {
    let (pixels, size) = boxed();
    let at = |x: u32, y: u32| (y * size[0] + x) as usize;
    let take = |spread: i32| {
        area(
            &pixels,
            size,
            [20, 20],
            &AreaSettings {
                spread,
                ..AreaSettings::default()
            },
        )
    };
    let plain = take(0);
    // The inside is 16 by 16; the plain fill tucks one pixel under.
    assert_eq!(count(&plain), 18 * 18);
    assert_eq!(plain[at(11, 20)], 255, "one under the line");
    let wide = take(1);
    assert_eq!(count(&wide), 20 * 20);
    let narrow = take(-2);
    assert_eq!(count(&narrow), 14 * 14);
    assert_eq!(narrow[at(12, 20)], 0, "kept back from the line");
    assert_eq!(narrow[at(13, 20)], 255);
    // Close gap with a negative spread still holds inside.
    let held = area(
        &pixels,
        size,
        [20, 20],
        &AreaSettings {
            gap: 1,
            spread: -1,
            ..AreaSettings::default()
        },
    );
    // The inside less its corners (the way back to the lines goes
    // straight, a pixel a step), kept a pixel back from the lines.
    assert!(
        (16 * 16 - 4..=16 * 16).contains(&count(&held)),
        "{}",
        count(&held)
    );
    assert_eq!(held[at(11, 20)], 0);
    assert_eq!(held[at(12, 20)], 255);
}

#[test]
fn connected_only_off_takes_every_like_pixel() {
    let (pixels, size) = boxed();
    let joined = area(&pixels, size, [20, 20], &AreaSettings::default());
    let every = area(
        &pixels,
        size,
        [20, 20],
        &AreaSettings {
            connected_only: false,
            ..AreaSettings::default()
        },
    );
    // Off, the clear outside counts as well; only the lines stay out.
    assert!(count(&every) > count(&joined));
    assert_eq!(count(&every), 40 * 40, "tucked under every line");
}

#[test]
fn blur_edge_softens_the_edge_only() {
    let (pixels, size) = boxed();
    let hard = area(&pixels, size, [20, 20], &AreaSettings::default());
    assert!(hard.iter().all(|value| *value == 0 || *value == 255));
    let settings = AreaSettings {
        blur: 4.0,
        ..AreaSettings::default()
    };
    let soft = area(&pixels, size, [20, 20], &settings);
    assert!(soft.iter().any(|value| (1..255).contains(value)));
    assert_eq!(soft[(20 * size[0] + 20) as usize], 255);
    assert_eq!(soft[(2 * size[0] + 2) as usize], 0);
}

#[test]
fn close_gap_works_for_auto_select_as_for_fill() {
    // A ring with a gap: without Close gap the area leaks out.
    let (mut pixels, size) = boxed();
    for y in 19..21 {
        for x in 10..12 {
            let at = ((y * size[0] + x) * 4) as usize;
            pixels[at..at + 4].copy_from_slice(&[0, 0, 0, 0]);
        }
    }
    let leak = area(&pixels, size, [20, 20], &AreaSettings::default());
    assert!(count(&leak) > 1000);
    // Auto Select takes its area with the same settings as Fill.
    let settings = AreaSettings {
        tolerance: 0.1,
        gap: 2,
        ..AreaSettings::default()
    };
    let held = area(&pixels, size, [20, 20], &settings);
    assert!(count(&held) < 20 * 20, "{}", count(&held));
}

/// Five layers: a plain one, a draft, a text layer, paper, a locked
/// one, a reference layer, and two in a folder.
fn stack() -> (Vec<ReferLayer>, [EntityId; 9]) {
    let ids: [EntityId; 9] = std::array::from_fn(|_| EntityId::new());
    let layer = |index: usize| ReferLayer {
        id: ids[index],
        draft: false,
        text: false,
        paper: false,
        locked: false,
        reference: false,
        folder: false,
        around: Vec::new(),
    };
    let layers = vec![
        ReferLayer {
            paper: true,
            ..layer(0)
        },
        layer(1),
        ReferLayer {
            draft: true,
            ..layer(2)
        },
        ReferLayer {
            text: true,
            ..layer(3)
        },
        ReferLayer {
            locked: true,
            ..layer(4)
        },
        ReferLayer {
            reference: true,
            ..layer(5)
        },
        ReferLayer {
            folder: true,
            ..layer(6)
        },
        ReferLayer {
            around: vec![ids[6]],
            ..layer(7)
        },
        ReferLayer {
            around: vec![ids[6]],
            ..layer(8)
        },
    ];
    (layers, ids)
}

#[test]
fn refer_modes_pick_their_layers() {
    let (layers, ids) = stack();
    let none = Exclude {
        drafts: false,
        text: false,
        paper: false,
        locked: false,
        editing: false,
    };
    let take = |editing: usize, picked: &[EntityId], refer: Refer, exclude: Exclude| {
        referred(&layers, Some(ids[editing]), picked, refer, exclude)
    };
    assert_eq!(take(1, &[], Refer::Editing, none), [ids[1]]);
    let all: Vec<EntityId> = ids.iter().copied().filter(|id| *id != ids[6]).collect();
    assert_eq!(
        take(1, &[], Refer::All, none),
        all,
        "a folder is not a layer"
    );
    assert_eq!(take(1, &[ids[5]], Refer::Selected, none), [ids[1], ids[5]]);
    assert_eq!(take(7, &[], Refer::Folder, none), [ids[7], ids[8]]);
    assert_eq!(
        take(1, &[], Refer::Folder, none),
        [ids[0], ids[1], ids[2], ids[3], ids[4], ids[5]],
        "outside folders: the layers outside folders"
    );
    assert_eq!(take(1, &[], Refer::Reference, none), [ids[5]]);
    // A reference folder: the layers in it count as reference layers.
    let mut folders = layers.clone();
    folders[6].reference = true;
    assert_eq!(
        referred(&folders, Some(ids[1]), &[], Refer::Reference, none),
        [ids[5], ids[7], ids[8]]
    );
    // The exclusions, one at a time and all together.
    let leave = |exclude: Exclude| take(1, &[], Refer::All, exclude);
    assert!(
        !leave(Exclude {
            drafts: true,
            ..none
        })
        .contains(&ids[2])
    );
    assert!(!leave(Exclude { text: true, ..none }).contains(&ids[3]));
    assert!(
        !leave(Exclude {
            paper: true,
            ..none
        })
        .contains(&ids[0])
    );
    assert!(
        !leave(Exclude {
            locked: true,
            ..none
        })
        .contains(&ids[4])
    );
    let every = Exclude {
        drafts: true,
        text: true,
        paper: true,
        locked: true,
        editing: false,
    };
    assert_eq!(leave(every), [ids[1], ids[5], ids[7], ids[8]]);
    // Leaving out the editing layer looks only at the others.
    assert!(
        !leave(Exclude {
            editing: true,
            ..none
        })
        .contains(&ids[1])
    );
    // The editing layer alone ignores the exclusions.
    assert_eq!(take(2, &[], Refer::Editing, every), [ids[2]]);
    // Choices round-trip by name.
    for refer in Refer::ALL {
        assert_eq!(Refer::from_id(refer.id()), Some(refer));
    }
}

#[test]
fn a_fill_looks_at_the_layers_it_refers_to_in_a_real_picture() {
    use sue_core::ReversibleTransaction;
    use sue_core::txn::SetProperty;
    let mut arena = Arena::new();
    let (mut edit, picture) = doc::create(&doc::NewPicture {
        name: "Test".to_owned(),
        width: 8,
        height: 4,
        dpi: 72.0,
        paper: Some(sue_core::Color::srgb8(255, 255, 255)),
        timelapse: false,
    })
    .unwrap();
    edit.apply(&mut arena).unwrap();
    let first = doc::layers(&arena, picture).last().unwrap().id;
    let (mut spawn, second) =
        doc::add_raster_layer(&arena, picture, Some(first), "Lines".to_owned(), None).unwrap();
    spawn.apply(&mut arena).unwrap();
    SetProperty::new(second, doc::REFERENCE, true)
        .apply(&mut arena)
        .unwrap();
    // A line down the whole picture at `x`.
    let paint = |arena: &mut Arena, layer: EntityId, x: u32| {
        let raster = doc::raster_mut(arena, layer).unwrap();
        for y in 0..4 {
            let at = (y * raster.width() + x) as usize * 4;
            raster.bytes_mut().unwrap()[at..at + 4].copy_from_slice(&[0, 0, 0, 255]);
        }
    };
    paint(&mut arena, first, 1);
    paint(&mut arena, second, 5);
    let dark = |pixels: &[u8], x: u32| pixels[((8 + x) * 4 + 3) as usize] == 255;
    let look = |refer: Refer, exclude: Exclude| {
        reference(&arena, picture, [8, 4], Some(first), &[], refer, exclude).unwrap()
    };
    let editing = look(Refer::Editing, Exclude::default());
    assert!(dark(&editing, 1) && !dark(&editing, 5));
    let all = look(Refer::All, Exclude::default());
    assert!(dark(&all, 1) && dark(&all, 5));
    assert_eq!(all[3], 0, "paper left out by default");
    let lines = look(Refer::Reference, Exclude::default());
    assert!(!dark(&lines, 1) && dark(&lines, 5));
    let with_paper = look(
        Refer::All,
        Exclude {
            paper: false,
            ..Exclude::default()
        },
    );
    assert_eq!(&with_paper[..4], &[255, 255, 255, 255]);
    // A fill from a clear point of the reference stops at its line.
    let mask = area(&lines, [8, 4], [0, 1], &AreaSettings::default());
    assert_eq!(mask[(8 + 5) as usize], 255, "tucked under the line");
    assert_eq!(mask[(8 + 6) as usize], 0, "not past it");
}
