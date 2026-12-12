//! Whether the folder of the panels is in a git repository is asked of the disk on a thread of its own (`in_repository_by`): the panels ask it at every frame in which the list of changes is empty, and a
//! folder on a mount that does not answer holds none of them.

use super::in_repository_by;
use crate::stuck_disk::place_of;
use crate::testkit::stuck_disk::{hold_out, until_back};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

#[test]
fn what_the_disk_says_of_the_folder_is_what_is_known_of_it() {
    let dir = crate::testkit::scratch::fresh("repository-says");
    assert!(in_repository_by(&dir, |_| true));
    assert!(!in_repository_by(&dir, |_| false), "a folder that answers that it is in no repository is in none");
}

#[test]
fn a_folder_that_does_not_answer_holds_no_frame_and_is_not_taken_for_one_that_is_in_no_repository() {
    let dir = crate::testkit::scratch::fresh("repository-stuck");
    let place = place_of("repository", &dir);
    let release = hold_out(&place);
    let asked = Arc::new(AtomicUsize::new(0));
    let counted = asked.clone();
    let known = in_repository_by(&dir, move |_| {
        counted.fetch_add(1, Ordering::SeqCst);
        false
    });
    assert!(known, "a folder that did not answer is as if it were in a repository: no repository is offered in it");
    assert_eq!(asked.load(Ordering::SeqCst), 0, "the folder is not asked a second time while the first question is out");
    release.send(()).unwrap();
    until_back(&place);
    assert!(!in_repository_by(&dir, |_| false), "the folder is asked again once it has come back");
}
