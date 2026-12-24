//! Tests of optional packages, from manifest to removal.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::{
    Chunk, ContentHash, Fetch, FetchError, NoNetwork, OptionalPackage, PackageFile, PackageHome,
    PackageKind, PkgError, Progress, Version,
};

/// A folder of this test's own, under the system's temporary one.
fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("sue-pkg-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).expect("a scratch folder");
    folder
}

fn bytes(seed: u8, length: usize) -> Vec<u8> {
    (0..length)
        .map(|at| (at as u8).wrapping_mul(31).wrapping_add(seed))
        .collect()
}

fn package(files: &[(&str, &[u8], &str)]) -> OptionalPackage {
    OptionalPackage {
        id: "hand-tracking".to_owned(),
        name: "Hand tracking".to_owned(),
        version: Version::new(1, 0, 0),
        kind: PackageKind::AiModel,
        summary: "Finds a hand in the camera's picture.".to_owned(),
        licence: "Apache-2.0".to_owned(),
        author: "Someone".to_owned(),
        homepage: "https://example.org/hands".to_owned(),
        files: files
            .iter()
            .map(|(name, content, source)| PackageFile {
                name: (*name).to_owned(),
                size: content.len() as u64,
                hash: ContentHash::of(content),
                source: (*source).to_owned(),
            })
            .collect(),
    }
}

/// Serves files from memory, in pieces of `piece` bytes; counts what
/// it was asked, can cancel after some pieces, fail after some, and
/// ignore where it was asked to start.
#[derive(Default)]
struct Served {
    files: Vec<(String, Vec<u8>)>,
    piece: usize,
    asked: Mutex<Vec<(String, u64)>>,
    fail_after: Option<usize>,
    cancel_after: Option<(usize, std::sync::Arc<Progress>)>,
    no_ranges: bool,
    offline: bool,
}

