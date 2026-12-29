//! The shadow stores that hold no checkpoint at all, and what takes them away (`prune_shadows`).
//!
//! A shadow store is the git folder that Cursio makes for a project that has no git of its own, and a snapshot writes the project's files into it as git objects BEFORE the ref
//! that makes them a checkpoint exists. A snapshot that is given up (it came after the turn had gone on, the project was too big, git failed) leaves its objects with nothing that
//! keeps them, and a store was taken away only when its project folder was gone: the store of a folder that is still there (a scratch folder that is used again and again, `/tmp`)
//! kept the objects of every snapshot that came to nothing, for good. One such store held 183 MB and not one checkpoint.
//!
//! A store with no ref has nothing that Undo All can go back to, so taking it away loses nobody's work, and the next snapshot of the folder makes it again. It is taken only when
//! nothing has written in it for a day, so that the first snapshot of a big folder, which writes for minutes before its ref is made, is never cut under. Whatever cannot be read is
//! taken for a store that is in use: nothing here is done on a guess.

use std::path::Path;
use std::time::{Duration, SystemTime};

/// How long nothing may have written in a store that holds no checkpoint before it is taken away.
pub(super) const EMPTY_STORE_IDLE: Duration = Duration::from_secs(24 * 3600);

/// Takes away every store in `shadows` that holds no ref and that nothing has written in for `EMPTY_STORE_IDLE` by `now`, and says how many went. A file that is no store (a name
/// that does not end in `.git`, or one that is no folder) is never touched.
pub(super) fn take_empty_in(shadows: &Path, now: SystemTime) -> usize {
    let Ok(entries) = std::fs::read_dir(shadows) else { return 0 };
    let mut removed = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        // `file_type` of an entry does not follow a link: a link named like a store is not one.
        let is_store_folder = entry.file_type().is_ok_and(|kind| kind.is_dir()) && path.extension().is_some_and(|ext| ext == "git");
        if is_store_folder && !holds_a_ref(&path) && idle_for(&path, now).is_some_and(|idle| idle >= EMPTY_STORE_IDLE) && std::fs::remove_dir_all(&path).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// Whether the store has a ref of any kind: a file anywhere under `refs` (git makes one file for each ref, and leaves the folders when it takes a ref away, so folders alone are no ref), or a
/// line of `packed-refs` that is a ref (`git gc` moves the refs there, and then no file is left under `refs`). What cannot be read may hold one, and so says yes.
fn holds_a_ref(git_dir: &Path) -> bool {
    packed_refs_hold_one(git_dir) || any_file_below(&git_dir.join("refs"))
}

fn packed_refs_hold_one(git_dir: &Path) -> bool {
    match std::fs::read_to_string(git_dir.join("packed-refs")) {
        // The header is a line of `#`, and a line of `^` is the commit that a tag points at: neither is a ref.
        Ok(text) => text.lines().any(|line| !line.trim().is_empty() && !line.starts_with('#') && !line.starts_with('^')),
        Err(error) => error.kind() != std::io::ErrorKind::NotFound,
    }
}

fn any_file_below(dir: &Path) -> bool {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => return error.kind() != std::io::ErrorKind::NotFound,
    };
    for entry in entries {
        let Ok(entry) = entry else { return true };
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => {
                if any_file_below(&entry.path()) {
                    return true;
                }
            }
            // A file, a link, or a thing that cannot be told: a ref, as far as this goes.
            _ => return true,
        }
    }
    false
}

