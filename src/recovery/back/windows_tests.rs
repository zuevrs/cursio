//! The way back on a Windows, in folders of the test's own. Until now these ran on a Unix only (the tests of the way back to an app of a Mac and to a folder of a Windows share one module that needs file
//! modes), so the Windows way back had no test on a Windows. What makes the build before a yes or a no, what going back writes, what a file that another program holds does to it, and how an update that was
//! blocked, a way back that was made and an update that is tried again are told apart by what each leaves: the two pointers, the note of the version that was begun (`update_tried`) and the record of
//! starts (`launch_record`). Nothing is started: the way of starting is the test's own, the programs are bytes, and a file that another program holds is held by the test itself.

#![cfg(windows)]

use super::*;
use crate::launch_record::{self, Begin, Offer};
use crate::testkit::scratch::Scratch;
use crate::update_tried;
use crate::testkit::win_install::begin_restart;
use std::cell::Cell;
use std::os::windows::fs::OpenOptionsExt as _;

const OLD: &str = "0.1.0-alpha.13";
const NEW: &str = "0.1.0-alpha.14";

fn facts_of(version: &str) -> Facts {
    Facts { ours: Formats { version: version.to_string(), wire: 7, layout: Some(1) }, layout: Layout::Version(1), held: Held::Nothing }
}

/// What a build says to `--resume-formats`, as a line.
fn line(version: &str) -> String {
    serde_json::json!({ "format": 1, "wire": 7, "version": version, "build": "a build of the test", "state_version": 1 }).to_string()
}

/// What the program in the folder of a build says: the build of its folder (a program that is bytes is never run).
fn ask(program: &Path) -> Result<String, String> {
    let folder = program.parent().and_then(Path::file_name).and_then(std::ffi::OsStr::to_str).unwrap_or_default();
    Ok(line(folder))
}

/// The folders of the builds in a place with a space, a bracket and a letter that is not of the alphabet that the system speaks, the small program, the two pointers, and the data folder of a person.
struct World {
    _dir: Scratch,
    install: Install,
    data: PathBuf,
}

fn world(name: &str, current: &str, previous: Option<&str>) -> World {
    let dir = Scratch::new(name);
    dir.create();
    let root = dir.path().join("Programs (x86)").join("Cursio ü");
    for version in [OLD, NEW] {
        std::fs::create_dir_all(root.join(version)).unwrap();
        std::fs::write(root.join(version).join(win_install::EXE), format!("program {version}")).unwrap();
    }
    std::fs::write(root.join(win_install::STUB), b"small program").unwrap();
    std::fs::write(root.join(win_install::CURRENT), format!("{current}\r\n")).unwrap();
    if let Some(previous) = previous {
        std::fs::write(root.join(win_install::PREVIOUS), format!("{previous}\r\n")).unwrap();
    }
    let data = dir.path().join("Roaming").join("Cursio");
    std::fs::create_dir_all(&data).unwrap();
    World { install: Install::at(root), data, _dir: dir }
}

/// The two pointers as the bytes that are on the disk.
fn on_disk(w: &World) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
    let read = |name: &str| std::fs::read(w.install.root().join(name)).ok();
    (read(win_install::CURRENT), read(win_install::PREVIOUS))
}

fn both(w: &World) -> (Option<String>, Option<String>) {
    (w.install.current(), w.install.previous())
}

fn named(current: &str, previous: &str) -> (Option<String>, Option<String>) {
    (Some(current.to_string()), Some(previous.to_string()))
}

/// A file that another program has open: it may be read, and not be written, replaced, renamed or taken away. It is let go when this is dropped.
fn held(path: &Path) -> std::fs::File {
    std::fs::OpenOptions::new().read(true).share_mode(1).open(path).unwrap()
}

fn way_back(w: &World, running: &Path) -> Result<Back, String> {
    find_folders(&w.install, running, &facts_of(NEW), &ask)
}

