//! What the Projects page tells a person who typed a folder that is said from nowhere (`projects`, not `~/projects` and not a whole path): how to say it, with an example of a folder at the root of
//! the disk as the system the window runs on writes one. The window of a test is a Mac's unless the body says it is a PC's (`keymap::windows::as_a_pc`).

use super::say_it_from_words;
use crate::keymap::windows::as_a_pc;

#[test]
fn the_example_of_a_folder_at_the_root_of_the_disk_is_one_that_the_system_writes() {
    assert_eq!(say_it_from_words(), "Say it from the home folder (~/code) or from the root of the disk (/srv/git)");
    as_a_pc(|| assert_eq!(say_it_from_words(), r"Say it from the home folder (~/code) or from the root of the disk (C:\Work\git)"));
}
