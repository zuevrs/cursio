//! The replacement of the app (`swap::replace` and `undo`): the new app takes the place of the old one, the old one is kept for a way back and never deleted, and every rename that fails halfway leaves a
//! working app where the old one was, or says where the old one is. The operations are the ones of the system, and the ones of the test where it makes a rename fail at the step it chooses (a function that
//! counts its own calls, because the operations are plain functions). The apps are folders with one file that says which build it is, in places that have a space and a quote in their names.

use super::swap::{Ops, Replaced, cannot_exchange, replace, replace_keeping_with, replace_with, undo, undo_with};
use super::{held_of, previous_dir, previous_of, staged};
use crate::testkit::scratch::{fresh, names_in};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

const VERSION: &str = "0.1.0-alpha.5";

struct World {
    root: PathBuf,
    app: PathBuf,
}

/// The app that runs (its file says `old`), and the copy of the new build in the stage (its file says `new`).
fn world(name: &str) -> World {
    let base = fresh(name);
    let app = base.join("Mac's Apps").join("Cursio's.app");
    let root = base.join("Data folder");
    std::fs::create_dir_all(app.join("Contents")).unwrap();
    std::fs::write(app.join("Contents").join("who"), "old").unwrap();
    let copy = staged(&root, &app, VERSION).unwrap();
    std::fs::create_dir_all(copy.join("Contents")).unwrap();
    std::fs::write(copy.join("Contents").join("who"), "new").unwrap();
    World { root, app }
}

/// Which build an app is, from its file; `gone` where there is no app there.
fn who(app: &Path) -> String {
    std::fs::read_to_string(app.join("Contents").join("who")).unwrap_or_else(|_| "gone".to_string())
}

impl World {
    fn stage(&self) -> PathBuf {
        staged(&self.root, &self.app, VERSION).unwrap()
    }

    fn backup(&self) -> PathBuf {
        previous_of(&self.root, &self.app).unwrap()
    }
}

fn unsupported(_: &Path, _: &Path) -> io::Result<()> {
    Err(io::Error::from(io::ErrorKind::Unsupported))
}

fn refused(_: &Path, _: &Path) -> io::Result<()> {
    Err(io::Error::from(io::ErrorKind::PermissionDenied))
}

fn renamed(a: &Path, b: &Path) -> io::Result<()> {
    std::fs::rename(a, b)
}

/// An exchange that is made of three renames through a name that is free, so that a test can have an exchange on a system that has none.
fn swapped(a: &Path, b: &Path) -> io::Result<()> {
    let aside = a.with_extension("swap-aside");
    std::fs::rename(a, &aside)?;
    std::fs::rename(b, a)?;
    std::fs::rename(&aside, b)
}

static FIRST: AtomicUsize = AtomicUsize::new(0);
static SECOND: AtomicUsize = AtomicUsize::new(0);
static SECOND_AND_THIRD: AtomicUsize = AtomicUsize::new(0);
static UNDO_SECOND: AtomicUsize = AtomicUsize::new(0);

fn fail_on(count: &AtomicUsize, fails: &[usize], a: &Path, b: &Path) -> io::Result<()> {
    if fails.contains(&count.fetch_add(1, Ordering::SeqCst)) { Err(io::Error::from(io::ErrorKind::PermissionDenied)) } else { std::fs::rename(a, b) }
}

fn first_fails(a: &Path, b: &Path) -> io::Result<()> {
    fail_on(&FIRST, &[0], a, b)
}

fn second_fails(a: &Path, b: &Path) -> io::Result<()> {
    fail_on(&SECOND, &[1], a, b)
}

fn second_and_third_fail(a: &Path, b: &Path) -> io::Result<()> {
    fail_on(&SECOND_AND_THIRD, &[1, 2], a, b)
}

fn undo_second_fails(a: &Path, b: &Path) -> io::Result<()> {
    fail_on(&UNDO_SECOND, &[1], a, b)
}

fn by_renames() -> Ops {
    Ops { exchange: unsupported, rename: renamed }
}

#[test]
fn the_new_app_takes_the_place_of_the_old_one_which_is_kept_for_a_way_back() {
    let world = world("mac-swap-system");
    let replaced = replace(&world.root, &world.app, VERSION).expect("replaced");
    assert_eq!(replaced, Replaced { previous: world.backup() });
    assert_eq!(replaced.previous, previous_dir(&world.root).join("Cursio's.app"));
    assert_eq!((who(&world.app), who(&replaced.previous)), ("new".to_string(), "old".to_string()), "the new build is in the place and the old one is kept, not deleted");
    assert!(names_in(world.stage().parent().unwrap()).is_empty(), "the stage holds no copy now: it is the app");
}

#[test]
fn the_same_by_two_renames_where_the_disk_cannot_exchange() {
    let world = world("mac-swap-renames");
    let replaced = replace_with(&by_renames(), &world.root, &world.app, VERSION).expect("replaced");
    assert_eq!(replaced.previous, world.backup());
    assert_eq!((who(&world.app), who(&replaced.previous)), ("new".to_string(), "old".to_string()));
    assert!(names_in(world.stage().parent().unwrap()).is_empty());
}

