//! The picture that is open in the viewer is the picture that its file is now (`preview_follow`, `Seen`), in a window of GPUI's test platform over a real folder: a picture that an agent writes again is
//! drawn from what it wrote and not from what the cache held of the file, a picture that is taken away says so as a text does and one that comes back is drawn, a picture that is moved is followed to its
//! new place, and a picture that was written to while another file was open is drawn as it is now when it is opened again. A picture that was not written to is not read again.

use super::follow_tests::{Folder, Opened, frames, later, open, said, show, write, write_picture};
use super::moved_tests::{at, git_says_moved, keep_the_tree};
use super::*;
use gpui_kit::TestAppContext;
use std::fs;
use std::time::SystemTime;

/// The size in pixels of the picture of `path` as the cache holds it decoded: none while it is not held or not read yet.
fn drawn_size(cx: &mut TestAppContext, path: &Path) -> Option<(i32, i32)> {
    cx.update(|cx| crate::picture_cache::decoded_of(cx, path)).map(|decoded| (decoded.size(0).width.0, decoded.size(0).height.0))
}

/// The decoded picture of `path` as the cache holds it now, to tell whether it is the same one later.
fn held(cx: &mut TestAppContext, path: &Path) -> Arc<gpui_kit::RenderImage> {
    cx.update(|cx| crate::picture_cache::decoded_of(cx, path)).expect("the picture is held and read")
}

/// How many bytes the viewer says the file that is open has.
fn size_said(cx: &mut TestAppContext, opened: &Opened) -> Option<u64> {
    opened.2.read_with(cx, |ws, _| ws.files.card.preview.as_ref().map(|preview| preview.size))
}

/// The file that the viewer is on. A file that is asked for and not opened (`preview_root` turns away what lies in no project that the open card shows) leaves it where it was, so a test that opens a
/// file again says where the viewer is before it says what was drawn.
fn viewing(cx: &mut TestAppContext, opened: &Opened) -> Option<PathBuf> {
    at(cx, opened).map(|(path, _)| path)
}

#[gpui_kit::test]
fn a_picture_that_is_written_again_while_it_is_open_is_drawn_from_what_it_is_now(cx: &mut TestAppContext) {
    let folder = Folder::new("picture-again");
    let path = folder.file("a.png");
    write_picture(&path, 6, 4, 1);
    let opened = open(cx, &folder.0);
    show(cx, &opened, &path);
    frames(cx, &opened);
    assert_eq!(drawn_size(cx, &path), Some((6, 4)), "the picture is drawn from its file");
    let before = size_said(cx, &opened);

    write_picture(&path, 9, 5, 2);
    later(cx, 3);
    frames(cx, &opened);
    frames(cx, &opened);
    assert_eq!(said(cx, &opened), "image", "it is still a picture, and is not read as text");
    assert_eq!(drawn_size(cx, &path), Some((9, 5)), "what is drawn is what the file holds now, and not what the cache held of it");
    assert_ne!(size_said(cx, &opened), before, "the size under it is not the size of the file that was written over");
    assert_eq!(size_said(cx, &opened), Some(fs::metadata(&path).unwrap().len()), "it is the size of the file");
}

#[gpui_kit::test]
fn a_picture_that_was_not_written_to_is_not_read_again(cx: &mut TestAppContext) {
    let folder = Folder::new("picture-quiet");
    let path = folder.file("a.png");
    write_picture(&path, 6, 4, 1);
    let opened = open(cx, &folder.0);
    show(cx, &opened, &path);
    frames(cx, &opened);
    let first = held(cx, &path);
    for _ in 0..4 {
        later(cx, 3);
        frames(cx, &opened);
    }
    assert!(Arc::ptr_eq(&first, &held(cx, &path)), "the file has the size and the time it had, so the cache keeps the picture it has, however long it is looked at");
}

#[gpui_kit::test]
fn a_picture_that_is_taken_away_says_so_and_one_that_comes_back_is_drawn(cx: &mut TestAppContext) {
    let folder = Folder::new("picture-gone");
    let path = folder.file("a.png");
    write_picture(&path, 6, 4, 1);
    let opened = open(cx, &folder.0);
    show(cx, &opened, &path);
    frames(cx, &opened);

    fs::remove_file(&path).unwrap();
    later(cx, 3);
    frames(cx, &opened);
    let gone = said(cx, &opened);
    assert!(gone.starts_with("said: It cannot be read"), "the words of a file that cannot be read, as a text says them: {gone}");

    write_picture(&path, 3, 3, 3);
    later(cx, 3);
    frames(cx, &opened);
    frames(cx, &opened);
    assert_eq!(said(cx, &opened), "image");
    assert_eq!(drawn_size(cx, &path), Some((3, 3)), "the picture that came back is the one that is drawn");
}

#[gpui_kit::test]
fn a_picture_that_is_written_over_with_what_is_no_picture_is_the_card_of_a_file_that_is_not_a_picture(cx: &mut TestAppContext) {
    let folder = Folder::new("picture-text");
    let path = folder.file("a.png");
    write_picture(&path, 6, 4, 1);
    let opened = open(cx, &folder.0);
    show(cx, &opened, &path);
    frames(cx, &opened);

    write(&path, "version https://git-lfs.github.com/spec/v1\noid sha256:4d7a\nsize 12345\n", 2);
    later(cx, 3);
    frames(cx, &opened);
    let card = opened.2.read_with(cx, |ws, _| matches!(ws.files.card.preview.as_ref().map(Preview::file), Some(Shown::NotPicture)));
    assert!(card, "the file begins with no picture's bytes now: it is that card, and is not read as text");
}

