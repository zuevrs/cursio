//! Which files begin as a picture does (`head_is_a_picture`): the look that GPUI takes of a file before it decodes it, so that a file that is named as a picture and that GPUI would make an empty box of is
//! known before it is drawn.

use super::*;
use crate::testkit::picture_heads as heads;

/// Whether a file that is named `shot.png` and holds `bytes` begins as a picture.
fn begins_as_a_picture(bytes: &[u8]) -> bool {
    let dir = crate::testkit::scratch::fresh("picture-head");
    std::fs::write(dir.join("shot.png"), bytes).unwrap();
    head_is_a_picture(&dir.join("shot.png"))
}

#[test]
fn every_kind_that_is_drawn_begins_as_a_picture_whatever_the_file_is_named() {
    assert!(begins_as_a_picture(&heads::png(1, 1)));
    assert!(begins_as_a_picture(&heads::jpeg(1, 1, false)));
    assert!(begins_as_a_picture(&heads::gif(1, 1)));
    assert!(begins_as_a_picture(&heads::webp("VP8L", 1, 1)));
    assert!(begins_as_a_picture(&heads::bmp(1, 1)));
}

#[test]
fn a_pointer_of_git_lfs_the_notes_of_a_mac_a_text_and_a_file_of_no_bytes_do_not() {
    assert!(!begins_as_a_picture(b"version https://git-lfs.github.com/spec/v1\noid sha256:4d7a214614ab2935c943f9e0ff69d22eadbb8f32b1258daaa5e2ca24d17e2393\nsize 12345\n"));
    // The first bytes of a file of notes that a Mac writes beside a file (the number of its kind, then its version).
    assert!(!begins_as_a_picture(&[0x00, 0x05, 0x16, 0x07, 0x00, 0x02, 0x00, 0x00, b'M', b'a', b'c', b' ', b'O', b'S', b' ', b'X']));
    assert!(!begins_as_a_picture(b"just some words that a person put in a file"));
    assert!(!begins_as_a_picture(&[]));
}

#[test]
fn a_file_that_cannot_be_read_is_let_be_for_the_loader_to_say_so() {
    let dir = crate::testkit::scratch::fresh("picture-head-gone");
    assert!(head_is_a_picture(&dir.join("gone.png")), "a file that is not there: the picture says that it is gone");
}
