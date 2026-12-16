//! The card of a question that keeps its answer takes files with it (build51, p3): a button `Attach` by its row for words, a picture that is
//! pasted in its field, files that are put on it. Each file is a card like the composer's, at most five and each at most ten megabytes,
//! and what is refused is said in words next to the field. The files are told to the program once, just before the answer. A card of rows
//! alone and a permission have no place for them; the questions of a set that is paged through take them since fix120 (d3) and are in
//! `ask_attach_set.rs`.

use super::*;
use crate::chat_ui::ask_card::Act;

/// What the agent asked: a question of two rows, with a row for words of the person's own when `free`, kept by the program when `kept`
/// (`cursor/ask_question`), one of a set of two when `step` says so.
pub(super) fn question(kept: bool, free: bool, step: Option<(usize, usize)>) -> Event {
    Event::Ask {
        id: 31,
        what: AskKind::Question,
        title: "Which screenshot?".into(),
        details: vec![],
        offers: vec!["Left".into(), "Right".into()],
        shape: chat::Shape { free: free.then(|| "Other".to_string()), kept, step, ..chat::Shape::default() },
    }
}

/// A window whose field had the keyboard when the agent asked this: the card has taken it.
pub(super) fn asked(cx: &mut TestAppContext, ask: Event) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let said = vec![Event::User { text: "choose".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }, ask];
    let (guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.ask.motion = Some(false);
            window.focus(&view.focus, cx);
            view.ask_sync(window, cx);
        });
    })
    .unwrap();
    forget_told();
    (guard, handle, terminal, view)
}

/// Whether the card of this question has its button for files.
pub(super) fn has_the_button(cx: &mut TestAppContext, ask: Event) -> bool {
    let (_guard, handle, _terminal, _view) = asked(cx, ask);
    cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 900.0).contains_key("chat-ask-attach")).unwrap()
}

/// A file of `size` bytes in a folder of this test's own (it is made by its size alone: nothing reads it).
pub(super) fn file_of(dir: &Path, name: &str, size: u64) -> PathBuf {
    let path = dir.join(name);
    std::fs::File::create(&path).expect("a file").set_len(size).expect("its size");
    path
}

// Mended to the new fact (fix120, d3): the questions of a set that is paged through have the button now; a form's field, which the program
// does not keep, still has none.
#[gpui_kit::test]
fn only_a_question_that_keeps_its_answer_and_has_a_row_for_words_has_the_button(cx: &mut TestAppContext) {
    assert!(has_the_button(cx, question(true, true, None)), "a question of `cursor/ask_question` that is asked alone takes files");
    assert!(!has_the_button(cx, question(true, false, None)), "with no row for words there is nothing for the files to go with");
    assert!(!has_the_button(cx, question(false, true, None)), "a question that the program does not keep has no place to put them");
    assert!(has_the_button(cx, question(true, true, Some((0, 2)))), "the questions of a set that is paged through take files, each its own");
    assert!(has_the_button(cx, question(true, true, Some((1, 2)))), "the last of them too");
    assert!(!has_the_button(cx, question(true, false, Some((0, 2)))), "a question of a set with no row for words has none");
    assert!(!has_the_button(cx, question(false, true, Some((0, 2)))), "the field of a form is asked one after the other and is not kept");
}

#[gpui_kit::test]
fn files_are_attached_refused_in_words_taken_off_and_told_once_just_before_the_answer(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("ask-attach");
    let small: Vec<PathBuf> = (1..=6).map(|n| file_of(&dir, &format!("f{n}.txt"), 4)).collect();
    let huge = file_of(&dir, "huge.bin", crate::answer_files::MOST_BYTES + 1);
    let (_guard, handle, _terminal, view) = asked(cx, question(true, true, None));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.ask_attach(&small[..3], cx));
        let drawn = drawn_at(window, cx, 900.0);
        for at in 0..3 {
            assert!(drawn.contains_key(&format!("chat-ask-file-{at}")), "a card for each file: {:?}", names_with(&drawn, "chat-ask"));
        }
        assert!(!drawn.contains_key("chat-ask-file-3") && !drawn.contains_key("chat-ask-attach-said"), "{:?}", names_with(&drawn, "chat-ask"));
        // The same file put on again is the one file.
        view.update(cx, |view, cx| view.ask_attach(&small[..1], cx));
        assert_eq!(view.read(cx).ask.files.paths().len(), 3);
        // Two more fit; the sixth is not taken, and the card says why next to the field.
        view.update(cx, |view, cx| view.ask_attach(&small[3..], cx));
        assert_eq!(view.read(cx).ask.files.paths().len(), 5, "five is the most");
        let said = view.read(cx).ask.files.said().map(str::to_string).unwrap_or_default();
        assert_eq!(said, "f6.txt is not attached: 5 files are the most that go with an answer");
        let drawn = drawn_again(window, cx);
        assert!(drawn.contains_key("chat-ask-attach-said"), "{:?}", names_with(&drawn, "chat-ask"));
        // A file over ten megabytes is refused in the same place, and the five stay.
        view.update(cx, |view, cx| view.ask_attach(std::slice::from_ref(&huge), cx));
        let said = view.read(cx).ask.files.said().map(str::to_string).unwrap_or_default();
        assert_eq!(said, "huge.bin is not attached: it is larger than 10 MB");
        assert_eq!(view.read(cx).ask.files.paths().len(), 5);
        // A file that is taken off puts its place back, and what was said of the others is gone.
        view.update(cx, |view, cx| view.ask_detach(0, cx));
        assert_eq!(view.read(cx).ask.files.paths().len(), 4);
        assert_eq!(view.read(cx).ask.files.said(), None);
        assert!(said_so().is_empty(), "nothing is told while the files are only chosen: {:?}", said_so());
        // The words of the answer go with them: the files are told first, once, and then the answer.
        view.update(cx, |view, cx| view.ask_act(Act::Row(2), window, cx));
        window.input("because", cx);
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.ask_act(Act::Send, window, cx));
        let held: Vec<String> = small[1..5].iter().map(|path| path.to_string_lossy().into_owned()).collect();
        let told = said_so();
        assert!(
            matches!(told.as_slice(), [chat::Input::Attach { ask: 31, files }, chat::Input::Reply { ask: 31, text }] if files == &held && text == "because"),
            "the files, then the words: {told:?}"
        );
    })
    .unwrap();
}

