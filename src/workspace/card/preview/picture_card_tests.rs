//! A file that has the name of a picture and is no plain file, or is too big to be drawn, is the card of a file that is not text and is not handed to the loader of pictures, which reads a file to its
//! end (`preview_open`): a pipe named `shot.png` in a folder from an archive does not hold the window, and a picture of a gigabyte does not fill its memory. One that is a plain file and begins with no
//! picture's bytes (the pointer that Git LFS leaves in place of a picture, a Mac's notes `._shot.png`) is the card of a file that is not a picture, and not an empty box.

use super::follow_tests::{Folder, open, said, show};
use super::{Preview, Shown};
use gpui_kit::TestAppContext;

// Mended to the new fact: the small file is a picture that begins as one does (a file of zeros was drawn, and is a file that is not a picture now: the test below).
#[gpui_kit::test]
fn a_picture_of_a_size_that_is_drawn_is_one_and_a_file_that_is_too_big_for_one_is_a_card(cx: &mut TestAppContext) {
    let folder = Folder::new("picture-card-size");
    let small = folder.file("small.png");
    std::fs::write(&small, crate::testkit::picture_heads::png(1, 1)).unwrap();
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

#[gpui_kit::test]
fn a_file_named_as_a_picture_that_begins_with_no_picture_is_the_card_of_a_file_that_is_not_a_picture(cx: &mut TestAppContext) {
    let folder = Folder::new("picture-card-none");
    let pointer = folder.file("logo.png");
    std::fs::write(&pointer, "version https://git-lfs.github.com/spec/v1\noid sha256:4d7a214614ab2935c943f9e0ff69d22eadbb8f32b1258daaa5e2ca24d17e2393\nsize 12345\n").unwrap();
    let notes = folder.file("._logo.png");
    std::fs::write(&notes, [0x00, 0x05, 0x16, 0x07, 0x00, 0x02, 0x00, 0x00, b'M', b'a', b'c']).unwrap();
    let card = |cx: &mut TestAppContext, file: &std::path::Path| {
        // Each file has a window of its own, as in the test above.
        let opened = open(cx, &folder.0);
        show(cx, &opened, file);
        opened.2.read_with(cx, |ws, _| matches!(ws.files.card.preview.as_ref().map(Preview::file), Some(Shown::NotPicture)))
    };
    assert!(card(cx, &pointer), "a pointer named as a picture is a card that says it is none, and no picture is asked for");
    assert!(card(cx, &notes), "the notes of a Mac that are named as a picture are a card too");
}
