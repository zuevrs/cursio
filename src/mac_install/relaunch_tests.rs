//! The last step of the update of a Mac (`relaunch`): a detached `sh` waits for the window to end, opens the new app, and puts the old one back when the new one does not take the marker away. The helper is the
//! real `/bin/sh` running the real script; `open` is a stand-in that the test writes (it logs, and either does what a new build does at its start, or does nothing, or fails). Nothing here opens an app, and the
//! window that ends is a process of the test's own.

#![cfg(unix)]

use super::kit::sq;
use super::relaunch::{came_up, spawn, take_note};
use super::{Programs, Replaced, held_of, note_file, pending_file, previous_of, staged};
use crate::testkit::scratch::fresh;
use crate::testkit::stage::executable;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const VERSION: &str = "0.1.0-alpha.5";
const PUT_BACK: &str = "the new build did not start, so the old one was put back";

/// What the stand-in `open` does when it is asked to open an app.
#[derive(Clone, Copy, PartialEq)]
enum Open {
    /// What a new build does at its start: it takes the marker away.
    CameUp,
    /// The app is opened and says nothing: no marker is taken away.
    Silent,
    /// The system cannot open the app.
    Fails,
}

struct World {
    base: PathBuf,
    root: PathBuf,
    app: PathBuf,
    replaced: Replaced,
    log: PathBuf,
}

/// The state that `replace` leaves: the new app in the place (its file says `new`), the old one in the way back (`old`). Every place has a space and a quote in it.
fn world(name: &str) -> World {
    let base = fresh(name);
    let app = base.join("Mac's Apps").join("Cursio's.app");
    let root = base.join("Data folder's");
    let backup = previous_of(&root, &app).unwrap();
    for (place, who) in [(&app, "new"), (&backup, "old")] {
        let contents = place.join("Contents");
        std::fs::create_dir_all(contents.join("MacOS")).unwrap();
        std::fs::write(contents.join("Info.plist"), "<plist><dict/></plist>").unwrap();
        std::fs::write(contents.join("MacOS/cursio"), who).unwrap();
        std::fs::write(place.join("Contents").join("who"), who).unwrap();
    }
    let log = base.join("log.txt");
    World { base, root, app, replaced: Replaced { previous: backup }, log }
}

fn who(app: &Path) -> String {
    std::fs::read_to_string(app.join("Contents").join("who")).unwrap_or_else(|_| "gone".to_string())
}

impl World {
    fn open(&self, how: Open, file: &str) -> PathBuf {
        let (log, pending) = (sq(&self.log), sq(&pending_file(&self.root)));
        let tail = match how {
            Open::CameUp => format!("rm -f {pending}"),
            Open::Silent => "true".to_string(),
            Open::Fails => "exit 1".to_string(),
        };
        executable(&self.base.join(file), format!("#!/bin/sh\necho \"open $*\" >> {log}\n{tail}\n"))
    }

    fn programs(&self, how: Open) -> Programs {
        Programs {
            hdiutil: self.base.join("no-hdiutil"),
            ditto: self.base.join("no-ditto"),
            open: self.open(how, "open"),
            sh: PathBuf::from("/bin/sh"),
            detach_pause: Duration::from_millis(1),
        }
    }

    fn lines(&self) -> Vec<String> {
        std::fs::read_to_string(&self.log).unwrap_or_default().lines().map(str::to_string).collect()
    }

    /// Waits for the log to have `count` lines, as long as a slow Mac needs, and gives them.
    fn wait_for_lines(&self, count: usize) -> Vec<String> {
        let until = Instant::now() + Duration::from_secs(60);
        while self.lines().len() < count && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        self.lines()
    }

    fn note(&self) -> Option<String> {
        std::fs::read_to_string(note_file(&self.root)).ok()
    }
}

/// The number of a process that has ended, as a window that has quit leaves it.
fn ended() -> u32 {
    let mut child = std::process::Command::new("/usr/bin/true").spawn().expect("a program that ends");
    let pid = child.id();
    child.wait().unwrap();
    pid
}

