use sue_core::{PixelFormat, RasterTile2D};

use super::*;

/// A fresh folder for one test.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sue-batch-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let pixels = (0..width * height)
        .flat_map(|index| [(index * 7 % 256) as u8, 40, 220, 255])
        .collect();
    let tile = RasterTile2D::from_bytes(width, height, PixelFormat::Rgba8, pixels).unwrap();
    sue_io::encode_png(&tile).unwrap()
}

#[test]
fn outputs_go_next_to_their_file_and_never_over_it() {
    let dir = folder("out");
    let source = dir.join("photo.png");
    std::fs::write(&source, b"x").unwrap();
    let none = HashSet::new();
    let mut output = JobOutput {
        replace: true,
        ..JobOutput::default()
    };
    assert_eq!(
        output.path_for(&source, "jxl", &none),
        dir.join("photo.jxl")
    );
    // The same name and format would be the source itself: keep both.
    assert_eq!(
        output.path_for(&source, "png", &none),
        dir.join("photo (2).png")
    );
    output.pattern = "{name}-small".to_owned();
    output.folder = Some(dir.join("out"));
    assert_eq!(
        output.path_for(&source, "png", &none),
        dir.join("out").join("photo-small.png")
    );
    // A pattern names a file, never a folder.
    output.pattern = "../{name}".to_owned();
    assert_eq!(
        output.path_for(&source, "png", &none),
        dir.join("out").join(".._photo.png")
    );
    // Keep both: a file that exists gets a free sibling.
    output = JobOutput::default();
    std::fs::write(dir.join("photo.webp"), b"x").unwrap();
    assert_eq!(
        output.path_for(&source, "webp", &none),
        dir.join("photo (2).webp")
    );
    output.replace = true;
    assert_eq!(
        output.path_for(&source, "webp", &none),
        dir.join("photo.webp")
    );
    // Two results of one run never share a name, even replacing.
    let taken = HashSet::from([dir.join("photo.webp")]);
    assert_eq!(
        output.path_for(&dir.join("photo.jpg"), "webp", &taken),
        dir.join("photo (2).webp")
    );
    // A name that differs from the source's only in case is the
    // source on Windows: replacing never takes it.
    let shout = dir.join("Shout.PNG");
    std::fs::write(&shout, b"x").unwrap();
    assert_eq!(
        output.path_for(&shout, "png", &none),
        dir.join("Shout (2).png")
    );
    // Nor another file of the run, which a worker may still read.
    let sources = HashSet::from([dir.join("scan.jpg"), dir.join("scan.png")]);
    assert_eq!(
        output.path_for(&dir.join("scan.png"), "jpg", &sources),
        dir.join("scan (2).jpg")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn copies_of_picked_files_ask_where_their_results_go() {
    // A stand-in for a phone's cache: the copy of a file picked on its
    // own is in `picked/1`, a chosen folder's files are in `picked/2`.
    let stays = |path: &Path| path == Path::new("picked/1");
    let item = |path: &str| JobItem {
        path: PathBuf::from(path),
        name: "Picture.png".to_owned(),
        size: 1,
        status: JobStatus::Waiting,
    };
    let mut list = JobList::default();
    list.items.push(item("picked/2/Song.png"));
    assert!(!list.strands_next_to(stays), "these land where they are");
    list.items.push(item("picked/1/Picture.png"));
    assert!(list.strands_next_to(stays));
    assert!(
        !list.strands_next_to(sue_platform::stays_in_cache),
        "a desktop writes next to every file"
    );
    // Already on its way, it asks nothing.
    let pool = JobPool::inline();
    list.items[1].status =
        JobStatus::Working(pool.spawn("x", |_| Ok((PathBuf::new(), String::new()))));
    assert!(!list.strands_next_to(stays));
    list.items[1].status = JobStatus::Done(PathBuf::new(), String::new());
    assert!(list.strands_next_to(stays));
    // With a folder chosen, every result goes there.
    list.output.folder = Some(PathBuf::from("picked/3"));
    assert!(!list.strands_next_to(stays));
    // And a run waits for that folder.
    list.output.folder = None;
    list.stays = |path| path == Path::new("picked/1");
    assert_eq!(list.start(), Start::NeedsFolder);
    let chosen = folder("chosen");
    list.set_folder(&chosen);
    assert_eq!(list.output.folder, Some(chosen.clone()));
    // A picker that hands a file gives its folder.
    list.set_folder(&chosen.join("picture.png"));
    assert_eq!(list.output.folder, Some(chosen.clone()));
    assert_eq!(
        list.start(),
        Start::Started(2),
        "the converted one again too"
    );
    while list.poll().is_none() {
        std::thread::yield_now();
    }
    let _ = std::fs::remove_dir_all(&chosen);
}

#[test]
fn a_folder_of_pictures_converts_in_the_background() {
    let dir = folder("run");
    for name in ["a.png", "b.png", "c.png"] {
        std::fs::write(dir.join(name), png(8, 4)).unwrap();
    }
    std::fs::write(dir.join("notes.txt"), b"not a picture").unwrap();
    std::fs::write(dir.join("broken.png"), b"not a png either").unwrap();
    let mut list = JobList::default().with_pool(JobPool::new(2));
    assert_eq!(list.add_path(&dir), 4, "pictures only");
    assert_eq!(list.add_path(&dir.join("a.png")), 0, "once each");
    assert_eq!(list.add_path(&dir.join("notes.txt")), 0);
    assert!(list.picture.choose_format("jpg"));
    list.picture.options.quarter_turns = 1;
    list.picture.options.brightness = 0.1;
    list.output.pattern = "{name}-turned".to_owned();
    assert_eq!(list.convert_label(), tr!("batch-convert-count", count = 4));
    assert_eq!(list.start(), Start::Started(4));
    assert_eq!(list.start(), Start::Nothing, "one run at a time");
    let summary = loop {
        if let Some(summary) = list.poll() {
            break summary;
        }
        std::thread::yield_now();
    };
    assert_eq!(summary.done.len(), 3);
    assert_eq!(summary.failed, 1);
    assert!(list.poll().is_none(), "reported once");
    assert!(!summary.message().is_empty());
    for name in ["a", "b", "c"] {
        let out = dir.join(format!("{name}-turned.jpg"));
        let bytes = std::fs::read(&out).unwrap();
        let back = read_picture(&out, &bytes).unwrap();
        assert_eq!((back.width(), back.height()), (4, 8), "turned a quarter");
    }
    let failed = list
        .items()
        .iter()
        .find(|item| item.name == "broken.png")
        .unwrap();
    assert!(matches!(failed.status, JobStatus::Failed(_)));
    // A second run keeps both files.
    assert_eq!(list.start(), Start::Started(4));
    while list.poll().is_none() {
        std::thread::yield_now();
    }
    assert!(dir.join("a-turned (2).jpg").exists());
    list.remove(0);
    assert_eq!(list.items().len(), 3);
    list.clear();
    assert!(list.items().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_summary_counts_in_words_and_names_the_folder() {
    let summary = |done: &[&str], failed| RunSummary {
        done: done.iter().map(PathBuf::from).collect(),
        failed,
    };
    let one_folder = summary(&["out/a.jpg", "out/b.jpg"], 0).message();
    assert!(
        one_folder.starts_with("2 pictures converted into "),
        "{one_folder}"
    );
    assert!(!one_folder.contains("failed"), "{one_folder}");
    let one_failed = summary(&["out/a.jpg"], 1).message();
    assert!(
        one_failed.starts_with("1 picture converted into "),
        "{one_failed}"
    );
    assert!(one_failed.ends_with(", 1 failed"), "{one_failed}");
    let spread = summary(&["one/a.jpg", "two/b.jpg"], 0).message();
    assert_eq!(spread, "2 pictures converted next to their files");
}

#[test]
fn a_run_never_writes_over_a_file_it_converts() {
    let dir = folder("sources");
    std::fs::write(dir.join("scan.png"), png(6, 6)).unwrap();
    let mut jpeg = PictureSettings::default();
    assert!(jpeg.choose_format("jpg"));
    let tile = read_picture(Path::new("scan.png"), &png(6, 6)).unwrap();
    let original = jpeg.export(&tile).unwrap();
    std::fs::write(dir.join("scan.jpg"), &original).unwrap();
    let mut list = JobList::default().with_pool(JobPool::inline());
    assert_eq!(list.add_path(&dir), 2);
    list.picture = jpeg;
    list.output.replace = true;
    assert_eq!(list.start(), Start::Started(2));
    let summary = list.poll().expect("an inline pool finishes at once");
    assert_eq!((summary.done.len(), summary.failed), (2, 0));
    assert_eq!(std::fs::read(dir.join("scan.jpg")).unwrap(), original);
    for name in ["scan (2).jpg", "scan (3).jpg"] {
        assert!(dir.join(name).exists(), "{name}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_folder_and_quality_start_from_the_rice() {
    let mut rice = RiceSchema::parse(sue_rice::DEFAULT_RICE).unwrap();
    assert_eq!(JobList::from_rice(&rice).output.folder, None);
    rice.set(
        "io.convert_dir",
        sue_rice::RiceValue::Text("N:/exports".to_owned()),
    )
    .unwrap();
    rice.set("io.jpeg_quality", sue_rice::RiceValue::Int(70))
        .unwrap();
    let list = JobList::from_rice(&rice);
    assert_eq!(list.output.folder, Some(PathBuf::from("N:/exports")));
    assert_eq!(list.picture.options.jpeg_quality, 70);
}

#[test]
fn the_dialog_draws_an_empty_and_a_full_list() {
    let ctx = Context::default();
    let theme = Theme::from_rice(&RiceSchema::default());
    theme.motion.store(&ctx);
    let dir = folder("dialog");
    std::fs::write(dir.join("a.png"), png(4, 4)).unwrap();
    let mut list = JobList::default().with_pool(JobPool::inline());
    for fill in [false, true] {
        if fill {
            list.add_path(&dir);
        }
        for frame in 0..4 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1100.0, 900.0),
                )),
                time: Some(f64::from(frame) * 0.1),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let (answer, requests) = list.show_dialog(ui.ctx(), &theme, "Batch");
                assert_eq!(answer, None);
                assert!(requests.is_empty());
            });
            output.textures_delta.clear();
        }
    }
    assert_eq!(list.items().len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}