#[test]
fn the_same_by_an_exchange_when_it_works_and_the_old_app_is_moved_to_the_way_back_afterwards() {
    let world = world("mac-swap-exchange");
    let ops = Ops { exchange: swapped, rename: renamed };
    let replaced = replace_with(&ops, &world.root, &world.app, VERSION).expect("replaced");
    assert_eq!((who(&world.app), who(&replaced.previous)), ("new".to_string(), "old".to_string()));
    assert_eq!(replaced.previous, world.backup());
    // Where the old app cannot be moved after the exchange it stays where the exchange left it, which is a way back all the same, and the words that undo needs name it.
    let world = self::world("mac-swap-exchange-stays");
    let ops = Ops { exchange: swapped, rename: refused };
    let replaced = replace_with(&ops, &world.root, &world.app, VERSION).expect("the exchange was made");
    assert_eq!(replaced.previous, world.stage(), "the old app stays where the new one was");
    assert_eq!((who(&world.app), who(&replaced.previous)), ("new".to_string(), "old".to_string()));
    // And that is undone by one exchange, with nothing to move.
    undo_with(&ops, &world.root, &world.app, VERSION, &replaced).expect("undone");
    assert_eq!((who(&world.app), who(&world.stage())), ("old".to_string(), "new".to_string()));
}

#[test]
fn the_way_back_of_an_earlier_update_is_taken_away_when_the_next_one_comes() {
    let world = world("mac-swap-older");
    let older = world.backup();
    std::fs::create_dir_all(older.join("Contents")).unwrap();
    std::fs::write(older.join("Contents").join("who"), "older").unwrap();
    std::fs::write(previous_dir(&world.root).join("junk"), b"x").unwrap();
    replace_with(&by_renames(), &world.root, &world.app, VERSION).expect("replaced");
    assert_eq!(names_in(&previous_dir(&world.root)), ["Cursio's.app"], "one way back is kept, the newest");
    assert_eq!(who(&world.backup()), "old");
}

#[test]
fn files_beside_a_backup_survive_rotation_undo_and_retry_without_reusing_a_recovery() {
    let world = world_with_a_way_back("mac-backup-neighbours");
    let previous = previous_dir(&world.root);
    let sibling = previous.join("working copy");
    std::fs::create_dir(&sibling).unwrap();
    std::fs::write(sibling.join("draft"), b"unsaved").unwrap();
    let earlier = previous.with_file_name(".recovered-previous.1");
    std::fs::create_dir(&earlier).unwrap();
    let placed = replace_keeping_with(&Ops::system(), &world.root, &world.app, VERSION).unwrap();
    undo(&world.root, &world.app, VERSION, &placed).unwrap();
    assert_eq!(who(&world.backup()), "older");
    std::fs::write(previous.join("draft"), b"later").unwrap();
    replace(&world.root, &world.app, VERSION).unwrap();
    assert_eq!(who(&world.backup()), "old");
    assert!(names_in(&earlier).is_empty());
    assert_eq!(std::fs::read(previous.with_file_name(".recovered-previous.2").join("working copy/draft")).unwrap(), b"unsaved");
    assert_eq!(std::fs::read(previous.with_file_name(".recovered-previous.3").join("draft")).unwrap(), b"later");
}

#[test]
fn the_way_back_of_an_earlier_update_stays_when_the_system_refuses_the_exchange() {
    // The page says that the old app is kept "until the next update takes it away": an update that did not happen takes nothing away.
    let world = world("mac-swap-older-refused");
    let older = world.backup();
    std::fs::create_dir_all(older.join("Contents")).unwrap();
    std::fs::write(older.join("Contents").join("who"), "older").unwrap();
    replace_with(&Ops { exchange: refused, rename: renamed }, &world.root, &world.app, VERSION).unwrap_err();
    assert_eq!(who(&older), "older", "the way back that the update before kept is where it was");
    assert_eq!((who(&world.app), who(&world.stage())), ("old".to_string(), "new".to_string()), "and nothing else moved");
}

#[test]
fn an_exchange_that_the_system_refuses_changes_nothing_and_says_why() {
    let world = world("mac-swap-refused");
    let words = replace_with(&Ops { exchange: refused, rename: renamed }, &world.root, &world.app, VERSION).unwrap_err();
    assert!(words.contains("could not be put in place"), "{words}");
    assert!(!words.contains("os error") && !words.contains("PermissionDenied"), "{words}");
    assert_eq!((who(&world.app), who(&world.stage())), ("old".to_string(), "new".to_string()), "nothing moved");
    assert!(names_in(&previous_dir(&world.root)).is_empty());
}

