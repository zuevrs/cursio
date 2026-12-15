//! What the disk says of a picture that is opened (`picture_facts_by`: its size, and whether it is a file that a picture is drawn from) is asked of it on a thread of its own: a click on a picture in a
//! folder that does not answer holds no window.

use super::{picture_facts_by, picture_on_disk};
use crate::stuck_disk::place_of;
use crate::testkit::stuck_disk::{hold_out, until_back};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

// Mended to the new fact: the question carries one more answer, whether the file is drawn, and the answer for a folder that is held out is the picture as it always was (drawn, with no size).
#[test]
fn a_picture_that_the_disk_answers_for_has_the_size_that_it_says() {
    let dir = crate::testkit::scratch::fresh("picture-size-answers");
    assert_eq!(picture_facts_by(&dir.join("shot.png"), |_| (4096, true)), (4096, true));
}

#[test]
fn a_picture_in_a_folder_that_does_not_answer_has_no_size_to_say_and_holds_no_click() {
    let dir = crate::testkit::scratch::fresh("picture-size-stuck");
    let place = place_of("picture", &dir);
    let release = hold_out(&place);
    let asked = Arc::new(AtomicUsize::new(0));
    let counted = asked.clone();
    let facts = picture_facts_by(&dir.join("shot.png"), move |_| {
        counted.fetch_add(1, Ordering::SeqCst);
        (4096, true)
    });
    assert_eq!(facts, (0, true), "the click is told at once that there is no size to say");
    assert_eq!(asked.load(Ordering::SeqCst), 0, "the disk is not asked a second time while the first question is out");
    release.send(()).unwrap();
    until_back(&place);
    assert_eq!(picture_facts_by(&dir.join("shot.png"), |_| (4096, true)), (4096, true), "the disk is asked again once it has come back");
}

#[test]
fn a_picture_file_is_drawn_up_to_the_most_and_a_bigger_file_or_a_folder_is_not() {
    let dir = crate::testkit::scratch::fresh("picture-on-disk");
    std::fs::write(dir.join("shot.png"), [0u8; 100]).unwrap();
    assert_eq!(picture_on_disk(&dir.join("shot.png")), (100, true));
    let big = std::fs::File::create(dir.join("big.png")).unwrap();
    big.set_len(crate::picture_cache::MOST_FILE_BYTES).unwrap();
    assert_eq!(picture_on_disk(&dir.join("big.png")), (crate::picture_cache::MOST_FILE_BYTES, true), "the most that is drawn");
    big.set_len(crate::picture_cache::MOST_FILE_BYTES + 1).unwrap();
    assert_eq!(picture_on_disk(&dir.join("big.png")), (crate::picture_cache::MOST_FILE_BYTES + 1, false), "one byte more is a file to open in its own program");
    std::fs::create_dir(dir.join("folder.png")).unwrap();
    assert!(!picture_on_disk(&dir.join("folder.png")).1, "a folder is no picture");
    assert_eq!(picture_on_disk(&dir.join("gone.png")), (0, true), "a file that is not there is asked for as it was: the picture says that it is gone");
}
