//! The list of files that an `@` in a Thread offers is made by a walk of the folder the agent works in, up to a hundred thousand names. A Thread whose folder is the person's home (the
//! first Thread of a person who has chosen no project is there) walked the Mail, the Photos and the caches of every program, and on a Mac the folders of Documents, Desktop and
//! Downloads each asked the person for leave in the name of a window that had only been typed an `@` into. The home and the folders that hold it are not walked.

use super::*;

#[test]
fn the_home_and_the_folders_that_hold_it_are_too_wide_to_walk_and_a_folder_in_it_is_not() {
    let home = Path::new("/Users/person");
    for root in ["/Users/person", "/Users/person/", "/Users", "/", ""] {
        assert!(too_wide_to_index(Path::new(root), home), "{root:?} holds the home");
    }
    for root in ["/Users/person/Projects/app", "/Users/person/Library", "/Users/person/Documents", "/Users/other", "/Users/personal", "/tmp/work"] {
        assert!(!too_wide_to_index(Path::new(root), home), "{root:?} is a folder to look in");
    }
}
