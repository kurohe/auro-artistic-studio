use super::*;

#[test]
fn every_setting_has_a_default_to_go_back_to() {
    let rice = every_setting();
    let missing: Vec<&str> = rice
        .entries()
        .iter()
        .map(RiceEntry::path)
        .filter(|path| default_of(path).is_none())
        .collect();
    assert!(missing.is_empty(), "no shipped value for {missing:?}");
    let mut changed_rice = every_setting();
    let path = "general.confirm_on_exit";
    let shipped = default_of(path).unwrap();
    let other = match shipped {
        RiceValue::Bool(on) => RiceValue::Bool(!on),
        _ => panic!("a switch"),
    };
    changed_rice.set(path, other).unwrap();
    let back = changed(changed_rice.entries(), &changed_rice);
    assert_eq!(back, vec![(path.to_owned(), shipped)]);
    assert!(changed(rice.entries(), &rice).is_empty(), "as shipped");
}

#[test]
fn choices_read_like_words() {
    assert_eq!(choice_label("high-refresh"), "High refresh");
}

/// Every setting Sue declares, with its English name, description and
/// choices.
fn every_setting() -> RiceSchema {
    let mut rice = RiceSchema::parse(sue_rice::DEFAULT_RICE).expect("the shipped rice parses");
    sue_wm::register_rice(&mut rice).expect("the shell's settings register");
    rice.register_all(&crate::engine::shell_declarations())
        .expect("the engine's settings register");
    rice.register_all(
        &crate::applets::launchpad()
            .expect("the built-in applets install")
            .rice_declarations(),
    )
    .expect("the applets' settings register");
    rice
}

/// The `rice.ftl` lines of `entry` in English.
fn english_of(entry: &RiceEntry) -> String {
    let mut out = format!("{} = {}\n", rice_message(entry.path()), entry.label());
    if let Some(description) = entry.description() {
        out.push_str(&format!("    .description = {description}\n"));
    }
    if let RiceParameter::EnumChoice { options, .. } = entry.parameter() {
        for option in options {
            if named_choice(option) {
                out.push_str(&format!("    .{option} = {}\n", choice_label(option)));
            }
        }
    }
    out
}

#[test]
fn every_setting_reads_its_english_from_the_language_database() {
    let _english = sue_lang::scope(sue_lang::ENGLISH);
    let rice = every_setting();
    let mut wrong = Vec::new();
    let mut same = Vec::new();

    let mut file = String::new();
    let mut section = "";
    for entry in rice.entries() {
        if entry.section() != section {
            section = entry.section();
            file.push_str(&format!("\n## [{section}]\n\n"));
        }
        file.push_str(&english_of(entry));
        // What people read may say it in plainer words than the
        // declaration (the settings file's own comment); every such
        // line is in the ledger of reworded lines.
        let message = rice_message(entry.path());
        let reworded = REWORDED.contains(&("rice", message.as_str()));
        let as_declared = label_of(entry) == entry.label()
            && description_of(entry).as_deref() == entry.description();
        let mut fine = sue_lang::has("rice", &message) && (reworded || as_declared);
        if let Some(description) = entry.description() {
            let key = format!("{message}.description");
            fine &= sue_lang::has("rice", &key)
                && (reworded || sue_lang::text("rice", &key) == description);
        }
        if reworded && as_declared {
            same.push(message.clone());
        }
        if let RiceParameter::EnumChoice { options, .. } = entry.parameter() {
            for option in options {
                if named_choice(option) {
                    let key = format!("{}.{option}", rice_message(entry.path()));
                    fine &= sue_lang::has("rice", &key);
                }
            }
        }
        if !fine {
            wrong.push(english_of(entry));
        }
    }
    assert!(
        wrong.is_empty(),
        "sue-lang-files/en/rice.ftl lacks or differs from these settings; \
             the lines they need:\n\n{}\nThe whole file reads:\n{file}",
        wrong.join("")
    );
    assert!(
        same.is_empty(),
        "reworded, yet the English is the declaration's again: take {same:?} out of REWORDED"
    );
}

