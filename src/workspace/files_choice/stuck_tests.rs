//! A project on a mount that does not answer: a name typed for a new file or folder is not made on the thread that handles Enter. The disk is asked on a thread of its own and waited for a moment,
//! so a folder that does not answer holds no press and has nothing made in it.

use super::*;
use crate::testkit::stuck_disk::{hold_out, until_back};
use std::time::{Duration, Instant};

#[test]
fn a_project_whose_folder_does_not_answer_makes_nothing_and_holds_no_press_of_enter() {
    let root = crate::testkit::scratch::fresh("new-entry-stuck");
    let page = root.join("docs").join("page.md");
    assert_eq!(made_within(&root, "docs/page.md", Make::File), Some(Ok(page.clone())), "the disk answers: what is named is made");
    assert!(page.is_file());
    assert_eq!(made_within(&root, "docs/page.md", Make::File), Some(Err("There is something with that name already".to_string())), "and a name that is taken says so");
    // The folder of the project stops answering.
    let release = hold_out(&root);
    let began = Instant::now();
    assert_eq!(made_within(&root, "other.md", Make::File), None, "a folder that does not answer is not waited for");
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_millis(500)), "the press of Enter was held by a disk that does not answer");
    assert!(!root.join("other.md").exists(), "and nothing was made while it did not");
    release.send(()).unwrap();
    until_back(&root);
    assert_eq!(made_within(&root, "other.md", Make::File), Some(Ok(root.join("other.md"))), "once the folder answers the name is made");
}
