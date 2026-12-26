use super::save_as_types;

#[test]
fn save_as_offers_every_picture_and_the_photoshop_documents_last() {
    let _english = sue_lang::scope(sue_lang::ENGLISH);
    for saves_clip in [true, false] {
        let types = save_as_types(saves_clip);
        let first = &types[0].extensions[0];
        assert_eq!(first, if saves_clip { "clip" } else { "auro" });
        let names: Vec<&str> = types.iter().map(|kind| kind.name.as_str()).collect();
        assert_eq!(
            &names[names.len() - 2..],
            ["Photoshop Big Document", "Photoshop Document"]
        );
        for extension in ["png", "jpg", "gif", "qoi", "ico", "ppm", "psd", "psb"] {
            assert!(
                types
                    .iter()
                    .any(|kind| kind.extensions.iter().any(|found| found == extension)),
                "{extension}"
            );
        }
    }
}