/// How long nothing has written in the store, by `now`: the newest change of the folder, of what is directly in it, and of what is directly in `objects` (a loose object is a file in a folder of
/// two hex digits, and that folder changes when the file is made, so a snapshot that is under way keeps it young). None where that cannot be known, and for a change that is after `now` (a clock
/// that was put back): such a store is not idle.
fn idle_for(git_dir: &Path, now: SystemTime) -> Option<Duration> {
    let changed = |meta: std::io::Result<std::fs::Metadata>| meta.and_then(|meta| meta.modified()).ok();
    let mut newest = changed(std::fs::metadata(git_dir))?;
    for entry in std::fs::read_dir(git_dir).ok()?.flatten() {
        newest = newest.max(changed(entry.metadata())?);
        if entry.file_name() == "objects" {
            for folder in std::fs::read_dir(entry.path()).ok()?.flatten() {
                newest = newest.max(changed(folder.metadata())?);
            }
        }
    }
    now.duration_since(newest).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const DAY: Duration = EMPTY_STORE_IDLE;

    /// A folder of this test's own, with a `shadows` folder in it.
    fn shadows(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("cursio-shadow-prune-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("shadows")).expect("a folder to keep the stores in");
        root.join("shadows")
    }

    /// A store as `git init --bare` leaves one, with some loose objects in it and no ref.
    fn store(shadows: &Path, name: &str) -> PathBuf {
        let git = shadows.join(format!("{name}.git"));
        for folder in ["refs/heads", "refs/tags", "objects/info", "objects/pack", "objects/ab", "objects/cd", "hooks", "info"] {
            std::fs::create_dir_all(git.join(folder)).expect("a folder of the store");
        }
        std::fs::write(git.join("HEAD"), "ref: refs/heads/master\n").expect("HEAD");
        std::fs::write(git.join("cursio-root"), "/some/folder").expect("the marker");
        std::fs::write(git.join("index"), vec![1u8; 4096]).expect("the index");
        std::fs::write(git.join("objects/ab/0123"), vec![7u8; 100_000]).expect("an object");
        std::fs::write(git.join("objects/cd/4567"), vec![7u8; 100_000]).expect("an object");
        git
    }

    fn put(git: &Path, at: &str, text: &str) {
        let file = git.join(at);
        std::fs::create_dir_all(file.parent().expect("a parent")).expect("a folder for the ref");
        std::fs::write(file, text).expect("a file of the store");
    }

    /// A moment well after everything that a test has just written.
    fn after(by: Duration) -> SystemTime {
        SystemTime::now() + by
    }

    #[test]
    fn a_store_with_no_ref_that_nothing_has_written_in_for_a_day_goes_whole_and_the_folder_it_was_made_of_is_not_touched() {
        let shadows = shadows("idle");
        let git = store(&shadows, "aaaa");
        let project = shadows.parent().unwrap().join("project");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(project.join("notes.txt"), "mine").unwrap();
        assert_eq!(take_empty_in(&shadows, after(DAY + Duration::from_secs(60))), 1);
        assert!(!git.exists(), "the store of a snapshot that came to nothing is gone");
        assert_eq!(std::fs::read_to_string(project.join("notes.txt")).unwrap(), "mine");
        let _ = std::fs::remove_dir_all(shadows.parent().unwrap());
    }

    #[test]
    fn a_store_that_was_written_in_within_the_day_is_kept_for_a_first_snapshot_may_be_under_way() {
        let shadows = shadows("young");
        let git = store(&shadows, "bbbb");
        assert_eq!(take_empty_in(&shadows, after(Duration::from_secs(60))), 0, "a minute old");
        assert_eq!(take_empty_in(&shadows, after(DAY - Duration::from_secs(3600))), 0, "a day less an hour");
        assert!(git.join("objects/ab/0123").is_file());
        let _ = std::fs::remove_dir_all(shadows.parent().unwrap());
    }

    #[test]
    fn a_store_that_holds_a_checkpoint_is_kept_however_long_it_has_been_idle() {
        let shadows = shadows("ref");
        let git = store(&shadows, "cccc");
        put(&git, "refs/cursio/checkpoints/chat-1/1", "0123456789012345678901234567890123456789\n");
        assert_eq!(take_empty_in(&shadows, after(DAY * 400)), 0);
        assert!(git.join("objects/cd/4567").is_file());
        let _ = std::fs::remove_dir_all(shadows.parent().unwrap());
    }

    #[test]
    fn a_store_whose_refs_were_packed_by_git_is_kept_though_no_file_is_left_under_refs() {
        let shadows = shadows("packed");
        let git = store(&shadows, "dddd");
        put(
            &git,
            "packed-refs",
            "# pack-refs with: peeled fully-peeled sorted \n0123456789012345678901234567890123456789 refs/cursio/checkpoints/chat-1/1\n0123456789012345678901234567890123456789 refs/cursio/checkpoints/chat-1/2\n",
        );
        assert_eq!(take_empty_in(&shadows, after(DAY * 400)), 0, "the checkpoints are in packed-refs");
        assert!(git.join("objects/ab/0123").is_file());
        let _ = std::fs::remove_dir_all(shadows.parent().unwrap());
    }

    #[test]
    fn a_packed_refs_file_with_only_its_header_and_the_folders_that_a_deleted_ref_leaves_are_no_ref() {
        let shadows = shadows("none");
        let git = store(&shadows, "eeee");
        // What is left after every checkpoint was taken away: the header, a peeled line of no ref, and the folders of the scope.
        put(&git, "packed-refs", "# pack-refs with: peeled fully-peeled sorted \n\n^0123456789012345678901234567890123456789\n");
        std::fs::create_dir_all(git.join("refs/cursio/checkpoints/chat-1")).unwrap();
        assert_eq!(take_empty_in(&shadows, after(DAY + Duration::from_secs(60))), 1);
        assert!(!git.exists());
        let _ = std::fs::remove_dir_all(shadows.parent().unwrap());
    }

    #[test]
    fn a_ref_that_cannot_be_told_from_the_lock_of_one_in_the_making_keeps_the_store() {
        let shadows = shadows("lock");
        let git = store(&shadows, "ffff");
        put(&git, "refs/cursio/checkpoints/chat-1/3.lock", "");
        assert_eq!(take_empty_in(&shadows, after(DAY * 3)), 0, "a lock file is a file under refs: the store is kept");
        let _ = std::fs::remove_dir_all(shadows.parent().unwrap());
    }

    #[test]
    fn a_clock_that_was_put_back_makes_no_store_idle() {
        let shadows = shadows("clock");
        let git = store(&shadows, "1111");
        let before = SystemTime::now() - DAY * 30;
        assert_eq!(take_empty_in(&shadows, before), 0, "every change is after `now`");
        assert!(git.is_dir());
        let _ = std::fs::remove_dir_all(shadows.parent().unwrap());
    }

    #[test]
    fn only_a_store_is_taken_and_only_the_idle_empty_ones_of_several() {
        let shadows = shadows("several");
        let empty = store(&shadows, "2222");
        let kept = store(&shadows, "3333");
        put(&kept, "refs/cursio/checkpoints/pane-3/9", "0123456789012345678901234567890123456789\n");
        std::fs::write(shadows.join("notes.txt"), "not a store").unwrap();
        std::fs::create_dir_all(shadows.join("a-folder")).unwrap();
        std::fs::write(shadows.join("a-file.git"), "a file named like a store").unwrap();
        assert_eq!(take_empty_in(&shadows, after(DAY * 2)), 1);
        assert!(!empty.exists() && kept.is_dir());
        assert!(shadows.join("notes.txt").is_file() && shadows.join("a-folder").is_dir() && shadows.join("a-file.git").is_file());
        assert_eq!(take_empty_in(&shadows.join("not-here"), after(DAY * 2)), 0, "a folder that is not there has no store");
        let _ = std::fs::remove_dir_all(shadows.parent().unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn a_link_named_like_a_store_is_not_one_and_what_it_points_at_is_never_reached() {
        let shadows = shadows("link");
        let outside = shadows.parent().unwrap().join("outside.git");
        std::fs::create_dir_all(outside.join("objects")).unwrap();
        std::fs::write(outside.join("keep.txt"), "not a store of ours").unwrap();
        std::os::unix::fs::symlink(&outside, shadows.join("linked.git")).unwrap();
        assert_eq!(take_empty_in(&shadows, after(DAY * 3)), 0);
        assert!(outside.join("keep.txt").is_file() && shadows.join("linked.git").exists());
        let _ = std::fs::remove_dir_all(shadows.parent().unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn an_object_folder_that_a_snapshot_has_just_written_in_keeps_a_store_that_is_otherwise_old() {
        let shadows = shadows("objects");
        let git = store(&shadows, "4444");
        let old = SystemTime::now() - DAY * 10;
        // Everything that a store holds is ten days old, but the folder of two hex digits that an object was just made in.
        for entry in std::fs::read_dir(&git).unwrap().flatten() {
            std::fs::File::open(entry.path()).unwrap().set_modified(old).unwrap();
        }
        for folder in std::fs::read_dir(git.join("objects")).unwrap().flatten() {
            std::fs::File::open(folder.path()).unwrap().set_modified(old).unwrap();
        }
        std::fs::File::open(&git).unwrap().set_modified(old).unwrap();
        // Ten days old all through: idle.
        assert!(idle_for(&git, SystemTime::now()).unwrap() >= DAY * 9);
        std::fs::File::open(git.join("objects/cd")).unwrap().set_modified(SystemTime::now()).unwrap();
        assert!(idle_for(&git, SystemTime::now()).unwrap() < Duration::from_secs(60), "the change of a folder of objects counts");
        assert_eq!(take_empty_in(&shadows, SystemTime::now() + Duration::from_secs(60)), 0);
        assert!(git.is_dir());
        let _ = std::fs::remove_dir_all(shadows.parent().unwrap());
    }
}
