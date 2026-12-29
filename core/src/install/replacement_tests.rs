//! The last steps of a change (`replacement::replace`) against a disk that refuses each step it is asked for, on files that are made up in a folder of each test's own: a replacement that is refused and the put-back of
//! the older copy that is refused after it, a change that is stopped between its copy and its rename, and another writer that saves or makes a copy in between. The asks: the file and the copy beside it stay whole,
//! the last whole copy that the person had is still on the disk, a refusal that cannot put it back says where it is, and the change that is said again afterwards goes through and takes away what is its own. A
//! Windows holds a file for real in the tests that say so (`hold_for_reading`); every other system gets the same refusals from the fake. Nothing here asks the crate, so these run the same on every system.

use super::replacement::{Disk, Failed, MOST, Replacing, previous_path, remove_waiting, replace, settle, take_away_by};
use std::cell::{Cell, RefCell};
use std::io;
use std::path::{Path, PathBuf};

/// The file as it is, which the changes of these tests replace.
const DARK: &str = "{\"theme\": \"dark\"}\n";
/// What the copy beside the file holds before the change: the file as it was before an earlier change.
const OLDER: &str = "{\"theme\": \"older\"}\n";
/// What a change puts in place.
const NEW: &str = "{\"theme\": \"light\"}\n";
/// What a change that is said again puts in place.
const NEWER: &str = "{\"theme\": \"light\", \"again\": 1}\n";
/// What the agent saves when it saves its own settings in the moment between.
const SAVED: &str = "{\"theme\": \"dark\", \"saved\": 1}\n";
/// What a writer that went on with no turn made of the copy.
const THEIRS: &str = "the copy of the other writer\n";

/// The names that are beside each other when nothing is left over: the file and its copy.
const TWO: [&str; 2] = ["settings.json", "settings.json.cursio-backup"];
/// The same with one older copy that stays under its second name.
const THREE: [&str; 3] = ["settings.json", "settings.json.cursio-backup", "settings.json.cursio-backup.previous"];

/// The files of a folder of the test's own, with steps that are refused on purpose.
#[derive(Default)]
struct Fake {
    /// The copies that are refused: the place, and how many copies to it are made before the refusals begin.
    refused_copies: RefCell<Vec<(PathBuf, usize)>>,
    /// The place of each copy that was made.
    copies_made: RefCell<Vec<PathBuf>>,
    /// The replacement is refused, as a program that holds the file refuses it.
    refused_replacement: Cell<bool>,
    /// The files that cannot be taken away, as a scanner that is looking at them does not let them go.
    held: RefCell<Vec<PathBuf>>,
    /// What the disk was asked to do that changes a file, in the order it was asked (a copy by its name, a replacement), and the steps that a caller made between them (`staged`).
    asked: RefCell<Vec<String>>,
}

impl Fake {
    fn refuse_copies_to(&self, place: &Path, after: usize) {
        self.refused_copies.borrow_mut().push((place.to_path_buf(), after));
    }

    fn refuse_replacement(&self) {
        self.refused_replacement.set(true);
    }

    fn refuse_take_away(&self, place: &Path) {
        self.held.borrow_mut().push(place.to_path_buf());
    }

    /// Every refusal is lifted: the program that held the files has let go.
    fn let_go(&self) {
        self.refused_copies.borrow_mut().clear();
        self.refused_replacement.set(false);
        self.held.borrow_mut().clear();
    }

    fn copies_to(&self, place: &Path) -> usize {
        self.copies_made.borrow().iter().filter(|made| made.as_path() == place).count()
    }
}

impl Disk for Fake {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        std::fs::read(path)
    }

    fn text_of(&self, path: &Path) -> Option<String> {
        std::fs::read_to_string(path).ok()
    }

    fn is_taken(&self, path: &Path) -> bool {
        std::fs::symlink_metadata(path).is_ok()
    }

    fn is_a_file(&self, path: &Path) -> bool {
        std::fs::metadata(path).is_ok_and(|meta| meta.is_file())
    }

    fn is_a_folder(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn keep_copy(&self, _like: &Path, copy: &Path, bytes: &[u8]) -> io::Result<()> {
        let made = self.copies_to(copy);
        if self.refused_copies.borrow().iter().any(|(place, after)| place == copy && made >= *after) {
            return Err(io::Error::from(io::ErrorKind::PermissionDenied));
        }
        // Whole or not at all, as the program's own copy is: a piece first, which takes the place, and which is not left where it could not.
        let mut name = copy.file_name().unwrap_or_default().to_os_string();
        name.push(".fake-piece");
        let piece = copy.with_file_name(name);
        std::fs::write(&piece, bytes)?;
        let placed = std::fs::rename(&piece, copy);
        if placed.is_err() {
            let _ = std::fs::remove_file(&piece);
        }
        placed?;
        self.copies_made.borrow_mut().push(copy.to_path_buf());
        self.asked.borrow_mut().push(format!("copy {}", copy.file_name().unwrap_or_default().to_string_lossy()));
        Ok(())
    }

    fn replace(&self, staging: &Path, file: &Path) -> io::Result<()> {
        self.asked.borrow_mut().push("replace".to_string());
        if self.refused_replacement.get() {
            return Err(io::Error::from(io::ErrorKind::PermissionDenied));
        }
        std::fs::rename(staging, file)
    }

    fn take_away(&self, path: &Path) {
        if self.held.borrow().contains(&path.to_path_buf()) {
            return;
        }
        let _ = std::fs::remove_file(path);
    }
}

