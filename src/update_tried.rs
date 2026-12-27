//! The version that a window began to restart into, kept in a file, so that a build that never had a working window is not started again by itself.
//!
//! The update that goes by itself restarts into the newest version when the person is away. A build that then does not get to a working window is put back (by the person, or on a Mac by the helper that
//! waits for it): the old build starts again, finds the same version waiting, and would begin the same restart at its next quiet moment, a restart of the person's work every few minutes. The version is
//! written down before the new build is started and taken out when a window of that build has worked (`launch_record::healthy`). While it is in the file the switch does not start that version by itself
//! (`blocks`): the card keeps its button, and a press of it is the person's own word and tries once more. A newer version is another version and goes by itself as before.

use std::path::{Path, PathBuf};

/// The file in the data folder.
const FILE: &str = "update-tried";

/// The most that the file is read as: a version is a few letters.
const MOST_READ: u64 = 256;

fn path() -> PathBuf {
    crate::config::data_dir().join(FILE)
}

/// Whether the switch must leave `offered` to the person's press: only a later release can resume unattended restarts after a failure.
pub(crate) fn blocks(tried: Option<&str>, offered: &str) -> bool {
    // A stale feed after rollback must not restart into an older build either.
    tried.is_some_and(|last| !crate::update_version::app_upgrade(last, offered))
}

/// The version that the file at `path` names: none where there is no file, it cannot be read, or what it says is no version.
pub(crate) fn read_at(path: &Path) -> Option<String> {
    let text = crate::os_fs::read_text_up_to(path, MOST_READ)?;
    let word = text.trim();
    crate::update_version::is_version(word).then(|| word.to_string())
}

/// Writes `version` as the one that was begun. A file that cannot be written holds nothing back, as no one is kept from an update by a disk that refuses a few letters.
pub(crate) fn mark_at(path: &Path, version: &str) {
    if crate::update_version::app_release(version) {
        let _ = crate::atomic_file::write(path, format!("{version}\n").as_bytes(), crate::atomic_file::Mode::Usual);
    }
}

/// Takes the file away: the restart did not begin after all, or the build that was begun has worked.
pub(crate) fn clear_at(path: &Path) {
    let _ = std::fs::remove_file(path);
}

/// A failed start and a healthy window can each retire only their own marker.
pub(crate) fn reached_at(path: &Path, running: &str) {
    if read_at(path).as_deref() == Some(running) {
        clear_at(path);
    }
}

/// The version that the data folder names. A test's or a script's window has none, so that what it does is never held back by what a person's window left.
pub(crate) fn read() -> Option<String> {
    crate::update_check::own_run().then(|| read_at(&path())).flatten()
}

/// The restart into `version` is about to begin.
pub(crate) fn mark(version: &str) {
    if crate::update_check::own_run() {
        mark_at(&path(), version);
    }
}

/// The attempt to start this particular version failed. A second window
/// may already have marked a different build while the launcher was open.
pub(crate) fn cancel(version: &str) {
    if crate::update_check::own_run() {
        reached_at(&path(), version);
    }
}

/// This build has had a window that worked: the restart that brought it here is over.
pub(crate) fn reached() {
    if crate::update_check::own_run() {
        reached_at(&path(), env!("CARGO_PKG_VERSION"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;

    fn file(name: &str) -> (Scratch, PathBuf) {
        let dir = Scratch::new(name);
        dir.create();
        let path = dir.path().join(FILE);
        (dir, path)
    }

    #[test]
    fn only_the_version_that_was_begun_is_left_to_the_persons_press() {
        assert!(blocks(Some("0.1.0-alpha.15"), "0.1.0-alpha.15"));
        assert!(!blocks(Some("0.1.0-alpha.15"), "0.1.0-alpha.16"), "a newer version is another version");
        assert!(!blocks(None, "0.1.0-alpha.15"), "nothing was begun");
    }

    #[test]
    fn a_version_is_written_down_read_back_and_taken_out_again() {
        let (_dir, path) = file("tried-round");
        assert_eq!(read_at(&path), None);
        mark_at(&path, "0.1.0-alpha.15");
        assert_eq!(read_at(&path).as_deref(), Some("0.1.0-alpha.15"));
        mark_at(&path, "0.1.0-alpha.16");
        assert_eq!(read_at(&path).as_deref(), Some("0.1.0-alpha.16"), "the latest restart is the one that is held");
        clear_at(&path);
        assert_eq!(read_at(&path), None);
        clear_at(&path);
    }

    #[test]
    fn a_late_start_error_may_only_retire_the_release_that_failed() {
        let (_dir, path) = file("cancel-late");
        let (first, next) = ("1.4.2", "1.5.0");
        mark_at(&path, first);
        mark_at(&path, next);
        reached_at(&path, first);
        assert!(blocks(read_at(&path).as_deref(), next));
        reached_at(&path, next);
        assert!(!blocks(read_at(&path).as_deref(), next));
    }

    #[test]
    fn a_window_that_worked_takes_out_its_own_version_and_no_other() {
        let (_dir, path) = file("tried-reached");
        mark_at(&path, "0.1.0-alpha.15");
        reached_at(&path, "0.1.0-alpha.14");
        assert_eq!(read_at(&path).as_deref(), Some("0.1.0-alpha.15"), "the old build that runs again has not done the work of the new one");
        reached_at(&path, "0.1.0-alpha.15");
        assert_eq!(read_at(&path), None);
    }

    #[test]
    fn a_file_that_is_no_version_says_nothing_and_a_text_that_is_none_is_not_written() {
        let (_dir, path) = file("tried-garbage");
        for text in ["", "\n", "latest\n", "rm -rf /\n", "0.1.0-alpha.15 and more words\n", "\u{0}\u{0}"] {
            std::fs::write(&path, text).unwrap();
            assert_eq!(read_at(&path), None, "{text:?}");
        }
        std::fs::remove_file(&path).unwrap();
        mark_at(&path, "not a version");
        assert!(!path.exists());
    }

    #[test]
    fn a_window_of_a_test_has_no_version_held_and_writes_none() {
        // `own_run` is false in a test: nothing that a test does reaches the data folder of the person who runs it.
        assert_eq!(read(), None);
        mark("0.1.0-alpha.15");
        cancel("0.1.0-alpha.15");
        reached();
    }
}
