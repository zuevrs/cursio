//! A chip of a message that was SENT says what it is once (fix33_element_chip_once). Where the label that it had in the field is not kept
//! (the file of an element, of the changes), its name is its kind, and the small print under it was the kind again: `Element` over
//! `Element`. Now the small print is what the file weighs that the badge beside the name does not say, read from the file once, and where
//! the file cannot be read there is none and the card is as high as the others. The chip of the field, with the label of its own, is as it was.
//!
//! What a card says is read by the names of its parts (`probe::slug` writes the words): `user-file-name-N-WORDS` is its name with its badge, and
//! `user-file-about-N-WORDS` is its column of text, which is there only where a small print is (the field's are `chat-context-` and `chat-file-`
//! for a pill and a file, the box that edits a message has `msg-edit-file-`), `-weight-N` is the badge and `user-file-N` the whole chip.
#[cfg(unix)]
use super::*;

/// A file with a name of this test's own, in the folder that the window keeps what it made for messages in (a name that begins with the word
/// of a kind is how `kind_of_file` knows it), private to the user as `keep_file` makes that folder.
#[cfg(unix)]
fn kept(name: &str, bytes: &[u8]) -> String {
    use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
    let dir = context_dir();
    let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir);
    let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path.to_string_lossy().into_owned()
}

/// The words of a part of a card as its name writes them.
#[cfg(unix)]
fn said(words: &str) -> String {
    crate::probe::slug(words, || "card".to_string())
}

/// The names of what is drawn that begin with `prefix`, without it: the words that the parts of the cards say.
#[cfg(unix)]
fn words_under(boxes: &Boxes, prefix: &str) -> Vec<String> {
    names_with(boxes, prefix).into_iter().map(|name| name[prefix.len()..].to_string()).collect()
}

/// What one card says: the words of its name, the words of its small print (none where it has none), and whether it has a badge.
#[cfg(unix)]
type Says = (Vec<String>, Vec<String>, bool);

/// What the card `at` of the kind that `lead` names (`user-file`, `chat-context`, `msg-edit-file`) says in the frame `boxes`.
#[cfg(unix)]
fn card_says(boxes: &Boxes, lead: &str, at: usize) -> Says {
    (words_under(boxes, &format!("{lead}-name-{at}-")), words_under(boxes, &format!("{lead}-about-{at}-")), boxes.contains_key(&format!("{lead}-weight-{at}")))
}

