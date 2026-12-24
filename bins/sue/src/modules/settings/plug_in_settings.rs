//! The Settings window.

pub(crate) fn applet() -> Box<dyn sue_wm::SueApplet> {
    Box::new(crate::settings::Settings::default())
}