#[test]
fn a_new_build_that_takes_the_marker_away_is_opened_once_and_the_old_one_stays_where_it_was_kept() {
    let world = world("mac-relaunch-up");
    let programs = world.programs(Open::CameUp);
    spawn(&programs, ended(), &world.root, &world.app, VERSION, &world.replaced, 30).expect("the helper starts");
    let lines = world.wait_for_lines(1);
    assert_eq!(lines, [format!("open -n {}", world.app.display())], "the new app is opened by `open -n`, once");
    // The helper ends at once when the marker is gone: nothing is moved afterwards, however long it is left.
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_millis(1200));
    while Instant::now() < until {
        assert_eq!((who(&world.app), who(&world.replaced.previous)), ("new".to_string(), "old".to_string()));
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(world.lines().len(), 1);
    assert!(!pending_file(&world.root).exists());
    assert_eq!(world.note(), None, "no note of a start that did not come up");
}

#[test]
fn a_new_build_that_does_not_take_the_marker_away_is_replaced_by_the_old_one_and_the_note_says_so() {
    let world = world("mac-relaunch-silent");
    let programs = world.programs(Open::Silent);
    // A note of an earlier start is taken away when the next one begins.
    std::fs::create_dir_all(note_file(&world.root).parent().unwrap()).unwrap();
    std::fs::write(note_file(&world.root), "0.1.0-alpha.3\nan older note\n").unwrap();
    spawn(&programs, ended(), &world.root, &world.app, VERSION, &world.replaced, 1).expect("the helper starts");
    assert!(world.note().is_none() || world.note().is_some_and(|text| !text.contains("an older note")), "the note of an earlier start is gone when a start begins");
    let lines = world.wait_for_lines(2);
    assert_eq!(lines, [format!("open -n {0}", world.app.display()), format!("open -n {0}", world.app.display())], "the new app, and then the old one in its place");
    assert_eq!((who(&world.app), who(&staged(&world.root, &world.app, VERSION).unwrap())), ("old".to_string(), "new".to_string()), "the old app is back, the new one is in its stage");
    assert_eq!(world.note(), Some(format!("{VERSION}\n{PUT_BACK}\n{}\n", super::relaunch::build_id(&world.app).unwrap())));
    assert!(!pending_file(&world.root).exists(), "the marker does not outlive the start");
    assert!(!world.replaced.previous.exists(), "the way back is the app again, and is no longer a way back");
}

/// The state that `replace` leaves when the exchange could not move the old app into `previous`: the old app is at the stage, where the new one went back to.
fn world_with_the_old_app_at_the_stage(name: &str) -> World {
    let mut world = world(name);
    let stage = staged(&world.root, &world.app, VERSION).unwrap();
    std::fs::create_dir_all(stage.parent().unwrap()).unwrap();
    std::fs::rename(&world.replaced.previous, &stage).unwrap();
    world.replaced = Replaced { previous: stage };
    world
}

#[test]
fn a_new_build_that_does_not_come_up_changes_places_with_the_old_app_that_waits_at_the_stage_and_is_not_put_inside_it() {
    let world = world_with_the_old_app_at_the_stage("mac-relaunch-at-stage");
    let (programs, stage) = (world.programs(Open::Silent), world.replaced.previous.clone());
    spawn(&programs, ended(), &world.root, &world.app, VERSION, &world.replaced, 1).expect("the helper starts");
    world.wait_for_lines(2);
    assert_eq!((who(&world.app), who(&stage)), ("old".to_string(), "new".to_string()), "the old app is back, the new one is at its stage");
    for app in [&world.app, &stage] {
        assert!(!app.join(app.file_name().unwrap()).exists(), "no app is inside the other: {}", app.display());
    }
    assert!(!stage.with_file_name(format!("{}.moving", stage.file_name().unwrap().to_string_lossy())).exists(), "the name that was free for the change is free again");
    assert_eq!(world.note(), Some(format!("{VERSION}\n{PUT_BACK}\n{}\n", super::relaunch::build_id(&world.app).unwrap())));
}