#[test]
fn a_rename_that_fails_first_changes_nothing() {
    let world = world("mac-swap-first");
    let words = replace_with(&Ops { exchange: unsupported, rename: first_fails }, &world.root, &world.app, VERSION).unwrap_err();
    assert!(words.contains("could not be moved aside"), "{words}");
    assert_eq!((who(&world.app), who(&world.stage())), ("old".to_string(), "new".to_string()));
    assert!(names_in(&previous_dir(&world.root)).is_empty());
}

#[test]
fn a_rename_that_fails_second_puts_the_old_app_back_and_says_so() {
    let world = world("mac-swap-second");
    let words = replace_with(&Ops { exchange: unsupported, rename: second_fails }, &world.root, &world.app, VERSION).unwrap_err();
    assert!(words.contains("so the old one stays"), "{words}");
    assert_eq!((who(&world.app), who(&world.stage())), ("old".to_string(), "new".to_string()), "the old app is in its place and the copy is where it was");
    assert!(names_in(&previous_dir(&world.root)).is_empty(), "no app is left in the way back: it is in its place");
}

#[test]
fn a_put_back_that_fails_too_says_where_the_old_app_is() {
    let world = world("mac-swap-third");
    let words = replace_with(&Ops { exchange: unsupported, rename: second_and_third_fail }, &world.root, &world.app, VERSION).unwrap_err();
    assert!(words.contains("the old one is in") && words.contains(&world.backup().display().to_string()), "{words}");
    assert_eq!(who(&world.backup()), "old", "the old app is whole where the words say");
    assert_eq!(who(&world.stage()), "new", "the copy is where it was");
}

#[test]
fn a_copy_that_is_not_there_a_version_that_is_not_a_folder_and_an_app_with_no_name_move_nothing() {
    let world = world("mac-swap-absent");
    let older = world.backup();
    std::fs::create_dir_all(older.join("Contents")).unwrap();
    std::fs::write(older.join("Contents").join("who"), "older").unwrap();
    for version in ["0.1.0-alpha.6", "../x", "", "a/b"] {
        let words = replace_with(&by_renames(), &world.root, &world.app, version).unwrap_err();
        assert!(words.contains("not in its folder"), "{version:?}: {words}");
    }
    assert_eq!(who(&world.app), "old");
    assert_eq!(who(&older), "older", "the way back of the update before is kept until a copy is really about to be put in place");
    let words = replace_with(&by_renames(), &world.root, Path::new("/"), VERSION).unwrap_err();
    assert!(words.contains("not in its folder"), "{words}");
    // A copy that is a file and not a folder is no copy.
    let file = staged(&world.root, &world.app, "0.1.0-alpha.7").unwrap();
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, b"a file").unwrap();
    assert!(replace_with(&by_renames(), &world.root, &world.app, "0.1.0-alpha.7").is_err());
}

#[test]
fn the_old_app_is_put_back_and_the_new_one_into_its_stage_by_the_system_and_by_renames() {
    for (name, ops) in [("mac-swap-undo-system", Ops::system()), ("mac-swap-undo-renames", by_renames()), ("mac-swap-undo-exchange", Ops { exchange: swapped, rename: renamed })] {
        let world = world(name);
        let replaced = replace_with(&ops, &world.root, &world.app, VERSION).expect("replaced");
        assert_eq!(who(&world.app), "new", "{name}");
        undo_with(&ops, &world.root, &world.app, VERSION, &replaced).expect("undone");
        assert_eq!((who(&world.app), who(&world.stage())), ("old".to_string(), "new".to_string()), "{name}: the person has the app that ran, and the copy waits in its stage");
        assert!(names_in(&previous_dir(&world.root)).is_empty(), "{name}: nothing is left in the way back");
        // The copy that waits is the one that a press of `Restart to update` can use again.
        replace_with(&ops, &world.root, &world.app, VERSION).expect("replaced again");
        assert_eq!(who(&world.app), "new", "{name}");
    }
    // The public ones are the same with the system's operations.
    let world = world("mac-swap-undo-public");
    let replaced = replace(&world.root, &world.app, VERSION).expect("replaced");
    undo(&world.root, &world.app, VERSION, &replaced).expect("undone");
    assert_eq!((who(&world.app), who(&world.stage())), ("old".to_string(), "new".to_string()));
}

#[test]
fn a_restart_put_back_after_its_stage_was_swept_can_be_tried_again() {
    let world = world("mac-swap-swept");
    let replaced = replace(&world.root, &world.app, VERSION).unwrap();
    // The restart's last check can change its answer after the exchange, before the helper starts.
    std::fs::remove_dir(world.stage().parent().unwrap()).unwrap();
    undo(&world.root, &world.app, VERSION, &replaced).unwrap();
    assert_eq!(who(&world.app), "old");
    assert_eq!(who(&world.stage()), "new");
    assert!(!world.backup().exists());
    replace(&world.root, &world.app, VERSION).expect("retry");
    assert_eq!(who(&world.app), "new");
    assert_eq!(who(&world.backup()), "old");
}

