/// Font characters used as icons in the code under `dir`, with where.
fn glyphs(root: &Path, dir: &str) -> Vec<String> {
    let mut files = Vec::new();
    rust_files(&root.join(dir), &mut files);
    files.sort();
    let mut found = Vec::new();
    for path in files {
        let name = relative(root, &path);
        let lexed = read_lexed(root, &path);
        for (at, literal) in &lexed.literals {
            // A literal inside a blanked test module is not counted.
            if lexed.code.get(*at) == Some(&b' ') {
                continue;
            }
            let line = lexed.code[..*at].iter().filter(|b| **b == b'\n').count() + 1;
            for c in literal
                .chars()
                .filter(|c| is_icon_glyph(*c) && !is_text_glyph(&name, *c))
            {
                found.push(format!("{name}:{line}: U+{:04X} {c}", u32::from(c)));
            }
        }
    }
    found
}

// ----- The tests -------------------------------------------------------------

#[test]
fn literal_styling_never_grows() {
    let root = repository();
    let mut report = Vec::new();
    let mut grown = Vec::new();
    for area in &AREAS {
        let now = area_counts(&root, area);
        report.push(format!("{}: {now} (table {})", area.folder, area.baseline));
        for ((column, was), (_, is)) in area.baseline.columns().into_iter().zip(now.columns()) {
            if is > was {
                grown.push(format!(
                    "{}: {column} literals rose from {was} to {is}",
                    area.folder
                ));
            } else if is < was {
                println!(
                    "{}: {column} literals fell from {was} to {is}; lower its row in AREAS",
                    area.folder
                );
            }
        }
    }
    let report = report.join("\n");
    println!("{report}");
    assert!(
        grown.is_empty(),
        "Literal styling grew in interface code. Read the value from the \
         theme's tokens (sue_wm::ui::tokens) instead, or, for picture \
         content, add the function to PICTURE in bins/sue/src/ui_lint.rs.\n{}\n\nNow:\n{report}",
        grown.join("\n")
    );
}

#[test]
fn every_area_of_the_plan_is_counted_and_none_was_lost() {
    let root = repository();
    for area in &AREAS {
        let file = root.join(format!("{}.rs", area.folder));
        assert!(
            file.is_file() || root.join(area.folder).is_dir(),
            "{} is gone: move its row in AREAS to where its code went, \
             or the ratchet stops counting it",
            area.folder
        );
        assert!(
            !area_files(&root, area).is_empty(),
            "{} has no code",
            area.folder
        );
    }
}

#[test]
fn every_picture_exception_names_a_function_that_exists() {
    let root = repository();
    for (folder, function, _) in PICTURE {
        let area = Area {
            folder,
            baseline: Counts::default(),
        };
        let pattern = format!("fn {function}");
        let found = area_files(&root, &area).iter().any(|path| {
            let source = std::fs::read_to_string(path).unwrap_or_default();
            source.match_indices(&pattern).any(|(at, _)| {
                source[at + pattern.len()..]
                    .chars()
                    .next()
                    .is_none_or(|c| !c.is_alphanumeric() && c != '_')
            })
        });
        assert!(
            found,
            "PICTURE names fn {function} in {folder}, which has no such function"
        );
    }
}

#[test]
fn font_characters_are_not_coming_back_as_icons() {
    let root = repository();
    let mut grown = Vec::new();
    let mut report = Vec::new();
    for (dir, allowed) in INTERFACE.into_iter().zip(GLYPH_BASELINE) {
        let found = glyphs(&root, dir);
        let count = u32::try_from(found.len()).expect("fewer than 4 billion");
        report.push(format!("{dir}: {count} (table {allowed})"));
        if count > allowed {
            grown.push(format!(
                "{dir}: {count}, more than {allowed}:\n{}",
                found.join("\n")
            ));
        }
    }
    let report = report.join("\n");
    println!("{report}");
    assert!(
        grown.is_empty(),
        "Font characters are used as icons. Draw the icon with \
         sue_wm::icons (decision D7) instead.\n{}\n\nNow:\n{report}",
        grown.join("\n\n")
    );
}

/// Interface text lives in the language files, so an icon written as a
/// character could come in through them as well as through the code.
/// None holds one, in any language.
#[test]
fn language_files_hold_no_font_characters_as_icons() {
    fn ftl_files(dir: &Path, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                ftl_files(&path, found);
            } else if path.extension().is_some_and(|e| e == "ftl") {
                found.push(path);
            }
        }
    }
    let root = repository();
    let mut files = Vec::new();
    ftl_files(&root.join("sue-lang-files"), &mut files);
    files.sort();
    assert!(files.len() > 10, "the language files are where they were");
    let mut found = Vec::new();
    for path in files {
        let text = std::fs::read_to_string(&path).expect("a language file reads");
        for (index, line) in text.lines().enumerate() {
            if line.trim_start().starts_with('#') {
                continue;
            }
            for c in line.chars().filter(|c| is_icon_glyph(*c)) {
                found.push(format!(
                    "{}:{}: U+{:04X} {c}",
                    relative(&root, &path),
                    index + 1,
                    u32::from(c)
                ));
            }
        }
    }
    assert!(
        found.is_empty(),
        "Font characters are used as icons in the language files. Draw \
         the icon with sue_wm::icons (decision D7) instead.\n{}",
        found.join("\n")
    );
}

