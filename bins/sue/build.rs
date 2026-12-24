//! Wires the folders of modules, tests and scenes, and stamps the build's date.

use std::path::PathBuf;

/// Auto-discovery of modules, as `sue-addon` finds its add-ons: writes `out`
/// with a module for every `.rs` file of `folder` but `mod.rs`, so adding a
/// file wires it in and deleting it takes it out.
fn wire(folder: &str, out: &str) {
    let folder = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default()).join(folder);
    println!("cargo:rerun-if-changed={}", folder.display());
    let mut found: Vec<PathBuf> = match std::fs::read_dir(&folder) {
        Ok(entries) => entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
            .filter(|path| path.file_name().is_some_and(|name| name != "mod.rs"))
            .collect(),
        Err(error) => panic!("could not read {}: {error}", folder.display()),
    };
    found.sort();
    let mut code = String::new();
    for path in &found {
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        code.push_str(&format!(
            "#[path = {:?}]\nmod {name};\n",
            path.display().to_string()
        ));
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap_or_default()).join(out);
    if let Err(error) = std::fs::write(&out, code) {
        panic!("could not write {}: {error}", out.display());
    }
}

/// Every folder of `src/modules/` is a module: one file in it has
/// `fn applet()`. Writes `modules.rs` with each and the list `MODULES`.
fn wire_modules() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default())
        .join("src/modules");
    println!("cargo:rerun-if-changed={}", root.display());
    let entries = |dir: &std::path::Path| -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .collect();
        found.sort();
        found
    };
    let (mut mods, mut list) = (String::new(), String::new());
    for folder in entries(&root).into_iter().filter(|path| path.is_dir()) {
        let entry = entries(&folder).into_iter().find(|path| {
            std::fs::read_to_string(path).is_ok_and(|text| text.contains("fn applet("))
        });
        let (Some(name), Some(entry)) = (folder.file_name().and_then(|name| name.to_str()), entry)
        else {
            panic!("{} has no file with `fn applet()`", folder.display());
        };
        mods += &format!("#[path = {:?}]\nmod {name};\n", entry.display().to_string());
        list += &format!("{name}::applet, ");
    }
    let code = format!("{mods}const MODULES: &[fn() -> Box<dyn SueApplet>] = &[{list}];\n");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap_or_default()).join("modules.rs");
    if let Err(error) = std::fs::write(&out, code) {
        panic!("could not write {}: {error}", out.display());
    }
}

fn main() {
    wire_modules();
    wire("src/runtime/tests", "runtime_tests.rs");
    wire("src/snapshot/scenes", "snapshot_scenes.rs");

    // When this copy was built, for the update check: a release made
    // after it is newer than it, whatever the version numbers say.
    // A reproducible build names its own time.
    println!("cargo:rerun-if-env-changed=SOURCE_DATE_EPOCH");
    println!("cargo:rerun-if-env-changed=SUE_VERSION");
    let built = std::env::var("SOURCE_DATE_EPOCH")
        .ok()
        .and_then(|epoch| epoch.trim().parse::<u64>().ok())
        .or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .ok()
                .map(|since| since.as_secs())
        });
    if let Some(built) = built {
        println!("cargo:rustc-env=SUE_BUILD_DATE={built}");
    }
}
