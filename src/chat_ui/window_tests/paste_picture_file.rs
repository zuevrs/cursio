//! A picture that is copied is a picture when it is pasted into the field of a Thread, as it is when it is dropped on it (`fix205_thread_paste_picture`: "when I paste
//! a picture into a Thread, just a PATH is inserted"). A file copied in the Finder, or by a tool that leaves its file, was pasted as its path, as every file is, and so
//! were the words of a tool that puts the picture's own path beside the picture's bytes. A file that is no picture and a folder stay their paths in the words, and where
//! the picture cannot go (the agent takes none, it is too large) the Thread says so in the words that it has for a dropped one, and gives no path. The rules under
//! it, which file is a picture and which words name one, are `tests/paste_file_rules.rs`.

use super::*;
use crate::testkit::chords;

/// What the person sees of a path in the list of attachments.
fn text_of(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// The smallest picture there is: a 1 x 1 PNG, so that a chip that is drawn for it has a picture to draw.
const PNG: [u8; 67] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06,
    0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D,
    0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

/// A file in a folder of this test's own, with `bytes` in it.
fn file_with(name: &str, bytes: &[u8]) -> PathBuf {
    let path = crate::testkit::scratch::fresh("paste-picture-file").join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

/// What the Finder leaves when files are copied: the files, and their names as words beside them, which are not what the person means.
fn copied(paths: &[&Path]) -> ClipboardItem {
    let names: Vec<String> = paths.iter().filter_map(|path| path.file_name()).map(|name| name.to_string_lossy().into_owned()).collect();
    ClipboardItem {
        entries: vec![ClipboardEntry::ExternalPaths(ExternalPaths(paths.iter().map(|path| path.to_path_buf()).collect())), ClipboardEntry::from(names.join("\n"))],
    }
}

/// The keyboard is in the field, `item` is on the clipboard and the system's paste (Command and V on a Mac) is pressed.
fn paste_item(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, item: ClipboardItem) {
    view.update(cx, |view, cx| window.focus(&view.focus, cx));
    cx.write_to_clipboard(item);
    window.press(&chords::secondary("v"), cx);
}

#[gpui_kit::test]
fn a_picture_file_that_was_copied_is_a_chip_and_none_of_its_path_is_in_the_words(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    let picture = file_with("copied-shot.png", &PNG);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("look at", window, cx)));
        paste_item(window, cx, &view, copied(&[&picture]));
        let field = view.read(cx);
        assert_eq!(field.attached(), [text_of(&picture)], "the picture's own file goes along with the message, as a dropped one does");
        // Mended to the NEW fact: the picture stands in the words where the caret was, as its chip (`inline_media::CHIP_WORDS`), and the row over the field does not draw it again.
        assert_eq!(field.draft(cx), format!("{}look at", crate::inline_media::CHIP_WORDS), "and no word of its path is in the field, only the chip that stands for it");
        assert!(field.unplaced(cx).is_empty(), "the chip is the picture's place, so the row has nothing of it to draw");
        let drawn = frames_of(window, cx);
        assert!(!drawn.contains_key("chat-file-0"), "the picture is drawn once: {:?}", drawn.keys().collect::<Vec<_>>());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_picture_with_its_own_path_as_words_is_a_chip_and_the_path_is_not_pasted(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    let (beside, alone) = (file_with("path-beside.png", &PNG), file_with("path alone.png", &PNG));
    cx.update_window(handle, |_, window, cx| {
        // What a tool that puts the file's path beside the picture's bytes leaves: the words and the picture, both.
        let both = ClipboardItem { entries: vec![ClipboardEntry::from(text_of(&beside)), ClipboardEntry::Image(gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Png, PNG.to_vec()))] };
        paste_item(window, cx, &view, both);
        assert_eq!(view.read(cx).attached(), [text_of(&beside)], "the file that the words name is the picture");
        assert_eq!(view.read(cx).draft(cx), "", "and the words are not in the field");
        // The words alone are the same, and so is the address of the file, with the escapes that an address has.
        let address = crate::testkit::file_address(&alone).replace(' ', "%20");
        paste_item(window, cx, &view, ClipboardItem::new_string(address));
        assert_eq!(view.read(cx).attached(), [text_of(&beside), text_of(&alone)]);
        assert_eq!(view.read(cx).draft(cx), "");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_text_file_that_was_copied_is_its_path_in_the_words_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    let notes = file_with("copied notes.txt", b"hello");
    cx.update_window(handle, |_, window, cx| {
        paste_item(window, cx, &view, copied(&[&notes]));
        assert_eq!(view.read(cx).draft(cx), format!("\"{}\"", text_of(&notes)), "its path, in quotes where it has a space, and not the name that the Finder puts beside it");
        assert!(view.read(cx).attached().is_empty(), "a file that is no picture does not go along by being pasted");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_list_with_a_picture_in_it_sends_the_picture_along_and_the_rest_are_their_paths_in_one_insert(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    // The picture is named for what is in it: a file is judged by its bytes as well as by its ending, and a PNG that is called `.jpg` goes along under its own name (`photos_as_pictures.rs`).
    let (notes, picture) = (file_with("list-notes.txt", b"hello"), file_with("list-shot.png", &PNG));
    let folder = crate::testkit::scratch::fresh("paste-picture-folder");
    cx.update_window(handle, |_, window, cx| {
        paste_item(window, cx, &view, copied(&[&notes, &picture, &folder]));
        assert_eq!(view.read(cx).attached(), [text_of(&picture)], "the picture goes along; the text file and the folder do not");
        // Mended to the NEW fact: the chip of the picture stands after the words that were put in with it, where the caret is left.
        let words = format!("{}{}", path_words(&[notes.clone(), folder.clone()]), crate::inline_media::CHIP_WORDS);
        assert_eq!(view.read(cx).draft(cx), words, "the two paths are the words, in the order that they were copied, and then the chip of the picture");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_copied_picture_for_an_agent_that_takes_none_is_refused_in_words_and_offered_as_its_path(cx: &mut TestAppContext) {
    let said = vec![Event::Hello { who: "Cursor Agent".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-paste-pics".into()) }, Event::Takes { image: false }];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    let picture = file_with("refused-shot.png", &PNG);
    cx.update_window(handle, |_, window, cx| {
        paste_item(window, cx, &view, copied(&[&picture]));
        assert!(view.read(cx).attached().is_empty(), "the agent takes no pictures");
        assert_eq!(view.read(cx).draft(cx), "", "and the path is not given to the person in the words: it is offered, as for a dropped picture");
        assert_eq!(view.read(cx).path_offers, [text_of(&picture)]);
        let said = notes(&terminal, cx);
        assert!(said.iter().any(|line| line == "Cursor Agent takes no pictures, so refused-shot.png was not attached"), "{said:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_copied_picture_over_fifty_megabytes_is_refused_in_words_and_its_path_is_not_pasted(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    let huge = file_with("huge-shot.png", &PNG);
    std::fs::OpenOptions::new().write(true).open(&huge).unwrap().set_len(chat::MOST_FILE + 1).unwrap();
    cx.update_window(handle, |_, window, cx| {
        paste_item(window, cx, &view, copied(&[&huge]));
        assert!(view.read(cx).attached().is_empty());
        assert_eq!(view.read(cx).draft(cx), "", "no path in the field");
        let said = notes(&terminal, cx);
        assert!(said.iter().any(|line| line == "huge-shot.png is larger than 50 MB, so it was not attached"), "{said:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_screenshot_that_is_refused_is_called_pasted_image_and_not_by_the_hash_of_its_file(cx: &mut TestAppContext) {
    use crate::testkit::scratch::Made;
    let said = vec![Event::Hello { who: "dsh".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-paste-name".into()) }, Event::Takes { image: false }];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    // A tail of this process's own (a decoder stops at the end of the picture), so that the file kept for the picture is this test's alone.
    let mut bytes = PNG.to_vec();
    bytes.extend_from_slice(format!("{}-called-in-words", std::process::id()).as_bytes());
    let mut made = Made::default();
    cx.update_window(handle, |_, window, cx| {
        paste_item(window, cx, &view, ClipboardItem::new_image(&gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Png, bytes)));
        let offered = view.read(cx).path_offers.clone();
        assert_eq!(offered.len(), 1, "the screenshot is offered as its path, as a dropped picture is");
        made.add(&offered[0]);
        assert!(Path::new(&offered[0]).file_name().is_some_and(|name| name.to_string_lossy().starts_with("pasted-")), "the file is named by what it is made of: {offered:?}");
        let said = notes(&terminal, cx);
        assert!(said.iter().any(|line| line == "dsh takes no pictures, so Pasted image was not attached"), "the words call it what its chip would: {said:?}");
        assert!(!said.iter().any(|line| line.contains("pasted-")), "none of them gives the name of its file: {said:?}");
        assert_eq!(called_in_words(Path::new(&offered[0])), "Pasted image", "and so does the pill that offers its path");
        assert_eq!(called_in_words(&picture_named("holiday.png")), "holiday.png", "a file that is no pasted picture is called by its own name");
    })
    .unwrap();
}

/// A path that no file is at, with this name in a folder that is not the one of pasted pictures.
fn picture_named(name: &str) -> PathBuf {
    std::env::temp_dir().join("called-in-words").join(name)
}
