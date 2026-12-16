//! What a paste on the quick-entry bar comes to (`bar_paste`): files that were copied come first, then words, and a picture alone on the clipboard is either a file kept for the message or the line that says why it is
//! not (it is over the most that goes with a message, or no file could be made of it). Nothing here reads the system's clipboard or opens a window: the clipboard is a value, a picture is a few bytes, and how heavy
//! a picture is is a number.

use super::*;
use crate::quick_entry::{Chip, Chips, Lands, carry};
use crate::testkit::scratch::fresh;
use std::cell::Cell;

/// Some bytes under the name of a picture: nothing here reads them, so they need not be one.
fn picture(bytes: &[u8]) -> ClipboardEntry {
    ClipboardEntry::Image(gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Png, bytes.to_vec()))
}

fn clipboard(entries: Vec<ClipboardEntry>) -> ClipboardItem {
    ClipboardItem { entries }
}

fn copied(paths: &[&str]) -> ClipboardEntry {
    ClipboardEntry::ExternalPaths(ExternalPaths(paths.iter().map(PathBuf::from).collect()))
}

/// A picture of `len` bytes alone on the clipboard, made without a hash or a copy of its bytes: a run of zeroes that the system hands out as they are touched and nothing here touches, so that
/// one over the most that goes with a message weighs in without taking the room of one.
fn heavy_picture(len: u64) -> ClipboardItem {
    clipboard(vec![ClipboardEntry::Image(gpui_kit::Image { format: gpui_kit::ImageFormat::Png, bytes: vec![0; len as usize], id: 0 })])
}

/// What a paste comes to where every picture is kept as `/kept/pasted-1.png`, and how many times a file was made.
fn pasted(item: &ClipboardItem) -> (BarPaste, usize) {
    let made = Cell::new(0);
    let came = bar_paste_by(item, |_| {
        made.set(made.get() + 1);
        Ok(PathBuf::from("/kept/pasted-1.png"))
    });
    (came, made.get())
}

#[test]
fn a_picture_over_the_most_that_goes_with_a_message_is_refused_in_the_threads_words_and_nothing_is_made_of_it() {
    let (came, made) = pasted(&heavy_picture(chat::MOST_FILE + 1));
    let said = refusal_words(tr!("Pasted image"), chat::MOST_FILE + 1, false, "").expect("one byte over the most is refused");
    assert_eq!(came, BarPaste::Refused(said), "the bar says what the field of a Thread says of the same picture");
    assert_eq!(made, 0, "it was weighed before a file was made for it");
}

#[test]
fn a_picture_is_refused_over_the_most_and_not_at_it_or_below_it() {
    for size in [0, 1, chat::MOST_FILE - 1, chat::MOST_FILE] {
        assert_eq!(heavy_picture_words(size), None, "{size} bytes go with a message");
    }
    for size in [chat::MOST_FILE + 1, chat::MOST_FILE + 2, u64::MAX] {
        assert!(heavy_picture_words(size).is_some(), "{size} bytes do not");
    }
}

#[test]
fn what_the_bar_lets_a_pasted_picture_be_is_what_it_lets_go_with_the_message() {
    // A picture that the paste let on the bar is a chip of the size it weighs, and the send weighs the chip: a size that is neither let on nor let go would be a paste that said nothing and kept
    // nothing, and one that is both would be a chip that the send then refuses.
    for size in [chat::MOST_FILE - 1, chat::MOST_FILE, chat::MOST_FILE + 1] {
        let mut chips = Chips::default();
        chips.add(Chip { path: PathBuf::from("/kept/pasted-1.png"), picture: true, size });
        let goes = carry(Lands::Chat { pictures: true }, false, "Claude", &chips).is_ok();
        assert_eq!(heavy_picture_words(size).is_none(), goes, "{size} bytes: let on the bar and let go are the one rule");
    }
}

#[test]
fn a_picture_alone_is_a_file_kept_for_the_message() {
    let (came, made) = pasted(&clipboard(vec![picture(b"a screenshot")]));
    assert_eq!(came, BarPaste::Files(vec![PathBuf::from("/kept/pasted-1.png")]));
    assert_eq!(made, 1, "one file for one picture");
}