/// Lines whose English was reworded into plain words by 0.0.8 (P3-15),
/// as (namespace, key): the work list of the translation pass at the
/// end of the release (owner note 13). Until then the other languages
/// keep the translation they had, which names the same setting in the
/// older words; the pass translates the new words and takes the key
/// out of this list.
const REWORDED: &[(&str, &str)] = &[
    ("settings", "applet-summary"),
    ("sue", "could-not-save-the-rice"),
    ("sue", "rice-file-has-error"),
    ("sue", "rice-file-matches-what-sue-shows"),
    ("sue", "export-rice"),
    ("sue", "over-mib-limit-io-max-ingest"),
    ("rice", "profile-hardware"),
    ("rice", "display-frame_rate_cap"),
    ("rice", "display-ui_scale"),
    ("rice", "display-interface"),
    ("rice", "display-phone_frame"),
    ("rice", "display-gpu_preference"),
    ("rice", "motion-spring_stiffness"),
    ("rice", "motion-spring_damping"),
    ("rice", "motion-settle_grace_ms"),
    ("rice", "motion-message_seconds"),
    ("rice", "layout-border_width"),
    ("rice", "layout-control_radius"),
    ("rice", "layout-card_radius"),
    ("rice", "layout-pill_radius"),
    ("rice", "layout-pill_height"),
    ("rice", "layout-bar_height"),
    ("rice", "layout-settings_sidebar_width"),
    ("rice", "colors-void"),
    ("rice", "colors-panel"),
    ("rice", "colors-pill"),
    ("rice", "colors-hover"),
    ("rice", "colors-active"),
    ("rice", "colors-border"),
    ("rice", "colors-border_active"),
    ("rice", "colors-muted"),
    ("rice", "colors-selection"),
    ("rice", "colors-selection_text"),
    ("rice", "colors-grid"),
    ("rice", "typography-ui_font"),
    ("rice", "typography-ui_size"),
    ("rice", "typography-small_size"),
    ("rice", "typography-title_size"),
    ("rice", "typography-heading_size"),
    ("rice", "typography-mono_size"),
    ("rice", "input-wheel_line_px"),
    ("rice", "io-jxl_effort"),
    ("rice", "io-jpeg_lossless_transcode"),
    ("rice", "io-byte_map_width"),
    ("rice", "io-max_ingest_mib"),
    ("rice", "io-convert_dir"),
    ("rice", "audio-buffer_frames"),
    ("rice", "audio-realtime_priority"),
    ("rice", "packages-require_signatures"),
    ("rice", "sue_paint-dpi"),
    ("rice", "sue_paint-materials_dir"),
    ("rice", "sue_paint-touch_mode"),
    ("rice", "sue_paint-pen_pressure"),
    ("rice", "sue_paint-shift_line"),
    ("rice", "sue_paint-two_finger_tap"),
    ("rice", "sue_paint-three_finger_tap"),
    ("rice", "sue_paint-finger_draws"),
    ("rice", "sue_paint-two_finger_swipe"),
    ("rice", "sue_paint-two_finger_pinch"),
    ("rice", "sue_paint-two_finger_rotation"),
    ("rice", "sue_paint-brush_cursor"),
    ("rice", "sue_paint-selection_layer_opacity"),
    ("rice", "sue_paint-rotate_step"),
    ("rice", "sue_paint-language"),
    ("rice", "sue_paint_colors-void"),
    ("rice", "sue_paint_colors-panel"),
    ("rice", "sue_paint_colors-pill"),
    ("rice", "sue_paint_colors-hover"),
    ("rice", "sue_paint_colors-active"),
    ("rice", "sue_paint_colors-border"),
    ("rice", "sue_paint_colors-border_active"),
    ("rice", "sue_paint_colors-muted"),
    ("rice", "sue_paint_colors-selection"),
    ("rice", "sue_paint_colors-selection_text"),
    ("rice", "sue_paint_colors-grid"),
    ("rice", "sue_paint-custom_key_1"),
    ("rice", "sue_paint-custom_key_2"),
    ("rice", "sue_paint-custom_key_3"),
    ("rice", "sue_paint-custom_key_4"),
    ("rice", "sue_paint-custom_key_5"),
    ("rice", "sue_paint-custom_key_6"),
    ("rice", "sue_paint-custom_key_7"),
    ("rice", "keys-command_palette"),
    ("rice", "keys-command_palette_alt"),
    ("rice", "keys-open_settings"),
    ("rice", "keys-open_file"),
    ("rice", "keys-redo_alt"),
];