#[test]
fn an_app_that_cannot_be_opened_is_the_same_failure_and_the_old_one_is_opened_in_its_place() {
    let world = world("mac-relaunch-fails");
    let programs = world.programs(Open::Fails);
    spawn(&programs, ended(), &world.root, &world.app, VERSION, &world.replaced, 30).expect("the helper starts");
    let lines = world.wait_for_lines(2);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(who(&world.app), "old", "no wait for a marker that cannot come: the old app is back at once");
    assert_eq!(world.note(), Some(format!("{VERSION}\n{PUT_BACK}\n{}\n", super::relaunch::build_id(&world.app).unwrap())));
}

#[test]
fn the_helper_waits_for_the_window_to_end_and_opens_nothing_before() {
    let world = world("mac-relaunch-waits");
    let programs = world.programs(Open::CameUp);
    let mut window = std::process::Command::new("/bin/sleep").arg("60").spawn().expect("a process that stands for the window");
    spawn(&programs, window.id(), &world.root, &world.app, VERSION, &world.replaced, 30).expect("the helper starts");
    assert!(pending_file(&world.root).exists(), "the marker is made before the helper starts: the new build is to take it away");
    std::thread::sleep(Duration::from_millis(1500));
    assert!(world.lines().is_empty(), "the app is not opened while the window runs: {:?}", world.lines());
    assert_eq!(who(&world.app), "new");
    window.kill().unwrap();
    window.wait().unwrap();
    let lines = world.wait_for_lines(1);
    assert_eq!(lines.len(), 1, "the app is opened when the window has ended");
}

#[test]
fn every_place_is_a_parameter_of_the_script_with_the_systems_own_path() {
    let world = world("mac-relaunch-args");
    let mut programs = world.programs(Open::Silent);
    let (arguments, path) = (world.base.join("arguments.bin"), world.base.join("path.txt"));
    // The stand-in for `sh` writes every word it was given, each ended by a NUL (the script is many lines), and then the PATH it was started with.
    programs.sh = executable(&world.base.join("sh"), format!("#!/bin/sh\nprintf '%s\\0' \"$@\" > {}\nprintf '%s' \"$PATH\" > {}\n", sq(&arguments), sq(&path)));
    spawn(&programs, 4242, &world.root, &world.app, VERSION, &world.replaced, 7).expect("the helper starts");
    let until = Instant::now() + Duration::from_secs(60);
    while !std::fs::read_to_string(&path).is_ok_and(|text| !text.is_empty()) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    let bytes = std::fs::read(&arguments).unwrap();
    let mut words: Vec<String> = bytes.split(|byte| *byte == 0).map(|word| String::from_utf8_lossy(word).into_owned()).collect();
    assert_eq!(words.pop().as_deref(), Some(""), "every word ends with a NUL");
    let aside = staged(&world.root, &world.app, VERSION).unwrap();
    assert_eq!(words[0], "-c");
    assert!(words[1].contains("kill -0 \"$pid\""), "the second word is the script");
    assert!(!words[1].contains(&world.app.display().to_string()) && !words[1].contains(VERSION), "no place and no version is spliced into the text of the script");
    let attempt = super::standing::identity_of(&pending_file(&world.root)).unwrap();
    assert_eq!(
        words[2..],
        [
            "cursio-restart".to_string(),
            "4242".to_string(),
            programs.open.display().to_string(),
            world.app.display().to_string(),
            pending_file(&world.root).display().to_string(),
            world.replaced.previous.display().to_string(),
            note_file(&world.root).display().to_string(),
            VERSION.to_string(),
            aside.display().to_string(),
            "7".to_string(),
            PUT_BACK.to_string(),
            super::relaunch::receipt(&world.app, VERSION).unwrap().trim_end().to_string(),
            super::relaunch::build_id(&world.replaced.previous).unwrap(),
            format!("{}:{}", attempt.0, attempt.1),
        ]
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "/usr/bin:/bin", "the helper runs with the system's own folders");
    assert!(aside.parent().unwrap().is_dir(), "the folder that the new app goes back to exists before the helper starts");
    assert_eq!(std::fs::read_to_string(pending_file(&world.root)).unwrap(), super::relaunch::receipt(&world.app, VERSION).unwrap());
}

