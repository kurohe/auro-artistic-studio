//! External add-ons: compiled Rust libraries in `~/.config/sue/addons/`
//! (`.so`, `.dll` or `.dylib`) that Sue loads into its own process.
//!
//! An add-on is a normal crate built as a `cdylib` against this crate; it
//! ends with `sue_wm::export_addon!(...)` and hands Sue a real
//! `Box<dyn HubAddon>`. There is no protocol and no parser: Sue calls the
//! add-on's `ui` with its own `egui::Ui`. Build it with the same `rustc`
//! as Sue; any other is refused with a message (see `sue-addon-load`).
//! The separate `sue-addons` package has `welcome` and `hello` as examples.
//!
//! A loaded add-on runs with all of Sue's rights, so only put in this
//! folder what you built or read. `SUE_ADDONS` names another folder.

use std::path::PathBuf;

#[cfg(desktop_addons)]
use std::path::Path;

#[cfg(desktop_addons)]
use egui::Ui;

#[cfg(desktop_addons)]
use crate::icons::Icon;
#[cfg(desktop_addons)]
use crate::{AddonCx, AddonPlace, HubAddon};

/// Makes an add-on from inside a library: `export_addon!(MyAddon::new())`
/// where the expression is a `HubAddon`. Put it once at the end of the
/// add-on's `lib.rs`.
#[macro_export]
macro_rules! export_addon {
    ($make:expr) => {
        $crate::__load::export_entry!(
            ::std::boxed::Box<dyn $crate::HubAddon>,
            ::std::boxed::Box::new($make)
        );
    };
}

/// The folder of the add-ons.
#[must_use]
pub fn addons_dir() -> Option<PathBuf> {
    if let Some(folder) = std::env::var_os("SUE_ADDONS").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(folder));
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))?;
    Some(base.join("sue").join("addons"))
}

/// Finds the libraries and registers each as an add-on (once per run; not
/// in tests, which must not depend on a person's folder).
pub(crate) fn start_once() {
    #[cfg(all(desktop_addons, not(test)))]
    {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(start);
    }
}

#[cfg(desktop_addons)]
fn is_library(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext == "so" || ext == "dll" || ext == "dylib")
}

#[cfg(desktop_addons)]
#[cfg_attr(test, allow(dead_code))]
fn start() {
    let Some(dir) = addons_dir() else { return };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| is_library(path))
        .collect();
    files.sort();
    for file in files {
        let stem = file
            .file_stem()
            .map(|s| s.to_string_lossy().trim_start_matches("lib").to_owned())
            .unwrap_or_default();
        let addon: Box<dyn HubAddon> = match sue_addon_load::load::<Box<dyn HubAddon>>(&file) {
            Ok(loaded) => Box::new(Library { loaded }),
            Err(message) => Box::new(Broken { stem, message }),
        };
        crate::addon::register(addon);
    }
}

#[cfg(desktop_addons)]
/// A loaded add-on. `loaded` keeps the library open as long as the
/// add-on lives and drops the add-on before the library.
struct Library {
    loaded: sue_addon_load::Loaded<Box<dyn HubAddon>>,
}

#[cfg(desktop_addons)]
impl HubAddon for Library {
    fn id(&self) -> &str {
        self.loaded.value.id()
    }

    fn title(&self) -> String {
        self.loaded.value.title()
    }

    fn icon(&self) -> Icon {
        self.loaded.value.icon()
    }

    fn place(&self) -> AddonPlace {
        self.loaded.value.place()
    }

    fn ui(&mut self, ui: &mut Ui, cx: &mut AddonCx<'_>) {
        self.loaded.value.ui(ui, cx);
    }

    fn poll(&mut self) -> bool {
        self.loaded.value.poll()
    }
}

/// A library that would not load: a window says why.
#[cfg(desktop_addons)]
struct Broken {
    stem: String,
    message: String,
}

#[cfg(desktop_addons)]
impl HubAddon for Broken {
    fn id(&self) -> &str {
        &self.stem
    }

    fn title(&self) -> String {
        format!("{} (error)", self.stem)
    }

    fn ui(&mut self, ui: &mut Ui, _cx: &mut AddonCx<'_>) {
        for line in self.message.lines().take(40) {
            ui.label(line);
        }
    }
}

#[cfg(test)]
mod tests {
    #[allow(unused_imports)]
    use super::*;

    #[cfg(desktop_addons)]
    #[test]
    fn only_libraries_are_taken() {
        assert!(is_library(Path::new("libhello.so")));
        assert!(is_library(Path::new("hello.dll")));
        assert!(!is_library(Path::new("hello.rs")));
    }
}
