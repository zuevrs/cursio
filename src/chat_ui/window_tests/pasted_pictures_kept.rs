//! A picture that went along with a message is still there when the system tidies its temporary folder (b449). A pasted picture was kept in
//! `$TMPDIR/cursio-pasted`, and a message that was sent keeps only the path of its picture; macOS clears that folder in time, and the picture of a message
//! that was sent last week became an empty sign on a well. The pictures are kept in the folder of Cursio's own data now, which nothing clears but
//! the cap that `kept_pictures` holds the folder to, and a picture whose file is gone for any reason says so where the pointer rests on it, in
//! words, and shows no empty box.
//!
//! What the system does to its temporary folder is done here by hand: a file that lies in it and is not in the folder of Cursio's data is removed (in a
//! test the folder of the data is a folder of this process inside the temporary folder, which is not where a person's account keeps it).

use super::menus_and_slash::{drawn_again, point_at, rested};
use super::*;
use crate::chat::{Event, How};
use crate::chat_ui::media_row::THUMB;
use crate::testkit::scratch::Made;

/// The smallest picture there is: a 1 x 1 PNG.
const TINY_PNG: [u8; 67] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06,
    0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D,
    0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

/// A picture that no other test or run has: the tiny picture, with a tail that is this process's and this call's own (a decoder stops at the end
/// of the picture), so that the file that is kept for it, which is named by what it is made of, is this test's alone.
fn a_picture_of_its_own(tag: &str) -> Vec<u8> {
    let mut bytes = TINY_PNG.to_vec();
    bytes.extend_from_slice(format!("{}-{tag}-{:?}", std::process::id(), std::time::SystemTime::now()).as_bytes());
    bytes
}

/// The picture pasted into a field, as a paste does it: the file that the window keeps for it.
fn pasted(bytes: &[u8]) -> PathBuf {
    let item = ClipboardItem::new_image(&gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Png, bytes.to_vec()));
    match bar_paste(&item) {
        BarPaste::Files(mut files) => files.remove(0),
        other => panic!("a picture on the clipboard is a file of the message: {other:?}"),
    }
}

/// What the system does to its temporary folder in time: what lies in it goes. Cursio's folder of data is not in it where a person runs it.
fn the_system_clears_its_temporary_folder(path: &Path) {
    if path.starts_with(std::env::temp_dir()) && !path.starts_with(crate::config::data_dir()) {
        std::fs::remove_file(path).unwrap();
    }
}

/// A message that was sent with the picture at `path`, and its answer.
fn sent_with(path: &Path) -> Vec<Event> {
    vec![
        Event::User { text: "look at this".into(), queued: false, files: vec![path.to_string_lossy().into_owned()] },
        Event::Said { text: "I see it.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

#[gpui_kit::test]
fn a_pasted_picture_of_a_sent_message_is_still_there_after_the_system_has_cleared_its_temporary_folder(cx: &mut TestAppContext) {
    let mut made = Made::default();
    let path = pasted(&a_picture_of_its_own("cleared"));
    made.add(&path);
    assert!(path.is_file(), "the paste kept a file: {path:?}");
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, sent_with(&path));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key("user-file-0"), "the message has its picture: {:?}", boxes.keys().collect::<Vec<_>>());
    })
    .unwrap();
    the_system_clears_its_temporary_folder(&path);
    assert!(path.is_file(), "the picture of the message is still on the disk after the system cleared its temporary folder: {path:?}");
}

#[gpui_kit::test]
fn a_sent_message_whose_picture_is_gone_says_so_where_the_pointer_rests_on_it_and_draws_no_empty_box(cx: &mut TestAppContext) {
    let mut made = Made::default();
    let path = pasted(&a_picture_of_its_own("gone"));
    made.add(&path);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, sent_with(&path));
    // The file goes, whoever took it (the person, a tidy that ran, another program): the message is shown after that.
    std::fs::remove_file(&path).unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        let thumb = boxes["user-file-0"];
        assert!((thumb.2 - THUMB).abs() < 0.5 && (thumb.3 - THUMB).abs() < 0.5, "the picture is still one thumbnail: {thumb:?}");
        point_at(window, cx, "user-file-0");
    })
    .unwrap();
    rested(cx);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        let said = || boxes.keys().filter(|name| name.starts_with("chat-picture")).collect::<Vec<_>>();
        let (gone, name) = (boxes.get("chat-picture-gone").copied(), boxes.get("chat-picture-name").copied());
        assert!(gone.is_some(), "the larger picture says that the picture is gone: {:?}", said());
        let (gone, name) = (gone.unwrap(), name.expect("the name of the picture is under it"));
        // No box of the size of the picture stands empty between the words and the name (280 x 200 is the larger picture of a chip).
        let between = name.1 - (gone.1 + gone.3);
        assert!(gone.3 < 40.0 && between < 24.0, "a line of words and the name, and no empty picture of 200 points: {gone:?} {name:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_sent_message_whose_picture_is_there_shows_the_larger_picture_and_says_nothing_of_it_being_gone(cx: &mut TestAppContext) {
    let mut made = Made::default();
    let path = pasted(&a_picture_of_its_own("there"));
    made.add(&path);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, sent_with(&path));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        point_at(window, cx, "user-file-0");
    })
    .unwrap();
    rested(cx);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert!(boxes.contains_key("chat-picture-name"), "the larger picture and its name: {:?}", boxes.keys().filter(|name| name.starts_with("chat-picture")).collect::<Vec<_>>());
        assert!(!boxes.contains_key("chat-picture-gone"), "nothing is gone here");
    })
    .unwrap();
}

/// A message that was sent before the pictures were moved to the folder of the data names a file in the old folder, among the temporary files: it is still a
/// pasted picture there (it is called `Pasted image` on its card and its larger picture is drawn while the file is there), and a file of the same name in any
/// other folder is no pasted picture of the window's.
#[test]
fn a_message_that_names_a_picture_in_the_old_temporary_folder_still_calls_it_a_pasted_picture() {
    let name = "pasted-49bc0fdce6a1.png";
    let (old, new) = (crate::kept_pictures::old_pasted_dir().join(name), pasted_dir().join(name));
    let (old, new) = (old.to_string_lossy().into_owned(), new.to_string_lossy().into_owned());
    assert_ne!(old, new, "the old folder is not the new one");
    assert_eq!(pasted_names(&[&old, &new], &pasted_dir()), [Some("Pasted image".to_string()), Some("Pasted image 2".to_string())]);
    let elsewhere = std::env::temp_dir().join("somewhere-else").join(name).to_string_lossy().into_owned();
    assert_eq!(pasted_names(&[&elsewhere], &pasted_dir()), [None], "a folder that is neither of the two is no folder of the window's");
}
