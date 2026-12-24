use super::*;

#[test]
fn every_filter_dialog_is_tall_enough_for_its_settings() {
    // The gradient map needs its two columns; the rest one.
    let gradient = Filter::GradientMap {
        from: [0; 3],
        to: [255; 3],
    };
    assert!(dialog_size(&gradient).x > dialog_size(&Filter::Invert).x);
    assert!(dialog_size(&gradient).y > dialog_size(&Filter::Invert).y);
    assert!(correction_size(&gradient).y < dialog_size(&gradient).y);
}