/// The language files of every language but English, as (language,
/// namespace, text).
fn translations() -> Vec<(String, String, String)> {
    let locales =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sue-lang-files");
    let mut found = Vec::new();
    for language in std::fs::read_dir(&locales)
        .expect("the languages")
        .flatten()
    {
        let tag = language.file_name().to_string_lossy().into_owned();
        if tag == sue_lang::ENGLISH {
            continue;
        }
        for file in std::fs::read_dir(language.path())
            .expect("a language")
            .flatten()
        {
            let name = file.file_name().to_string_lossy().into_owned();
            if let Some(namespace) = name.strip_suffix(".ftl") {
                let text = std::fs::read_to_string(file.path()).expect("a language file");
                found.push((tag.clone(), namespace.to_owned(), text));
            }
        }
    }
    found
}

#[test]
fn the_ledger_of_reworded_lines_names_english_lines_once() {
    let _english = sue_lang::scope(sue_lang::ENGLISH);
    for (index, (namespace, key)) in REWORDED.iter().enumerate() {
        assert!(sue_lang::has(namespace, key), "{namespace} {key}");
        assert!(
            !REWORDED[..index].contains(&(*namespace, *key)),
            "{namespace} {key} twice"
        );
    }
}

/// The check of the translation pass: it fails while a language keeps
/// a translation of words the English no longer says. Translation is
/// off until the end of the release (owner note 13), so it runs then:
/// `cargo test -p sue -- --ignored reworded`.
#[test]
#[ignore = "the translation pass at the end of the release runs it (owner note 13)"]
fn a_reworded_line_keeps_no_translation_of_its_old_words() {
    let files = translations();
    assert!(files.len() >= 8 * 3, "the language files are found");
    let mut stale = Vec::new();
    for (namespace, key) in REWORDED {
        assert!(sue_lang::has(namespace, key), "{namespace} {key}");
        for (language, file, text) in &files {
            let defines = text.lines().any(|line| {
                line.strip_prefix(key)
                    .is_some_and(|rest| rest.trim_start().starts_with('='))
            });
            if file == namespace && defines {
                stale.push(format!("{language}/{namespace}.ftl: {key}"));
            }
        }
    }
    assert!(
        stale.is_empty(),
        "a translation of words the English no longer says:\n{}",
        stale.join("\n")
    );
}

/// Settings as Sue boots: every page, with what no page claims folded
/// into Advanced.
fn booted() -> (crate::engine::Engine, Vec<SettingsPage>, std::path::PathBuf) {
    let (host, root) = crate::engine::tests::temp_host("settings-pages");
    let engine = crate::engine::Engine::boot(&host).expect("Auro Artistic Studio boots");
    let pages = all_pages(&engine.catalog, &engine.world.rice);
    (engine, pages, root)
}

