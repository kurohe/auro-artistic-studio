use super::*;

fn temp(tag: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let dir = std::env::temp_dir().join(format!(
        "sue-work-{tag}-{}-{unique}",
        sue_platform::process_id()
    ));
    sue_platform::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn files_come_back_newest_first_and_survive_a_restart() {
    let root = temp("recent");
    let picture = root.join("cat.png");
    let story = root.join("story.auro");
    let album = root.join("Album.auro");
    for file in [&picture, &story, &album] {
        sue_platform::fs::write(file, b"x").unwrap();
    }
    let paint = AppletId::new("sue-paint").unwrap();
    let mut list = WorkList::open(root.join("work"));
    list.remember(&story, true, None, 100).unwrap();
    list.remember(&picture, false, Some(paint.clone()), 200)
        .unwrap();
    list.remember(&album, false, None, 300).unwrap();
    // Opened again later, a file moves back to the top and keeps when it
    // was saved.
    list.remember(&story, false, None, 400).unwrap();
    let order: Vec<&Path> = list.recent().map(|file| file.path.as_path()).collect();
    assert_eq!(order, [story.as_path(), album.as_path(), picture.as_path()]);
    assert_eq!(list.recent().next().unwrap().saved, 100);
    assert_eq!(list.recent().next().unwrap().last(), 400);

    // Read again, the same list; the projects come by name.
    let mut again = WorkList::open(root.join("work"));
    assert_eq!(
        again.recent().cloned().collect::<Vec<_>>(),
        list.recent().cloned().collect::<Vec<_>>()
    );
    assert_eq!(again.recent().nth(2).unwrap().page, Some(paint));
    let projects: Vec<String> = again.projects().iter().map(|file| file.title()).collect();
    assert_eq!(projects, ["Album", "story"]);

    // A file that is gone is forgotten; so is one asked for.
    sue_platform::fs::remove_file(&album).unwrap();
    again.refresh();
    assert_eq!(again.recent().count(), 2);
    again.forget(&picture).unwrap();
    assert_eq!(WorkList::open(root.join("work")).recent().count(), 1);
    let _ = sue_platform::fs::remove_dir_all(&root);
}

#[test]
fn kept_work_shows_in_other_runs_until_saved_or_discarded() {
    let root = temp("autosave");
    let project = root.join("story.auro");
    let writer = AppletId::new("sue-writer").unwrap();
    let mut first = WorkList::open(root.join("work"));
    first
        .keep(b"one", None, "Novel", Some(writer.clone()), 1_000)
        .unwrap();
    assert_eq!(
        first.unsaved().count(),
        0,
        "a run's own work is not shown to it"
    );
    let own = first.own_id(0);

    // The next run sees it, with what it holds.
    let mut second = WorkList::open(root.join("work"));
    let kept = second.unsaved().next().cloned().unwrap();
    assert_eq!(kept.id, own);
    assert_eq!(kept.title(), "Novel");
    assert_eq!(kept.page, Some(writer));
    assert_eq!(sue_platform::fs::read(&kept.file).unwrap(), b"one");

    // Kept again after it was saved as a project, it says which.
    first
        .keep(b"two", Some(&project), "Novel", None, 2_000)
        .unwrap();
    second.refresh();
    let kept = second.unsaved().next().cloned().unwrap();
    assert_eq!(kept.title(), "story");
    assert_eq!(kept.project.as_deref(), Some(project.as_path()));

    // A run that takes it over keeps it as its own.
    second.adopt(&kept.id);
    assert_eq!(second.unsaved().count(), 0);
    // Discarded, it is gone for everyone.
    second.discard(&kept.id).unwrap();
    assert!(!kept.file.exists());
    assert_eq!(WorkList::open(root.join("work")).unsaved().count(), 0);

    // Kept work its project file caught up with is let go.
    let mut third = WorkList::open(root.join("work"));
    third.keep(b"three", Some(&project), "", None, 10).unwrap();
    sue_platform::fs::write(&project, b"saved later").unwrap();
    let mut fourth = WorkList::open(root.join("work"));
    assert_eq!(fourth.unsaved().count(), 1);
    fourth.refresh();
    assert_eq!(fourth.unsaved().count(), 0);
    let _ = sue_platform::fs::remove_dir_all(&root);
}

#[test]
fn a_list_without_a_folder_writes_nothing() {
    let mut list = WorkList::default();
    list.remember(Path::new("/nowhere/a.auro"), true, None, 5)
        .unwrap();
    list.keep(b"x", None, "", None, 5).unwrap();
    assert_eq!(list.recent().count(), 1);
    assert_eq!(list.unsaved().count(), 0);
    assert!(list.dir().is_none());
}

#[test]
fn times_read_as_people_say_them() {
    let now = 1_761_696_000; // 2025-10-29
    assert_eq!(ago(now - 5, now), "just now");
    assert_eq!(ago(now - 60, now), "a minute ago");
    assert_eq!(ago(now - 600, now), "10 minutes ago");
    assert_eq!(ago(now - 7_200, now), "2 hours ago");
    assert_eq!(ago(now - 90_000, now), "yesterday");
    assert_eq!(ago(now - 3 * 86_400, now), "3 days ago");
    assert_eq!(ago(now - 30 * 86_400, now), "2025-09-29");
    assert_eq!(civil_date(0), (1970, 1, 1));
    assert_eq!(civil_date(19_782), (2024, 2, 29));
}

#[test]
fn labels_sort_work_and_survive_a_restart() {
    let root = temp("labels");
    let picture = root.join("cat.png");
    let mut list = WorkList::open(root.join("work"));
    // A first run has Work.
    assert_eq!(list.labels().len(), 1);
    let work = list.labels()[0].clone();
    list.edit_labels(&LabelEdit::Add("Comics	".to_owned()))
        .unwrap();
    list.edit_labels(&LabelEdit::Add("Comics".to_owned()))
        .unwrap();
    assert_eq!(list.labels(), [work.clone(), "Comics".to_owned()]);
    for label in [&work, "Comics", "Nowhere"] {
        list.edit_labels(&LabelEdit::Mark {
            path: picture.clone(),
            label: label.to_owned(),
            on: true,
        })
        .unwrap();
    }
    list.edit_labels(&LabelEdit::Favorite {
        path: picture.clone(),
        on: true,
    })
    .unwrap();
    // A label that is not in the list is not put on anything.
    assert!(!list.has_label(&picture, "Nowhere"));
    list.edit_labels(&LabelEdit::Rename {
        from: "Comics".to_owned(),
        to: "Manga".to_owned(),
    })
    .unwrap();
    let again = WorkList::open(root.join("work"));
    assert_eq!(again.labels(), [work.clone(), "Manga".to_owned()]);
    assert!(again.has_label(&picture, "Manga") && again.has_label(&picture, &work));
    assert!(again.is_favorite(&picture));
    // Removing a label takes it off every file.
    list.edit_labels(&LabelEdit::Remove(work.clone())).unwrap();
    list.edit_labels(&LabelEdit::Favorite {
        path: picture.clone(),
        on: false,
    })
    .unwrap();
    let again = WorkList::open(root.join("work"));
    assert_eq!(again.labels(), ["Manga".to_owned()]);
    assert!(!again.has_label(&picture, &work) && !again.is_favorite(&picture));
    let _ = sue_platform::fs::remove_dir_all(&root);
}

#[test]
fn a_tag_no_file_wears_any_more_is_gone() {
    let root = temp("tag-gone");
    let one = root.join("one.png");
    let two = root.join("two.png");
    let mut list = WorkList::open(root.join("work"));
    list.edit_labels(&LabelEdit::Add("cat".to_owned())).unwrap();
    for path in [&one, &two] {
        list.edit_labels(&LabelEdit::Mark {
            path: path.clone(),
            label: "cat".to_owned(),
            on: true,
        })
        .unwrap();
    }
    let off = |list: &mut WorkList, path: &PathBuf| {
        list.edit_labels(&LabelEdit::Mark {
            path: path.clone(),
            label: "cat".to_owned(),
            on: false,
        })
        .unwrap();
    };
    // One file still wears it: it stays.
    off(&mut list, &one);
    assert!(list.labels().contains(&"cat".to_owned()));
    // The last one lets go: the tag is gone, and stays gone.
    off(&mut list, &two);
    assert!(!list.labels().contains(&"cat".to_owned()));
    let again = WorkList::open(root.join("work"));
    assert!(!again.labels().contains(&"cat".to_owned()));
    let _ = sue_platform::fs::remove_dir_all(&root);
}

/// An arena of one 16 by 16 layer whose first pixel is `shade`.
fn work_of(shade: u8) -> sue_core::Arena {
    let mut pixels = vec![9_u8; 16 * 16 * 4];
    pixels[0] = shade;
    let raster =
        sue_core::RasterTile2D::from_bytes(16, 16, sue_core::PixelFormat::Rgba8, pixels)
            .unwrap();
    let mut arena = sue_core::Arena::new();
    arena.spawn("Layer", raster);
    arena
}

/// The first pixel of the kept work.
fn shade_of(file: &SueFile) -> u8 {
    let arena = file.arena(&sue_core::ComponentRegistry::new()).unwrap();
    let (_, entity) = arena.iter().next().unwrap();
    entity
        .component(sue_core::ComponentKind::RasterTile2D)
        .and_then(sue_core::ComponentData::as_raster)
        .and_then(sue_core::RasterTile2D::bytes)
        .unwrap()[0]
}

#[test]
fn kept_work_grows_a_journal_survives_a_cut_and_is_compacted() {
    let root = temp("journal");
    let mut list = WorkList::open(root.join("work"));
    let autosave = list.next_keep(None, "Picture", None, 1_000).unwrap();
    let keep = |kept: Option<Kept>, shade: u8| {
        let mut next = kept
            .as_ref()
            .map_or_else(SueFile::new, |kept| kept.file.clone());
        next.set_arena(&work_of(shade));
        autosave
            .write(kept, next, || {
                Some(Chunk {
                    tag: sue_core::file::THUMBNAIL,
                    version: 1,
                    payload: vec![shade],
                })
            })
            .unwrap()
    };
    // The first keep is whole, with its preview; no journal yet.
    let kept = keep(Some(Kept::starting_from(SueFile::new())), 1);
    list.kept(autosave.clone());
    assert!(!autosave.journal().exists());
    assert_eq!(kept.records(), 0);
    let whole = sue_platform::fs::read(&autosave.file).unwrap();
    assert_eq!(shade_of(&autosave.load().unwrap()), 1);
    // The next ones go onto the journal; the whole file stays.
    let kept = keep(Some(kept), 2);
    let kept = keep(Some(kept), 3);
    assert_eq!(kept.records(), 2);
    assert_eq!(sue_platform::fs::read(&autosave.file).unwrap(), whole);
    let loaded = autosave.load().unwrap();
    assert_eq!(shade_of(&loaded), 3);
    assert_eq!(
        loaded.chunk(sue_core::file::THUMBNAIL).unwrap().payload,
        [1],
        "the preview of the whole file stands"
    );
    // A crash in the middle of the last record: the one before stands.
    let journal = sue_platform::fs::read(autosave.journal()).unwrap();
    sue_platform::fs::write(autosave.journal(), &journal[..journal.len() - 3]).unwrap();
    assert_eq!(shade_of(&autosave.load().unwrap()), 2);
    // Another run lists it with its journal, and drops both with it.
    let other = WorkList::open(root.join("work"));
    assert_eq!(other.unsaved().count(), 1);
    // Without the kept state (a failed write), the next keep is whole.
    let kept = keep(None, 4);
    assert!(!autosave.journal().exists());
    assert_eq!(shade_of(&autosave.load().unwrap()), 4);
    // Records pile up to the limit, then the work is written whole.
    let mut kept = keep(Some(kept), 5);
    for shade in 6..(6 + COMPACT_RECORDS as u8) {
        kept = keep(Some(kept), shade);
    }
    assert!(kept.records() < 5, "compacted ({} records)", kept.records());
    assert_eq!(
        shade_of(&autosave.load().unwrap()),
        5 + COMPACT_RECORDS as u8
    );
    list.discard(&autosave.id).unwrap();
    assert!(!autosave.file.exists() && !autosave.journal().exists());
    let _ = sue_platform::fs::remove_dir_all(&root);
}