#[test]
fn a_helper_that_cannot_be_started_leaves_no_marker_and_says_so_and_a_version_that_is_no_folder_starts_nothing() {
    let world = world("mac-relaunch-refused");
    let mut programs = world.programs(Open::CameUp);
    programs.sh = world.base.join("no-sh-here");
    let words = spawn(&programs, ended(), &world.root, &world.app, VERSION, &world.replaced, 30).unwrap_err();
    assert!(words.contains("sh") && !words.contains("os error"), "{words}");
    assert!(!pending_file(&world.root).exists(), "a marker that no helper waits for is never left");
    let programs = world.programs(Open::CameUp);
    for version in ["../x", "", "a/b"] {
        let words = spawn(&programs, ended(), &world.root, &world.app, version, &world.replaced, 30).unwrap_err();
        assert!(words.contains("not one that can be put in a folder"), "{version:?}: {words}");
        assert!(!pending_file(&world.root).exists());
    }
    assert!(world.lines().is_empty(), "nothing was opened");
    // A data folder that cannot hold the marker is said in words, and nothing is started.
    let blocker = world.base.join("a-file");
    std::fs::write(&blocker, b"not a folder").unwrap();
    let words = spawn(&programs, ended(), &blocker.join("data"), &world.app, VERSION, &world.replaced, 30).unwrap_err();
    assert!(!words.is_empty() && !words.contains("os error"), "{words}");
    assert!(world.lines().is_empty());
}

#[test]
fn a_build_takes_the_marker_that_names_it_and_leaves_one_that_names_another() {
    let world = world("mac-relaunch-came-up");
    let pending = pending_file(&world.root);
    std::fs::create_dir_all(pending.parent().unwrap()).unwrap();
    assert!(!came_up(&world.root, VERSION), "no marker is no start under way");
    std::fs::write(&pending, format!("{VERSION}\n")).unwrap();
    assert!(!came_up(&world.root, "0.1.0-alpha.4"), "a build that is not the one that was started says nothing for it");
    assert!(pending.exists());
    assert!(came_up(&world.root, VERSION));
    assert!(!pending.exists(), "the marker is what the helper waits to see gone");
    assert!(!came_up(&world.root, VERSION), "and it is said once");
    // Spaces and a Windows line end around the version are no difference; an empty marker and one that names nothing are none.
    std::fs::write(&pending, format!("  {VERSION}\r\n")).unwrap();
    assert!(came_up(&world.root, VERSION));
    std::fs::write(&pending, "").unwrap();
    assert!(!came_up(&world.root, VERSION));
    std::fs::write(&pending, "\n\n").unwrap();
    assert!(!came_up(&world.root, ""));
}

#[test]
fn the_note_of_a_start_that_did_not_come_up_is_read_once_and_only_if_it_is_one() {
    let world = world("mac-relaunch-note");
    let note = note_file(&world.root);
    std::fs::create_dir_all(note.parent().unwrap()).unwrap();
    assert_eq!(take_note(&world.root), None, "no note");
    std::fs::write(&note, format!("{VERSION}\n{PUT_BACK}\n")).unwrap();
    assert_eq!(take_note(&world.root), Some((VERSION.to_string(), PUT_BACK.to_string())));
    assert!(!note.exists(), "the note is told once");
    assert_eq!(take_note(&world.root), None);
    // What is not a note is none, and is taken away all the same, so that it does not stand for ever.
    for bad in ["", "no second line", "../x\nwords\n", "0.1.0-alpha.5\n\n", "0.1.0-alpha.5\n   \n", "a/b\nwords"] {
        std::fs::write(&note, bad).unwrap();
        assert_eq!(take_note(&world.root), None, "{bad:?}");
        assert!(!note.exists(), "{bad:?}");
    }
    // The words are cut to a length that a card can hold, between whole letters, and a note larger than the most that is read is not read past it.
    std::fs::write(&note, format!("{VERSION}\n{}\n", "я".repeat(900))).unwrap();
    let (_, words) = take_note(&world.root).expect("a note");
    assert_eq!(words.chars().count(), 300);
    std::fs::write(&note, format!("{VERSION}\n{}\n", "x".repeat(100_000))).unwrap();
    let (_, words) = take_note(&world.root).expect("a long note");
    assert!(words.chars().count() <= 300);
}