/// A folder of the test's own, empty.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-replacement-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The names that are in a folder, in order.
fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

fn text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

/// How a program words a refusal of the disk: the way that `install::rewrite` does, which is what a person reads.
fn words(at: &Path, error: io::Error) -> String {
    format!("cannot write {}: {error}; nothing was changed", at.display())
}

/// A folder with the file as it is and, beside it, the copy that an earlier change left.
struct Scene {
    dir: PathBuf,
    file: PathBuf,
    backup: PathBuf,
}

impl Scene {
    fn new(name: &str) -> Scene {
        let dir = folder(name);
        let scene = Scene { file: dir.join("settings.json"), backup: dir.join("settings.json.cursio-backup"), dir };
        std::fs::write(&scene.file, DARK).unwrap();
        std::fs::write(&scene.backup, OLDER).unwrap();
        scene
    }

    /// A change that is said, as `install::rewrite` makes it: its new file is beside the file (the piece of the `number`th change), and it is taken away when the change is not made.
    fn change(&self, disk: &Fake, number: usize, new: &str, before: Option<&str>, each: bool, copied: &mut dyn FnMut()) -> Result<Option<PathBuf>, Failed> {
        let staging = self.dir.join(format!("settings.json.1-{number}.part"));
        std::fs::write(&staging, new).unwrap();
        let job = Replacing { path: &self.file, target: &self.file, staging: &staging, backup: &self.backup, before, each };
        let done = replace(disk, &job, &words, copied, None);
        if done.is_err() {
            disk.take_away(&staging);
        }
        done
    }

    /// A change of every kind that the person says, from the file as it is, with a step of the caller's own to make right before the replacement (`replace`'s `staged`).
    fn say_staged(&self, disk: &Fake, number: usize, copied: &mut dyn FnMut(), staged: &mut dyn FnMut() -> Result<(), String>) -> Result<Option<PathBuf>, Failed> {
        let staging = self.dir.join(format!("settings.json.1-{number}.part"));
        std::fs::write(&staging, NEW).unwrap();
        let job = Replacing { path: &self.file, target: &self.file, staging: &staging, backup: &self.backup, before: Some(DARK), each: true };
        let done = replace(disk, &job, &words, copied, Some(staged));
        if done.is_err() {
            disk.take_away(&staging);
        }
        done
    }

    /// A change of every kind that the person says, from the file as it is.
    fn say(&self, disk: &Fake, number: usize, new: &str) -> Result<Option<PathBuf>, Failed> {
        self.change(disk, number, new, Some(DARK), true, &mut || {})
    }

    /// The place of the `n`th older copy.
    fn previous(&self, n: usize) -> PathBuf {
        previous_path(&self.backup, n)
    }

    /// What the double failure leaves: the replacement is refused, and so is the put-back (the second copy to the place of the copy beside the file; the first is the copy that the change makes).
    fn fail_twice(&self, disk: &Fake) -> Failed {
        disk.refuse_replacement();
        disk.refuse_copies_to(&self.backup, 1);
        self.say(disk, 1, NEW).expect_err("a replacement that was refused was made")
    }
}

