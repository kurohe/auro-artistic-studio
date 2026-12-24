use super::*;

fn named(rgb: [u8; 3], name: &str) -> Cell {
    Some(Swatch {
        rgb,
        name: name.to_owned(),
    })
}

#[test]
fn sets_round_trip_with_names_and_empty_cells() {
    let mut sets = builtin();
    sets.push(ColorSet {
        name: "Mine 100% done\twell".to_owned(),
        cells: vec![
            named([255, 0, 0], "Red  apple / 50%"),
            None,
            Some(Swatch::of([1, 2, 3])),
            None,
        ],
    });
    let text = write(&sets);
    assert!(text.starts_with(HEADER));
    assert_eq!(parse(&text), sets);
}

#[test]
fn gimp_palettes_round_trip_and_hex_lists_import() {
    let set = ColorSet {
        name: "Mine".to_owned(),
        cells: vec![
            named([255, 0, 0], "Apple red"),
            None,
            Some(Swatch::of([1, 2, 3])),
        ],
    };
    let gpl = export_gpl(&set);
    assert!(gpl.starts_with("GIMP Palette\nName: Mine\n"));
    assert_eq!(
        import(&gpl),
        Imported {
            name: Some("Mine".to_owned()),
            cells: set.cells.clone(),
        }
    );
    // What Sue 0.0.75 wrote: the hex code as the name.
    let old = "GIMP Palette\nName: Old\nColumns: 8\n#\n255   0   0\t#ff0000\n";
    assert_eq!(import(old).cells, vec![Some(Swatch::of([255, 0, 0]))]);
    assert_eq!(
        import("#00ff00\n#123\nnot a color\n").cells,
        vec![
            Some(Swatch::of([0, 255, 0])),
            Some(Swatch::of([17, 34, 51]))
        ]
    );
}

/// A color set laid out as Clip Studio Paint lays its `.cls` files
/// out, written here from that description (no file of theirs).
fn cls(name: &str, cells: &[Option<([u8; 3], &str)>]) -> Vec<u8> {
    let part = |bytes: &[u8]| {
        let mut out = u32::try_from(bytes.len()).unwrap().to_le_bytes().to_vec();
        out.extend_from_slice(bytes);
        out
    };
    let short = |bytes: &[u8]| {
        let mut out = u16::try_from(bytes.len()).unwrap().to_le_bytes().to_vec();
        out.extend_from_slice(bytes);
        out
    };
    let mut head = short(b"legacy");
    head.extend_from_slice(&[0; 4]);
    head.extend(short(name.as_bytes()));
    let mut body = Vec::new();
    for cell in cells {
        let mut one = Vec::new();
        match cell {
            None => one.extend_from_slice(&[0; 8]),
            Some((rgb, name)) => {
                one.extend_from_slice(rgb);
                one.push(255);
                if name.is_empty() {
                    one.extend_from_slice(&0_u32.to_le_bytes());
                } else {
                    one.extend_from_slice(&1_u32.to_le_bytes());
                    let units: Vec<u8> =
                        name.encode_utf16().flat_map(u16::to_le_bytes).collect();
                    one.extend(short(&units));
                }
            }
        }
        body.extend(part(&one));
    }
    let mut file = b"SLCC\x00\x01".to_vec();
    file.extend(part(&head));
    file.extend(part(&u32::try_from(cells.len()).unwrap().to_le_bytes()));
    file.extend(part(&body));
    file
}

#[test]
fn clip_studio_color_sets_import() {
    let bytes = cls(
        "Warm colors",
        &[Some(([0, 0, 0], "Ink")), None, Some(([255, 50, 100], ""))],
    );
    assert_eq!(
        import_cls(&bytes),
        Ok(Imported {
            name: Some("Warm colors".to_owned()),
            cells: vec![
                named([0, 0, 0], "Ink"),
                None,
                Some(Swatch::of([255, 50, 100]))
            ],
        })
    );
    assert_eq!(import_cls(b"GIMP Palette"), Err(ClsError::NotAColorSet));
    // Cut anywhere, it is refused, never read past its end.
    for end in 4..bytes.len() {
        assert_eq!(
            import_cls(&bytes[..end]),
            Err(ClsError::Cut),
            "cut at {end}"
        );
    }
}

