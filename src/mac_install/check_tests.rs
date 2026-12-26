//! The check of a copy that was taken out of the dmg (`mac_install::check`): it must be the app that was meant, of the version that was meant, with a program that can be asked, and whatever it
//! is not, it is taken away before it is ever put in a place. The copies are made by the test, the answers of their programs are the test's own (a program that can say them is a test of `says`).

use super::{IDENTIFIER, check, install_dir, staged};
use crate::testkit::scratch::fresh;
use crate::win_install::beside::Checked;
use crate::win_install::says::{Language, Said};
use std::cell::Cell;
use std::path::{Path, PathBuf};

const VERSION: &str = "0.1.0-alpha.5";

/// The text of an `Info.plist` as `bundle.sh` writes it, with what a test changes.
fn info(identifier: &str, executable: &str, version: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\">\n<dict>\n    <key>CFBundleIdentifier</key><string>{identifier}</string>\n    \
         <key>CFBundleExecutable</key><string>{executable}</string>\n    <key>CFBundleShortVersionString</key><string>{version}</string>\n    \
         <key>CFBundleVersion</key><string>{version}</string>\n</dict>\n</plist>\n"
    )
}

/// The world of a test: the data folder, the app that runs (with its own `Info.plist`, which says `identifier`), and nothing staged yet.
struct World {
    root: PathBuf,
    app: PathBuf,
}

fn world(name: &str, app_name: &str, identifier: &str) -> World {
    let base = fresh(name);
    let app = base.join("Applications").join(app_name);
    std::fs::create_dir_all(app.join("Contents")).unwrap();
    std::fs::write(app.join("Contents").join("Info.plist"), info(identifier, "cursio", "0.1.0-alpha.4")).unwrap();
    World { root: base.join("data"), app }
}

impl World {
    /// The copy of `version`, made as `stage` makes it: in its own folder of the stage, under the name of the app that runs, with `plist` as its `Info.plist` and a program called `program` (none: no program).
    fn copy(&self, version: &str, plist: &str, program: Option<&str>) -> PathBuf {
        let copy = staged(&self.root, &self.app, version).expect("a place for the copy");
        std::fs::create_dir_all(copy.join("Contents").join("MacOS")).unwrap();
        std::fs::write(copy.join("Contents").join("Info.plist"), plist).unwrap();
        if let Some(program) = program {
            std::fs::write(copy.join("Contents").join("MacOS").join(program), b"the new program").unwrap();
        }
        copy
    }
}

fn says(version: &str, wire: u32) -> impl FnOnce(&Path) -> Result<Said, String> {
    let version = version.to_string();
    move |_: &Path| Ok(Said { version, wire })
}

fn never(_: &Path) -> Result<Said, String> {
    panic!("a copy that is not the build that was meant is never asked who it is");
}

#[test]
fn a_copy_that_is_the_app_and_the_version_that_were_meant_is_asked_and_kept() {
    let world = world("mac-check-good", "Cursio.app", IDENTIFIER);
    let copy = world.copy(VERSION, &info(IDENTIFIER, "cursio", VERSION), Some("cursio"));
    let asked = Cell::new(None);
    let ours = crate::wire::VERSION;
    let checked = check(&world.root, &world.app, VERSION, ours, |program: &Path| {
        asked.set(Some(program.to_path_buf()));
        Ok(Said { version: VERSION.to_string(), wire: ours })
    })
    .expect("a good copy is checked");
    assert_eq!(checked, Checked { version: VERSION.to_string(), language: Language::Same });
    assert_eq!(asked.take(), Some(copy.join("Contents").join("MacOS").join("cursio")), "the program of the copy is the one that is asked");
    assert!(copy.is_dir(), "a copy that passes stays where it is, for the replacement");
}