/// What `replace_keeping` puts aside, beside the copy of `VERSION`: the way back of the update before this one (its file says `older`).
fn put_aside_in(world: &World) -> PathBuf {
    let held = held_of(&world.root, VERSION).unwrap();
    std::fs::create_dir_all(held.join("Cursio's.app").join("Contents")).unwrap();
    std::fs::write(held.join("Cursio's.app").join("Contents").join("who"), "older").unwrap();
    held
}

#[test]
fn a_build_that_comes_up_lets_go_of_what_its_update_put_aside_and_a_build_that_is_another_does_not() {
    let world = world("mac-relaunch-let-go");
    let held = put_aside_in(&world);
    let pending = pending_file(&world.root);
    std::fs::create_dir_all(pending.parent().unwrap()).unwrap();
    std::fs::write(&pending, format!("{VERSION}\n")).unwrap();
    assert!(!came_up(&world.root, "0.1.0-alpha.4"));
    assert!(held.is_dir(), "a build that is not the one that was started lets go of nothing");
    assert!(came_up(&world.root, VERSION));
    assert!(!held.exists(), "the update stands, and the way back of the one before it is no longer wanted");
    assert_eq!((who(&world.app), who(&world.replaced.previous)), ("new".to_string(), "old".to_string()), "the app that ran is the way back");
}

#[test]
fn the_note_of_a_start_that_did_not_come_up_gives_back_the_way_back_that_the_update_put_aside() {
    let world = world("mac-relaunch-note-aside");
    let held = put_aside_in(&world);
    let note = note_file(&world.root);
    std::fs::create_dir_all(note.parent().unwrap()).unwrap();
    std::fs::write(&note, format!("{VERSION}\n{PUT_BACK}\n")).unwrap();
    // The helper has put the old app back in its place, so the way back that it was in is empty.
    std::fs::remove_dir_all(&world.replaced.previous).unwrap();
    assert_eq!(take_note(&world.root), Some((VERSION.to_string(), PUT_BACK.to_string())));
    assert_eq!(who(&world.replaced.previous), "older", "the way back that the update before kept stands again");
    assert!(!held.exists());
    assert_eq!(take_note(&world.root), None, "and it is told once");
    assert_eq!(who(&world.replaced.previous), "older");
}

#[test]
fn a_way_back_that_stands_is_not_replaced_by_what_was_put_aside_when_the_note_is_read() {
    let world = world("mac-relaunch-note-stands");
    put_aside_in(&world);
    let note = note_file(&world.root);
    std::fs::create_dir_all(note.parent().unwrap()).unwrap();
    std::fs::write(&note, format!("{VERSION}\n{PUT_BACK}\n")).unwrap();
    assert_eq!(take_note(&world.root), Some((VERSION.to_string(), PUT_BACK.to_string())));
    assert_eq!(who(&world.replaced.previous), "old", "the app that stands in the way back is kept as it is");
}

#[test]
fn a_note_that_is_not_one_gives_nothing_back_and_the_way_back_that_was_put_aside_waits() {
    let world = world("mac-relaunch-note-not-one");
    let held = put_aside_in(&world);
    std::fs::remove_dir_all(&world.replaced.previous).unwrap();
    std::fs::create_dir_all(note_file(&world.root).parent().unwrap()).unwrap();
    std::fs::write(note_file(&world.root), "../x\nwords\n").unwrap();
    assert_eq!(take_note(&world.root), None);
    assert!(held.is_dir());
    assert_eq!(who(&world.replaced.previous), "gone");
}

