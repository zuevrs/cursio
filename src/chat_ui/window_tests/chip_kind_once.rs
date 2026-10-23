//! A chip of a message that was SENT says what it is once (fix33_element_chip_once). Where the label that it had in the field is not kept
//! (the file of an element, of the changes), its name is its kind, and the small print under it was the kind again: `Element` over
//! `Element`. Now the small print is what the file weighs that the badge beside the name does not say, read from the file once, and where
//! the file cannot be read there is none and the card is as high as the others. The chip of the field, with the label of its own, is as it was.
//!
//! What a card says is read by the names of its parts (`probe::slug` writes the words): `user-file-name-N-WORDS` and `user-file-about-N-WORDS`
//! for its name and its small print (the field's are `chat-context-` and `chat-file-` for a pill and a file, the box that edits a message
//! has `msg-edit-file-`), `-weight-N` for the badge and `user-file-N` for the whole chip.
use super::*;

/// A file with a name of this test's own, in the folder that the window keeps what it made for messages in (a name that begins with the word
/// of a kind is how `kind_of_file` knows it), private to the user as `keep_file` makes that folder.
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
fn said(words: &str) -> String {
    crate::probe::slug(words, || "card".to_string())
}

/// The names of what is drawn that begin with `prefix`, without it: the words that the parts of the cards say.
fn words_under(boxes: &Boxes, prefix: &str) -> Vec<String> {
    names_with(boxes, prefix).into_iter().map(|name| name[prefix.len()..].to_string()).collect()
}

/// The chips of one message: an element and the changes that were kept for it, a terminal whose file is gone, and a file of the project.
/// What `say` tells of them for a card `at`: its name, its small print, and whether it has a badge.
fn card_says(boxes: &Boxes, lead: &str, at: usize) -> (Vec<String>, Vec<String>, bool) {
    (words_under(boxes, &format!("{lead}-name-{at}-")), words_under(boxes, &format!("{lead}-about-{at}-")), boxes.contains_key(&format!("{lead}-weight-{at}")))
}

/// What the four cards of the message say, in the order of its files, as `(name, small print, badge)`, for the cards that `lead` names.
fn four_cards(boxes: &Boxes, lead: &str, first: usize) -> Vec<(Vec<String>, Vec<String>, bool)> {
    (first..first + 4).map(|at| card_says(boxes, lead, at)).collect()
}

fn the_words_of_the_four(boxes: &Boxes, lead: &str, first: usize) -> Vec<(Vec<String>, Vec<String>, bool)> {
    let (element, changes) = (said("Element"), said("Changes"));
    let want = vec![
        // The element: its kind is its name, and the badge says its 7 lines, so what is under it is the 77 bytes.
        (vec![element], vec![said("77 B")], true),
        // The changes: the same, 32 lines and 2 KB.
        (vec![changes], vec![said("2 KB")], true),
        // The terminal whose file is gone before anything read it: its name, and nothing under it, no badge.
        (vec![said("Terminal")], vec![], false),
        // A file of the project is what it was: its name over its kind, no weight.
        (vec![said("notes.txt")], vec![said("TXT")], false),
    ];
    let got = four_cards(boxes, lead, first);
    assert_eq!(got, want, "what the cards of {lead} say: {:?}", names_with(boxes, lead));
    got
}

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
        the_words_of_the_four(&drawn, "user-file", 0);
        // A chip with nothing under its name is as high as the ones that have a line there: a row of them is not ragged.
        let heights: Vec<f32> = (0..4).map(|at| drawn[&format!("user-file-{at}")].3).collect();
        assert!(heights.iter().all(|height| (height - heights[0]).abs() <= 0.5 && *height > 20.0), "the four chips are as high as one another: {heights:?}");
        // What the first frame read is not read again: with the files gone, the next frame says the same.
        std::fs::remove_file(&element).unwrap();
        std::fs::remove_file(&changes).unwrap();
        let again = frames_of(window, cx);
        the_words_of_the_four(&again, "user-file", 0);
        // The box that edits the message has the same chips, and says the same of them.
        click_named(window, cx, "msg-box-0");
        let editing = frames_of(window, cx);
        the_words_of_the_four(&editing, "msg-edit-file", 0);
        let heights: Vec<f32> = (0..4).map(|at| editing[&format!("msg-edit-file-0-{at}")].3).collect();
        assert!(heights.iter().all(|height| (height - heights[0]).abs() <= 0.5), "the chips of the box are as high as one another: {heights:?}");
    })
    .unwrap();
}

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
