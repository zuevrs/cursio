//! A row of the Customize view that was not read for a reason that can pass is read again at the next look (b3109). `stamp_of` is the sizes and times of what a read looked at, with no file opened, and a file that another
//! program held for a moment (a scanner, an indexer: common on Windows) has the size and the time it had when it is let go: the stamp then says that nothing changed, and the row stayed `unreadable` until a file did.

use std::fs;
use std::path::{Path, PathBuf};

use super::*;
use crate::testkit::scratch::Scratch;
use crate::vendors::customize::Kind;

fn skill(dir: &Path, name: &str) -> PathBuf {
    let file = dir.join(name).join("SKILL.md");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, format!("---\nname: {name}\ndescription: Reads\n---\nBody of {name}.\n")).unwrap();
    file
}

fn named<'a>(list: &'a Customize, name: &str) -> &'a Entry {
    let all: Vec<&str> = list.entries[Kind::Skills.index()].iter().map(|entry| entry.name.as_str()).collect();
    list.entries[Kind::Skills.index()].iter().find(|entry| entry.name == name).unwrap_or_else(|| panic!("no {name} among {all:?}"))
}

/// Runs `during` while another program holds `file` so that it cannot be opened for reading, and lets it go after; the size and the time of the file are as they were. A Windows program that opens a file and shares it with
/// nobody does that (`ERROR_SHARING_VIOLATION`).
#[cfg(windows)]
fn while_held<R>(file: &Path, during: impl FnOnce() -> R) -> Option<R> {
    use std::os::windows::fs::OpenOptionsExt as _;
    let held = fs::OpenOptions::new().read(true).share_mode(0).open(file).unwrap();
    let out = during();
    drop(held);
    Some(out)
}

/// The same on a Unix, where what holds a file from a reader is its mode: it is shut and opened again, which changes no size and no time. Nothing is held from a program that runs as the owner of everything (root), and then
/// there is no run.
#[cfg(unix)]
fn while_held<R>(file: &Path, during: impl FnOnce() -> R) -> Option<R> {
    use std::os::unix::fs::PermissionsExt as _;
    let before = fs::metadata(file).unwrap().permissions();
    fs::set_permissions(file, fs::Permissions::from_mode(0o000)).unwrap();
    let out = fs::File::open(file).is_err().then(during);
    fs::set_permissions(file, before).unwrap();
    out
}

#[test]
fn a_file_that_another_program_held_for_a_moment_is_read_again_at_the_next_look() {
    let scratch = Scratch::new("stale-held");
    let home = scratch.create().join("home");
    let skills = crate::vendors::VendorId::Claude.spec().default_home_in(&home).join("skills");
    let held = skill(&skills, "held");
    skill(&skills, "free");
    let world = World::under(&home, None);

    let Some((list, while_it_is_held)) = while_held(&held, || {
        let list = read(&world);
        // At a look while the file is still held: it is read again, since the reason can pass at any look.
        let stale = [list.is_stale(&world), list.is_stale(&world)];
        (list, stale)
    }) else {
        return;
    };
    assert!(matches!(named(&list, "held").reading, Reading::Unreadable(_)), "it was held when it was read: {:?}", named(&list, "held").reading);
    assert_eq!(named(&list, "free").reading, Reading::Read, "one file that is held does not take the others out of the list");
    assert_eq!(while_it_is_held, [true, true], "a row that was not read for a reason that can pass is stale at every look");

    // It is let go with the size and the time that it had: nothing that the stamp looks at has changed, and the row is stale still.
    assert_eq!(list.stamp, stamp_of(&world), "the stamp is what it was");
    assert!(list.is_stale(&world), "the stamp says nothing changed, and the row that was not read is read again");
    let again = read(&world);
    assert_eq!(named(&again, "held").reading, Reading::Read, "the read that follows finds it");
    assert!(!again.is_stale(&world), "once every row is read nothing is stale");
}

#[test]
fn a_file_that_is_not_text_is_not_read_again_at_every_look() {
    // What is in the file is the reason, and a change of it is a change of the stamp: a row that cannot pass is not a read for every look.
    let scratch = Scratch::new("stale-binary");
    let home = scratch.create().join("home");
    let skills = crate::vendors::VendorId::Claude.spec().default_home_in(&home).join("skills");
    skill(&skills, "good");
    fs::create_dir_all(skills.join("binary")).unwrap();
    fs::write(skills.join("binary/SKILL.md"), [0x89u8, b'P', b'N', b'G', 0, 1, 2]).unwrap();
    let world = World::under(&home, None);
    let list = read(&world);
    assert_eq!(named(&list, "binary").reading, Reading::Unreadable("is not text".to_string()));
    assert!(!list.is_stale(&world), "a file that is not text stays as it is until it changes");
    fs::write(skills.join("binary/SKILL.md"), "---\nname: binary\ndescription: Now text\n---\n").unwrap();
    assert!(list.is_stale(&world), "and its change is read, as ever");
}

#[test]
fn only_a_refusal_of_the_system_is_a_reason_that_can_pass() {
    use std::io::{Error, ErrorKind};
    let said = |kind: ErrorKind| Reading::Unreadable(crate::io_words::why(&Error::from(kind)));
    assert!(said(ErrorKind::PermissionDenied).may_pass(), "a refusal that the person lifts does not touch the stamp");
    assert!(said(ErrorKind::TimedOut).may_pass());
    assert!(!said(ErrorKind::NotFound).may_pass(), "a file that is not there has no size and no time, and the stamp shows when it comes");
    assert!(!Reading::Unreadable(NOT_TEXT.to_string()).may_pass());
    assert!(!Reading::Unreadable(NOT_PLAIN.to_string()).may_pass());
    assert!(!Reading::Read.may_pass());
}

#[cfg(windows)]
#[test]
fn a_file_that_another_program_has_open_is_a_reason_that_can_pass() {
    // `ERROR_SHARING_VIOLATION` (32) and `ERROR_LOCK_VIOLATION` (33): what a scanner or an indexer that holds a file gives to whoever opens it.
    for code in [32, 33] {
        let said = crate::io_words::why(&std::io::Error::from_raw_os_error(code));
        assert!(Reading::Unreadable(said.clone()).may_pass(), "{code}: {said}");
    }
}