#[test]
fn an_undo_that_fails_puts_the_new_app_back_in_the_place_and_says_where_the_old_one_is() {
    let world = world("mac-swap-undo-fails");
    let replaced = replace_with(&by_renames(), &world.root, &world.app, VERSION).expect("replaced");
    let words = undo_with(&Ops { exchange: unsupported, rename: undo_second_fails }, &world.root, &world.app, VERSION, &replaced).unwrap_err();
    assert!(words.contains("could not be put back") && words.contains(&replaced.previous.display().to_string()), "{words}");
    assert_eq!(who(&world.app), "new", "the place of the app is not left empty");
    assert_eq!(who(&replaced.previous), "old", "the old app is where the words say");
    // An undo whose version is no folder is refused in words.
    assert!(undo_with(&by_renames(), &world.root, &world.app, "../x", &replaced).is_err());
    // An undo whose operations all refuse says where the old app is, and moves nothing.
    let world = self::world("mac-swap-undo-refused");
    let replaced = replace_with(&by_renames(), &world.root, &world.app, VERSION).expect("replaced");
    let words = undo_with(&Ops { exchange: refused, rename: renamed }, &world.root, &world.app, VERSION, &replaced).unwrap_err();
    assert!(words.contains(&replaced.previous.display().to_string()), "{words}");
    assert_eq!((who(&world.app), who(&replaced.previous)), ("new".to_string(), "old".to_string()));
}

/// The world of an update that follows another: as `world`, and the way back that the update before kept (its file says `older`) is where it is kept.
fn world_with_a_way_back(name: &str) -> World {
    let world = world(name);
    let older = world.backup();
    std::fs::create_dir_all(older.join("Contents")).unwrap();
    std::fs::write(older.join("Contents").join("who"), "older").unwrap();
    world
}

static KEEPING_FIRST: AtomicUsize = AtomicUsize::new(0);
static KEEPING_SECOND: AtomicUsize = AtomicUsize::new(0);

fn keeping_first_fails(a: &Path, b: &Path) -> io::Result<()> {
    fail_on(&KEEPING_FIRST, &[0], a, b)
}

fn keeping_second_fails(a: &Path, b: &Path) -> io::Result<()> {
    fail_on(&KEEPING_SECOND, &[1], a, b)
}

#[test]
fn an_update_that_is_put_back_has_taken_nothing_away_the_way_back_of_the_update_before_stands_again() {
    for (name, ops) in [("mac-keep-system", Ops::system()), ("mac-keep-renames", by_renames()), ("mac-keep-exchange", Ops { exchange: swapped, rename: renamed })] {
        let world = world_with_a_way_back(name);
        let replaced = replace_keeping_with(&ops, &world.root, &world.app, VERSION).expect("replaced");
        // The way back is the app that ran, as it is for any update; the one before it is put aside and is not the way back while this update stands.
        assert_eq!((who(&world.app), who(&replaced.previous)), ("new".to_string(), "old".to_string()), "{name}");
        assert_eq!(names_in(&previous_dir(&world.root)), ["Cursio's.app"], "{name}: one way back is kept, the newest");
        assert!(held_of(&world.root, VERSION).unwrap().is_dir(), "{name}: the one before is put aside, not taken away");
        undo_with(&ops, &world.root, &world.app, VERSION, &replaced).expect("undone");
        assert_eq!((who(&world.app), who(&world.stage())), ("old".to_string(), "new".to_string()), "{name}");
        assert_eq!(names_in(&previous_dir(&world.root)), ["Cursio's.app"], "{name}");
        assert_eq!(who(&world.backup()), "older", "{name}: the way back that the update before kept stands again, as if no update was tried");
        assert!(!held_of(&world.root, VERSION).unwrap().exists(), "{name}: nothing is left aside");
        // The copy that waits is the one that a press can use again: the way back is put aside again, and the app that ran is the way back.
        let again = replace_keeping_with(&ops, &world.root, &world.app, VERSION).expect("replaced again");
        assert_eq!((who(&world.app), who(&again.previous)), ("new".to_string(), "old".to_string()), "{name}");
    }
}

#[test]
fn a_replacement_that_fails_gives_the_way_back_of_the_update_before_back_where_it_stood() {
    // The first rename fails: nothing moved, and the way back is where it was. The second fails: the old app is put back, and so is the way back.
    for (name, ops) in [
        ("mac-keep-first", Ops { exchange: unsupported, rename: keeping_first_fails }),
        ("mac-keep-second", Ops { exchange: unsupported, rename: keeping_second_fails }),
        ("mac-keep-refused", Ops { exchange: refused, rename: renamed }),
    ] {
        let world = world_with_a_way_back(name);
        replace_keeping_with(&ops, &world.root, &world.app, VERSION).unwrap_err();
        assert_eq!((who(&world.app), who(&world.stage())), ("old".to_string(), "new".to_string()), "{name}: nothing moved");
        assert_eq!(who(&world.backup()), "older", "{name}: the way back that the update before kept is where it was");
        assert!(!held_of(&world.root, VERSION).unwrap().exists(), "{name}: nothing is left aside");
    }
}