#[test]
fn a_picture_is_kept_as_it_came_for_a_real_folder_and_pasted_twice_is_one_file() {
    let dir = fresh("bar-paste-kept");
    let item = clipboard(vec![picture(b"\x89PNG a picture that no decoder is asked for")]);
    let kept = || match bar_paste_by(&item, |picture| keep_picture(picture, &dir)) {
        BarPaste::Files(files) => files,
        other => panic!("a picture that can be kept is a file: {other:?}"),
    };
    let first = kept();
    assert_eq!(first.len(), 1);
    assert!(first[0].starts_with(&dir) && first[0].is_file(), "the file is in the folder that was given: {first:?}");
    assert_eq!(std::fs::read(&first[0]).unwrap(), b"\x89PNG a picture that no decoder is asked for", "with the bytes that were copied");
    assert_eq!(kept(), first, "the same picture pasted again is the one file");
}

#[test]
fn bytes_that_are_no_picture_of_their_kind_are_kept_as_they_came_and_are_no_refusal() {
    let dir = fresh("bar-paste-malformed");
    let item = clipboard(vec![ClipboardEntry::Image(gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Tiff, b"this is not a tiff".to_vec()))]);
    match bar_paste_by(&item, |picture| keep_picture(picture, &dir)) {
        BarPaste::Files(files) => assert_eq!(std::fs::read(&files[0]).unwrap(), b"this is not a tiff", "a picture that cannot be read goes along as it was, as it always did"),
        other => panic!("a picture that cannot be read is no refusal: {other:?}"),
    }
}

#[test]
fn a_picture_that_no_file_could_be_made_of_says_why_and_is_no_file() {
    // The folder of the pictures is under a file, so that no folder can be made there: a write that really fails, and before anything is written.
    let dir = fresh("bar-paste-blocked");
    let file = dir.join("in the way");
    std::fs::write(&file, b"x").unwrap();
    let blocked = file.join("pasted");
    let item = clipboard(vec![picture(b"a screenshot")]);
    let because = crate::io_words::why(&keep_picture(&Picture { bytes: b"a screenshot".to_vec(), extension: "png" }, &blocked).expect_err("a folder cannot be made under a file"));
    match bar_paste_by(&item, |picture| keep_picture(picture, &blocked)) {
        BarPaste::Refused(said) => assert!(said.contains(&because), "the line says what the disk said: {said:?} / {because:?}"),
        other => panic!("a write that fails is told: {other:?}"),
    }
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "and nothing was left of it but the file that stood in the way");
}

#[test]
fn files_that_were_copied_come_first_and_words_win_over_a_picture() {
    let words = || ClipboardEntry::from("what a page copies".to_string());
    let heavy = || heavy_picture(chat::MOST_FILE + 1).entries.remove(0);
    let files = || vec![PathBuf::from("/a/notes.txt"), PathBuf::from("/a/shot.png")];
    // A page leaves a picture beside the words that it copies: the paste is the words, and no file is made of the picture.
    assert_eq!(pasted(&clipboard(vec![words(), picture(b"beside the words")])), (BarPaste::Words, 0));
    // A file manager leaves the name of a copied file and its icon beside the path: the paste is the path.
    let beside_files = || vec![copied(&["/a/notes.txt", "/a/shot.png"]), words(), picture(b"the icon of a file")];
    assert_eq!(pasted(&clipboard(beside_files())), (BarPaste::Files(files()), 0));
    // And a picture that is too heavy to go is not looked at where files or words are the paste: it is no refusal there.
    let mut files_and_heavy = beside_files();
    files_and_heavy.push(heavy());
    assert_eq!(pasted(&clipboard(files_and_heavy)), (BarPaste::Files(files()), 0));
    assert_eq!(pasted(&clipboard(vec![words(), heavy()])), (BarPaste::Words, 0));
}

#[test]
fn words_an_empty_picture_and_an_empty_clipboard_are_the_fields_to_paste_and_make_nothing() {
    for item in [
        clipboard(vec![ClipboardEntry::from("words".to_string())]),
        clipboard(vec![picture(b"")]),
        clipboard(vec![copied(&[])]),
        clipboard(Vec::new()),
    ] {
        assert_eq!(pasted(&item), (BarPaste::Words, 0), "{item:?}");
    }
}
