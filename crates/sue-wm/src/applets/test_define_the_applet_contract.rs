use super::*;

/// An applet that says only who it is.
struct Bare;

impl SueApplet for Bare {
    fn manifest(&self) -> AppletManifest {
        AppletManifest::new("bare", "Bare", AppletRole::Studio, Icon::AppGeneric)
    }
}

#[test]
fn the_hub_and_settings_hooks_do_nothing_unless_an_applet_fills_them() {
    let bare = Bare;
    assert!(bare.settings_page().is_none());
    assert!(bare.setting_choices().is_empty());
    assert!(bare.hub_places().is_empty());
    assert!(bare.thumbnail().is_none());
    let place = HubPlace::new("materials", "Materials", Icon::Folder);
    assert_eq!(place.id, "materials");
    assert_eq!(place.label, "Materials");
    assert_eq!(place.icon, Icon::Folder);
}
