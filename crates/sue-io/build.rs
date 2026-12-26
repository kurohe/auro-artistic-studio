//! Auto-discovery of format handlers: every folder of `src/handlers/` but
//! `core/` is one. Writes `handlers.rs`: a module for each and `formats`,
//! which registers them all.

use std::path::PathBuf;

fn main() {
    let handlers = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default())
        .join("src/handlers");
    println!("cargo:rerun-if-changed={}", handlers.display());
    let mut found: Vec<(String, PathBuf)> = Vec::new();
    for folder in std::fs::read_dir(&handlers).into_iter().flatten().flatten() {
        let name = folder.file_name().to_string_lossy().into_owned();
        if name == "core" || !folder.path().is_dir() {
            continue;
        }
        let entry = std::fs::read_dir(folder.path())
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
            .find(|path| {
                std::fs::read_to_string(path)
                    .is_ok_and(|text| text.contains("pub(crate) fn register("))
            });
        if let Some(entry) = entry {
            found.push((name, entry));
        }
    }
    found.sort();
    let mut code = String::new();
    for (name, path) in &found {
        code.push_str(&format!(
            "#[path = {:?}]\nmod {name};\n",
            path.display().to_string()
        ));
    }
    code.push_str(
        "\n/// Every format this build reads or writes, with `registry` for `.auro`\n\
         /// projects. Content sniffing picks the handler first, the extension second.\n\
         #[must_use]\n\
         pub fn formats(registry: ComponentRegistry) -> FormatRegistry {\n\
         type Register = fn(&mut FormatRegistry, &mut Option<ComponentRegistry>);\n\
         let mut all: Vec<(u8, Register)> = vec![\n",
    );
    for (name, _) in &found {
        code.push_str(&format!("({name}::ORDER, {name}::register),\n"));
    }
    code.push_str(
        "];\nall.sort_by_key(|(order, _)| *order);\n\
         let mut formats = FormatRegistry::new();\n\
         let mut registry = Some(registry);\n\
         for (_, register) in all {\nregister(&mut formats, &mut registry);\n}\n\
         formats\n}\n",
    );
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap_or_default()).join("handlers.rs");
    if let Err(error) = std::fs::write(out, code) {
        panic!("could not write handlers.rs: {error}");
    }
}
