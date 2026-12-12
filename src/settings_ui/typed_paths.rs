//! A path that a person types into a field of the settings (a folder to look for projects in, a file to send to a Computer) is asked of the disk on a thread of its own and waited for a blink
//! (`stuck_disk`), so a mount that does not answer holds no key. A path that did not answer is not known to be gone and not known to be a file: what is safe to do then is said below.

use std::path::Path;

/// Whether a folder that was typed as a place to look for projects in is a folder, as far as is known. One that did not answer is let through: the look for projects runs out of the way of the window and says
/// what it found there.
pub(super) fn folder_is_there(folder: &Path) -> bool {
    crate::stuck_disk::is_dir_in("root", folder).unwrap_or(true)
}

/// Whether the path that was typed for a file to send is a file here. One that did not answer is no file that is known: it goes the way of a folder to fetch into, as a path that is not there does, and the
/// transfer, which runs out of the way of the window, says how it ended.
pub(super) fn file_is_there(path: &Path) -> bool {
    crate::stuck_disk::is_file_in("move", path).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stuck_disk::place_of;
    use crate::testkit::stuck_disk::{hold_out, until_back};

    #[test]
    fn a_path_that_answers_is_what_it_says() {
        let dir = crate::testkit::scratch::fresh("typed-answers");
        let file = dir.join("one.txt");
        std::fs::write(&file, "x").unwrap();
        assert!(folder_is_there(&dir));
        assert!(!folder_is_there(&dir.join("gone")), "a folder that is not there is not there");
        assert!(file_is_there(&file));
        assert!(!file_is_there(&dir), "a folder is no file to send");
    }

    #[test]
    fn a_path_in_a_folder_that_does_not_answer_holds_no_key_and_is_judged_by_what_is_safe() {
        let parent = crate::testkit::scratch::fresh("typed-stuck");
        let file = parent.join("one.txt");
        std::fs::write(&file, "x").unwrap();
        let (roots, moves) = (place_of("root", &parent), place_of("move", &parent));
        let (release_roots, release_moves) = (hold_out(&roots), hold_out(&moves));
        assert!(folder_is_there(&parent.join("code")), "a folder that did not answer is let through");
        assert!(!file_is_there(&file), "a file that did not answer is not sent: it is a path to fetch into");
        release_roots.send(()).unwrap();
        release_moves.send(()).unwrap();
        until_back(&roots);
        until_back(&moves);
        assert!(!folder_is_there(&parent.join("code")), "asked again once it has come back");
        assert!(file_is_there(&file), "asked again once it has come back");
    }
}