#[gpui_kit::test]
fn a_picture_that_is_moved_while_it_is_open_is_followed_to_its_new_place_and_drawn(cx: &mut TestAppContext) {
    let folder = Folder::new("picture-moved");
    let path = folder.file("a.png");
    write_picture(&path, 6, 4, 1);
    let opened = open(cx, &folder.0);
    keep_the_tree(cx, &opened);
    show(cx, &opened, &path);
    frames(cx, &opened);

    let new = folder.file("new/b.png");
    fs::create_dir_all(new.parent().unwrap()).unwrap();
    fs::rename(&path, &new).unwrap();
    git_says_moved(cx, &opened, "a.png", "new/", files::Mark::Untracked);
    later(cx, 3);
    frames(cx, &opened);
    frames(cx, &opened);
    assert_eq!(said(cx, &opened), "image", "the picture is what it was, in its new place");
    assert_eq!(at(cx, &opened), Some((new.clone(), "new/b.png".to_string())), "the viewer is on the new path");
    assert_eq!(drawn_size(cx, &new), Some((6, 4)), "and draws the picture from there");
}

#[gpui_kit::test]
fn a_picture_that_was_written_to_while_another_file_was_open_is_drawn_as_it_is_when_it_is_opened_again(cx: &mut TestAppContext) {
    let folder = Folder::new("picture-reopened");
    let (picture, text) = (folder.file("a.png"), folder.file("b.txt"));
    write_picture(&picture, 6, 4, 1);
    write(&text, "words\n", 1);
    let opened = open(cx, &folder.0);
    // The first frame of the open card would put the tree of the pane's folder in the place of the test's, and a file that lies in no project that the card shows is not opened at all
    // (`preview_root`): the picture would never be opened again, and the cache never asked of it.
    keep_the_tree(cx, &opened);
    show(cx, &opened, &picture);
    frames(cx, &opened);
    assert_eq!(drawn_size(cx, &picture), Some((6, 4)));

    // The viewer is on another file, and an agent writes the picture: the cache still holds what it drew of the file.
    show(cx, &opened, &text);
    assert_eq!(viewing(cx, &opened), Some(text.clone()), "the viewer is on the other file");
    write_picture(&picture, 9, 5, 2);
    show(cx, &opened, &picture);
    assert_eq!(viewing(cx, &opened), Some(picture.clone()), "and on the picture again: it was opened, and not left where it was");
    frames(cx, &opened);
    assert_eq!(drawn_size(cx, &picture), Some((9, 5)), "the file is not what the cache held of it, so it is drawn from what it is now");
}

#[gpui_kit::test]
fn a_picture_that_was_not_written_to_is_drawn_from_what_the_cache_holds_when_it_is_opened_again(cx: &mut TestAppContext) {
    let folder = Folder::new("picture-kept");
    let (picture, text) = (folder.file("a.png"), folder.file("b.txt"));
    write_picture(&picture, 6, 4, 1);
    write(&text, "words\n", 1);
    let opened = open(cx, &folder.0);
    // As in the test above: the viewer is to be on each file in turn.
    keep_the_tree(cx, &opened);
    show(cx, &opened, &picture);
    frames(cx, &opened);
    let first = held(cx, &picture);

    show(cx, &opened, &text);
    assert_eq!(viewing(cx, &opened), Some(text.clone()), "the viewer is on the other file");
    show(cx, &opened, &picture);
    assert_eq!(viewing(cx, &opened), Some(picture.clone()), "and on the picture again: it was opened, and not left where it was");
    frames(cx, &opened);
    assert!(Arc::ptr_eq(&first, &held(cx, &picture)), "nothing was written, so nothing is read again and the picture does not blink");
}

#[test]
fn a_picture_that_was_written_to_since_it_was_last_noted_is_told_from_one_that_was_not() {
    let (path, other) = (PathBuf::from("/p/a.png"), PathBuf::from("/p/b.png"));
    let (one, two) = (Stamp { len: 10, modified: SystemTime::UNIX_EPOCH + Duration::from_secs(1), id: None }, Stamp { len: 12, modified: SystemTime::UNIX_EPOCH + Duration::from_secs(2), id: None });
    let mut seen = Seen::default();
    assert!(!seen.note(&path, Some(one)), "a picture that was not noted before is not said to have changed: nothing tells what the cache holds of it");
    assert!(!seen.note(&path, Some(one)), "the size and the time that it had are the picture that it was");
    assert!(seen.note(&path, Some(two)), "a file that was written to is not what it was");
    assert!(!seen.note(&path, Some(two)));
    assert!(!seen.note(&other, Some(one)), "each picture has what it was");
    assert!(seen.note(&path, None), "a file that is not there is not what it was");
    assert!(seen.note(&path, Some(two)), "and one that comes back is not what it was either");

    // The pictures that were looked at longest ago are let go of, so that the list does not grow with a long day's work.
    for n in 0..MOST_SEEN {
        seen.note(&PathBuf::from(format!("/q/{n}.png")), Some(one));
    }
    assert!(!seen.note(&path, Some(one)), "this one was noted so long ago that nothing is kept of it");
}