#[test]
fn a_copy_that_speaks_another_language_than_the_panes_is_told_so_and_kept() {
    let world = world("mac-check-language", "Cursio.app", IDENTIFIER);
    world.copy(VERSION, &info(IDENTIFIER, "cursio", VERSION), Some("cursio"));
    let ours = crate::wire::VERSION;
    let checked = check(&world.root, &world.app, VERSION, ours, says(VERSION, ours + 1)).expect("checked");
    assert_eq!(checked.language, Language::Another { theirs: ours + 1 });
    assert!(staged(&world.root, &world.app, VERSION).unwrap().is_dir());
}

#[test]
fn a_copy_whose_plist_or_program_names_another_version_is_taken_away_unasked_or_asked_and_taken_away() {
    let world = world("mac-check-version", "Cursio.app", IDENTIFIER);
    // The plist says another version: it is not asked at all.
    let copy = world.copy(VERSION, &info(IDENTIFIER, "cursio", "0.1.0-alpha.4"), Some("cursio"));
    let words = check(&world.root, &world.app, VERSION, 1, never).unwrap_err();
    assert!(words.contains("0.1.0-alpha.4") && words.contains(VERSION), "{words}");
    assert!(!copy.exists(), "a copy of another version is taken away");
    // The plist says the version but the program says another: asked, and taken away.
    let copy = world.copy(VERSION, &info(IDENTIFIER, "cursio", VERSION), Some("cursio"));
    let words = check(&world.root, &world.app, VERSION, 1, says("0.1.0-alpha.3", 1)).unwrap_err();
    assert!(words.contains("0.1.0-alpha.3"), "{words}");
    assert!(!copy.exists());
    // The program does not answer at all: its words are the answer, and the copy goes.
    let copy = world.copy(VERSION, &info(IDENTIFIER, "cursio", VERSION), Some("cursio"));
    let words = check(&world.root, &world.app, VERSION, 1, |_: &Path| Err("it did not answer".to_string())).unwrap_err();
    assert_eq!(words, "it did not answer");
    assert!(!copy.exists());
    // A plist with no version at all says `nothing`, and is the same.
    let copy = world.copy(VERSION, "<plist><dict><key>CFBundleIdentifier</key><string>dev.cursio.terminal</string></dict></plist>", Some("cursio"));
    assert!(check(&world.root, &world.app, VERSION, 1, never).unwrap_err().contains("nothing"));
    assert!(!copy.exists());
}

#[test]
fn an_app_that_is_not_the_one_that_runs_is_never_put_in_its_place() {
    // The identifier is the one that the app that runs has (the file of that app is read first), and Cursio's own when that cannot be read.
    let world = world("mac-check-identifier", "Cursio.app", "dev.cursio.beta");
    let copy = world.copy(VERSION, &info(IDENTIFIER, "cursio", VERSION), Some("cursio"));
    assert!(check(&world.root, &world.app, VERSION, 1, never).unwrap_err().contains("not Cursio"));
    assert!(!copy.exists(), "an app of another identifier is taken away");
    let copy = world.copy(VERSION, &info("dev.cursio.beta", "cursio", VERSION), Some("cursio"));
    check(&world.root, &world.app, VERSION, 1, says(VERSION, 1)).expect("a copy with the identifier of the app that runs is the one");
    assert!(copy.is_dir());
    // An app that runs and cannot say who it is: Cursio's own identifier is the one that counts, so another app's is refused.
    let blind = world.app.join("Contents").join("Info.plist");
    std::fs::remove_file(&blind).unwrap();
    let copy = world.copy(VERSION, &info("com.example.other", "cursio", VERSION), Some("cursio"));
    assert!(check(&world.root, &world.app, VERSION, 1, never).is_err());
    assert!(!copy.exists());
    let _copy = world.copy(VERSION, &info(IDENTIFIER, "cursio", VERSION), Some("cursio"));
    check(&world.root, &world.app, VERSION, 1, says(VERSION, 1)).expect("Cursio's own identifier is the one that counts");
}

