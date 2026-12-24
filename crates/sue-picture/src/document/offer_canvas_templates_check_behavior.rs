use super::*;

#[test]
fn templates_register_by_category_and_make_their_sizes() {
    let mut all = CanvasTemplates::builtin();
    assert_eq!(all.categories().len(), 4);
    assert_eq!(all.of(ILLUSTRATION).count(), 3);
    assert_eq!(all.of(WEBTOON).count(), 3);
    // A4 at 350 dpi.
    let a4 = all
        .get("sue_paint.comic_a4")
        .unwrap()
        .picture([0, 0])
        .unwrap();
    assert_eq!((a4.width, a4.height), (2894, 4093));
    assert_eq!(all.get("sue_paint.comic_a4").unwrap().work, Work::Comic);
    let tall = all
        .get("sue_paint.webtoon_690")
        .unwrap()
        .picture([0, 0])
        .unwrap();
    assert_eq!((tall.width, tall.height), (690, 20_000));
    let screen = all.get("sue_paint.screen").unwrap();
    assert_eq!(
        screen.picture([1080, 2280]).map(|p| (p.width, p.height)),
        Some((1080, 2280))
    );
    assert!(
        all.get("sue_paint.custom")
            .unwrap()
            .picture([1, 1])
            .is_none()
    );
    // One more registers in its category; a taken id or an unknown
    // category does not.
    let more = CanvasTemplate {
        id: "test.square".to_owned(),
        category: ILLUSTRATION.to_owned(),
        name: String::new(),
        make: Make::Size {
            width: 2048.0,
            height: 2048.0,
            unit: Unit::Px,
            dpi: 72.0,
        },
        work: Work::Illustration,
    };
    all.register(more.clone()).unwrap();
    assert!(all.register(more.clone()).is_err());
    assert!(
        all.register(CanvasTemplate {
            id: "test.other".to_owned(),
            category: "test.nowhere".to_owned(),
            ..more
        })
        .is_err()
    );
    assert_eq!(all.of(ILLUSTRATION).count(), 4);
    assert!(all.register_category(COMIC, "Comic").is_err());
}