#[test]
fn the_build_that_previous_names_is_offered_where_this_one_is_current_in_either_case_of_its_drive_and_nowhere_else() {
    let w = world("back-win-offer", NEW, Some(OLD));
    let running = w.install.exe(NEW).unwrap();
    assert_eq!(way_back(&w, &running).expect("a way back").version, OLD);

    // The program that runs is named with the letter of its drive in the other case: it is the same build.
    let text = running.to_string_lossy().into_owned();
    let (drive, rest) = text.split_at(1);
    let other_case = if drive.chars().all(|letter| letter.is_ascii_uppercase()) { drive.to_ascii_lowercase() } else { drive.to_ascii_uppercase() };
    let flipped = format!("{other_case}{rest}");
    assert_ne!(flipped, text, "the scratch folder is on a drive that has a letter: {text}");
    assert_eq!(way_back(&w, Path::new(&flipped)).expect("the same program").version, OLD);

    let why = |w: &World, running: &Path| way_back(w, running).err().unwrap_or_default();
    // A start of a build that the pointer does not name.
    let other = world("back-win-other", OLD, Some(NEW));
    assert!(why(&other, &other.install.exe(NEW).unwrap()).contains("not the build that is current"));
    // No earlier build is kept, or the one that is kept is this one.
    let none = world("back-win-none", NEW, None);
    assert!(why(&none, &none.install.exe(NEW).unwrap()).contains("no earlier build"));
    let same = world("back-win-same", NEW, Some(NEW));
    assert!(why(&same, &same.install.exe(NEW).unwrap()).contains("no earlier build"), "going back to this very build is no way back");
    // The earlier build has no program.
    let gone = world("back-win-gone", NEW, Some(OLD));
    std::fs::remove_file(gone.install.exe(OLD).unwrap()).unwrap();
    assert!(!why(&gone, &gone.install.exe(NEW).unwrap()).is_empty());
    // A program that is in none of the folders of the builds.
    let elsewhere = world("back-win-elsewhere", NEW, Some(OLD));
    let stray = elsewhere.install.root().join("elsewhere").join(win_install::EXE);
    std::fs::create_dir_all(stray.parent().unwrap()).unwrap();
    std::fs::write(&stray, b"a program").unwrap();
    assert!(!why(&elsewhere, &stray).is_empty());
    // The program in the folder of the earlier build says it is another build.
    let liar = world("back-win-says", NEW, Some(OLD));
    let says_another = find_folders(&liar.install, &liar.install.exe(NEW).unwrap(), &facts_of(NEW), &|_: &Path| Ok(line("0.1.0-alpha.12")));
    assert!(says_another.is_err());
}

#[test]
fn going_back_makes_the_earlier_build_current_keeps_both_folders_and_starts_the_small_program_once() {
    let w = world("back-win-go", NEW, Some(OLD));
    let back = way_back(&w, &w.install.exe(NEW).unwrap()).expect("a way back");
    let started = Cell::new(0);
    let start = |install: &Install| {
        assert_eq!(install.current().as_deref(), Some(OLD), "the pointer is written before the build is started");
        started.set(started.get() + 1);
        Ok(())
    };
    go_with(&back, &|_: &Path| panic!("a Windows opens no app"), &start).expect("gone back");
    assert_eq!(both(&w), named(OLD, NEW), "going back twice is going forward");
    assert!(w.install.exe(NEW).unwrap().is_file() && w.install.exe(OLD).unwrap().is_file(), "no folder is touched");
    assert_eq!(started.get(), 1);
}

#[test]
fn where_the_earlier_build_cannot_be_started_the_pointers_are_as_they_were_byte_for_byte() {
    let w = world("back-win-start", NEW, Some(OLD));
    let before = on_disk(&w);
    let back = way_back(&w, &w.install.exe(NEW).unwrap()).expect("a way back");
    let why = go_with(&back, &|_: &Path| Ok(()), &|_: &Install| Err("cursio-launch.exe is not beside the builds".to_string())).expect_err("not started");
    assert!(why.contains("cursio-launch.exe is not beside the builds") && why.contains("earlier version was not started"), "{why}");
    assert_eq!(on_disk(&w), before, "nothing is left changed behind a card that says it was not");
}