/// The card of this question has a file on it, and a press on its first row answers: what was told, in order.
fn told_after_a_row(cx: &mut TestAppContext, file: Option<&Path>, row: usize) -> Vec<chat::Input> {
    let (_guard, handle, _terminal, view) = asked(cx, question(true, true, None));
    cx.update_window(handle, |_, window, cx| {
        if let Some(file) = file {
            view.update(cx, |view, cx| view.ask_attach(std::slice::from_ref(&file.to_path_buf()), cx));
        }
        view.update(cx, |view, cx| view.ask_act(Act::Row(row), window, cx));
        said_so()
    })
    .unwrap()
}

#[gpui_kit::test]
fn a_row_that_answers_by_itself_tells_the_files_first_and_a_card_without_files_tells_none(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("ask-attach-row");
    let one = file_of(&dir, "trace.log", 9);
    let held = vec![one.to_string_lossy().into_owned()];
    let told = told_after_a_row(cx, Some(&one), 1);
    assert!(
        matches!(told.as_slice(), [chat::Input::Attach { ask: 31, files }, chat::Input::Answer { ask: 31, choice: Some(1) }] if files == &held),
        "{told:?}"
    );
    let told = told_after_a_row(cx, None, 0);
    assert!(matches!(told.as_slice(), [chat::Input::Answer { ask: 31, choice: Some(0) }]), "no files, no `Attach`: {told:?}");
}

#[gpui_kit::test]
fn a_picture_that_is_pasted_in_the_field_is_a_file_of_the_answer_and_words_are_pasted_as_words(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, question(true, true, None));
    // A paste is an action: each paste is dispatched, and what it did is read in the next update (`dispatch_then_read`).
    cx.update_window(handle, |_, window, cx| {
        // The row for words has the keyboard: what is pasted there is the field's, unless it is a picture and nothing else.
        view.update(cx, |view, cx| view.ask_act(Act::Row(2), window, cx));
        drawn_at(window, cx, 900.0);
        let in_field = view.read(cx).ask.field.read(cx).focus.is_focused(window);
        assert!(in_field, "the row for words has put the keyboard in its field");
        cx.write_to_clipboard(ClipboardItem::new_string("some words".into()));
    })
    .unwrap();
    dispatch_then_read(cx, handle, Box::new(Paste), |_, cx| {
        assert!(view.read(cx).ask.files.paths().is_empty(), "words on the clipboard are words");
        assert_eq!(view.read(cx).ask.field.read(cx).text(), "some words", "the words went into the field");
        let png = gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Png, vec![0x89, b'P', b'N', b'G', 1, 2, 3, 4]);
        cx.write_to_clipboard(ClipboardItem::new_image(&png));
    });
    dispatch_then_read(cx, handle, Box::new(Paste), |window, cx| {
        let held = view.read(cx).ask.files.paths();
        assert_eq!(held.len(), 1, "the picture is a file of the answer: {held:?}");
        let name = Path::new(&held[0]).file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        assert!(name.starts_with("pasted-") && name.ends_with(".png"), "{name}");
        assert_eq!(view.read(cx).ask.field.read(cx).text(), "some words", "the picture is not words: the field is as it was");
        let drawn = drawn_again(window, cx);
        assert!(drawn.contains_key("chat-ask-file-0"), "{:?}", names_with(&drawn, "chat-ask"));
    });
}

#[gpui_kit::test]
fn a_picture_over_the_most_that_an_answer_takes_is_refused_before_a_file_is_written_for_it(cx: &mut TestAppContext) {
    // A size that no other picture of a test has, so that a file of it in the folder of pasted pictures is this paste's.
    let size = crate::answer_files::MOST_BYTES + 3;
    let (_guard, handle, _terminal, view) = asked(cx, question(true, true, None));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.ask_act(Act::Row(2), window, cx));
        drawn_at(window, cx, 900.0);
        let mut bytes = vec![0x89, b'P', b'N', b'G'];
        bytes.resize(size as usize, 7);
        cx.write_to_clipboard(ClipboardItem::new_image(&gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Png, bytes)));
    })
    .unwrap();
    dispatch_then_read(cx, handle, Box::new(Paste), |_, cx| {
        assert!(view.read(cx).ask.files.paths().is_empty(), "a picture that is too large is no file of the answer");
        assert!(view.read(cx).ask.files.said().is_some(), "and the card says why");
    });
    let written = std::fs::read_dir(crate::kept_pictures::pasted_dir())
        .into_iter()
        .flatten()
        .flatten()
        .any(|entry| entry.metadata().is_ok_and(|meta| meta.len() == size));
    assert!(!written, "nothing was written to the disk for a picture that was going to be refused");
}
