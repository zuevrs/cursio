//! What the disk says of a picture that is opened (`picture_facts_by`: its size, and whether it is a file that a picture is drawn from) is asked of it on a thread of its own: a click on a picture in a
//! folder that does not answer holds no window.

use super::{Looks, picture_facts_by, picture_on_disk};
use crate::stuck_disk::place_of;
use crate::testkit::stuck_disk::{hold_out, until_back};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

// Mended to the new fact: the question carries one more answer, what the file is (`Looks`: drawn, a card of a file that is not text, or the card of a file that is not a picture), and the answer for a folder that is held out is the picture as it always was (drawn, with no size).
#[test]
fn a_picture_that_the_disk_answers_for_has_the_size_that_it_says() {
    let dir = crate::testkit::scratch::fresh("picture-size-answers");
    assert_eq!(picture_facts_by(&dir.join("shot.png"), |_| (4096, Looks::Drawn)), (4096, Looks::Drawn));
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
        (4096, Looks::Drawn)
    });
    assert_eq!(facts, (0, Looks::Drawn), "the click is told at once that there is no size to say");
    assert_eq!(asked.load(Ordering::SeqCst), 0, "the disk is not asked a second time while the first question is out");
    release.send(()).unwrap();
    until_back(&place);
    assert_eq!(picture_facts_by(&dir.join("shot.png"), |_| (4096, Looks::Drawn)), (4096, Looks::Drawn), "the disk is asked again once it has come back");
}

// Mended to the new fact: the files of this test begin as a picture does (a file of zeros was a picture that is drawn, and is a file that is not a picture now: `a_file_named_as_a_picture_that_begins_with_no_picture_is_none`).
#[test]
fn a_picture_file_is_drawn_up_to_the_most_and_a_bigger_file_or_a_folder_is_not() {
    let dir = crate::testkit::scratch::fresh("picture-on-disk");
    let head = crate::testkit::picture_heads::png(1, 1);
    std::fs::write(dir.join("shot.png"), &head).unwrap();
    assert_eq!(picture_on_disk(&dir.join("shot.png")), (head.len() as u64, Looks::Drawn));
    std::fs::write(dir.join("big.png"), &head).unwrap();
    let big = std::fs::OpenOptions::new().write(true).open(dir.join("big.png")).unwrap();
    big.set_len(crate::picture_cache::MOST_FILE_BYTES).unwrap();
    assert_eq!(picture_on_disk(&dir.join("big.png")), (crate::picture_cache::MOST_FILE_BYTES, Looks::Drawn), "the most that is drawn");
    big.set_len(crate::picture_cache::MOST_FILE_BYTES + 1).unwrap();
    assert_eq!(picture_on_disk(&dir.join("big.png")), (crate::picture_cache::MOST_FILE_BYTES + 1, Looks::Card), "one byte more is a file to open in its own program");
    std::fs::create_dir(dir.join("folder.png")).unwrap();
    assert_eq!(picture_on_disk(&dir.join("folder.png")).1, Looks::Card, "a folder is no picture");
    assert_eq!(picture_on_disk(&dir.join("gone.png")), (0, Looks::Drawn), "a file that is not there is asked for as it was: the picture says that it is gone");
}

/// What GPUI would make an empty box of: the pointer that Git LFS leaves where a picture was not fetched, the `._shot.png` that a Mac writes beside a file on a disk that has no place for its notes (it begins
/// with a number of its own, and its name is the picture's), a file of no bytes and a file of plain text.
#[test]
fn a_file_named_as_a_picture_that_begins_with_no_picture_is_none() {
    let dir = crate::testkit::scratch::fresh("picture-on-disk-none");
    let pointer = "version https://git-lfs.github.com/spec/v1\noid sha256:4d7a214614ab2935c943f9e0ff69d22eadbb8f32b1258daaa5e2ca24d17e2393\nsize 12345\n";
    std::fs::write(dir.join("logo.png"), pointer).unwrap();
    assert_eq!(picture_on_disk(&dir.join("logo.png")), (pointer.len() as u64, Looks::NotPicture), "a pointer is a text and no picture");
    let mut notes = vec![0x00, 0x05, 0x16, 0x07, 0x00, 0x02, 0x00, 0x00];
    notes.extend(b"Mac OS X        ");
    notes.resize(120, 0);
    std::fs::write(dir.join("._logo.png"), &notes).unwrap();
    assert_eq!(picture_on_disk(&dir.join("._logo.png")), (120, Looks::NotPicture), "the notes of a Mac that are named as the picture are no picture");
    std::fs::write(dir.join("empty.png"), "").unwrap();
    assert_eq!(picture_on_disk(&dir.join("empty.png")), (0, Looks::NotPicture), "a file of no bytes is no picture");
    // A file that begins as a picture of another kind than its name says is one (`picture_cache::head_is_a_picture`).
    let jpeg = crate::testkit::picture_heads::jpeg(1, 1, false);
    std::fs::write(dir.join("photo.png"), &jpeg).unwrap();
    assert_eq!(picture_on_disk(&dir.join("photo.png")), (jpeg.len() as u64, Looks::Drawn));
}
