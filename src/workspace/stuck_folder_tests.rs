//! A folder on a mount that does not answer is not a window that stands still: it is a folder that is not answering, said so in a moment (`stuck_disk`). The stand-in for the mount is a question
//! that does not come back.

use super::project_follow::folder_trouble_by;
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