#[test]
fn where_a_pointer_cannot_be_written_going_back_changes_nothing_or_leaves_the_earlier_build_current() {
    let w = world("back-win-held", NEW, Some(OLD));
    let before = on_disk(&w);
    let back = way_back(&w, &w.install.exe(NEW).unwrap()).expect("a way back");
    let started = Cell::new(0);
    let start = |_: &Install| {
        started.set(started.get() + 1);
        Ok(())
    };

    // A folder where the pointer should be, and a pointer that another program holds: the first write is refused, and the second is not made, so that nothing changes and nothing is started.
    let held_current = held(&w.install.root().join(win_install::CURRENT));
    let why = go_with(&back, &|_: &Path| Ok(()), &start).expect_err("not written");
    assert!(why.contains("could not be made current") && why.contains("another program holds it"), "{why}");
    assert_eq!((on_disk(&w), started.get()), (before.clone(), 0));
    drop(held_current);

    // The way forward that could not be noted: the earlier build is current and is started, and the build that was left is not named by `previous`. The earlier build then finds no earlier build to offer,
    // and the next update makes the pointers whole.
    let held_previous = held(&w.install.root().join(win_install::PREVIOUS));
    go_with(&back, &|_: &Path| Ok(()), &start).expect("the earlier version is current all the same");
    assert_eq!((both(&w), started.get()), (named(OLD, OLD), 1));
    let found = find_folders(&w.install, &w.install.exe(OLD).unwrap(), &Facts { ours: Formats { version: OLD.to_string(), wire: 7, layout: Some(1) }, layout: Layout::Absent, held: Held::Nothing }, &ask);
    assert!(found.err().is_some_and(|why| why.contains("no earlier build")));
    drop(held_previous);
    begin_restart(&w.install, NEW).unwrap();
    assert_eq!(both(&w), named(NEW, OLD));
}

#[test]
fn a_blocked_update_a_way_back_that_was_made_and_a_retry_are_told_apart_by_what_each_leaves() {
    let w = world("back-win-cycle", OLD, None);
    let (tried, launches) = (w.data.join("update-tried"), w.data.join("launches"));
    let before = on_disk(&w);

    // An update that is blocked at its pointer: the build that runs stays current, no way back is written for a change that did not happen, and nothing says that a restart was begun or that a start was counted.
    let hold = held(&w.install.root().join(win_install::CURRENT));
    assert!(begin_restart(&w.install, NEW).is_err());
    drop(hold);
    assert_eq!(on_disk(&w), before);
    assert_eq!(update_tried::read_at(&tried), None);
    assert_eq!(launch_record::read_at(&launches), launch_record::Record::default());

    // The same update, not blocked: the new build is current and the old one is what going back goes to. The window notes the version that it begins, and the new build never gets to a window that works: its
    // starts are counted, and the third offers the way out.
    begin_restart(&w.install, NEW).unwrap();
    assert_eq!(both(&w), named(NEW, OLD));
    update_tried::mark_at(&tried, NEW);
    for pid in [101, 102] {
        assert!(matches!(crate::testkit::launch_record::begin_at(&launches, NEW, pid, |_| false), Begin::Normal));
    }
    assert!(matches!(crate::testkit::launch_record::begin_at(&launches, NEW, 103, |_| false), Begin::Offer(Offer { failed: 2 })));

    // The way back is taken: the build before is current and the one that never worked is what going back goes to. The note of the version stays, so that the build before does not begin the same restart again
    // by itself, and a newer version is another version.
    let back = way_back(&w, &w.install.exe(NEW).unwrap()).expect("a way back to the build before");
    go_with(&back, &|_: &Path| panic!("a Windows opens no app"), &|_: &Install| Ok(())).unwrap();
    assert_eq!(both(&w), named(OLD, NEW));
    let noted = update_tried::read_at(&tried);
    assert_eq!(noted.as_deref(), Some(NEW));
    assert!(update_tried::blocks(noted.as_deref(), NEW) && !update_tried::blocks(noted.as_deref(), "0.1.0-alpha.15"));
    // The build before has a window that works: that is its own record, and the note of the other version is not taken out by it.
    assert!(matches!(crate::testkit::launch_record::begin_at(&launches, OLD, 201, |_| false), Begin::Normal));
    launch_record::healthy_at(&launches, OLD);
    update_tried::reached_at(&tried, OLD);
    assert_eq!(update_tried::read_at(&tried).as_deref(), Some(NEW));
    assert_eq!(launch_record::read_at(&launches).healthy.as_deref(), Some(launch_record::token(OLD).as_str()));

    // The person presses the update again: the same version is made current once more, and what going back goes to is the build that worked, not a build that was never started.
    begin_restart(&w.install, NEW).unwrap();
    assert_eq!(both(&w), named(NEW, OLD));
    update_tried::mark_at(&tried, NEW);
    assert!(matches!(crate::testkit::launch_record::begin_at(&launches, NEW, 301, |_| false), Begin::Normal));
    launch_record::healthy_at(&launches, NEW);
    update_tried::reached_at(&tried, NEW);
    assert_eq!(update_tried::read_at(&tried), None, "a window of the new build has worked, and the note is out");
    assert_eq!(launch_record::read_at(&launches).healthy.as_deref(), Some(launch_record::token(NEW).as_str()));
}
