//! The look at the app that a press is about to replace (`stands::still_stands`): the place that still holds the app that runs is let through, and a place that is plainly another thing (nothing, a link, a plain
//! file, an app that says an earlier or a later version) is told in words. What cannot be read plainly is let through, as every app was before the place was looked at. Nothing is written. Every place is the test's own.

#![cfg(unix)]

use super::kit::put_app;
use super::stands::still_stands;
use crate::testkit::scratch::fresh;
use std::path::Path;

const RUNNING: &str = "0.1.0-alpha.1";

fn app_in(base: &Path, version: &str) -> std::path::PathBuf {
    put_app(&base.join("Mac's Apps"), "Cursio's.app", version, 1);
    base.join("Mac's Apps").join("Cursio's.app")
}

#[test]
fn the_app_that_runs_is_let_through_and_nothing_is_written_to_it() {
    let base = fresh("mac-stands-same");
    let app = app_in(&base, RUNNING);
    let plist = app.join("Contents").join("Info.plist");
    let before = (std::fs::read(&plist).unwrap(), std::fs::metadata(&plist).unwrap().modified().unwrap());
    assert_eq!(still_stands(&app, RUNNING), Ok(()));
    assert_eq!((std::fs::read(&plist).unwrap(), std::fs::metadata(&plist).unwrap().modified().unwrap()), before);
}

#[test]
fn a_place_with_nothing_in_it_is_told_with_the_place_in_the_words() {
    let base = fresh("mac-stands-nothing");
    let app = base.join("Mac's Apps").join("Cursio's.app");
    let words = still_stands(&app, RUNNING).unwrap_err();
    assert!(words.contains("is not at") && words.contains(&app.display().to_string()) && words.contains("nothing was replaced"), "{words}");
    std::fs::create_dir_all(app.parent().unwrap()).unwrap();
    assert!(still_stands(&app, RUNNING).is_err(), "the folder above it is there, and the app is not");
}

#[test]
fn an_app_that_says_an_earlier_or_a_later_version_is_another_app() {
    for other in ["0.1.0-alpha.9", "0.1.0-alpha.0", "0.2.0"] {
        let base = fresh("mac-stands-another");
        let app = app_in(&base, other);
        let words = still_stands(&app, RUNNING).unwrap_err();
        assert!(words.contains("is not the one that runs") && words.contains(&app.display().to_string()) && words.contains("nothing was replaced"), "{other}: {words}");
    }
}

#[test]
fn a_link_and_a_plain_file_are_not_the_app_that_runs() {
    let base = fresh("mac-stands-link");
    let real = app_in(&base, RUNNING);
    let link = base.join("A link").join("Cursio's.app");
    std::fs::create_dir_all(link.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&real, &link).unwrap();
    assert!(still_stands(&link, RUNNING).is_err(), "a link is never followed, so it is never the app that runs");
    let file = base.join("A file");
    std::fs::write(&file, b"not an app").unwrap();
    assert!(still_stands(&file, RUNNING).is_err());
    assert_eq!(still_stands(&real, RUNNING), Ok(()), "the app itself is untouched by what was asked of the others");
}

/// What the disk does not say plainly is no difference: a window whose app was always replaced from where it stands is not stopped by a plist that a tool of the person's made binary, one that says no
/// version, a version that cannot be put in order against the one that runs, or a place that cannot be looked at.
#[test]
fn what_cannot_be_read_plainly_is_let_through_as_every_app_was_before_the_place_was_looked_at() {
    let base = fresh("mac-stands-plain");
    let app = app_in(&base, RUNNING);
    let plist = app.join("Contents").join("Info.plist");
    std::fs::write(&plist, b"bplist00\x00\x01 not text").unwrap();
    assert_eq!(still_stands(&app, RUNNING), Ok(()), "a plist that is no text");
    std::fs::write(&plist, "<plist><dict><key>CFBundleIdentifier</key><string>dev.cursio.terminal</string></dict></plist>").unwrap();
    assert_eq!(still_stands(&app, RUNNING), Ok(()), "a plist with no version");
    std::fs::remove_file(&plist).unwrap();
    assert_eq!(still_stands(&app, RUNNING), Ok(()), "an app with no plist");
    std::fs::write(&plist, "<plist><dict><key>CFBundleShortVersionString</key><string>a trial build</string></dict></plist>").unwrap();
    assert_eq!(still_stands(&app, RUNNING), Ok(()), "a version that is no version");
    // A place that cannot be looked at (the folder above it has no rights to look in) is the replacement's to say.
    // SAFETY: `geteuid` only reads the number of the user of this process.
    if unsafe { libc::geteuid() } != 0 {
        use std::os::unix::fs::PermissionsExt as _;
        let folder = base.join("Mac's Apps");
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o000)).unwrap();
        let answer = still_stands(&app, RUNNING);
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(answer, Ok(()), "a place that cannot be looked at");
    }
}
