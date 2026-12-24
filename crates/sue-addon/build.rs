//! Auto-discovery of add-ons: every folder of `src/` but `core/` is one.
//! Writes `addons.rs`: a module for each and `builtin`, which makes them all.

use std::path::PathBuf;

fn main() {
    let src = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default()).join("src");
    println!("cargo:rerun-if-changed={}", src.display());
    let mut found: Vec<(String, PathBuf)> = Vec::new();
    for folder in std::fs::read_dir(&src).into_iter().flatten().flatten() {
        let name = folder.file_name().to_string_lossy().into_owned();
        if name == "core" || !folder.path().is_dir() {
            continue;
        }
        let files: Vec<PathBuf> = std::fs::read_dir(folder.path())
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
            .collect();
        if files.is_empty() {
            continue;
        }
        let entry = files.iter().find(|path| {
            std::fs::read_to_string(path).is_ok_and(|text| text.contains("fn addon<"))
        });
        let Some(entry) = entry else {
            panic!("src/{name}/ has no file with `pub(crate) fn addon<H: WindowHost>()`");
        };
        found.push((name, entry.clone()));
    }
    found.sort();
    let mut code = String::new();
    for (name, path) in &found {
        code.push_str(&format!("#[path = {:?}]\nmod {name};\n", path.display().to_string()));
    }
    code.push_str("\n/// Every add-on of this crate.\n#[must_use]\n");
    code.push_str("pub fn builtin<H: WindowHost>() -> Vec<Box<dyn HubAddon<H>>> {\n    vec![\n");
    for (name, _) in &found {
        code.push_str(&format!("        {name}::addon::<H>(),\n"));
    }
    code.push_str("    ]\n}\n");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap_or_default()).join("addons.rs");
    if let Err(error) = std::fs::write(out, code) {
        panic!("could not write addons.rs: {error}");
    }
}
