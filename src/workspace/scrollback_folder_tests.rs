//! The folder that the scrollback of a pane is written in is the person's alone, or nothing is written (t3 of the outbound audit).
//!
//! The folder is `cursio-scrollback` in the temporary folder. A Mac's is the person's own, but `TMPDIR` may name `/tmp`, which is anyone's,
//! and the name of the folder and of the file in it (the number of the process and of the pane) can be worked out: another account can make
//! the folder first, open to all, with a link under the very name of the file that will be written, pointing at a file of the person's.
//! The writer follows a link (a state file kept in a dotfiles repository stays a link), so the text of a terminal would land in that file.

use super::editor_door::scrollback_place;
#[cfg(unix)]
use super::editor_door::scrollback_file;
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use std::os::unix::fs::{symlink, PermissionsExt as _};

#[cfg(unix)]
const OWN: &str = "the person's own file\n";

#[cfg(unix)]
#[test]
fn a_folder_that_someone_made_first_is_not_written_in_and_the_link_that_they_left_in_it_leads_nowhere() {
    let root = Scratch::new("ob-scrollback-open");
    root.create();
    let victim = root.join("victim.txt");
    std::fs::write(&victim, OWN).unwrap();
    let folder = root.join("cursio-scrollback");
    std::fs::create_dir(&folder).unwrap();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o777)).unwrap();
    symlink(&victim, scrollback_file(&folder, 3)).unwrap();
    let said = scrollback_place(&folder, 3, "what a terminal showed\n");
    assert!(said.is_err(), "a folder that others can write in is refused whole: {said:?}");
    assert_eq!(std::fs::read_to_string(&victim).unwrap(), OWN, "the file that the link led to is as it was");
}

#[cfg(unix)]
#[test]
fn a_link_in_the_place_of_the_folder_is_not_the_folder() {
    let root = Scratch::new("ob-scrollback-link");
    root.create();
    let elsewhere = root.join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    std::fs::set_permissions(&elsewhere, std::fs::Permissions::from_mode(0o700)).unwrap();
    let folder = root.join("cursio-scrollback");
    symlink(&elsewhere, &folder).unwrap();
    assert!(scrollback_place(&folder, 1, "text\n").is_err(), "where a link leads is not what the person made");
    assert_eq!(std::fs::read_dir(&elsewhere).unwrap().count(), 0, "and nothing was put there");
}

#[test]
fn a_folder_of_the_persons_own_is_used_again_and_again() {
    let root = Scratch::new("ob-scrollback-own");
    root.create();
    let folder = root.join("cursio-scrollback");
    for text in ["one\n", "two\n"] {
        let place = scrollback_place(&folder, 9, text).expect("written").expect("something to open");
        assert_eq!(std::fs::read_to_string(&place.path).unwrap(), text);
    }
}