#[test]
fn where_the_way_back_cannot_be_put_aside_or_there_is_none_the_replacement_is_the_one_that_it_always_was() {
    // No copy in the stage (so no folder to put anything aside in), a version that is no folder, and no way back at all: nothing is put aside and nothing is given back.
    let world = world_with_a_way_back("mac-keep-absent");
    for version in ["0.1.0-alpha.6", "../x", ""] {
        replace_keeping_with(&by_renames(), &world.root, &world.app, version).unwrap_err();
        assert_eq!(who(&world.backup()), "older", "{version:?}: the way back is where it was");
    }
    let world = self::world("mac-keep-none");
    let replaced = replace_keeping_with(&by_renames(), &world.root, &world.app, VERSION).expect("replaced");
    assert_eq!((who(&world.app), who(&replaced.previous)), ("new".to_string(), "old".to_string()));
    assert!(!held_of(&world.root, VERSION).unwrap().exists(), "there was nothing to put aside");
    undo_with(&by_renames(), &world.root, &world.app, VERSION, &replaced).expect("undone");
    assert!(names_in(&previous_dir(&world.root)).is_empty(), "and nothing is made up for the way back when the update is put back");
}

#[test]
fn what_an_earlier_try_left_aside_is_not_given_back_for_the_way_back_that_stood_when_this_one_began() {
    let world = world_with_a_way_back("mac-keep-stale");
    let held = held_of(&world.root, VERSION).unwrap();
    std::fs::create_dir_all(held.join("Cursio's.app").join("Contents")).unwrap();
    std::fs::write(held.join("Cursio's.app").join("Contents").join("who"), "stale").unwrap();
    let replaced = replace_keeping_with(&by_renames(), &world.root, &world.app, VERSION).expect("replaced");
    undo_with(&by_renames(), &world.root, &world.app, VERSION, &replaced).expect("undone");
    assert_eq!(who(&world.backup()), "older", "the way back that stood is the one that stands again, not what an earlier try left");
}

#[test]
fn only_the_refusals_that_mean_not_this_way_send_the_exchange_to_the_renames() {
    assert!(cannot_exchange(&io::Error::from(io::ErrorKind::Unsupported)));
    #[cfg(unix)]
    {
        assert!(cannot_exchange(&io::Error::from_raw_os_error(libc::ENOTSUP)));
        assert!(cannot_exchange(&io::Error::from_raw_os_error(libc::EINVAL)));
        // A refusal of the person's rights, a full disk, a place that is not there and a second disk are the update's failures and not the disk's way of saying no.
        for code in [libc::EACCES, libc::EPERM, libc::ENOSPC, libc::ENOENT, libc::EXDEV, libc::EBUSY] {
            assert!(!cannot_exchange(&io::Error::from_raw_os_error(code)), "{code}");
        }
    }
    assert!(!cannot_exchange(&io::Error::from(io::ErrorKind::PermissionDenied)));
    assert!(!cannot_exchange(&io::Error::from(io::ErrorKind::NotFound)));
}

#[cfg(target_os = "macos")]
#[test]
fn the_exchange_of_a_mac_swaps_two_folders_in_one_step() {
    let world = world("mac-swap-real-exchange");
    let (a, b) = (world.app.clone(), world.stage());
    match (Ops::system().exchange)(&a, &b) {
        Ok(()) => assert_eq!((who(&a), who(&b)), ("new".to_string(), "old".to_string())),
        // A disk that does not exchange says so in the way that sends the update to the renames, and moves nothing.
        Err(error) => {
            assert!(cannot_exchange(&error), "{error}");
            assert_eq!((who(&a), who(&b)), ("old".to_string(), "new".to_string()));
        }
    }
    // A name that is not there is an error of its own and not the disk's way of saying no.
    let error = (Ops::system().exchange)(&a, &world.root.join("nothing")).unwrap_err();
    assert!(!cannot_exchange(&error), "{error}");
}

#[test]
fn interrupted_before_exchange_then_duplicate_and_retry_keep_both_backups() {
    let world = world_with_a_way_back("mac-interrupted-before");
    let data = world.root.join("threads");
    std::fs::write(&data, b"person").unwrap();
    assert!(super::put_aside(&world.root, VERSION).unwrap());
    let ops = by_renames();
    let replaced = replace_keeping_with(&ops, &world.root, &world.app, VERSION).unwrap();
    assert!(replace_keeping_with(&ops, &world.root, &world.app, VERSION).is_err());
    assert_eq!(who(&world.backup()), "old");
    undo_with(&ops, &world.root, &world.app, VERSION, &replaced).unwrap();
    assert_eq!(who(&world.backup()), "older");
    assert_eq!(who(&world.app), "old");
    assert!(undo_with(&ops, &world.root, &world.app, VERSION, &replaced).is_err());
    assert_eq!(who(&world.app), "old");
    assert_eq!(who(&world.backup()), "older");
    assert_eq!(std::fs::read(data).unwrap(), b"person");
    replace_keeping_with(&ops, &world.root, &world.app, VERSION).unwrap();
    assert_eq!(who(&world.app), "new");
}