#[test]
fn a_change_puts_the_new_file_in_place_and_keeps_the_file_as_it_was_in_the_copy_and_nothing_else_beside_it() {
    let scene = Scene::new("goes-through");
    let disk = Fake::default();
    let copy = scene.say(&disk, 1, NEW).unwrap();
    assert_eq!(copy.as_deref(), Some(scene.backup.as_path()));
    assert_eq!(text(&scene.file), NEW);
    assert_eq!(text(&scene.backup), DARK, "the copy is the file as it was");
    assert_eq!(names(&scene.dir), TWO, "the older copy that was set aside is taken away when the file is replaced");
    assert_eq!(disk.copies_to(&scene.previous(1)), 1, "the older copy was on the disk under its second name before the copy over it was made");
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[test]
fn a_replacement_that_is_refused_puts_the_older_copy_back_and_leaves_nothing_else_beside_the_file() {
    let scene = Scene::new("refused-once");
    let disk = Fake::default();
    disk.refuse_replacement();
    let failed = scene.say(&disk, 1, NEW).expect_err("a replacement that was refused was made");
    assert!(failed.left.is_none(), "an older copy that is back at its own name is nothing to tell: {failed:?}");
    assert!(failed.words.starts_with("cannot write ") && failed.words.ends_with("; nothing was changed"), "{}", failed.words);
    assert_eq!(text(&scene.file), DARK);
    assert_eq!(text(&scene.backup), OLDER, "the copy of the earlier change went with a change that was refused");
    assert_eq!(names(&scene.dir), TWO);
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[test]
fn a_replacement_that_is_refused_and_a_put_back_that_is_refused_too_keep_the_file_and_both_copies_and_say_where() {
    let scene = Scene::new("twice");
    let disk = Fake::default();
    let failed = scene.fail_twice(&disk);
    let left = failed.left.as_ref().expect("a put-back that was refused was told nowhere");
    assert_eq!(left.place, scene.previous(1), "the place that the refusal tells");
    assert_eq!(left.why.as_ref().map(io::Error::kind), Some(io::ErrorKind::PermissionDenied), "the refusal of the put-back is told, not dropped");
    assert!(failed.words.starts_with("cannot write "), "the refusal of the replacement is still the one that is said: {}", failed.words);
    assert_eq!(text(&scene.file), DARK, "what the person has in the file is as it was");
    assert_eq!(text(&scene.backup), DARK, "the copy beside the file is whole: the file as it is");
    assert_eq!(text(&left.place), OLDER, "the last whole copy of what the file held before is on the disk where the refusal says");
    assert_eq!(names(&scene.dir), THREE, "nothing else is left: no piece of the put-back and no new file");
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[test]
fn a_change_said_again_after_the_double_failure_finds_the_older_copy_put_back_first_and_goes_through_once() {
    let scene = Scene::new("twice-then-again");
    let disk = Fake::default();
    scene.fail_twice(&disk);
    // The program lets go, and the change is said again.
    disk.let_go();
    scene.say(&disk, 2, NEW).unwrap();
    assert_eq!(text(&scene.file), NEW);
    assert_eq!(text(&scene.backup), DARK, "the copy is the file as it was before this change");
    assert_eq!(names(&scene.dir), TWO, "the older copy that was kept is taken away by the change that goes through");
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[test]
fn a_change_said_again_and_refused_again_leaves_the_last_usable_copy_at_its_own_name() {
    let scene = Scene::new("twice-then-refused");
    let disk = Fake::default();
    scene.fail_twice(&disk);
    // The put-back works now, and the replacement is still refused: the older copy that the first double failure kept is put back before this change, and again after it.
    disk.let_go();
    disk.refuse_replacement();
    let failed = scene.say(&disk, 2, NEW).expect_err("a replacement that was refused was made");
    assert!(failed.left.is_none(), "{failed:?}");
    assert_eq!(text(&scene.backup), OLDER, "the last copy that was usable before any of the tries is the copy beside the file again");
    assert_eq!(text(&scene.file), DARK);
    assert_eq!(names(&scene.dir), TWO);
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[test]
fn a_change_that_is_stopped_between_its_copy_and_its_rename_leaves_the_older_copy_on_the_disk() {
    let scene = Scene::new("stopped");
    let disk = Fake::default();
    // The process is gone at the moment of the hook: nothing is put back and nothing is taken away, and nothing that was in memory comes with it.
    let stopped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| scene.change(&disk, 1, NEW, Some(DARK), true, &mut || std::panic::resume_unwind(Box::new("stopped")))));
    assert!(stopped.is_err(), "the change was not stopped");
    assert_eq!(text(&scene.file), DARK, "what the person has in the file is as it was");
    assert_eq!(text(&scene.backup), DARK, "what the stop left: the copy beside the file is a copy of the file as it is");
    assert_eq!(text(&scene.previous(1)), OLDER, "and the older copy is on the disk");
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[test]
fn a_change_said_again_after_a_stop_between_its_copy_and_its_rename_settles_the_older_copy_and_goes_through_once() {
    let scene = Scene::new("stopped-then-again");
    let stopped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| scene.change(&Fake::default(), 1, NEW, Some(DARK), true, &mut || std::panic::resume_unwind(Box::new("stopped")))));
    assert!(stopped.is_err(), "the change was not stopped");
    // A new process: a disk with nothing in memory, and the piece of the stopped change is as a start after it finds it (the sweep of the pieces of a process that is gone takes it away).
    let _ = std::fs::remove_file(scene.dir.join("settings.json.1-1.part"));
    let disk = Fake::default();
    scene.say(&disk, 1, NEW).unwrap();
    assert_eq!(text(&scene.file), NEW);
    assert_eq!(text(&scene.backup), DARK, "the copy is the file as it was before this change");
    assert_eq!(names(&scene.dir), TWO, "nothing is left from the stop");
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[test]
fn a_change_said_again_after_a_stop_and_refused_leaves_the_last_usable_copy_at_its_own_name() {
    let scene = Scene::new("stopped-then-refused");
    let stopped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| scene.change(&Fake::default(), 1, NEW, Some(DARK), true, &mut || std::panic::resume_unwind(Box::new("stopped")))));
    assert!(stopped.is_err(), "the change was not stopped");
    let _ = std::fs::remove_file(scene.dir.join("settings.json.1-1.part"));
    let disk = Fake::default();
    disk.refuse_replacement();
    let failed = scene.say(&disk, 1, NEW).expect_err("a replacement that was refused was made");
    assert!(failed.left.is_none(), "{failed:?}");
    assert_eq!(text(&scene.backup), OLDER, "the stop took the last usable copy out of its place, and the try after it put it back");
    assert_eq!(text(&scene.file), DARK);
    assert_eq!(names(&scene.dir), TWO);
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[test]
fn a_change_said_again_after_another_writer_saved_the_file_keeps_the_older_copy_that_was_kept_and_goes_through() {
    let scene = Scene::new("other-writer-retry");
    let disk = Fake::default();
    scene.fail_twice(&disk);
    disk.let_go();
    // The agent saves its own settings, and the change is said again from what it saved.
    std::fs::write(&scene.file, SAVED).unwrap();
    scene.change(&disk, 2, NEWER, Some(SAVED), true, &mut || {}).unwrap();
    assert_eq!(text(&scene.file), NEWER);
    assert_eq!(text(&scene.backup), SAVED, "the copy is the file as it was before this change");
    assert_eq!(text(&scene.previous(1)), OLDER, "the older copy that the refusal told of is not written over, and not taken away by a change that is not the one it was kept for");
    assert!(!scene.previous(2).exists(), "what this change set aside is taken away");
    assert_eq!(names(&scene.dir), THREE);
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[test]
fn a_second_double_failure_keeps_the_older_copy_of_the_first_and_its_own_under_another_name() {
    let scene = Scene::new("twice-and-twice");
    let disk = Fake::default();
    scene.fail_twice(&disk);
    disk.let_go();
    std::fs::write(&scene.file, SAVED).unwrap();
    // The same again from what the agent saved: the copy beside the file (a copy of the file as it was before the first try) is the one that is set aside now.
    disk.refuse_replacement();
    disk.refuse_copies_to(&scene.backup, disk.copies_to(&scene.backup) + 1);
    let failed = scene.change(&disk, 2, NEWER, Some(SAVED), true, &mut || {}).expect_err("a replacement that was refused was made");
    let left = failed.left.as_ref().expect("a put-back that was refused was told nowhere");
    assert_eq!(left.place, scene.previous(2), "a name that is free: the older copy of the first try is not written over");
    assert_eq!(text(&scene.previous(1)), OLDER);
    assert_eq!(text(&scene.previous(2)), DARK);
    assert_eq!(text(&scene.file), SAVED, "what the agent saved is as it was");
    assert_eq!(text(&scene.backup), SAVED, "whole: the file as it is");
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[test]
fn a_copy_that_another_writer_made_in_the_meantime_is_not_written_over_by_the_put_back() {
    let scene = Scene::new("other-writer-copy");
    let disk = Fake::default();
    disk.refuse_replacement();
    // A writer that went on with no turn made its own copy after this one's.
    let failed = scene.change(&disk, 1, NEW, Some(DARK), true, &mut || std::fs::write(&scene.backup, THEIRS).unwrap()).expect_err("a replacement that was refused was made");
    let left = failed.left.as_ref().expect("the older copy that was set aside is told, when it stays");
    assert!(left.why.is_none(), "nothing was refused: the copy was not this change's to put back over");
    assert_eq!(text(&scene.backup), THEIRS, "the older copy was put over the copy of the other writer");
    assert_eq!(text(&left.place), OLDER);
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[test]
fn the_agent_that_saves_its_file_between_the_copy_and_the_rename_is_not_written_over_and_the_older_copy_is_back() {
    let scene = Scene::new("agent-saved");
    let disk = Fake::default();
    let failed = scene.change(&disk, 1, NEW, Some(DARK), true, &mut || std::fs::write(&scene.file, SAVED).unwrap()).expect_err("a change made from the file as it was before the agent saved it was written");
    assert!(failed.words.contains("was changed by something else"), "{}", failed.words);
    assert!(failed.left.is_none(), "{failed:?}");
    assert_eq!(text(&scene.file), SAVED, "what the agent saved is not written over");
    assert_eq!(text(&scene.backup), OLDER);
    assert_eq!(names(&scene.dir), TWO);
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[test]
fn a_copy_that_is_refused_changes_nothing_beside_the_file() {
    let scene = Scene::new("copy-refused");
    let disk = Fake::default();
    // The older copy goes under its second name, and the copy over the one beside the file is refused: the change is not made, and the older copy is not left in two places.
    disk.refuse_copies_to(&scene.backup, 0);
    let failed = scene.say(&disk, 1, NEW).expect_err("a copy that was refused did not stop the change");
    assert!(failed.left.is_none(), "{failed:?}");
    assert!(failed.words.starts_with("cannot write "), "{}", failed.words);
    assert_eq!(text(&scene.file), DARK);
    assert_eq!(text(&scene.backup), OLDER, "the copy beside the file was not written over");
    assert_eq!(names(&scene.dir), TWO);
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[test]
fn an_older_copy_that_cannot_be_put_under_its_second_name_stops_the_change_before_the_copy_beside_the_file_is_touched() {
    let scene = Scene::new("no-second-name");
    let disk = Fake::default();
    disk.refuse_copies_to(&scene.previous(1), 0);
    let failed = scene.say(&disk, 1, NEW).expect_err("the change went on with the older copy only in memory");
    assert!(failed.left.is_none(), "{failed:?}");
    assert_eq!(text(&scene.backup), OLDER, "the change did not begin");
    assert_eq!(text(&scene.file), DARK);
    assert_eq!(names(&scene.dir), TWO, "nothing is left beside the file");
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[test]
fn a_change_whose_every_second_name_is_taken_is_refused_before_anything_is_written_and_says_where_they_are() {
    let scene = Scene::new("all-taken");
    let disk = Fake::default();
    for n in 1..=MOST {
        std::fs::write(scene.previous(n), format!("older copy {n}\n")).unwrap();
    }
    let failed = scene.say(&disk, 1, NEW).expect_err("a copy that was kept was written over");
    assert!(failed.words.contains(&scene.previous(1).display().to_string()), "the places are told: {}", failed.words);
    assert!(failed.left.is_none(), "{failed:?}");
    assert_eq!(text(&scene.backup), OLDER);
    assert_eq!(text(&scene.file), DARK);
    for n in 1..=MOST {
        assert_eq!(text(&scene.previous(n)), format!("older copy {n}\n"), "the copy kept under name {n} was written over");
    }
    assert_eq!(names(&scene.dir).len(), 2 + MOST, "something was made beside the file: {:?}", names(&scene.dir));
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[test]
fn an_older_copy_that_cannot_be_taken_away_when_the_file_is_replaced_is_left_alone_by_the_next_change() {
    let scene = Scene::new("stuck");
    let disk = Fake::default();
    // A program holds the older copy, which cannot be taken away now: the change is made all the same.
    disk.refuse_take_away(&scene.previous(1));
    scene.say(&disk, 1, NEW).unwrap();
    assert_eq!(names(&scene.dir), THREE);
    // The next change finds a copy beside the file that is not the file, so the older copy that stayed is not put over it, and a name that is free is used for its own.
    scene.change(&disk, 2, NEWER, Some(NEW), true, &mut || {}).unwrap();
    assert_eq!(text(&scene.backup), NEW);
    assert_eq!(text(&scene.previous(1)), OLDER, "the copy that stays is not written over");
    assert!(!scene.previous(2).exists(), "the copy of this change is taken away: it is its own");
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[test]
fn a_stopped_change_that_cannot_be_settled_leaves_the_older_copy_where_it_is_and_the_next_try_settles_it() {
    let scene = Scene::new("settle-refused");
    let stopped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| scene.change(&Fake::default(), 1, NEW, Some(DARK), true, &mut || std::panic::resume_unwind(Box::new("stopped")))));
    assert!(stopped.is_err(), "the change was not stopped");
    let disk = Fake::default();
    disk.refuse_copies_to(&scene.backup, 0);
    settle(&disk, &scene.backup, DARK.as_bytes());
    assert_eq!(text(&scene.backup), DARK);
    assert_eq!(text(&scene.previous(1)), OLDER, "the older copy is not taken away by a settling that could not put it back");
    disk.let_go();
    settle(&disk, &scene.backup, DARK.as_bytes());
    assert_eq!(text(&scene.backup), OLDER);
    assert!(!scene.previous(1).exists());
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[test]
fn the_first_copy_is_left_as_it_is_and_has_no_older_copy() {
    let scene = Scene::new("first-copy");
    let disk = Fake::default();
    // The copy of a window that changes a setting at every click: the first one stays.
    let copy = scene.change(&disk, 1, NEW, Some(DARK), false, &mut || {}).unwrap();
    assert_eq!(copy.as_deref(), Some(scene.backup.as_path()));
    assert_eq!(text(&scene.file), NEW);
    assert_eq!(text(&scene.backup), OLDER, "the first copy is not written over");
    assert!(disk.copies_made.borrow().is_empty(), "a copy was made for a change that keeps the first one: {:?}", disk.copies_made.borrow());
    assert_eq!(names(&scene.dir), TWO);
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[test]
fn a_copy_that_a_change_made_goes_with_the_change_that_was_not_made() {
    for each in [true, false] {
        let scene = Scene::new("made-copy");
        std::fs::remove_file(&scene.backup).unwrap();
        let disk = Fake::default();
        disk.refuse_replacement();
        let failed = scene.change(&disk, 1, NEW, Some(DARK), each, &mut || {}).expect_err("a replacement that was refused was made");
        assert!(failed.left.is_none(), "each {each}: {failed:?}");
        assert_eq!(text(&scene.file), DARK, "each {each}");
        assert_eq!(names(&scene.dir), ["settings.json"], "each {each}: the copy of a change that was not made is left beside the file");
        let _ = std::fs::remove_dir_all(&scene.dir);
    }
}

#[test]
fn a_file_that_was_not_there_has_no_copy_and_no_older_copy() {
    let scene = Scene::new("not-there");
    std::fs::remove_file(&scene.file).unwrap();
    let disk = Fake::default();
    let copy = scene.change(&disk, 1, NEW, None, true, &mut || {}).unwrap();
    assert_eq!(copy, None);
    assert_eq!(text(&scene.file), NEW);
    assert_eq!(text(&scene.backup), OLDER, "a copy that was there is not for the change of a file that was not");
    assert!(disk.copies_made.borrow().is_empty());
    assert_eq!(names(&scene.dir), TWO);
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[test]
fn a_folder_at_the_name_of_the_copy_stops_the_change_in_words_that_name_the_copy() {
    let scene = Scene::new("copy-is-a-folder");
    std::fs::remove_file(&scene.backup).unwrap();
    std::fs::create_dir(&scene.backup).unwrap();
    let disk = Fake::default();
    let failed = scene.say(&disk, 1, NEW).expect_err("a folder was written over");
    assert!(failed.words.contains("settings.json.cursio-backup"), "the words name the copy that cannot be made: {}", failed.words);
    assert!(failed.left.is_none(), "{failed:?}");
    assert_eq!(text(&scene.file), DARK);
    assert!(scene.backup.is_dir(), "what stands at the name is not touched");
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[test]
fn a_refusal_that_is_no_hold_is_not_asked_again() {
    let mut asked = 0;
    take_away_by(
        &mut || {
            asked += 1;
            Err(io::Error::from(io::ErrorKind::NotFound))
        },
        &mut || panic!("a file that is not there was waited for"),
    );
    assert_eq!(asked, 1);
}

#[test]
fn a_file_that_nothing_holds_is_taken_away_and_one_that_is_not_there_is_no_trouble() {
    let dir = folder("take-away");
    let place = dir.join("older-copy");
    std::fs::write(&place, OLDER).unwrap();
    remove_waiting(&place);
    assert!(!place.exists());
    remove_waiting(&place);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A file that another program holds as a scanner or an editor does: others may read it, and none may write it, put another file over it or take it away.
#[cfg(windows)]
fn hold_for_reading(path: &Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt as _;
    const FILE_SHARE_READ: u32 = 1;
    std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(path).unwrap()
}

#[cfg(windows)]
#[test]
fn a_file_that_a_program_holds_is_asked_for_again_until_the_program_lets_go() {
    let dir = folder("hold-lets-go");
    let place = dir.join("older-copy");
    std::fs::write(&place, OLDER).unwrap();
    let mut held = Some(hold_for_reading(&place));
    let mut waits = 0;
    take_away_by(&mut || std::fs::remove_file(&place), &mut || {
        waits += 1;
        // The program lets go while the change waits.
        held.take();
        true
    });
    assert_eq!(waits, 1, "the file was asked for again after the program let go");
    assert!(!place.exists(), "the file was not taken away once the program let go");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn a_hold_that_does_not_let_go_ends_the_asking_and_leaves_the_file_where_it_is() {
    let dir = folder("hold-for-good");
    let place = dir.join("older-copy");
    std::fs::write(&place, OLDER).unwrap();
    let held = hold_for_reading(&place);
    let mut waits = 0;
    take_away_by(&mut || std::fs::remove_file(&place), &mut || {
        waits += 1;
        waits < 4
    });
    assert_eq!(waits, 4, "the asking did not end where `wait` said so");
    assert_eq!(text(&place), OLDER, "a file that a program holds is left as it is");
    drop(held);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The failure that Windows gives for real: a program holds the file, so that the replacement is denied, and holds the copy that this change made, so that the put-back is denied too. No refusal here
/// is the fake's: the fake does the system's own rename, and the system says no.
#[cfg(windows)]
#[test]
fn a_file_and_a_copy_that_a_program_holds_keep_the_file_and_both_copies_through_the_double_failure_and_the_change_said_again_goes_through() {
    let scene = Scene::new("held-twice");
    let disk = Fake::default();
    let held_file = hold_for_reading(&scene.file);
    let mut held_copy = None;
    let failed = scene.change(&disk, 1, NEW, Some(DARK), true, &mut || held_copy = Some(hold_for_reading(&scene.backup))).expect_err("a file that a program holds was written over");
    let left = failed.left.as_ref().expect("a put-back that the system refused was told nowhere");
    assert_eq!(left.why.as_ref().map(io::Error::kind), Some(io::ErrorKind::PermissionDenied), "the refusal of the put-back is the system's own");
    assert_eq!(left.place, scene.previous(1));
    assert_eq!(text(&scene.file), DARK, "what the person has in the file is as it was");
    assert_eq!(text(&scene.backup), DARK, "the copy beside the file is whole: the file as it is");
    assert_eq!(text(&left.place), OLDER, "the last whole copy of what the file held before is where the refusal says");
    assert_eq!(names(&scene.dir), THREE, "no piece of the put-back and no new file is left");
    // The programs let go, and the change is said again: the older copy is put back first, and the change is made once.
    drop((held_file, held_copy));
    scene.say(&disk, 2, NEW).unwrap();
    assert_eq!(text(&scene.file), NEW);
    assert_eq!(text(&scene.backup), DARK);
    assert_eq!(names(&scene.dir), TWO);
    let _ = std::fs::remove_dir_all(&scene.dir);
}

// The step that a caller makes right before the replacement (`staged`): a settings transfer keeps the record of how to take itself back there, over the record of the transfer before it, so that everything
// that can refuse the change comes before the record is touched.

#[test]
fn the_step_of_the_caller_is_made_after_the_copies_and_right_before_the_replacement() {
    let scene = Scene::new("staged-order");
    let disk = Fake::default();
    let mut seen = Vec::new();
    let copy = scene
        .say_staged(&disk, 1, &mut || {}, &mut || {
            seen.push((text(&scene.file), text(&scene.backup)));
            disk.asked.borrow_mut().push("staged".to_string());
            Ok(())
        })
        .unwrap();
    assert_eq!(copy.as_deref(), Some(scene.backup.as_path()));
    assert_eq!(*disk.asked.borrow(), ["copy settings.json.cursio-backup.previous", "copy settings.json.cursio-backup", "staged", "replace"]);
    assert_eq!(seen, [(DARK.to_string(), DARK.to_string())], "at the step the file is not replaced yet, and the copy beside it is the file as it is");
    assert_eq!(text(&scene.file), NEW);
    assert_eq!(text(&scene.backup), DARK);
    assert_eq!(names(&scene.dir), TWO);
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[test]
fn a_step_that_is_refused_is_a_change_that_is_refused_and_leaves_what_was_beside_the_file_as_it_was() {
    let scene = Scene::new("staged-refused");
    let disk = Fake::default();
    let failed = scene.say_staged(&disk, 1, &mut || {}, &mut || Err("cannot keep how to take it back".to_string())).expect_err("a step that was refused was followed by a replacement");
    assert_eq!(failed.words, "cannot keep how to take it back", "the words of the step are the words of the change");
    assert!(failed.left.is_none(), "an older copy that is back at its own name is nothing to tell: {failed:?}");
    assert!(!disk.asked.borrow().contains(&"replace".to_string()), "the file was replaced after a step that was refused: {:?}", disk.asked.borrow());
    assert_eq!(text(&scene.file), DARK);
    assert_eq!(text(&scene.backup), OLDER, "the copy of the earlier change is back at its own name");
    assert_eq!(names(&scene.dir), TWO, "no older copy and no new file is left beside the file");
    // The same change said again, with a step that goes through, is made once.
    let mut made = 0;
    scene
        .say_staged(&disk, 2, &mut || {}, &mut || {
            made += 1;
            Ok(())
        })
        .unwrap();
    assert_eq!(made, 1);
    assert_eq!(text(&scene.file), NEW);
    assert_eq!(text(&scene.backup), DARK);
    assert_eq!(names(&scene.dir), TWO);
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[test]
fn a_replacement_that_is_refused_after_the_step_was_made_is_said_in_its_own_words_and_the_step_is_left_to_the_caller_to_give_back() {
    let scene = Scene::new("staged-then-refused");
    let disk = Fake::default();
    disk.refuse_replacement();
    let mut made = 0;
    let failed = scene
        .say_staged(&disk, 1, &mut || {}, &mut || {
            made += 1;
            Ok(())
        })
        .expect_err("a replacement that was refused was made");
    assert_eq!(made, 1, "the step was made once, and no other step undoes it");
    assert!(failed.words.starts_with("cannot write ") && failed.words.ends_with("; nothing was changed"), "{}", failed.words);
    assert!(failed.left.is_none(), "{failed:?}");
    assert_eq!(text(&scene.file), DARK);
    assert_eq!(text(&scene.backup), OLDER, "the copy of the earlier change is back at its own name");
    assert_eq!(names(&scene.dir), TWO);
    // The program lets go, and the change is said again: the step is made again, once, and the change goes through.
    disk.let_go();
    scene
        .say_staged(&disk, 2, &mut || {}, &mut || {
            made += 1;
            Ok(())
        })
        .unwrap();
    assert_eq!(made, 2);
    assert_eq!(text(&scene.file), NEW);
    assert_eq!(text(&scene.backup), DARK);
    assert_eq!(names(&scene.dir), TWO);
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[test]
fn a_file_that_the_agent_saved_while_the_step_was_made_is_not_written_over_and_the_copy_of_the_earlier_change_is_back() {
    let scene = Scene::new("staged-saved");
    let disk = Fake::default();
    let failed = scene
        .say_staged(&disk, 1, &mut || {}, &mut || {
            std::fs::write(&scene.file, SAVED).unwrap();
            Ok(())
        })
        .expect_err("a file that was saved in the moment between was written over");
    assert!(failed.words.contains("was changed by something else"), "{}", failed.words);
    assert!(!disk.asked.borrow().contains(&"replace".to_string()), "{:?}", disk.asked.borrow());
    assert_eq!(text(&scene.file), SAVED, "what the agent saved is what the file holds");
    assert_eq!(text(&scene.backup), OLDER);
    assert_eq!(names(&scene.dir), TWO);
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[test]
fn the_step_is_not_made_for_a_change_that_a_step_before_it_refuses() {
    let mut made = 0;
    let mut step = || {
        made += 1;
        Ok(())
    };
    // The copy beside the file is refused.
    let scene = Scene::new("staged-copy-refused");
    let disk = Fake::default();
    disk.refuse_copies_to(&scene.backup, 0);
    scene.say_staged(&disk, 1, &mut || {}, &mut step).expect_err("a copy that was refused was followed by a replacement");
    assert_eq!((text(&scene.file), text(&scene.backup)), (DARK.to_string(), OLDER.to_string()));
    assert_eq!(names(&scene.dir), TWO);
    let _ = std::fs::remove_dir_all(&scene.dir);
    // A folder stands where the copy is kept.
    let scene = Scene::new("staged-copy-is-a-folder");
    std::fs::remove_file(&scene.backup).unwrap();
    std::fs::create_dir(&scene.backup).unwrap();
    scene.say_staged(&disk, 1, &mut || {}, &mut step).expect_err("a folder was written over");
    assert!(scene.backup.is_dir() && text(&scene.file) == DARK);
    let _ = std::fs::remove_dir_all(&scene.dir);
    // The agent saved its settings while the copy was made.
    let scene = Scene::new("staged-saved-in-the-copy");
    let failed = scene
        .say_staged(&disk, 1, &mut || std::fs::write(&scene.file, SAVED).unwrap(), &mut step)
        .expect_err("a file that was saved while its copy was made was written over");
    assert!(failed.words.contains("was changed by something else"), "{}", failed.words);
    assert_eq!((text(&scene.file), text(&scene.backup)), (SAVED.to_string(), OLDER.to_string()));
    let _ = std::fs::remove_dir_all(&scene.dir);
    assert_eq!(made, 0, "the step was made for a change that was refused before it");
}

#[test]
fn first_install_preserves_an_unreadable_newcomer_and_can_retry() {
    let scene = Scene::new("binary-newcomer");
    let disk = Fake::default();
    std::fs::write(&scene.file, [0xff]).unwrap();
    assert!(scene.change(&disk, 1, NEW, None, true, &mut || {}).is_err());
    assert_eq!(std::fs::read(&scene.file).unwrap(), [0xff]);
    assert_eq!(text(&scene.backup), OLDER);
    std::fs::remove_file(&scene.file).unwrap();
    assert!(scene.change(&disk, 2, NEW, None, true, &mut || {}).is_ok());
    assert_eq!(text(&scene.file), NEW);
}
