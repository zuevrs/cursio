//! The size that a picture says under it (`picture_size_by`) is asked of the disk on a thread of its own: a click on a picture in a folder that does not answer holds no window.

use super::picture_size_by;
use crate::stuck_disk::place_of;
use crate::testkit::stuck_disk::{hold_out, until_back};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

#[test]
fn a_picture_that_the_disk_answers_for_has_the_size_that_it_says() {
    let dir = crate::testkit::scratch::fresh("picture-size-answers");
    assert_eq!(picture_size_by(&dir.join("shot.png"), |_| 4096), 4096);
}

#[test]
fn a_picture_in_a_folder_that_does_not_answer_has_no_size_to_say_and_holds_no_click() {
    let dir = crate::testkit::scratch::fresh("picture-size-stuck");
    let place = place_of("picture", &dir);
    let release = hold_out(&place);
    let asked = Arc::new(AtomicUsize::new(0));
    let counted = asked.clone();
    let size = picture_size_by(&dir.join("shot.png"), move |_| {
        counted.fetch_add(1, Ordering::SeqCst);
        4096
    });
    assert_eq!(size, 0, "the click is told at once that there is no size to say");
    assert_eq!(asked.load(Ordering::SeqCst), 0, "the disk is not asked a second time while the first question is out");
    release.send(()).unwrap();
    until_back(&place);
    assert_eq!(picture_size_by(&dir.join("shot.png"), |_| 4096), 4096, "the disk is asked again once it has come back");
}
