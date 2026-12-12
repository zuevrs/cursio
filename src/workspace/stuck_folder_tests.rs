//! A folder on a mount that does not answer is not a window that stands still: it is a folder that is not answering, said so in a moment (`stuck_disk`). The stand-in for the mount is a question
//! that does not come back.

use super::project_follow::{folder_asked, folder_cannot_be_gone_to, folder_trouble_by};
use crate::testkit::stuck_disk::{hold_out, until_back};
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[test]
fn a_folder_that_does_not_answer_is_told_so_in_a_moment_and_is_not_waited_for_again() {
    let place = std::env::temp_dir().join(format!("cursio-stuck-folder-{}", std::process::id()));
    let (release, held) = mpsc::channel::<()>();
    let began = Instant::now();
    let said = folder_trouble_by(&place, move |_| {
        let _ = held.recv();
        None
    });
    assert_eq!(said, Some("is not answering"));
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)), "the window was held for a moment and not for the time the system takes");
    let again = Instant::now();
    assert_eq!(folder_trouble_by(&place, |_| None), Some("is not answering"), "while the first question is out the folder is not asked again");
    assert!(again.elapsed() < crate::testkit::slack_for(Duration::from_millis(500)), "and the window does not wait for it a second time");
    release.send(()).unwrap();
}

#[test]
fn a_folder_that_answers_says_what_is_wrong_with_it_or_nothing() {
    let place = std::env::temp_dir().join(format!("cursio-stuck-folder-ok-{}", std::process::id()));
    assert_eq!(folder_trouble_by(&place, |_| Some("is not a folder")), Some("is not a folder"));
    assert_eq!(folder_trouble_by(&place, |_| None), None);
}

#[test]
fn a_click_that_goes_back_to_a_folder_is_told_when_it_is_gone_or_does_not_answer_and_waits_for_no_disk() {
    let dir = crate::testkit::scratch::fresh("click-folder");
    let gone = dir.join("gone");
    assert_eq!(folder_asked(&dir), Some(true));
    assert_eq!(folder_cannot_be_gone_to(&dir), None, "a folder that is there is gone to without a word");
    let said = folder_cannot_be_gone_to(&gone).expect("a folder that is gone is said to be");
    assert!(said.ends_with("is not there any more."), "{said}");
    // The folder stops answering: it is the folder itself that the question is out for (`folder_asked`).
    let release = hold_out(&dir);
    let began = Instant::now();
    assert_eq!(folder_asked(&dir), None, "a folder that has not answered is not known to be gone");
    let said = folder_cannot_be_gone_to(&dir).expect("and is said not to answer");
    assert!(said.ends_with("is not answering."), "{said}");
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_millis(500)), "the click was held by a disk that does not answer");
    release.send(()).unwrap();
    until_back(&dir);
    assert_eq!(folder_cannot_be_gone_to(&dir), None, "and once it has answered it is gone to");
}

#[test]
fn the_folder_of_a_task_that_a_disk_has_not_answered_for_is_not_said_to_be_taken_and_holds_no_press() {
    let dir = crate::testkit::scratch::fresh("task-folder");
    let (taken, free) = (dir.join("fix-bug"), dir.join("add-help"));
    std::fs::create_dir(&taken).unwrap();
    assert!(super::isolation::folder_in_use(&taken), "the disk answers: a folder that is there is taken");
    assert!(!super::isolation::folder_in_use(&free), "and one that is not is free");
    let place = crate::stuck_disk::place_of("worktree", &dir);
    let release = hold_out(&place);
    let began = Instant::now();
    assert!(!super::isolation::folder_in_use(&taken), "a disk that has not answered has not said that the name is taken: the making meets it and goes on to the next number");
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_millis(500)), "the press was held by a disk that does not answer");
    release.send(()).unwrap();
    until_back(&place);
    assert!(super::isolation::folder_in_use(&taken), "and once the folder has answered the name is taken again");
}
