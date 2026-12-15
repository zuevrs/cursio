//! A clipboard that holds more than one kind of thing, as a page, a file manager or a screenshot tool leaves it: which of them a paste into the field of a Thread takes. One rule, the one that `picture_on` and
//! `paste_picture` write down: files that were copied come first, and the words and the picture's bytes beside them are not what the person meant; with no file, words win over a picture; a picture is a picture
//! only where nothing else is with it.

use super::*;
use crate::testkit::chords;

/// Some bytes under the name of a picture: nothing here reads them, so they need not be one.
fn picture(bytes: &[u8]) -> ClipboardEntry {
    ClipboardEntry::Image(gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Png, bytes.to_vec()))
}

/// What a page leaves beside the words that it copies, and what a file manager leaves beside a copied file: no other test has these bytes.
const BESIDE_WORDS: &[u8] = b"a picture that a page leaves beside the words that it copies";
const BESIDE_A_FILE: &[u8] = b"the icon that a file manager leaves beside a copied file";

/// A file of this test's own, with `bytes` in it.
fn file_with(name: &str, bytes: &[u8]) -> PathBuf {
    let path = crate::testkit::scratch::fresh("mixed-clipboard").join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

/// The keyboard is in the field, `entries` are on the clipboard and the system's paste is pressed.
fn paste(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, entries: Vec<ClipboardEntry>) {
    view.update(cx, |view, cx| window.focus(&view.focus, cx));
    cx.write_to_clipboard(ClipboardItem { entries });
    window.press(&chords::secondary("v"), cx);
}

/// Whether a picture of exactly these bytes was written to the folder of pasted pictures. Every test of the program has that folder, so a count of its files would count their pictures too:
/// what is looked for is these bytes.
fn kept(bytes: &[u8]) -> bool {
    std::fs::read_dir(pasted_dir()).is_ok_and(|entries| entries.flatten().any(|entry| std::fs::read(entry.path()).is_ok_and(|held| held == bytes)))
}

#[gpui_kit::test]
fn words_and_a_picture_on_one_clipboard_are_a_paste_of_the_words_and_no_picture_is_kept(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    cx.update_window(handle, |_, window, cx| {
        paste(window, cx, &view, vec![ClipboardEntry::from("what a page copies".to_string()), picture(BESIDE_WORDS)]);
        assert_eq!(view.read(cx).draft(cx), "what a page copies", "the words are the paste");
        assert!(view.read(cx).attached().is_empty(), "and the picture beside them goes along with nothing");
    })
    .unwrap();
    assert!(!kept(BESIDE_WORDS), "it was not written to the disk either");
}

#[gpui_kit::test]
fn files_words_and_a_picture_on_one_clipboard_are_a_paste_of_the_files(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    let (notes, shot) = (file_with("notes.txt", b"words"), file_with("shot.png", b"not read"));
    cx.update_window(handle, |_, window, cx| {
        let copied = |path: &Path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            vec![ClipboardEntry::ExternalPaths(ExternalPaths(vec![path.to_path_buf()].into())), ClipboardEntry::from(name), picture(BESIDE_A_FILE)]
        };
        // A file that is no picture is its path in the words, and the name and the icon beside it are nobody's.
        paste(window, cx, &view, copied(&notes));
        assert_eq!(view.read(cx).draft(cx), path_words(std::slice::from_ref(&notes)));
        assert!(view.read(cx).attached().is_empty());
        // A file that is a picture goes along with the message, once: the bytes beside it are not a second picture.
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("", window, cx)));
        paste(window, cx, &view, copied(&shot));
        assert_eq!(view.read(cx).attached(), [shot.to_string_lossy().into_owned()]);
        assert_eq!(view.read(cx).draft(cx), "");
    })
    .unwrap();
    assert!(!kept(BESIDE_A_FILE), "no copy of the icon was kept");
}

#[gpui_kit::test]
fn a_picture_alone_goes_along_with_the_message_and_an_empty_one_is_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    cx.update_window(handle, |_, window, cx| {
        paste(window, cx, &view, vec![picture(b"")]);
        assert!(view.read(cx).attached().is_empty(), "a picture of no bytes is no picture");
        assert_eq!(view.read(cx).draft(cx), "");
        paste(window, cx, &view, vec![picture(b"some bytes")]);
        assert_eq!(view.read(cx).attached().len(), 1, "a picture and nothing else is a picture");
        assert_eq!(view.read(cx).draft(cx), "", "and no path of it is in the words");
    })
    .unwrap();
}
