use super::*;
use sue_platform::{HeadlessHost, OsFamily};

fn every_declaration() -> Vec<RiceDeclaration> {
    let mut declarations = sue_wm::rice_declarations();
    declarations.extend(shell_declarations());
    declarations.extend(applets::launchpad().unwrap().rice_declarations());
    declarations
}

#[test]
fn shipped_rice_and_declarations_match_key_for_key() {
    let shipped = RiceSchema::parse(DEFAULT_RICE).unwrap();
    let declarations = every_declaration();
    for declaration in &declarations {
        assert_eq!(
            shipped.parameter(&declaration.path),
            Some(&declaration.default),
            "{} differs from its declaration",
            declaration.path
        );
        assert_eq!(
            shipped
                .entry(&declaration.path)
                .and_then(|entry| entry.description()),
            Some(declaration.description.as_str()),
            "{} has a different description",
            declaration.path
        );
    }
    for entry in shipped.entries() {
        assert!(
            declarations
                .iter()
                .any(|declaration| declaration.path == entry.path()),
            "{} is in default.toml but nothing declares it",
            entry.path()
        );
    }
}

/// Tests that boot an engine share process-wide state (the language,
/// the installed fonts, the job pool), and run together they starve
/// each other for many minutes; each takes its turn instead, from
/// [`temp_host`] until its thread ends.
static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

thread_local! {
    static HELD: std::cell::RefCell<Option<std::sync::MutexGuard<'static, ()>>> =
        const { std::cell::RefCell::new(None) };
}

pub(crate) fn temp_host(tag: &str) -> (HeadlessHost, PathBuf) {
    HELD.with(|held| {
        let mut held = held.borrow_mut();
        if held.is_none() {
            *held = Some(
                TURN.lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner),
            );
        }
    });
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let root = std::env::temp_dir().join(format!("sue-{tag}-{}-{unique}", std::process::id()));
    let paths = PlatformPaths {
        config_dir: root.join("config"),
        data_dir: root.join("data"),
        cache_dir: root.join("cache"),
        home_dir: root.join("home"),
    };
    let host = HeadlessHost::new(
        OsFamily::current(),
        FormFactor::Desktop,
        HardwareCapabilities::probe_portable(),
        paths,
    );
    (host, root)
}

#[test]
fn boot_starts_an_empty_project_with_the_studios_and_tools_installed() {
    let (host, root) = temp_host("boot");
    let engine = Engine::boot(&host).unwrap();
    assert!(engine.world.arena.is_empty(), "nothing is made at boot");
    let pages = |role: AppletRole| -> Vec<String> {
        engine
            .launchpad
            .manifests()
            .filter(|manifest| manifest.role == role)
            .map(|manifest| manifest.name.clone())
            .collect()
    };
    assert_eq!(
        pages(AppletRole::Studio),
        ["Auro Artistic Studio Paint"]
    );
    // Sue ships no tool of its own; a package may add one.
    assert_eq!(pages(AppletRole::Tool), Vec::<String>::new());
    assert_eq!(pages(AppletRole::Window), ["Settings"]);
    // Settings offers every studio and tool to pin, and the Hub.
    let pins: Vec<&str> = engine.catalog.choices[sue_wm::PIN_KEY]
        .iter()
        .map(|choice| choice.value.as_str())
        .collect();
    assert_eq!(pins, ["", "sue-paint"]);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_rice_file_in_another_shape_is_set_aside_and_the_defaults_used() {
    let (host, root) = temp_host("old-toml");
    let path = host.paths().rice_dir().join(RICE_FILE);
    let old = "# sue-rice format 6\n[layout]\ngap = 8\n";
    write_atomic(&path, old.as_bytes()).unwrap();
    let engine = Engine::boot(&host).unwrap();
    assert!(matches!(engine.rice_source, RiceSource::Recovered { .. }));
    let backup = path.with_extension("toml.broken");
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), old);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn unreadable_rice_is_set_aside_not_fatal() {
    let (host, root) = temp_host("broken");
    let path = host.paths().rice_dir().join(RICE_FILE);
    write_atomic(&path, b"# sue-rice format 3\n[broken\n").unwrap();
    let engine = Engine::boot(&host).unwrap();
    assert!(matches!(engine.rice_source, RiceSource::Recovered { .. }));
    assert!(path.with_extension("toml.broken").exists());
    assert!(!path.exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_catalog_reaches_every_rice_section() {
    let (host, root) = temp_host("catalog");
    let engine = Engine::boot(&host).unwrap();
    let titles: Vec<&str> = engine
        .catalog
        .pages
        .iter()
        .map(|page| page.title.as_str())
        .collect();
    // The studios register their own pages: the engine names none.
    assert_eq!(
        titles,
        [
            "General",
            "Language",
            "Appearance",
            "Display and Performance",
            "Sound",
            "Files",
            "Auro Artistic Studio Paint",
            "Keyboard Shortcuts",
            "Packages",
            "Advanced"
        ]
    );
    let claimed = |path: &str| {
        engine
            .catalog
            .keymaps
            .iter()
            .any(|map| path.starts_with(&format!("{}.", map.section)))
            || engine
                .catalog
                .pages
                .iter()
                .flat_map(|page| page.claims())
                .any(|item| match item {
                    SettingsItem::Param(param) => param == path,
                    SettingsItem::Section(section) => path.starts_with(&format!("{section}.")),
                    _ => false,
                })
    };
    for entry in engine.world.rice.entries() {
        assert!(
            claimed(entry.path()),
            "{} is on no Settings page",
            entry.path()
        );
    }
    assert_eq!(
        engine.world.rice.get_str(sue_wm::PIN_KEY),
        Some(""),
        "nothing is pinned: Auro Artistic Studio opens on the Hub"
    );
    assert!(
        engine
            .world
            .rice
            .entries()
            .iter()
            .any(|entry| entry.path() == "profile.hardware"
                && entry.label() == "Performance Preference")
    );
    let _ = std::fs::remove_dir_all(&root);
}