#[test]
fn sets_are_added_named_renamed_duplicated_moved_and_deleted() {
    let mut sets = ColorSets::default();
    let count = sets.sets.len();
    let mine = sets.new_set("My Colors");
    assert_eq!(sets.current, mine);
    assert_eq!(sets.cells().len(), NEW_CELLS);
    assert!(sets.cells().iter().all(Option::is_none));
    let second = sets.new_set("My Colors");
    assert_eq!(sets.sets[second].name, "My Colors 2");
    // Renaming to a name another set has numbers it; an empty name is
    // refused; a set keeps its own name.
    assert!(sets.rename(mine, "Skin"));
    assert!(sets.rename(mine, "Default"));
    assert_eq!(sets.sets[mine].name, "Default 2");
    assert!(sets.rename(mine, "Default 2"));
    assert_eq!(sets.sets[mine].name, "Default 2");
    assert!(!sets.rename(mine, "  "));
    // A copy goes right after it.
    let copy = sets.duplicate(mine).unwrap();
    assert_eq!(copy, mine + 1);
    assert_eq!(sets.sets[copy].name, "Default 3");
    // Moving keeps the set showing.
    sets.current = 0;
    assert!(sets.move_set(0, 2));
    assert_eq!(sets.current, 2);
    assert!(sets.move_set(3, 0));
    assert_eq!(sets.current, 3);
    // Standard sets come back as copies.
    let grays = sets.add_standard(Standard::Grays);
    assert_eq!(sets.sets[grays].name, "Grays 2");
    assert_eq!(sets.cells().len(), 17);
    // Deleting never leaves no set.
    let mut one = ColorSets {
        sets: vec![ColorSet::of("Only", &[])],
        ..ColorSets::default()
    };
    assert!(!one.delete(0));
    assert!(sets.delete(grays));
    assert_eq!(sets.sets.len(), count + 3);
}

#[test]
fn colors_fill_empty_cells_keep_their_places_and_take_names() {
    let mut sets = ColorSets::default();
    sets.new_set("Mine");
    assert_eq!(sets.add_color([1, 1, 1]), Some(0));
    assert_eq!(sets.add_color([2, 2, 2]), Some(1));
    assert!(sets.put(5, [5, 5, 5]));
    // Deleting leaves the cell empty; the next color fills it.
    assert!(sets.delete_color(0));
    assert_eq!(sets.cells()[0], None);
    assert_eq!(sets.cells()[1], Some(Swatch::of([2, 2, 2])));
    assert_eq!(sets.add_color([3, 3, 3]), Some(0));
    // A name stays when the color is replaced.
    assert!(sets.name_color(5, "  Five "));
    assert!(sets.put(5, [6, 6, 6]));
    assert_eq!(sets.cells()[5], named([6, 6, 6], "Five"));
    assert!(!sets.name_color(7, "Nothing here"));
    // A full set grows.
    let full = sets.add_set("Full", vec![Some(Swatch::of([0, 0, 0]))]);
    assert_eq!(sets.current, full);
    assert_eq!(sets.add_color([9, 9, 9]), Some(1));
    // Moving a cell shifts the ones between.
    sets.add_color([8, 8, 8]);
    assert!(sets.move_color(2, 0));
    assert_eq!(
        sets.cells()
            .iter()
            .flatten()
            .map(|swatch| swatch.rgb)
            .collect::<Vec<_>>(),
        vec![[8, 8, 8], [0, 0, 0], [9, 9, 9]],
        "moved to the front"
    );
    assert_eq!(sets.selected, Some(0));
}
