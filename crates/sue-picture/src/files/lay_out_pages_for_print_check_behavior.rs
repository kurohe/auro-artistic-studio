use super::*;

#[test]
fn pictures_fit_print_at_size_and_turn_the_paper() {
    let a4 = PrintSettings::default();
    // A tall picture fits A4 portrait inside the margins.
    let (paper, rect) = place(&a4, [1000, 2000], 300.0);
    assert!((paper[0] - 210.0 * POINTS_PER_MM).abs() < 0.01);
    let margin = 10.0 * POINTS_PER_MM;
    assert!(
        (rect[3] - (paper[1] - 2.0 * margin)).abs() < 0.01,
        "as tall as the room"
    );
    // A wide one turns the paper.
    let (paper, _) = place(&a4, [2000, 1000], 300.0);
    assert!(paper[0] > paper[1]);
    // Print size: 300 pixels at 300 dpi is one inch.
    let actual = PrintSettings { size: 1, ..a4 };
    let (_, rect) = place(&actual, [300, 600], 300.0);
    assert!((rect[2] - 72.0).abs() < 0.01 && (rect[3] - 144.0).abs() < 0.01);
    let half = PrintSettings {
        size: 2,
        percent: 50.0,
        ..a4
    };
    assert!((place(&half, [300, 600], 300.0).1[2] - 36.0).abs() < 0.01);
    // The PDF has a page per picture.
    let page =
        RasterTile2D::from_bytes(2, 2, sue_core::PixelFormat::Rgba8, vec![0; 16]).unwrap();
    let bytes = pdf(&a4, &[page.clone(), page], 72.0, "Print").unwrap();
    assert!(bytes.starts_with(b"%PDF"));
    assert_eq!(
        String::from_utf8_lossy(&bytes)
            .matches("/Type /Page ")
            .count(),
        2
    );
    assert!(pdf(&a4, &[], 72.0, "Print").is_err());
}
