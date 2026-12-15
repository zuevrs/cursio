//! A file that has the name of a picture and is no plain file, or is too big to be drawn, is the card of a file that is not text and is not handed to the loader of pictures, which reads a file to its
//! end (`preview_open`): a pipe named `shot.png` in a folder from an archive does not hold the window, and a picture of a gigabyte does not fill its memory.

use super::follow_tests::{Folder, open, said, show};
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_picture_of_a_size_that_is_drawn_is_one_and_a_file_that_is_too_big_for_one_is_a_card(cx: &mut TestAppContext) {
    let folder = Folder::new("picture-card-size");
    let small = folder.file("small.png");
    std::fs::write(&small, [0u8; 64]).unwrap();
    let big = folder.file("big.png");
    std::fs::File::create(&big).unwrap().set_len(crate::picture_cache::MOST_FILE_BYTES + 1).unwrap();
    let opened = open(cx, &folder.0);
    show(cx, &opened, &small);
    assert_eq!(said(cx, &opened), "image", "a picture of an ordinary size is drawn");
    // The big file has a window of its own, the first being let go of (a window opened under a window waits for itself). In the window of the first the Files card is open now, and with it the frames follow
    // the folder of the pane in front: the tree that was made for this folder is let go of, and a file that lies in no project that the card shows is not opened at all (`preview_root`), so what the
    // card says stays what it was for the small picture.
    drop(opened);
    let other = open(cx, &folder.0);
    show(cx, &other, &big);
    assert_eq!(said(cx, &other), "something else", "a file past the most is the card of a file, and nothing is read of it");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_pipe_that_is_named_as_a_picture_is_a_card_and_is_not_waited_for(cx: &mut TestAppContext) {
    let folder = Folder::new("picture-card-pipe");
    let pipe = folder.file("shot.png");
    let at = std::ffi::CString::new(pipe.to_str().unwrap()).unwrap();
    // SAFETY: `at` is a string that ends in NUL and lives through the call, and the mode is a plain number.
    assert_eq!(unsafe { libc::mkfifo(at.as_ptr(), 0o600) }, 0);
    let opened = open(cx, &folder.0);
    show(cx, &opened, &pipe);
    assert_eq!(said(cx, &opened), "something else");
}
