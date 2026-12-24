use super::*;

#[test]
fn lettering_reads_back_from_its_layer() {
    let lettering = Lettering {
        content: "Hello\nthere".to_owned(),
        font: String::new(),
        size: 30.0,
        rgb: [20, 40, 60],
        at: [12.0, 34.0],
        center: true,
        vertical: true,
        tracking: 0.25,
        leading: 1.5,
        justify: Justify::End,
        path: vec![[1.0, 2.0], [30.5, 40.0]],
        ruby: vec![sue_type::raster::Ruby {
            range: 0..2,
            text: "he, lo".to_owned(),
        }],
        style: sue_type::raster::TextStyle {
            bold: true,
            underline: true,
            ..sue_type::raster::TextStyle::default()
        },
    };
    let (pixels, covered) = lettering.draw(200, 200);
    assert!(covered.is_some());
    assert!(
        pixels
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[3] == 255)
    );
    let mut entity = sue_core::Entity::new(
        "Text",
        RasterTile2D::from_bytes(200, 200, PixelFormat::Rgba8, pixels).unwrap(),
    )
    .with_class(TEXT);
    for (key, value) in lettering.properties(covered) {
        entity.properties_mut().set(key, value);
    }
    assert_eq!(Lettering::of(&entity), Some(lettering));
    assert!(area_of(&entity).is_some());
}

#[test]
fn readings_stay_on_their_words_as_the_words_change() {
    let mut lettering = Lettering::new([0.0, 0.0], [0, 0, 0]);
    lettering.content = "tokyo station".to_owned();
    lettering.set_ruby(0..5, "toukyou");
    lettering.set_ruby(6..13, "eki");
    // Typed before both: they move along.
    let before = lettering.content.clone();
    lettering.content = "big tokyo station".to_owned();
    lettering.follow_edit(&before);
    assert_eq!(lettering.ruby[0].range, 4..9);
    assert_eq!(lettering.ruby[1].range, 10..17);
    // A word changed under a reading: that reading goes.
    let before = lettering.content.clone();
    lettering.content = "big kyoto station".to_owned();
    lettering.follow_edit(&before);
    assert_eq!(lettering.ruby.len(), 1);
    assert_eq!(lettering.ruby[0].text, "eki");
    // A new reading over part of one replaces it; an empty one takes
    // it away.
    lettering.set_ruby(10..13, "sta");
    assert_eq!(lettering.ruby.len(), 1);
    lettering.set_ruby(10..13, "");
    assert!(lettering.ruby.is_empty());
}