#[test]
fn a_copy_with_no_plist_no_program_or_a_plist_that_cannot_be_read_is_taken_away() {
    let world = world("mac-check-broken", "Cursio.app", IDENTIFIER);
    // No Info.plist.
    let copy = world.copy(VERSION, &info(IDENTIFIER, "cursio", VERSION), Some("cursio"));
    std::fs::remove_file(copy.join("Contents").join("Info.plist")).unwrap();
    assert!(check(&world.root, &world.app, VERSION, 1, never).unwrap_err().contains("Info.plist"));
    assert!(!copy.exists());
    // An Info.plist in the binary form is no plist that this can read.
    let copy = world.copy(VERSION, "bplist00\u{d1}\u{1}\u{2}", Some("cursio"));
    assert!(check(&world.root, &world.app, VERSION, 1, never).is_err());
    assert!(!copy.exists());
    // An Info.plist is read as far as a mebibyte: one that says what it is only after more than that says nothing.
    let copy = world.copy(VERSION, &format!("{}{}", " ".repeat(2 << 20), info(IDENTIFIER, "cursio", VERSION)), Some("cursio"));
    assert!(check(&world.root, &world.app, VERSION, 1, never).unwrap_err().contains("nothing"));
    assert!(!copy.exists());
    // A plist that is right and no program in `Contents/MacOS`.
    let copy = world.copy(VERSION, &info(IDENTIFIER, "cursio", VERSION), None);
    assert!(check(&world.root, &world.app, VERSION, 1, never).unwrap_err().contains("no program"));
    assert!(!copy.exists());
    // A program that is a folder is no program.
    let copy = world.copy(VERSION, &info(IDENTIFIER, "cursio", VERSION), None);
    std::fs::create_dir_all(copy.join("Contents").join("MacOS").join("cursio")).unwrap();
    assert!(check(&world.root, &world.app, VERSION, 1, never).unwrap_err().contains("no program"));
}

#[test]
fn a_program_name_that_leads_out_of_the_folder_of_programs_is_refused_and_one_with_a_space_and_a_quote_is_asked() {
    let world = world("mac-check-names", "Cursio.app", IDENTIFIER);
    for name in ["../../../../escape", "/bin/sh", ".hidden", "sub/cursio", ""] {
        let copy = world.copy(VERSION, &info(IDENTIFIER, name, VERSION), Some("cursio"));
        let words = check(&world.root, &world.app, VERSION, 1, never).unwrap_err();
        assert!(words.contains("no program that can be started"), "{name:?}: {words}");
        assert!(!copy.exists(), "{name:?}");
    }
    let copy = world.copy(VERSION, &info(IDENTIFIER, "Cursio's program", VERSION), Some("Cursio's program"));
    let asked = Cell::new(None);
    check(&world.root, &world.app, VERSION, 1, |program: &Path| {
        asked.set(Some(program.to_path_buf()));
        Ok(Said { version: VERSION.to_string(), wire: 1 })
    })
    .expect("a name with a space and a quote is a name");
    assert_eq!(asked.take(), Some(copy.join("Contents").join("MacOS").join("Cursio's program")));
    // A plist that names no program is the program of Cursio's bundle.
    let copy = world.copy(VERSION, "<plist><dict><key>CFBundleIdentifier</key><string>dev.cursio.terminal</string>\
        <key>CFBundleShortVersionString</key><string>0.1.0-alpha.5</string></dict></plist>", Some("cursio"));
    assert!(copy.is_dir());
    check(&world.root, &world.app, VERSION, 1, says(VERSION, 1)).expect("the bundle's own name of its program is the default");
}