#[test]
fn interrupted_exchange_can_roll_back_even_when_exchange_becomes_unavailable() {
    let world = world_with_a_way_back("mac-interrupted-exchange");
    let ops = Ops { exchange: swapped, rename: refused };
    let replaced = replace_keeping_with(&ops, &world.root, &world.app, VERSION).unwrap();
    assert_eq!(replaced.previous, world.stage());
    undo_with(&by_renames(), &world.root, &world.app, VERSION, &replaced).unwrap();
    assert_eq!(who(&world.app), "old");
    assert_eq!(who(&world.stage()), "new");
    assert_eq!(who(&world.backup()), "older");
}

#[test]
fn a_restart_in_progress_excludes_another_exchange() {
    let world = world_with_a_way_back("mac-pending-restart");
    let pending = super::pending_file(&world.root);
    std::fs::write(&pending, VERSION).unwrap();
    assert!(replace_keeping_with(&by_renames(), &world.root, &world.app, VERSION).is_err());
    assert_eq!(who(&world.app), "old");
    assert_eq!(who(&world.backup()), "older");
    assert_eq!(who(&world.stage()), "new");
    std::fs::remove_file(pending).unwrap();
    replace_keeping_with(&by_renames(), &world.root, &world.app, VERSION).unwrap();
}

#[test]
fn abandoned_restart_restores_the_only_backup_before_a_different_version_sweeps() {
    let world = world_with_a_way_back("mac-abandoned-restart");
    assert!(super::put_aside(&world.root, VERSION).unwrap());
    let pending = super::pending_file(&world.root);
    let file = std::fs::File::create(&pending).unwrap();
    file.set_modified(std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(86400)).unwrap();
    drop(file);
    super::prepare_sweep(&world.root).unwrap();
    std::fs::remove_dir_all(super::stage_dir(&world.root)).unwrap();
    assert!(!pending.exists());
    assert_eq!(who(&world.backup()), "older");
    assert_eq!(who(&world.app), "old");
}

#[test]
fn an_unusable_backup_destination_stops_before_exchange_and_can_be_repaired() {
    let world = world_with_a_way_back("mac-backup-blocked");
    let held = held_of(&world.root, VERSION).unwrap();
    std::fs::write(&held, b"unrelated").unwrap();
    let ops = Ops { exchange: swapped, rename: renamed };
    assert!(replace_keeping_with(&ops, &world.root, &world.app, VERSION).is_err());
    assert_eq!(std::fs::read(&held).unwrap(), b"unrelated");
    assert_eq!(who(&world.app), "old");
    assert_eq!(who(&world.backup()), "older");
    assert_eq!(who(&world.stage()), "new");
    std::fs::remove_file(held).unwrap();
    replace_keeping_with(&ops, &world.root, &world.app, VERSION).unwrap();
    assert_eq!(who(&world.backup()), "old");
}

#[cfg(unix)]
#[test]
fn interrupted_exchange_recovers_the_last_running_bundle_before_cache_validation_or_sweep() {
    let ops = Ops { exchange: swapped, rename: refused };
    for same_version in [true, false] {
        let world = world_with_a_way_back(if same_version { "mac-orphan-cache" } else { "mac-orphan-sweep" });
        let seal = world.app.join("Contents/_CodeSignature/CodeResources");
        std::fs::create_dir_all(seal.parent().unwrap()).unwrap();
        std::fs::write(&seal, b"old resources").unwrap();
        let kept = replace_keeping_with(&ops, &world.root, &world.app, VERSION).unwrap();
        assert_eq!(kept.previous, world.stage());
        if same_version {
            assert!(super::check(&world.root, &world.app, VERSION, 1, |_| panic!("never probe the backup")).is_err());
        } else {
            super::prepare_sweep(&world.root).unwrap();
            std::fs::remove_dir_all(super::stage_dir(&world.root)).unwrap();
        }
        assert_eq!(who(&world.app), "new");
        assert_eq!(who(&world.backup()), "old");
        assert_eq!(std::fs::read(world.backup().join("Contents/_CodeSignature/CodeResources")).unwrap(), b"old resources");
        super::prepare_sweep(&world.root).unwrap();
        assert_eq!(who(&world.backup()), "old");
    }
}

