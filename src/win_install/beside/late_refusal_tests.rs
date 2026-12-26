//! The update that a window makes of itself on Windows, where the last look before the restart refuses it after the pointers were moved (`update_inside_go`): the pointers are
//! given back as they were, so that the next start (a double-click, the Start menu, a link: whatever the small program starts) is the build that ran, with the way back that it
//! had, and a pointer that something else moved since is left alone. The install is a synthetic layout in a folder of the test's own, below a folder with the letters of a
//! Cyrillic name in it: builds that are bytes, the small program and the two pointers. Nothing is started and no window is opened.

use super::{give_back, pointers, switch};
use crate::testkit::scratch::fresh;
use crate::win_install::{CURRENT, EXE, Install, PREVIOUS, STUB};
use std::path::{Path, PathBuf};

const OLDER: &str = "0.1.0-alpha.3";
const RAN: &str = "0.1.0-alpha.4";
const NEW: &str = "0.1.0-alpha.5";
const NEWER: &str = "0.1.0-alpha.6";
/// A person's folder with the letters of a Cyrillic name in it.
const PERSON: &str = "\u{418}\u{432}\u{430}\u{43d} \u{41f}\u{435}\u{442}\u{440}\u{43e}\u{432}";

fn line(version: &str) -> String {
    format!("{version}\r\n")
}

fn build(root: &Path, version: &str) {
    let program = root.join(version).join(EXE);
    std::fs::create_dir_all(program.parent().unwrap()).unwrap();
    std::fs::write(program, format!("program {version}")).unwrap();
}

/// Three builds (the one that runs, the one before it and the new one, which is beside them and named by no pointer), the small program, `current` naming the build that runs, and
/// `previous` as it is given.
fn layout(name: &str, previous: Option<String>) -> (Install, PathBuf) {
    let root = fresh(name).join(PERSON).join("Programs").join("Cursio");
    for version in [OLDER, RAN, NEW] {
        build(&root, version);
    }
    std::fs::write(root.join(STUB), b"small program").unwrap();
    std::fs::write(root.join(CURRENT), line(RAN)).unwrap();
    if let Some(previous) = previous {
        std::fs::write(root.join(PREVIOUS), previous).unwrap();
    }
    (Install::at(&root), root)
}

fn both(install: &Install) -> (Option<String>, Option<String>) {
    (install.current(), install.previous())
}

fn files(root: &Path) -> (Vec<u8>, Option<Vec<u8>>) {
    (std::fs::read(root.join(CURRENT)).unwrap(), std::fs::read(root.join(PREVIOUS)).ok())
}

#[test]
fn a_late_refusal_gives_the_pointers_back_so_that_the_next_start_stays_on_the_build_that_ran_and_the_way_back_stands() {
    // The way back that the install had: one line (the usual case), two (a cut left the build before on a second line), or none.
    for (name, previous) in [("one", Some(line(OLDER))), ("cut", Some(format!("{}{}", line(RAN), line(OLDER)))), ("none", None)] {
        let (install, root) = layout(&format!("win-late-refusal-{name}"), previous);
        let (was, reads, bytes) = (pointers(&install), both(&install), files(&root));
        assert_eq!(reads.0.as_deref(), Some(RAN), "{name}");

        // The press: the pointer is moved before the last look, so a refusal at the last look finds it on the new build.
        switch(&install, NEW).unwrap();
        assert_eq!(install.current().as_deref(), Some(NEW), "{name}: moved before the last look");

        // The last look refuses: the next start is the build that ran, with the way back that it had, as the bytes were; every build is whole.
        give_back(&install, &was, NEW).unwrap();
        assert_eq!(install.current().as_deref(), Some(RAN), "{name}: the next start stays on the build that ran");
        assert_eq!(both(&install), reads, "{name}: the way back stands");
        assert_eq!(files(&root), bytes, "{name}: the pointers are as the bytes were");
        for version in [OLDER, RAN, NEW] {
            assert_eq!(std::fs::read(install.exe(version).unwrap()).unwrap(), format!("program {version}").into_bytes(), "{name}: {version} is whole");
        }

        // The press that comes after goes through as the first did.
        switch(&install, NEW).unwrap();
        assert_eq!((install.current().as_deref(), install.previous().as_deref()), (Some(NEW), Some(RAN)), "{name}");
    }
}

#[test]
fn a_pointer_that_something_else_moved_since_the_switch_is_a_newer_change_and_is_not_given_back() {
    let (install, root) = layout("win-late-refusal-newer", Some(line(OLDER)));
    let was = pointers(&install);
    switch(&install, NEW).unwrap();
    // A setup, or the update of a second window, makes a still newer build current after the switch.
    build(&root, NEWER);
    std::fs::write(root.join(CURRENT), line(NEWER)).unwrap();
    let bytes = files(&root);
    give_back(&install, &was, NEW).unwrap();
    assert_eq!(files(&root), bytes, "left as the newer change has them");
    assert_eq!(install.current().as_deref(), Some(NEWER));
}

#[test]
fn a_pointer_that_cannot_be_written_stops_the_give_back_at_the_first_refusal_with_words_and_the_pointer_that_decides_what_starts_whole() {
    let (install, root) = layout("win-late-refusal-held", Some(line(OLDER)));
    let was = pointers(&install);
    switch(&install, NEW).unwrap();
    // A folder at the place of `previous` refuses the write on every system, as a program that holds the file does: the first write of the give back is that one.
    std::fs::remove_file(root.join(PREVIOUS)).unwrap();
    std::fs::create_dir(root.join(PREVIOUS)).unwrap();
    let words = give_back(&install, &was, NEW).unwrap_err();
    assert!(words.contains("could not be made current"), "{words}");
    assert_eq!(std::fs::read(root.join(CURRENT)).unwrap(), line(NEW).into_bytes(), "`current` was not touched, so it names a build that is whole");
    assert_eq!(install.current().as_deref(), Some(NEW));
}

#[test]
fn failed_handoff_keeps_the_old_target_beyond_retention_and_retry_observes_the_new_program() {
    let (install, root) = layout("win-retry-retention", Some(line(OLDER)));
    let older = std::fs::File::options().write(true).open(root.join(OLDER).join(EXE)).unwrap();
    older.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(86400)).unwrap();
    drop(older);
    for version in [NEWER, "0.1.0-alpha.7", "0.1.0-alpha.8"] {
        build(&root, version);
    }
    assert!(install.plan(NEW).unwrap().prune.contains(&crate::remote_update::file_of(OLDER).unwrap()));
    let observe = |exe: &Path| {
        let bytes = std::fs::read_to_string(exe).unwrap();
        Ok(super::Said { version: bytes.strip_prefix("program ").unwrap().into(), wire: 1 })
    };
    let was = pointers(&install);
    let checked = super::check(&install, NEW, 1, observe).unwrap();
    switch(&install, &checked.version).unwrap();
    let failure = super::failed_restart(&install, &was, NEW, "refused".into());
    assert_eq!(failure, "refused");
    assert_eq!(pointers(&install), was);
    assert_eq!(both(&install), (Some(RAN.into()), Some(OLDER.into())));

    let retry = super::check(&install, NEW, 1, observe).unwrap();
    switch(&install, &retry.version).unwrap();
    let launched = install.exe(&install.current().unwrap()).unwrap();
    assert_eq!(observe(&launched).unwrap().version, NEW);
    assert_eq!(crate::win_install::version_that_runs(&root, &launched).as_deref(), Some(NEW));
    assert_ne!(launched, install.exe(RAN).unwrap());
    assert_eq!(install.previous().as_deref(), Some(RAN));
}