impl Fetch for Served {
    fn fetch(
        &self,
        url: &str,
        from: u64,
        sink: &mut dyn FnMut(Chunk<'_>) -> bool,
    ) -> Result<(), FetchError> {
        self.asked
            .lock()
            .expect("asked")
            .push((url.to_owned(), from));
        if self.offline {
            return Err(FetchError::Offline("no network".to_owned()));
        }
        let Some((_, content)) = self.files.iter().find(|(name, _)| name == url) else {
            return Err(FetchError::Failed(format!("{url}: 404")));
        };
        let mut from = from as usize;
        if self.no_ranges && from > 0 {
            from = 0;
            if !sink(Chunk::Restart) {
                return Ok(());
            }
        }
        for (sent, piece) in content[from..].chunks(self.piece.max(1)).enumerate() {
            if self.fail_after == Some(sent) {
                return Err(FetchError::Offline("the connection dropped".to_owned()));
            }
            if let Some((after, progress)) = &self.cancel_after
                && *after == sent
            {
                progress.cancel();
            }
            if !sink(Chunk::Data(piece)) {
                return Ok(());
            }
        }
        Ok(())
    }
}

fn tree(folder: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut walk = vec![folder.to_path_buf()];
    while let Some(next) = walk.pop() {
        for entry in fs::read_dir(&next).into_iter().flatten().flatten() {
            let path = entry.path();
            out.push(
                path.strip_prefix(folder)
                    .expect("inside")
                    .to_string_lossy()
                    .replace('\\', "/"),
            );
            if path.is_dir() {
                walk.push(path);
            }
        }
    }
    out.sort();
    out
}

#[test]
fn a_manifest_round_trips_through_its_text() {
    let made = package(&[
        ("a.onnx", &bytes(1, 10), "https://example.org/a.onnx"),
        ("b.onnx", &bytes(2, 20), "files/b.onnx"),
    ]);
    let text = made.to_text();
    assert_eq!(OptionalPackage::parse(&text).expect("parses"), made);
    assert_eq!(made.size(), 30);
    assert!(made.remote());
    // Comments, blank lines, unknown keys and the other spelling of
    // licence are all fine.
    let text = format!(
        "# A package\n\n{}future = thing\n",
        text.replace("licence =", "license =")
    );
    assert_eq!(OptionalPackage::parse(&text).expect("parses"), made);
    let manifest = made.manifest().expect("a manifest");
    assert_eq!(manifest.id, "hand-tracking");
    assert_eq!(manifest.payload_size, 30);
    assert_eq!(manifest.kind, PackageKind::AiModel);
}

#[test]
fn a_wrong_manifest_says_what_is_wrong() {
    let good = package(&[("a.onnx", &bytes(1, 10), "a.onnx")]).to_text();
    let wrong = |text: String| OptionalPackage::parse(&text).unwrap_err();
    assert!(
        matches!(wrong(good.replace("format = 1", "format = 9")), PkgError::Manifest(why) if why.contains("format 9"))
    );
    assert!(matches!(
        wrong(good.replace("format = 1\n", "")),
        PkgError::Manifest(_)
    ));
    assert!(matches!(
        wrong(good.replace("id = hand-tracking", "id = ../up")),
        PkgError::InvalidId(_)
    ));
    assert!(matches!(
        wrong(good.replace("version = 1.0.0", "version = one")),
        PkgError::InvalidVersion(_)
    ));
    assert!(
        matches!(wrong(good.replace("file = a.onnx", "file = ../a.onnx")), PkgError::Manifest(why) if why.contains("plain file name"))
    );
    assert!(matches!(
        wrong(good.replace("file = a.onnx", "file = package.suepkg")),
        PkgError::Manifest(_)
    ));
    assert!(
        matches!(wrong(format!("{good}just words\n")), PkgError::Manifest(why) if why.contains("key = value"))
    );
    let no_file: String = good
        .lines()
        .filter(|line| !line.starts_with("file"))
        .map(|l| format!("{l}\n"))
        .collect();
    assert!(matches!(wrong(no_file), PkgError::Manifest(why) if why.contains("no `file`")));
    assert!(matches!(
        wrong(format!(
            "{good}file = a.onnx | 10 | {} | a.onnx\n",
            "0".repeat(64)
        )),
        PkgError::Manifest(_)
    ));
    assert!(matches!(
        wrong(format!("{good}file = b.onnx | 10 | xyz | b.onnx\n")),
        PkgError::InvalidHex(_)
    ));
}

#[test]
fn installing_fetches_checks_and_moves_into_place() {
    let root = scratch("install");
    let home = PackageHome::new(&root);
    let (a, b) = (bytes(1, 1000), bytes(2, 300));
    let made = package(&[("a.onnx", &a, "https://x/a"), ("b.onnx", &b, "https://x/b")]);
    let served = Served {
        files: vec![
            ("https://x/a".to_owned(), a.clone()),
            ("https://x/b".to_owned(), b.clone()),
        ],
        piece: 128,
        ..Served::default()
    };
    assert!(home.installed("hand-tracking").is_none());
    assert!(home.all_installed().is_empty());
    let progress = Progress::default();
    home.install(&made, None, &served, &progress)
        .expect("installs");
    assert_eq!(progress.bytes(), (1300, 1300));
    assert_eq!(home.installed("hand-tracking"), Some(made.clone()));
    assert_eq!(home.all_installed(), vec![made.clone()]);
    assert_eq!(
        fs::read(home.folder("hand-tracking").join("a.onnx")).expect("a"),
        a
    );
    assert_eq!(
        tree(&root),
        [
            "hand-tracking",
            "hand-tracking/a.onnx",
            "hand-tracking/b.onnx",
            "hand-tracking/package.suepkg"
        ]
    );
    // A file gone missing: no longer installed.
    fs::remove_file(home.folder("hand-tracking").join("b.onnx")).expect("removes");
    assert!(home.installed("hand-tracking").is_none());
    // Installing again repairs it, and removing removes everything.
    home.install(&made, None, &served, &Progress::default())
        .expect("installs again");
    assert!(home.installed("hand-tracking").is_some());
    assert!(home.uninstall("hand-tracking").expect("removes"));
    assert!(!home.uninstall("hand-tracking").expect("nothing left"));
    assert!(tree(&root).is_empty());
    assert!(matches!(
        home.uninstall("../x"),
        Err(PkgError::InvalidId(_))
    ));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_file_that_is_not_the_one_named_is_refused() {
    let root = scratch("wrong");
    let home = PackageHome::new(&root);
    let a = bytes(1, 1000);
    let made = package(&[("a.onnx", &a, "https://x/a")]);
    // The same size, other bytes.
    let other = Served {
        files: vec![("https://x/a".to_owned(), bytes(9, 1000))],
        piece: 300,
        ..Served::default()
    };
    assert!(matches!(
        home.install(&made, None, &other, &Progress::default()),
        Err(PkgError::HashMismatch { .. })
    ));
    // Too long, and too short.
    let long = Served {
        files: vec![("https://x/a".to_owned(), bytes(1, 1200))],
        piece: 300,
        ..Served::default()
    };
    assert!(matches!(
        home.install(&made, None, &long, &Progress::default()),
        Err(PkgError::SizeMismatch { expected: 1000, .. })
    ));
    assert_eq!(
        tree(&root),
        [".staging", ".staging/hand-tracking"],
        "wrong files are thrown away"
    );
    let short = Served {
        files: vec![("https://x/a".to_owned(), bytes(1, 600))],
        piece: 300,
        ..Served::default()
    };
    assert!(matches!(
        home.install(&made, None, &short, &Progress::default()),
        Err(PkgError::Fetch(_))
    ));
    assert!(home.installed("hand-tracking").is_none());
    // Offline, and a link that is not there.
    let offline = Served {
        offline: true,
        ..Served::default()
    };
    assert!(matches!(
        home.install(&made, None, &offline, &Progress::default()),
        Err(PkgError::Offline(_))
    ));
    assert!(matches!(
        home.install(&made, None, &Served::default(), &Progress::default()),
        Err(PkgError::Fetch(_))
    ));
    assert!(matches!(
        home.install(&made, None, &NoNetwork, &Progress::default()),
        Err(PkgError::Offline(_))
    ));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_shared_package_installs_from_its_own_folder() {
    let root = scratch("local");
    let shared = root.join("shared");
    fs::create_dir_all(shared.join("files")).expect("folders");
    let (a, b) = (bytes(1, 70_000), bytes(2, 300));
    fs::write(shared.join("a.onnx"), &a).expect("a");
    fs::write(shared.join("files").join("b.onnx"), &b).expect("b");
    let made = package(&[("a.onnx", &a, "a.onnx"), ("b.onnx", &b, "files/b.onnx")]);
    assert!(!made.remote());
    let home = PackageHome::new(root.join("home"));
    home.install(&made, Some(&shared), &NoNetwork, &Progress::default())
        .expect("installs");
    assert_eq!(
        fs::read(home.folder("hand-tracking").join("a.onnx")).expect("a"),
        a
    );
    assert_eq!(home.installed("hand-tracking"), Some(made.clone()));
    // Without its folder, or with a path that leaves it, it cannot.
    home.uninstall("hand-tracking").expect("removes");
    assert!(matches!(
        home.install(&made, None, &NoNetwork, &Progress::default()),
        Err(PkgError::Fetch(_))
    ));
    let mut escaping = made;
    escaping.files[0].source = "../a.onnx".to_owned();
    assert!(matches!(
        home.install(
            &escaping,
            Some(&shared.join("files")),
            &NoNetwork,
            &Progress::default()
        ),
        Err(PkgError::Fetch(_))
    ));
    let _ = fs::remove_dir_all(&root);
}
