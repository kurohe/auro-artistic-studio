//! Several pictures brought in at once (chosen together in the file
//! dialog, or dropped together on a canvas), and layers that come to be
//! cels of an animation folder: they show on its timeline at once.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use egui::Ui;
use sue_core::EntityId;
use sue_wm::ui::radio;
use sue_wm::{AppletContext, Theme};

use super::SuePaint;
use crate::commands::fold_since;
use crate::dialogs::{Dialog, Outcome};

/// What several pictures become.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ImportAs {
    /// A layer each, on the canvas open now.
    Layers,
    /// A cel each, in a new animation folder, one frame after another.
    Frames,
    /// A canvas each.
    Canvases,
}

/// Import Pictures: the files, in the order they come in, and what they
/// become.
#[derive(Clone, Debug)]
pub(crate) struct ImportMany {
    pub paths: Vec<PathBuf>,
    pub how: ImportAs,
}

/// File names in the order people count them: `img2` before `img10`,
/// whatever the case of the letters.
pub(crate) fn natural_order(a: &Path, b: &Path) -> Ordering {
    let name = |path: &Path| {
        path.file_name()
            .map(|name| name.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    };
    natural(&name(a), &name(b)).then_with(|| a.cmp(b))
}

fn natural(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    let digits = |from: &mut std::iter::Peekable<std::str::Chars<'_>>| {
        let mut run = String::new();
        while let Some(digit) = from.peek().copied().filter(char::is_ascii_digit) {
            run.push(digit);
            from.next();
        }
        run
    };
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                // A run of digits counts as its number.
                let (x, y) = (digits(&mut a), digits(&mut b));
                let (bare_x, bare_y) = (x.trim_start_matches('0'), y.trim_start_matches('0'));
                let order = bare_x
                    .len()
                    .cmp(&bare_y.len())
                    .then_with(|| bare_x.cmp(bare_y))
                    .then_with(|| x.len().cmp(&y.len()));
                if order != Ordering::Equal {
                    return order;
                }
            }
            (Some(x), Some(y)) => {
                if x != y {
                    return x.cmp(&y);
                }
                a.next();
                b.next();
            }
        }
    }
}

/// The dialog's body: how many pictures, and the three ways in.
pub(crate) fn import_many_ui(ui: &mut Ui, many: &mut ImportMany, theme: &Theme) -> Outcome {
    crate::dialogs::note(
        ui,
        &tr!("import-pictures-count", count = many.paths.len()),
        theme,
    );
    for (index, (how, name)) in [
        (ImportAs::Layers, tr!("import-pictures-as-layers")),
        (ImportAs::Frames, tr!("import-pictures-as-frames")),
        (ImportAs::Canvases, tr!("import-pictures-as-canvases")),
    ]
    .into_iter()
    .enumerate()
    {
        let response =
            radio(("sue-paint-import-many", index), &name, many.how == how).show(ui, theme);
        if response.clicked() {
            many.how = how;
        }
    }
    Outcome::Open
}

impl SuePaint {
    /// Several pictures came in together: with a canvas open, asks what
    /// they become; with none, each opens as a canvas.
    pub(crate) fn ask_import_many(&mut self, cx: &mut AppletContext<'_>, paths: Vec<PathBuf>) {
        let mut many = ImportMany {
            paths,
            how: ImportAs::Layers,
        };
        many.paths.sort_by(|a, b| natural_order(a, b));
        many.paths.dedup();
        if self.picture().is_none() {
            many.how = ImportAs::Canvases;
            self.import_many_ok(cx, &many);
        } else {
            self.dialog = Some(Dialog::ImportMany(many));
        }
    }

    /// One more picture of a drop of several: it joins the pictures the
    /// dialog already asks about, in its place by name.
    pub(crate) fn add_to_import_many(&mut self, cx: &mut AppletContext<'_>, path: &Path) {
        if let Some(Dialog::ImportMany(many)) = &mut self.dialog {
            if !many.paths.iter().any(|known| known == path) {
                many.paths.push(path.to_path_buf());
                many.paths.sort_by(|a, b| natural_order(a, b));
            }
        } else {
            self.ask_import_many(cx, vec![path.to_path_buf()]);
        }
    }

    /// Brings the pictures in as the dialog says. The layers, and the
    /// frames with their folder, are one undo step.
    pub(crate) fn import_many_ok(&mut self, cx: &mut AppletContext<'_>, many: &ImportMany) {
        let _picture = match (many.how, self.picture()) {
            (ImportAs::Layers | ImportAs::Frames, Some(picture)) => picture,
            _ => {
                for path in &many.paths {
                    self.open_picked(cx, path, false);
                }
                return;
            }
        };
        let label = tr!("import-pictures", count = many.paths.len());
        let before = self.unkeyed_cels(cx.world.current());
        let (mark, recorded) = (cx.history.cursor(), cx.history.len());
        if many.how == ImportAs::Layers {
            for path in &many.paths {
                self.open_picked(cx, path, true);
            }
            fold_since(cx, mark, label);
            self.cel_new_layers(cx, before.as_deref(), recorded);
            return;
        }
        cx.fail(tr!("make-timeline-first-animation-timeline-new"));
    }

    /// There is no timeline, so no cel is waiting for a key.
    pub(crate) fn unkeyed_cels(&self, _arena: &sue_core::Document) -> Option<Vec<EntityId>> {
        None
    }

    pub(crate) fn cel_new_layers(
        &mut self,
        _cx: &mut AppletContext<'_>,
        _before: Option<&[EntityId]>,
        _recorded: usize,
    ) {
    }

    /// There is no timeline to drop a layer on.
    pub(crate) fn place_dropped(
        &mut self,
        _dragged: EntityId,
        _at: egui::Pos2,
        _cx: &mut AppletContext<'_>,
    ) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::natural_order;
    use std::path::PathBuf;

    #[test]
    fn file_names_sort_the_way_people_count() {
        let mut names: Vec<PathBuf> = ["img10.png", "img2.png", "IMG1.png", "img02.png", "a.png"]
            .iter()
            .map(PathBuf::from)
            .collect();
        names.sort_by(|a, b| natural_order(a, b));
        let names: Vec<String> = names
            .iter()
            .map(|name| name.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            ["a.png", "IMG1.png", "img2.png", "img02.png", "img10.png"]
        );
    }
}