#[cfg(unix)]
#[test]
fn an_unknown_occupant_blocks_recovery_until_the_original_is_returned() {
    let world = world("mac-orphan-changed");
    let ops = Ops { exchange: swapped, rename: refused };
    replace_keeping_with(&ops, &world.root, &world.app, VERSION).unwrap();
    let moved = world.root.join("moved.app");
    std::fs::rename(world.stage(), &moved).unwrap();
    std::fs::create_dir_all(world.stage().join("Contents")).unwrap();
    std::fs::write(world.stage().join("Contents/who"), "another").unwrap();
    assert!(super::prepare_sweep(&world.root).is_err());
    assert!(super::check(&world.root, &world.app, VERSION, 1, |_| panic!()).is_err());
    assert_eq!(who(&world.stage()), "another");
    assert_eq!(who(&moved), "old");
    std::fs::rename(world.stage(), world.root.join("another.app")).unwrap();
    std::fs::rename(&moved, world.stage()).unwrap();
    super::prepare_sweep(&world.root).unwrap();
    assert_eq!(who(&world.backup()), "old");
    assert_eq!(who(&world.root.join("another.app")), "another");
}

#[cfg(unix)]
#[test]
fn a_busy_backup_is_never_replaced_by_crash_recovery() {
    let world = world("mac-exchange-conflict");
    let ops = Ops { exchange: swapped, rename: refused };
    replace_keeping_with(&ops, &world.root, &world.app, VERSION).unwrap();
    let other = world.backup();
    std::fs::create_dir_all(other.join("Contents")).unwrap();
    std::fs::write(other.join("Contents/who"), b"occupied").unwrap();
    assert!(super::prepare_sweep(&world.root).is_err());
    assert_eq!(who(&other), "occupied");
    assert_eq!(who(&world.stage()), "old");
    std::fs::rename(&other, world.root.join("unrelated.app")).unwrap();
    super::prepare_sweep(&world.root).unwrap();
    assert_eq!(who(&world.backup()), "old");
    assert_eq!(who(&world.root.join("unrelated.app")), "occupied");
}

#[test]
fn interrupted_third_move_blocks_cleanup_even_for_a_different_release() {
    let world = world("mac-restart-moving");
    let moving = world.stage().with_extension("app.moving");
    std::fs::rename(world.stage(), &moving).unwrap();
    assert!(super::prepare_sweep(&world.root).is_err());
    assert_eq!(who(&moving), "new");
    assert_eq!(who(&world.app), "old");
    std::fs::rename(&moving, world.stage()).unwrap();
    super::prepare_sweep(&world.root).unwrap();
    assert_eq!(who(&world.stage()), "new");
}

#[cfg(unix)]
#[test]
fn an_interrupted_undo_restages_the_known_update_before_returning_the_earlier_backup() {
    let world = world_with_a_way_back("mac-undo-interrupted");
    let ops = Ops { exchange: swapped, rename: renamed };
    let kept = replace_keeping_with(&ops, &world.root, &world.app, VERSION).unwrap();
    swapped(&world.app, &kept.previous).unwrap();
    assert_eq!(who(&world.app), "old");
    super::prepare_sweep(&world.root).unwrap();
    assert_eq!(who(&world.backup()), "older");
    assert_eq!(who(&world.stage()), "new");
    let retry = replace_keeping_with(&ops, &world.root, &world.app, VERSION).unwrap();
    undo_with(&ops, &world.root, &world.app, VERSION, &retry).unwrap();
    assert_eq!(who(&world.app), "old");
    assert_eq!(who(&world.backup()), "older");
}

#[test]
fn an_unrelated_previous_entry_cannot_authorize_sweeping_the_only_backup() {
    let world = world_with_a_way_back("mac-backup-sibling");
    assert!(super::put_aside(&world.root, VERSION).unwrap());
    let other = previous_dir(&world.root).join("Elsewhere.app");
    std::fs::create_dir_all(&other).unwrap();
    let held = held_of(&world.root, VERSION).unwrap().join(world.app.file_name().unwrap());
    assert!(super::prepare_sweep(&world.root).is_err());
    assert_eq!(who(&held), "older");
    assert!(other.is_dir());
    std::fs::rename(&other, world.root.join("separate.app")).unwrap();
    super::prepare_sweep(&world.root).unwrap();
    assert_eq!(who(&world.backup()), "older");
    assert!(world.root.join("separate.app").is_dir());
}

