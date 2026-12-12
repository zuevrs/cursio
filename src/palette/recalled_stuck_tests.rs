//! A file that was picked lately lies in a folder that does not answer: it is left out of the list for as long as the folder is silent, and the
//! list is not held by it (the list is made on the window's thread, when the one search is opened or typed in).

use super::*;
use crate::testkit::stuck_disk::{hold_out, until_back};
use std::time::{Duration, Instant};

#[test]
fn a_file_picked_lately_in_a_folder_that_does_not_answer_is_left_out_and_holds_no_press() {
    let dir = crate::testkit::scratch::fresh("recalled-stuck");
    let (here, gone) = (dir.join("here.rs"), dir.join("gone.rs"));
    std::fs::write(&here, "fn main() {}\n").unwrap();
    let (key_here, key_gone) = (format!("file:{}", here.display()), format!("file:{}", gone.display()));
    assert!(recalled(&[], &key_here).is_some(), "the disk answers: a file that is there is found again");
    assert!(recalled(&[], &key_gone).is_none(), "and one that is not is not");
    // The folder stops answering.
    let place = crate::stuck_disk::place_of("recent_file", &dir);
    let release = hold_out(&place);
    let began = Instant::now();
    assert!(recalled(&[], &key_here).is_none(), "a file whose folder does not answer is left out of the list");
    assert!(recalled(&[], &key_gone).is_none());
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_millis(500)), "the list was held by a disk that does not answer");
    release.send(()).unwrap();
    until_back(&place);
    assert!(recalled(&[], &key_here).is_some(), "and the file is back in the list once the folder answers");
}
