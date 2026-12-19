//! The New canvas page's state on phones and tablets: which category
//! of the page is open, if any, and a movie picked there.

use sue_wm::AppletContext;

use crate::studio::SuePaint;

/// The New canvas page's state.
#[derive(Debug, Default)]
pub(crate) struct NewCanvas {
    /// The page shows, on this category.
    pub(crate) category: Option<usize>,
}

impl NewCanvas {
    /// Opens or closes the page by name, for scripts and snapshots:
    /// `new-canvas`, `new-canvas/<category>`, `new-canvas/close`.
    pub(crate) fn navigate(&mut self, target: &str) -> bool {
        match target {
            "new-canvas" => self.category = Some(0),
            "new-canvas/close" => self.category = None,
            other => match other
                .strip_prefix("new-canvas/")
                .and_then(|n| n.parse().ok())
            {
                Some(category) => self.category = Some(category),
                None => return false,
            },
        }
        true
    }
}

impl SuePaint {
    /// A movie picked on the New canvas page becomes a new animation.
    pub(crate) fn new_from_movie(&mut self, path: &std::path::Path, cx: &mut AppletContext<'_>) {
        let spec = crate::doc::NewPicture {
            name: path.file_stem().map_or_else(
                || tr!("animation"),
                |stem| stem.to_string_lossy().into_owned(),
            ),
            width: 1920,
            height: 1080,
            ..crate::doc::NewPicture::default()
        };
        let defaults = crate::dialogs::NewDialog::new(&spec);
        self.make_animation(cx, &spec, defaults.frames, defaults.fps);
        self.import_file(cx, "import-movie", path);
        self.new_canvas.category = None;
    }
}