#[test]
fn no_setting_has_two_rows_and_every_setting_has_one() {
    let (engine, pages, root) = booted();
    let rice = &engine.world.rice;
    let mut rows: Vec<String> = Vec::new();
    for page in &pages {
        for item in page.claims() {
            rows.extend(
                entries_of(rice, item)
                    .iter()
                    .map(|entry| entry.path().to_owned()),
            );
        }
    }
    for map in &engine.catalog.keymaps {
        rows.extend(
            rice.entries()
                .iter()
                .filter(|entry| entry.section() == map.section)
                .map(|entry| entry.path().to_owned()),
        );
    }
    let mut twice: Vec<&String> = rows
        .iter()
        .filter(|path| rows.iter().filter(|other| other == path).count() > 1)
        .collect();
    twice.dedup();
    assert!(twice.is_empty(), "rows shown twice: {twice:?}");
    for entry in rice.entries() {
        assert!(
            rows.iter().any(|row| row == entry.path()),
            "{} has no row",
            entry.path()
        );
    }
    // Sue's own pages, the studios' own, then the rest; no MCP page.
    let ids: Vec<&str> = pages.iter().map(|page| page.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "general",
            "language",
            "appearance",
            "display",
            "audio",
            "files",
            sue_paint::ID,
            "keymaps",
            "packages",
            ADVANCED_PAGE,
        ]
    );
    // The deep links of before still open their pages.
    assert!(
        engine
            .catalog
            .page("studios")
            .is_some_and(|page| page.id == sue_paint::ID)
    );
    assert_eq!(
        pages.last().map(|page| page.groups.len()),
        Some(1),
        "nothing unclaimed"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn every_row_and_group_reads_english() {
    let _english = sue_lang::scope(sue_lang::ENGLISH);
    let (engine, pages, root) = booted();
    let rice = &engine.world.rice;
    for page in &pages {
        assert!(!page.title.trim().is_empty(), "{}", page.id);
        for group in &page.groups {
            assert!(
                !group.title.trim().is_empty(),
                "{} has a group with no title",
                page.id
            );
            for item in &group.items {
                for entry in entries_of(rice, item) {
                    assert!(
                        sue_lang::has("rice", &rice_message(entry.path())),
                        "{} has no English name",
                        entry.path()
                    );
                }
                if let SettingsItem::Keys(id) = item {
                    let map = engine.catalog.keymap(id).expect("its key map");
                    for command in map.commands() {
                        assert!(!command.label.trim().is_empty(), "{}", command.command);
                        assert_ne!(
                            command.label, command.command,
                            "{} reads as a name",
                            command.command
                        );
                    }
                }
            }
        }
    }
    // The two studios' shortcuts are grouped as their menus are.
    let paint = engine
        .catalog
        .keymap(sue_paint::ID)
        .expect("Auro Artistic Studio Paint's keys");
    let titles: Vec<&str> = paint
        .groups
        .iter()
        .map(|group| group.title.as_str())
        .collect();
    assert_eq!(titles.first(), Some(&"File"), "{titles:?}");
    assert!(
        titles.contains(&"Edit") && titles.contains(&"Tools"),
        "{titles:?}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_key_held_twice_is_marked_on_both_rows_and_can_be_taken_back() {
    let (engine, _, root) = booted();
    let mut rice = engine.world.rice.clone();
    let map = engine
        .catalog
        .keymap(sue_paint::ID)
        .expect("Auro Artistic Studio Paint's keys")
        .clone();
    let maps = engine.catalog.keymaps.clone();
    let before = keys::resolve(&rice, &map, &maps);
    let r: sue_rice::Keybind = "R".parse().unwrap();
    assert!(keys::others(&before, "brush.bigger", &r).is_empty());
    // Bigger Brush on R as well as ]: both rows say who else holds it.
    let (path, value) = sue_wm::shortcuts::bind(
        &rice,
        &map.section,
        "brush.bigger",
        &"] or R".parse().unwrap(),
    );
    rice.set(&path, value).unwrap();
    let now = keys::resolve(&rice, &map, &maps);
    assert_eq!(
        keys::others(&now, "brush.bigger", &r),
        [keys::Holder::Command("tool.rotate".to_owned())]
    );
    assert_eq!(
        keys::others(&now, "tool.rotate", &r),
        [keys::Holder::Command("brush.bigger".to_owned())]
    );
    // The offer takes R from Rotate and leaves Bigger Brush whole.
    let other = keys::Holder::Command("tool.rotate".to_owned());
    let Some(Edit::Set(path, value)) = keys::take_from(&rice, &map, &maps, &other, &r) else {
        panic!("an edit");
    };
    rice.set(&path, value).unwrap();
    let after = keys::resolve(&rice, &map, &maps);
    assert!(keys::others(&after, "brush.bigger", &r).is_empty());
    let chords = |name: &str| {
        after
            .rows
            .iter()
            .find(|(command, _)| command == name)
            .map(|(_, chords)| chords.to_string())
    };
    assert_eq!(chords("tool.rotate").as_deref(), Some(""));
    assert_eq!(chords("brush.bigger").as_deref(), Some("] or R"));
    // A command that ships with no key can be given one, and its row
    // is marked like any other.
    let unkeyed = map
        .commands()
        .find(|command| command.defaults.is_empty())
        .expect("a command without a key")
        .command
        .clone();
    let (path, value) =
        sue_wm::shortcuts::bind(&rice, &map.section, &unkeyed, &"]".parse().unwrap());
    rice.set(&path, value).unwrap();
    let bracket: sue_rice::Keybind = "]".parse().unwrap();
    assert_eq!(
        keys::others(&keys::resolve(&rice, &map, &maps), &unkeyed, &bracket),
        [keys::Holder::Command("brush.bigger".to_owned())]
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// Sue's own keys run before a studio's, so a studio's command on one
/// of them never runs: both rows say so, and either can let go.
#[test]
fn a_key_of_sue_and_of_a_studio_is_marked_on_both_rows() {
    let _english = sue_lang::scope(sue_lang::ENGLISH);
    let (engine, _, root) = booted();
    let rice = engine.world.rice.clone();
    let maps = engine.catalog.keymaps.clone();
    let sue = engine.catalog.keymap(SUE_KEYMAP).expect("Auro Artistic Studio's keys");
    let paint = engine.catalog.keymap(sue_paint::ID).expect("Auro Artistic Studio Paint's");
    assert_eq!(maps[0].id, SUE_KEYMAP, "Auro Artistic Studio's own keys come first");
    let tab: sue_rice::Keybind = "Tab".parse().unwrap();
    // Tab ships as the command palette and as Hide All Palettes.
    let on_sue = keys::resolve(&rice, sue, &maps);
    let held = keys::others(&on_sue, "command_palette", &tab);
    let hide = keys::Holder::Other {
        map: sue_paint::ID.to_owned(),
        command: "window.hide_all".to_owned(),
    };
    assert_eq!(held, std::slice::from_ref(&hide));
    assert_eq!(
        keys::holder_label(&hide, sue, &maps),
        "Hide All Palettes in Auro Artistic Studio Paint"
    );
    let on_paint = keys::resolve(&rice, paint, &maps);
    let palette = keys::Holder::Other {
        map: SUE_KEYMAP.to_owned(),
        command: "command_palette".to_owned(),
    };
    assert_eq!(keys::others(&on_paint, "window.hide_all", &tab), [palette]);
    // Taken from Sue Paint on Sue's row: Tab is the palette's alone.
    let Some(Edit::Set(path, value)) = keys::take_from(&rice, sue, &maps, &hide, &tab) else {
        panic!("an edit");
    };
    assert_eq!(path, "sue_paint_keys.window_hide_all");
    let mut after = rice.clone();
    after.set(&path, value).unwrap();
    assert!(
        keys::others(&keys::resolve(&after, sue, &maps), "command_palette", &tab).is_empty()
    );
    assert_eq!(
        after
            .get_keybind("keys.command_palette")
            .unwrap()
            .to_string(),
        "Tab"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_search_finds_a_command_by_its_name_or_its_key() {
    let keys: sue_rice::Keybinds = "Ctrl+E".parse().unwrap();
    assert!(keys::finds(
        "merge",
        "Layer",
        "Merge with Layer Below",
        "layer.merge_down",
        &keys
    ));
    assert!(keys::finds(
        "layer.merge",
        "Layer",
        "Merge",
        "layer.merge_down",
        &keys
    ));
    assert!(keys::finds(
        "ctrl+e",
        "Layer",
        "Merge",
        "layer.merge_down",
        &keys
    ));
    assert!(!keys::finds(
        "ctrl",
        "Layer",
        "Merge",
        "layer.merge_down",
        &keys
    ));
    assert!(keys::finds("", "Layer", "Merge", "layer.merge_down", &keys));
}

#[test]
fn clip_studio_names_find_sue_paints_settings() {
    let _english = sue_lang::scope(sue_lang::ENGLISH);
    let (engine, pages, root) = booted();
    let words: Vec<(String, String)> = pages
        .iter()
        .flat_map(|page| page.search.iter().cloned())
        .collect();
    let cursor = engine
        .world
        .rice
        .entry("sue_paint.brush_cursor")
        .expect("a setting");
    assert!(matches(cursor, "brush-type cursor", &words));
    assert!(!matches(cursor, "brush-type cursor", &[]));
    let _ = std::fs::remove_dir_all(&root);
}