#[cfg(target_os = "macos")]
#[test]
fn direct_retry_recovers_an_interrupted_undo_and_preserves_a_busy_cache_slot() {
    let world = world_with_a_way_back("mac-direct-retry");
    let ops = Ops { exchange: swapped, rename: renamed };
    let contents = world.stage().join("Contents");
    std::fs::create_dir(contents.join("MacOS")).unwrap();
    std::fs::write(contents.join("MacOS/pilot"), VERSION).unwrap();
    let info = format!(
        "<plist><dict><key>CFBundleExecutable</key><string>pilot</string><key>CFBundleIdentifier</key><string>{}</string>\
         <key>CFBundleShortVersionString</key><string>{VERSION}</string></dict></plist>",
        super::IDENTIFIER
    );
    std::fs::write(contents.join("Info.plist"), info).unwrap();
    let kept = replace_keeping_with(&ops, &world.root, &world.app, VERSION).unwrap();
    // Fail restaging and block the immediate cleanup pass until restart.
    let busy = world.stage().with_extension("app.moving");
    std::fs::create_dir(&busy).unwrap();
    let blocked = Ops { exchange: swapped, rename: refused };
    undo_with(&blocked, &world.root, &world.app, VERSION, &kept).unwrap();
    assert!(!world.stage().exists());
    std::fs::remove_dir(busy).unwrap();
    let (_, verified) = super::check_restart(&world.root, &world.app, VERSION, 1, |program| {
        assert_eq!(std::fs::read(program).unwrap(), VERSION.as_bytes());
        Ok(super::Said { version: VERSION.into(), wire: 1 })
    })
    .unwrap();
    assert_eq!(who(&world.backup()), "older");
    assert_eq!(who(&world.app), "old");
    assert_eq!(who(&world.stage()), "new");
    let retry = verified.replace(&world.root, &world.app, VERSION).unwrap();
    assert_eq!(who(&world.app), "new");
    // Another copy appeared while waiting for the final confirmation.
    let occupant = world.stage();
    std::fs::create_dir_all(occupant.join("Contents")).unwrap();
    std::fs::write(occupant.join("Contents/who"), b"foreign").unwrap();
    retry.undo(&world.root, &world.app, VERSION).unwrap();
    assert_eq!(who(&world.app), "old");
    assert_eq!(who(&occupant), "foreign");
    assert!(retry.undo(&world.root, &world.app, VERSION).is_err());
    drop(retry);
    assert!(super::prepare_sweep(&world.root).is_err());
    std::fs::rename(occupant, world.root.join("unrelated.app")).unwrap();
    super::prepare_sweep(&world.root).unwrap();
    assert_eq!(who(&world.stage()), "new");
    assert_eq!(who(&world.backup()), "older");
    assert_eq!(who(&world.app), "old");
}

#[test]
fn live_exchange_refusal_keeps_the_app_at_its_launch_path() {
    let world = world_with_a_way_back("mac-live-no-swap");
    let ops = Ops {
        exchange: |a, b| super::swap::require_exchange(unsupported(a, b)),
        rename: |_, _| panic!("the launch path must stay occupied"),
    };
    assert!(replace_keeping_with(&ops, &world.root, &world.app, VERSION).is_err());
    assert_eq!(who(&world.app), "old");
    assert_eq!(who(&world.backup()), "older");
    assert_eq!(who(&world.stage()), "new");
    let supported = Ops { exchange: swapped, rename: renamed };
    let kept = replace_keeping_with(&supported, &world.root, &world.app, VERSION).unwrap();
    assert!(undo_with(&ops, &world.root, &world.app, VERSION, &kept).is_err());
    assert_eq!(who(&world.app), "new");
    assert_eq!(who(&kept.previous), "old");
    undo_with(&supported, &world.root, &world.app, VERSION, &kept).unwrap();
    assert_eq!(who(&world.app), "old");
    assert_eq!(who(&world.backup()), "older");
}

#[cfg(unix)]
#[test]
fn interrupted_exchange_checks_inside_the_original_bundle_before_cleanup() {
    for parked in [true, false] {
        let world = world(if parked { "mac-parked-binary" } else { "mac-stranded-binary" });
        let contents = world.app.join("Contents");
        std::fs::create_dir(contents.join("MacOS")).unwrap();
        std::fs::write(contents.join("Info.plist"), "<plist><dict><key>CFBundleExecutable</key><string>pilot</string></dict></plist>").unwrap();
        std::fs::write(contents.join("MacOS/pilot"), b"original").unwrap();
        let mut ops = Ops::system();
        #[cfg(not(target_os = "macos"))]
        {
            ops.exchange = swapped;
        }
        if !parked {
            ops.rename = refused;
        }
        let kept = replace_keeping_with(&ops, &world.root, &world.app, VERSION).unwrap();
        let executable = kept.previous.join("Contents/MacOS/pilot");
        let saved = world.root.join("displaced");
        std::fs::rename(executable.parent().unwrap(), &saved).unwrap();
        std::fs::create_dir(executable.parent().unwrap()).unwrap();
        std::fs::write(&executable, b"occupant").unwrap();
        assert!(super::prepare_sweep(&world.root).is_err());
        assert_eq!(std::fs::read(&executable).unwrap(), b"occupant");
        assert_eq!(who(&world.app), "new");
        std::fs::rename(&executable, world.root.join("foreign")).unwrap();
        std::fs::remove_dir(executable.parent().unwrap()).unwrap();
        std::fs::rename(saved, executable.parent().unwrap()).unwrap();
        super::prepare_sweep(&world.root).unwrap();
        super::prepare_sweep(&world.root).unwrap();
        assert_eq!(std::fs::read(world.backup().join("Contents/MacOS/pilot")).unwrap(), b"original");
        assert_eq!(std::fs::read(world.root.join("foreign")).unwrap(), b"occupant");
        assert!(!world.stage().with_file_name(".exchange").exists());
    }
}
