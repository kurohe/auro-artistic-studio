//! The painting studio.

pub(crate) fn applet() -> Box<dyn sue_wm::SueApplet> {
    Box::new(sue_paint::SuePaint::default())
}