#[test]
fn a_copy_that_is_not_there_a_version_that_is_not_a_folder_and_an_app_with_no_name_are_refused_before_anything_is_asked() {
    let world = world("mac-check-absent", "Cursio.app", IDENTIFIER);
    assert!(check(&world.root, &world.app, VERSION, 1, never).unwrap_err().contains("not in its folder"));
    // A version that came from the network and would lead out of the folder of the stage: nothing is looked at there, and nothing is taken away there.
    let outside = install_dir(&world.root).join("keep-me");
    std::fs::create_dir_all(&outside).unwrap();
    for version in ["../keep-me", "..", "", "a/b", ".hidden", "1 2"] {
        let words = check(&world.root, &world.app, version, 1, never).unwrap_err();
        assert!(words.contains("not in its folder"), "{version:?}: {words}");
    }
    assert!(outside.is_dir(), "no version takes away a folder that is not its own");
    // An app with no name has no place to be copied under.
    assert!(check(&world.root, Path::new("/"), VERSION, 1, never).is_err());
    assert!(staged(&world.root, Path::new("/"), VERSION).is_none());
}

#[test]
fn a_copy_of_another_version_does_not_stand_in_the_folder_of_this_one() {
    // Two copies at once: the one that was meant passes, and checking it does not touch the other.
    let world = world("mac-check-two", "Cursio.app", IDENTIFIER);
    let other = world.copy("0.1.0-alpha.6", &info(IDENTIFIER, "cursio", "0.1.0-alpha.6"), Some("cursio"));
    let wanted = world.copy(VERSION, &info(IDENTIFIER, "cursio", "0.1.0-alpha.4"), Some("cursio"));
    assert!(check(&world.root, &world.app, VERSION, 1, never).is_err());
    assert!(!wanted.exists());
    assert!(other.is_dir(), "the copy of another version is not this check's to take away");
}

#[cfg(unix)]
#[test]
fn a_redirected_program_or_version_folder_never_runs_or_removes_the_other_copy() {
    use std::os::unix::fs::symlink;
    let world = world("mac-check-redirect", "Cursio.app", IDENTIFIER);
    let copy = world.copy(VERSION, &info(IDENTIFIER, "cursio", VERSION), None);
    let data = world.root.join("personal");
    std::fs::write(&data, b"keep").unwrap();
    symlink(&data, copy.join("Contents/MacOS/cursio")).unwrap();
    assert!(check(&world.root, &world.app, VERSION, 1, never).is_err());
    assert_eq!(std::fs::read(&data).unwrap(), b"keep");
    let other = world.root.join("other");
    std::fs::create_dir_all(other.join("Cursio.app")).unwrap();
    symlink(&other, copy.parent().unwrap()).unwrap();
    assert!(check(&world.root, &world.app, VERSION, 1, never).is_err());
    assert!(other.join("Cursio.app").is_dir());
}

#[cfg(unix)]
#[test]
fn the_copy_at_confirmation_is_the_one_checked_even_across_a_cancel_and_retry() {
    let world = world("mac-restart-verified", "North Star.app", IDENTIFIER);
    let copy = world.copy(VERSION, &info(IDENTIFIER, "pilot", VERSION), Some("pilot"));
    let seal = copy.join("Contents/_CodeSignature/CodeResources");
    std::fs::create_dir_all(seal.parent().unwrap()).unwrap();
    std::fs::write(&seal, b"resource manifest").unwrap();
    let verify = || super::check_restart(&world.root, &world.app, VERSION, 12, says(VERSION, 12)).unwrap().1;
    let verified = verify();
    let other = world.root.join("second copy.app");
    std::fs::rename(&copy, &other).unwrap();
    world.copy(VERSION, &info(IDENTIFIER, "pilot", VERSION), Some("pilot"));
    assert!(verified.replace(&world.root, &world.app, VERSION).is_err());
    assert!(!super::previous_dir(&world.root).exists());
    std::fs::rename(&copy, world.root.join("unverified.app")).unwrap();
    std::fs::rename(&other, &copy).unwrap();
    std::fs::write(&seal, b"different manifest").unwrap();
    assert!(verified.replace(&world.root, &world.app, VERSION).is_err());
    let verified = verify();
    let next = verified.replace(&world.root, &world.app, VERSION).unwrap();
    assert!(check(&world.root, &world.app, VERSION, 12, never).is_err());
    next.undo(&world.root, &world.app, VERSION).unwrap();
    drop(next);
    let retry = verified.replace(&world.root, &world.app, VERSION).unwrap();
    assert_eq!(std::fs::read(world.app.join("Contents/_CodeSignature/CodeResources")).unwrap(), b"different manifest");
    let moved = world.root.join("moved.app");
    std::fs::rename(&world.app, &moved).unwrap();
    std::fs::create_dir(&world.app).unwrap();
    assert!(retry.undo(&world.root, &world.app, VERSION).is_err());
    assert!(world.app.read_dir().unwrap().next().is_none());
    assert!(super::previous_of(&world.root, &world.app).unwrap().is_dir());
    assert!(moved.join("Contents/MacOS/pilot").is_file());
}