/// The four chips of the message of the first test, as the cards that `lead` names say them, from the one at `first`: an element and the
/// changes that were kept for it, a terminal whose file is gone, and a file of the project.
#[cfg(unix)]
fn the_four_say_what_they_should(boxes: &Boxes, lead: &str, first: usize) {
    let want: Vec<Says> = vec![
        // The element: its kind is its name, and the badge says its 7 lines, so what is under it is the 77 bytes.
        (vec![said("Element")], vec![said("77 B")], true),
        // The changes: the same, 32 lines and 2,048 bytes, said as the one size function says them.
        (vec![said("Changes")], vec![said(&crate::figures::size_words(2048u64))], true),
        // The terminal whose file is gone before anything read it: its name, and nothing under it, no badge.
        (vec![said("Terminal")], vec![], false),
        // A file of the project is what it was: its name over its kind, no weight.
        (vec![said("notes.txt")], vec![said("TXT")], false),
    ];
    let got: Vec<Says> = (first..first + 4).map(|at| card_says(boxes, lead, at)).collect();
    assert_eq!(got, want, "what the cards of {lead} say: {:?}", names_with(boxes, lead));
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_chip_that_was_sent_says_its_kind_once_then_what_it_weighs_and_nothing_where_its_file_is_gone(cx: &mut TestAppContext) {
    let pid = std::process::id();
    // 7 lines of 11 bytes, and 32 lines of 64: 77 bytes and 2 KB.
    let element = kept(&format!("element-kind-once-{pid}.md"), "0123456789\n".repeat(7).as_bytes());
    let changes = kept(&format!("diff-kind-once-{pid}.diff"), format!("{}\n", "x".repeat(63)).repeat(32).as_bytes());
    let gone = context_dir().join(format!("terminal-kind-once-{pid}.txt")).to_string_lossy().into_owned();
    let notes = a_file("notes.txt").to_string_lossy().into_owned();
    let said_of_it = vec![
        Event::User { text: "look at these".into(), queued: false, files: vec![element.clone(), changes.clone(), gone, notes] },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said_of_it);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let drawn = frames_of(window, cx);
        the_four_say_what_they_should(&drawn, "user-file", 0);
        // A chip with nothing under its name is as high as the ones that have a line there: a row of them is not ragged.
        let heights: Vec<f32> = (0..4).map(|at| drawn[&format!("user-file-{at}")].3).collect();
        assert!(heights.iter().all(|height| (height - heights[0]).abs() <= 0.5 && *height > 20.0), "the four chips are as high as one another: {heights:?}");
        // The one line of a chip with nothing under it is in the middle of the card; where there is a small print, the text is taller than its name.
        let middle = |name: &str| drawn[name].1 + drawn[name].3 / 2.0;
        let (alone, chip) = (middle("user-file-name-2-terminal"), middle("user-file-2"));
        assert!((alone - chip).abs() <= 1.0, "the name of a chip with nothing under it is in the middle of it: {alone} against {chip}");
        let (name, column) = (drawn["user-file-name-0-element"], drawn["user-file-about-0-77-b"]);
        assert!(column.3 > name.3 + 8.0, "a small print makes the text of the chip taller than its name: {column:?} against {name:?}");
        // What the first frame read is not read again: with the files gone, the next frame says the same.
        std::fs::remove_file(&element).unwrap();
        std::fs::remove_file(&changes).unwrap();
        let again = frames_of(window, cx);
        the_four_say_what_they_should(&again, "user-file", 0);
        // The box that edits the message has the same chips, and says the same of them.
        click_named(window, cx, "msg-box-0");
        let editing = frames_of(window, cx);
        the_four_say_what_they_should(&editing, "msg-edit-file", 0);
        let heights: Vec<f32> = (0..4).map(|at| editing[&format!("msg-edit-file-0-{at}")].3).collect();
        assert!(heights.iter().all(|height| (height - heights[0]).abs() <= 0.5), "the chips of the box are as high as one another: {heights:?}");
    })
    .unwrap();
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_chip_of_the_field_keeps_its_label_and_its_weight_and_one_that_comes_back_called_by_its_kind_says_it_once(cx: &mut TestAppContext) {
    let pid = std::process::id();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let back = kept(&format!("element-kind-once-field-{pid}.md"), b"a\nb\nc\n");
    cx.update_window(handle, |_, window, cx| {
        // What a pick makes: the label that was made for it is the name, the kind and the size are under it, the lines are the badge.
        let pick = context::Snapshot { kind: context::Kind::Element, label: "textarea#text - ya.ru".into(), text: "Selector: textarea#text\n".into() };
        assert!(view.update(cx, |view, cx| view.add_context(pick, window, cx)));
        // What a draft that was kept brings back, or the chooser of the `+` gives: the file, called by its kind.
        view.update(cx, |view, cx| view.attach(&[PathBuf::from(&back)], cx));
        assert_eq!(view.read(cx).files.len(), 2, "the pick and the file: {:?}", view.read(cx).attached());
        let drawn = frames_of(window, cx);
        assert_eq!(card_says(&drawn, "chat-context", 0), (vec![said("textarea#text - ya.ru")], vec![said("Element \u{b7} 24 B")], true), "{:?}", names_with(&drawn, "chat-"));
        assert_eq!(card_says(&drawn, "chat-file", 1), (vec![said("Element")], vec![said("6 B")], true), "{:?}", names_with(&drawn, "chat-"));
    })
    .unwrap();
    let _ = std::fs::remove_file(&back);
}
