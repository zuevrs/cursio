//! The listening to the folder of a project (`listen_to_by`) is begun on a thread of the disk's own, so the frame that asks for it does not wait for a folder on a mount that does not answer.

use super::listen_to_by;
use crate::stuck_disk::place_of;
use crate::testkit::stuck_disk::{hold_out, until_back};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

#[test]
fn a_folder_that_answers_is_listened_to_by_what_it_says() {
    let dir = crate::testkit::scratch::fresh("listen-answers");
    assert_eq!(listen_to_by(&dir, |_| Ok::<_, String>(7)), Some(Ok(7)));
    assert_eq!(
        listen_to_by(&dir, |_| Err::<u8, _>("it is not a clone".to_string())),
        Some(Err("it is not a clone".to_string())),
        "what the system says against listening comes through, and is no folder that does not answer"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_folder_that_does_not_answer_holds_no_frame_and_is_listened_to_once_it_has_come_back() {
    let dir = crate::testkit::scratch::fresh("listen-stuck");
    let place = place_of("listening", &dir);
    let release = hold_out(&place);
    let begun = Arc::new(AtomicUsize::new(0));
    let counted = begun.clone();
    let asked = listen_to_by(&dir, move |_| {
        counted.fetch_add(1, Ordering::SeqCst);
        Ok::<_, String>(7)
    });
    assert_eq!(asked, None, "the frame is told at once that the folder did not answer");
    assert_eq!(begun.load(Ordering::SeqCst), 0, "no second start is made while the first is out");
    release.send(()).unwrap();
    until_back(&place);
    assert_eq!(listen_to_by(&dir, |_| Ok::<_, String>(7)), Some(Ok(7)), "the folder is asked again once it has come back");
    let _ = std::fs::remove_dir_all(&dir);
}