#[test]
fn a_new_build_that_does_not_come_up_leaves_the_old_app_with_the_way_back_of_the_update_before_it() {
    // The real helper puts the old app back; the window that comes up reads the note and the way back that the update put aside stands again.
    let world = world("mac-relaunch-silent-aside");
    let held = put_aside_in(&world);
    let programs = world.programs(Open::Silent);
    spawn(&programs, ended(), &world.root, &world.app, VERSION, &world.replaced, 1).expect("the helper starts");
    world.wait_for_lines(2);
    assert_eq!(who(&world.app), "old", "the old app is back in its place");
    assert!(held.is_dir(), "what the update put aside waits until the old app reads the note");
    assert_eq!(super::relaunch::note_for(&world.root, || Some(world.app.clone())), Some((VERSION.to_string(), PUT_BACK.to_string())));
    assert_eq!(who(&world.replaced.previous), "older", "the way back that the update before kept is the way back of the old app again");
    assert_eq!(who(&staged(&world.root, &world.app, VERSION).unwrap()), "new", "the new build waits in its stage");
    assert!(!held.exists());
}

#[cfg(unix)]
#[test]
fn the_next_attempt_at_the_same_release_keeps_its_own_marker() {
    let world = world("mac-start-next-attempt");
    let pending = pending_file(&world.root);
    let sibling = world.base.join("Elsewhere.app");
    std::fs::create_dir(&sibling).unwrap();
    let marker = super::relaunch::receipt(&world.app, VERSION).unwrap();
    std::fs::write(&pending, &marker).unwrap();
    let first = world.base.join("first");
    assert!(!super::relaunch::acknowledge(&world.root, VERSION, || {
        std::fs::rename(&pending, &first).unwrap();
        std::fs::write(&pending, &marker).unwrap();
        Some(world.app.clone())
    }));
    assert_eq!(std::fs::read_to_string(&pending).unwrap(), marker);
    assert!(!super::relaunch::acknowledge(&world.root, VERSION, || Some(sibling)));
    assert!(super::relaunch::acknowledge(&world.root, VERSION, || Some(world.app.clone())));
    assert!(first.is_file());
    assert_eq!(who(&world.replaced.previous), "old");
}

#[test]
fn a_moved_build_cannot_confirm_the_original_slot_and_a_later_launch_can_retry() {
    let world = world("mac-relaunch-offline");
    let held = put_aside_in(&world);
    let pending = pending_file(&world.root);
    let receipt = super::relaunch::receipt(&world.app, VERSION).unwrap();
    std::fs::write(&pending, &receipt).unwrap();
    let moved = world.app.with_file_name("Another name.app");
    std::fs::rename(&world.app, &moved).unwrap();
    let confirm = |path: &Path| super::relaunch::acknowledge(&world.root, VERSION, || Some(path.to_owned()));
    assert!(!confirm(&moved));
    std::fs::create_dir(&world.app).unwrap();
    assert!(!confirm(&world.app));
    assert_eq!(std::fs::read_to_string(&pending).unwrap(), receipt);
    assert!(held.exists());
    std::fs::remove_dir(&world.app).unwrap();
    std::fs::rename(&moved, &world.app).unwrap();
    assert!(confirm(&world.app));
    assert!(!confirm(&world.app));
    assert!(!held.exists());
}

#[test]
fn only_the_restored_copy_collects_the_rollback_note() {
    let world = world("mac-relaunch-owner");
    let programs = world.programs(Open::Fails);
    spawn(&programs, ended(), &world.root, &world.app, VERSION, &world.replaced, 0).unwrap();
    world.wait_for_lines(2);
    let other = staged(&world.root, &world.app, VERSION).unwrap();
    assert_eq!(super::relaunch::note_for(&world.root, || Some(other)), None);
    assert!(world.note().is_some());
    let read = || super::relaunch::note_for(&world.root, || Some(world.app.clone()));
    assert_eq!(read().unwrap().0, VERSION);
    assert_eq!(read(), None);
}