#[cfg(unix)]
#[test]
fn replacing_a_program_during_the_probe_invalidates_even_a_matching_reply() {
    let world = world("mac-restart-mid-check", "Orchid.app", IDENTIFIER);
    let copy = world.copy(VERSION, &info(IDENTIFIER, "petal", VERSION), Some("petal"));
    let result = super::check_restart(&world.root, &world.app, VERSION, 9, |program| {
        std::fs::rename(program, world.root.join("asked")).unwrap();
        std::fs::write(program, b"another program").unwrap();
        Ok(Said { version: VERSION.into(), wire: 9 })
    });
    assert!(result.is_err());
    assert_eq!(std::fs::read(copy.join("Contents/MacOS/petal")).unwrap(), b"another program");
    assert!(!super::previous_dir(&world.root).exists());
}

#[cfg(unix)]
#[test]
fn a_failed_probe_cannot_discard_the_next_windows_copy_or_its_siblings() {
    let world = world("mac-probe-lost", "Pine.app", IDENTIFIER);
    let copy = world.copy(VERSION, &info(IDENTIFIER, "leaf", VERSION), Some("leaf"));
    let sibling = copy.with_file_name("Another.app");
    std::fs::create_dir(&sibling).unwrap();
    let result = check(&world.root, &world.app, VERSION, 23, |_| {
        std::fs::rename(&copy, world.root.join("first.app")).unwrap();
        world.copy(VERSION, &info(IDENTIFIER, "branch", VERSION), Some("branch"));
        Err("probe cancelled".into())
    });
    assert!(result.is_err());
    assert!(copy.join("Contents/MacOS/branch").is_file());
    assert!(check(&world.root, &world.app, VERSION, 23, |_| Err("refused".into())).is_err());
    assert!(!copy.exists());
    assert!(sibling.is_dir());
}

#[cfg(unix)]
#[test]
fn only_the_placed_bundle_can_finish_the_retry_and_release_the_backup() {
    let world = world("mac-restart-handshake", "Sunrise.app", IDENTIFIER);
    world.copy(VERSION, &info(IDENTIFIER, "dawn", VERSION), Some("dawn"));
    let sibling = world.root.join("Other/Sunrise.app");
    std::fs::create_dir_all(&sibling).unwrap();
    let (_, verified) = super::check_restart(&world.root, &world.app, VERSION, 5, says(VERSION, 5)).unwrap();
    let restart = verified.replace(&world.root, &world.app, VERSION).unwrap();
    let pending = super::pending_file(&world.root);
    let marker = super::relaunch::marker_for(&world.app, VERSION).unwrap();
    std::fs::write(&pending, &marker).unwrap();
    drop(restart);
    assert!(!super::relaunch::acknowledge(&world.root, VERSION, || Some(sibling.clone())));
    assert!(super::prepare_sweep(&world.root).is_err());
    assert_eq!(std::fs::read_to_string(&pending).unwrap(), marker);
    assert!(super::relaunch::acknowledge(&world.root, VERSION, || Some(world.app.clone())));
    assert!(!super::relaunch::acknowledge(&world.root, VERSION, || Some(world.app.clone())));
    assert!(super::previous_of(&world.root, &world.app).unwrap().join("Contents/Info.plist").is_file());
    assert!(sibling.is_dir());
}
