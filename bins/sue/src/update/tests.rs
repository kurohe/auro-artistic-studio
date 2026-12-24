use super::*;

#[test]
fn notes_read_without_their_marks() {
    assert_eq!(
        plain("**Updates itself.** See [the page](https://example.com) and `sue`."),
        "Updates itself. See the page and sue."
    );
    assert_eq!(plain("a [b] c"), "a [b] c");
}

/// What GitHub answers for the latest release, cut to what Sue reads.
fn latest(version: &str, published: &str) -> Release {
    let json = format!(
        r###"{{"tag_name":"v{version}","name":"Auro Artistic Studio v{version}",
            "published_at":"{published}",
            "html_url":"https://github.com/kurohe/auro-artistic-studio/releases/tag/v{version}",
            "body":"## What's new in {version}\n\n### Added\n\n- Something.\n",
            "assets":[{{"name":"SHA256SUMS.txt","size":1,
            "browser_download_url":"https://example.com/SHA256SUMS.txt"}}]}}"###
    );
    Release::parse(&json).expect("a release")
}

/// When each release was published (0.0.81's is a day to come).
const OUT_0075: &str = "2026-11-09T10:00:00Z";
const OUT_008: &str = "2026-11-17T12:36:09Z";
const OUT_0081: &str = "2026-11-18T09:00:00Z";

/// A copy built an hour before its release went out.
fn built_for(published: &str) -> Option<u64> {
    update::unix_seconds(published).map(|at| at - 3600)
}

fn updater() -> Updater {
    let home = std::env::temp_dir().join("sue-update-tests");
    Updater::new(&PlatformPaths {
        home_dir: home.clone(),
        data_dir: home.join("data"),
        config_dir: home.join("config"),
        cache_dir: home.join("cache"),
    })
}

#[test]
fn github_times_read_as_seconds() {
    assert_eq!(update::unix_seconds("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(
        update::unix_seconds("2026-11-17T12:36:09Z"),
        Some(1_794_918_969)
    );
    assert_eq!(update::unix_seconds("soon"), None);
}

/// The report: 0.0.75 said it was up to date while 0.0.8 was out,
/// because 0.0.8 is below 0.0.75 as a semantic version.
#[test]
fn sue_0075_is_offered_008_and_0081() {
    assert!(!update::is_newer("v0.0.8", "0.0.75"), "the old rule hid it");
    for (version, out) in [("0.0.8", OUT_008), ("0.0.81", OUT_0081)] {
        let mut updater = updater();
        updater.answered(Ok(latest(version, out)), "0.0.75", built_for(OUT_0075));
        assert_eq!(updater.offered(), Some(version));
    }
    // The copies of 0.0.75 already out still use the old rule: it
    // shows them 0.0.81 too.
    assert!(update::is_newer("v0.0.81", "0.0.75"));
}

#[test]
fn sue_008_is_offered_0081_by_the_old_rule_and_the_new() {
    assert!(update::is_newer("v0.0.81", "0.0.8"), "the old rule");
    let mut updater = updater();
    updater.answered(Ok(latest("0.0.81", OUT_0081)), "0.0.8", built_for(OUT_008));
    assert_eq!(updater.offered(), Some("0.0.81"));
    // Without a build date the numbers decide, as before.
    let mut updater = updater_without_date("0.0.81", "0.0.8");
    assert_eq!(updater.offered(), Some("0.0.81"));
    updater.answered(Ok(latest("0.0.8", OUT_008)), "0.0.81", None);
    assert_eq!(updater.offered(), None);
}

fn updater_without_date(release: &str, current: &str) -> Updater {
    let mut updater = updater();
    updater.answered(Ok(latest(release, OUT_0081)), current, None);
    updater
}

#[test]
fn the_same_version_and_an_older_release_are_not_updates() {
    let mut updater = updater();
    updater.answered(Ok(latest("0.0.8", OUT_008)), "0.0.8", built_for(OUT_008));
    assert_eq!(updater.offered(), None);
    // A development build after the release is not sent back to it,
    updater.answered(Ok(latest("0.0.8", OUT_008)), "0.0.8+dev.3", None);
    assert_eq!(updater.offered(), None);
    // nor is a build of the next version, made after the last
    // release went out, although 0.0.8 differs from 0.0.81.
    let later = update::unix_seconds(OUT_008).map(|at| at + 3600);
    updater.answered(Ok(latest("0.0.8", OUT_008)), "0.0.81", later);
    assert_eq!(updater.offered(), None);
}

#[test]
fn a_failed_check_says_why() {
    let _english = sue_lang::scope(sue_lang::ENGLISH);
    let mut updater = updater();
    updater.answered(Err("http status: 403".to_owned()), "0.0.8", None);
    let why = updater.failure().expect("it failed");
    assert!(why.contains("http status: 403"), "{why}");
    assert!(why.contains("GitHub"), "{why}");
}

/// The notes begin with the heading the Release workflow writes; the
/// window's own title says the same, so it is read once.
#[test]
fn the_notes_do_not_say_what_is_new_twice() {
    let release = latest("0.0.8", OUT_008);
    assert!(release.notes.starts_with("## What's new in 0.0.8"));
    let body = notes_body(&release.notes);
    assert!(body.starts_with("### Added"), "{body}");
    assert!(!body.to_lowercase().contains("what's new"), "{body}");
    // Any other first heading stays.
    assert_eq!(notes_body("## Fixed\n\n- A bug."), "## Fixed\n\n- A bug.");
    assert_eq!(notes_body("What's new is this."), "What's new is this.");
}