#[test]
fn the_wrong_copy_cannot_cancel_timeout_and_the_next_try_can_confirm() {
    let world = world("mac-relaunch-offline-retry");
    let sibling = world.base.join("Elsewhere").join(world.app.file_name().unwrap());
    std::fs::create_dir_all(&sibling).unwrap();
    let pending = pending_file(&world.root);
    let programs = world.programs(Open::Silent);
    let confirm = |path: &Path| super::relaunch::acknowledge(&world.root, VERSION, || Some(path.to_owned()));
    let aside = staged(&world.root, &world.app, VERSION).unwrap();

    spawn(&programs, ended(), &world.root, &world.app, VERSION, &world.replaced, 1).unwrap();
    world.wait_for_lines(1);
    assert!(!confirm(&sibling));
    world.wait_for_lines(2);
    assert_eq!(who(&world.app), "old");
    assert_eq!(who(&aside), "new");
    assert!(!pending.exists());

    // Simulate the next exchange. The first helper must have relinquished the stage.
    std::fs::rename(&world.app, &world.replaced.previous).unwrap();
    std::fs::rename(&aside, &world.app).unwrap();
    spawn(&programs, ended(), &world.root, &world.app, VERSION, &world.replaced, 10).unwrap();
    world.wait_for_lines(3);
    assert!(confirm(&world.app));
    assert!(!pending.exists());
    assert_eq!(who(&world.replaced.previous), "old");
    assert_eq!(world.note(), None);
}

#[test]
fn an_abandoned_receipt_allows_a_fresh_attempt_without_crediting_the_sibling() {
    let world = world("mac-relaunch-abandoned");
    let pending = pending_file(&world.root);
    let sibling = world.base.join("Secondary.app");
    std::fs::rename(&world.app, &sibling).unwrap();
    let earlier = super::relaunch::receipt(&sibling, VERSION).unwrap();
    std::fs::write(&pending, earlier).unwrap();
    std::fs::rename(&sibling, &world.app).unwrap();
    assert!(!super::relaunch::acknowledge(&world.root, VERSION, || Some(world.app.clone())));
    assert!(super::available(&world.root).is_err());
    let abandoned = std::time::SystemTime::now() - Duration::from_secs(3600);
    std::fs::File::options().write(true).open(&pending).unwrap().set_modified(abandoned).unwrap();
    let programs = world.programs(Open::Silent);
    spawn(&programs, ended(), &world.root, &world.app, VERSION, &world.replaced, 10).unwrap();
    world.wait_for_lines(1);
    assert!(super::relaunch::acknowledge(&world.root, VERSION, || Some(world.app.clone())));
    assert_eq!(who(&world.app), "new");
    assert_eq!(who(&world.replaced.previous), "old");
}

#[test]
fn only_the_entry_point_can_confirm_and_a_previous_helper_can_finish_its_update() {
    let world = world("mac-start-entry-point");
    let pending = pending_file(&world.root);
    let contents = world.app.join("Contents");
    let main = contents.join("MacOS/cursio");
    let tool = contents.join("MacOS/other");
    std::fs::hard_link(&main, &tool).unwrap();
    let marker = super::relaunch::receipt(&world.app, VERSION).unwrap();
    std::fs::write(&pending, &marker).unwrap();
    let confirm = |path: &Path| super::relaunch::acknowledge(&world.root, VERSION, || super::running::launch_bundle(path));
    assert!(!confirm(&tool));
    let info = contents.join("Info.plist");
    std::fs::rename(&info, world.base.join("saved.plist")).unwrap();
    std::fs::copy(world.base.join("saved.plist"), &info).unwrap();
    assert!(!confirm(&main));
    assert_eq!(std::fs::read_to_string(&pending).unwrap(), marker);

    // Recreate the previous release's wire format independently of the reader.
    use std::os::unix::fs::MetadataExt as _;
    let meta = main.metadata().unwrap();
    let executable = format!("{}:{}:{}:{}", meta.dev(), meta.ino(), meta.len(), meta.mtime());
    let receipt = super::relaunch::receipt(&world.app, VERSION).unwrap();
    let mut fields: Vec<_> = receipt.trim_end().split('\t').collect();
    fields[3] = &executable;
    std::fs::write(&pending, format!("{}\n", fields.join("\t"))).unwrap();
    assert!(!confirm(&tool));
    let detached = world.base.join("program");
    std::fs::rename(&main, &detached).unwrap();
    std::os::unix::fs::symlink(&detached, &main).unwrap();
    assert!(super::running::launch_bundle(&main).is_none());
    std::fs::remove_file(&main).unwrap();
    std::fs::rename(detached, &main).unwrap();
    assert!(confirm(&main));
    assert!(!pending.exists());
}
