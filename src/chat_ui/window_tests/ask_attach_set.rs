//! The questions of a SET that is paged through take files as a question asked alone does (fix120, d3, b307): the button `Attach` by the row for
//! words, a picture that is pasted in the field, files that are put on the card. The files belong to the question that has them: they are told to
//! the program just before the step or the answer that leaves it (`Input::Attach`, then `Input::Step`, `Input::Answer` or `Input::Pick`), the program keeps them
//! with what was picked and written and says them back with the question when it is come back to (`Shape::files`), and a question that has none
//! says none. The words and the look are the card's of a question asked alone (`ask_attach.rs`): no new word and no new place.

use super::ask_attach::{asked, file_of};
use super::*;
use crate::chat_ui::ask_card::Act;
use gpui_kit::{FileDropEvent, PlatformInput};

/// Question `step` of a set of two (rows Left and Right, and a row for words when `words`), as the program tells it when it comes to it: with
/// what it kept of that question (`picked`, and the paths of its `files`). One id stands for the whole set.
fn set_question(step: usize, picked: &[usize], files: &[String], words: bool) -> Event {
    Event::Ask {
        id: 31,
        what: AskKind::Question,
        title: if step == 0 { "Which screenshot?".into() } else { "Which log?".into() },
        details: vec![],
        offers: vec!["Left".into(), "Right".into()],
        shape: chat::Shape {
            free: words.then(|| "Other".to_string()),
            kept: true,
            step: Some((step, 2)),
            picked: picked.to_vec(),
            files: files.to_vec(),
            ..chat::Shape::default()
        },
    }
}

/// The same with its row for words.
fn of_a_set(step: usize, picked: &[usize], files: &[String]) -> Event {
    set_question(step, picked, files, true)
}

/// The path as the window says it to the program.
fn said(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// The program tells question `step` of the set, and the window takes it up and draws it.
fn goes_to(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, ask: Event) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[ask], cx));
        view.update(cx, |view, cx| view.ask_sync(window, cx));
        drawn_at(window, cx, 900.0)
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_files_of_a_question_are_told_just_before_the_step_that_leaves_it_and_the_next_question_has_none_of_them(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("ask-attach-set");
    let first = [file_of(&dir, "left.png", 8), file_of(&dir, "trace.log", 3)];
    let last = file_of(&dir, "notes.md", 5);
    let (_guard, handle, terminal, view) = asked(cx, of_a_set(0, &[], &[]));
    cx.update_window(handle, |_, window, cx| {
        let drawn = drawn_at(window, cx, 900.0);
        assert!(drawn.contains_key("chat-ask-attach"), "the button is on the first question of a set: {:?}", names_with(&drawn, "chat-ask"));
        view.update(cx, |view, cx| view.ask_attach(&first, cx));
        let drawn = drawn_again(window, cx);
        assert!(drawn.contains_key("chat-ask-file-0") && drawn.contains_key("chat-ask-file-1"), "a card for each file: {:?}", names_with(&drawn, "chat-ask"));
        assert!(said_so().is_empty(), "nothing is told while the files are only chosen: {:?}", said_so());
        // On to the second: what is picked goes with the files, which go first.
        view.update(cx, |view, cx| view.ask_act(Act::Row(1), window, cx));
        view.update(cx, |view, cx| view.ask_act(Act::Step(1), window, cx));
        let held: Vec<String> = first.iter().map(|path| said(path)).collect();
        let told = said_so();
        // (Mended to the new fact, b4021: the step of a card of a set says which question it leaves, the first, as its answer does.)
        assert!(
            matches!(told.as_slice(), [chat::Input::Attach { ask: 31, files }, chat::Input::Placed { at: 0, input }] if files == &held && **input == chat::Input::Step { ask: 31, to: 1, chosen: vec![1], text: None }),
            "the files, then the step: {told:?}"
        );
        forget_told();
    })
    .unwrap();
    // The program asks the second question: the files of the first are not on it, and it takes its own.
    let drawn = goes_to(cx, handle, &terminal, &view, of_a_set(1, &[], &[]));
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).ask.files.paths().is_empty(), "the second question has no files");
        assert!(!drawn.contains_key("chat-ask-file-0") && drawn.contains_key("chat-ask-attach"), "{:?}", names_with(&drawn, "chat-ask"));
        view.update(cx, |view, cx| view.ask_attach(std::slice::from_ref(&last), cx));
        view.update(cx, |view, cx| view.ask_act(Act::Row(0), window, cx));
        view.update(cx, |view, cx| view.ask_act(Act::Send, window, cx));
        let told = said_so();
        // One row and no words is the answer by its offer, as it is for a question asked alone.
        // (Mended to the new fact, b3928: the answer of a card of a set says which question it is for, the second.)
        assert!(
            matches!(told.as_slice(), [chat::Input::Attach { ask: 31, files }, chat::Input::Placed { at: 1, input }] if files == &[said(&last)] && **input == chat::Input::Answer { ask: 31, choice: Some(0) }),
            "the files of the last question go with its answer, and only they: {told:?}"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_question_that_has_no_files_says_none_and_the_step_goes_on_without_them(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, of_a_set(0, &[], &[]));
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        view.update(cx, |view, cx| view.ask_act(Act::Row(0), window, cx));
        view.update(cx, |view, cx| view.ask_act(Act::Step(1), window, cx));
        let told = said_so();
        assert!(
            matches!(told.as_slice(), [chat::Input::Placed { at: 0, input }] if **input == chat::Input::Step { ask: 31, to: 1, chosen: vec![0], text: None }),
            "no `Attach`: {told:?}"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_question_that_is_come_back_to_shows_the_files_that_were_kept_for_it_and_says_them_again_on(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("ask-attach-set-back");
    let held: Vec<String> = [file_of(&dir, "one.txt", 2), file_of(&dir, "two.txt", 4)].iter().map(|path| said(path)).collect();
    // The program tells the first question as it was left: Right picked, and two files on it.
    let (_guard, handle, _terminal, view) = asked(cx, of_a_set(0, &[1], &held));
    cx.update_window(handle, |_, window, cx| {
        let drawn = drawn_at(window, cx, 900.0);
        assert_eq!(view.read(cx).ask.files.paths(), held, "the files that were kept are on the card again, in the order they were attached");
        assert!(drawn.contains_key("chat-ask-file-0") && drawn.contains_key("chat-ask-file-1"), "{:?}", names_with(&drawn, "chat-ask"));
        // On again with them: the program keeps what the window says last, so they are said again, before the step.
        view.update(cx, |view, cx| view.ask_act(Act::Step(1), window, cx));
        let told = said_so();
        assert!(
            matches!(told.as_slice(), [chat::Input::Attach { ask: 31, files }, chat::Input::Placed { at: 0, input }] if files == &held && matches!(**input, chat::Input::Step { ask: 31, to: 1, .. })),
            "{told:?}"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_question_whose_files_are_all_taken_off_says_none_and_the_program_lets_go_of_what_it_kept(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("ask-attach-set-off");
    let held: Vec<String> = [file_of(&dir, "one.txt", 2), file_of(&dir, "two.txt", 4)].iter().map(|path| said(path)).collect();
    let (_guard, handle, _terminal, view) = asked(cx, of_a_set(0, &[1], &held));
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        view.update(cx, |view, cx| view.ask_detach(0, cx));
        view.update(cx, |view, cx| view.ask_detach(0, cx));
        assert!(view.read(cx).ask.files.paths().is_empty());
        view.update(cx, |view, cx| view.ask_act(Act::Step(1), window, cx));
        let told = said_so();
        assert!(
            matches!(told.as_slice(), [chat::Input::Placed { at: 0, input }] if **input == chat::Input::Step { ask: 31, to: 1, chosen: vec![1], text: None }),
            "a window that has none left says nothing, and the program keeps none for the question: {told:?}"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_picture_that_is_pasted_in_a_question_of_a_set_is_a_file_of_that_question(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, of_a_set(0, &[], &[]));
    // A paste is an action: it is dispatched, and what it did is read in the next update (`dispatch_then_read`).
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.ask_act(Act::Row(2), window, cx));
        drawn_at(window, cx, 900.0);
        assert!(view.read(cx).ask.field.read(cx).focus.is_focused(window), "the row for words has put the keyboard in its field");
        let png = gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Png, vec![0x89, b'P', b'N', b'G', 1, 2, 3, 4]);
        cx.write_to_clipboard(ClipboardItem::new_image(&png));
    })
    .unwrap();
    dispatch_then_read(cx, handle, Box::new(Paste), |window, cx| {
        let held = view.read(cx).ask.files.paths();
        assert_eq!(held.len(), 1, "the picture is a file of the question: {held:?}");
        let name = Path::new(&held[0]).file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        assert!(name.starts_with("pasted-") && name.ends_with(".png"), "{name}");
        let drawn = drawn_again(window, cx);
        assert!(drawn.contains_key("chat-ask-file-0"), "{:?}", names_with(&drawn, "chat-ask"));
        window.input("see this", cx);
    });
    // And it goes with the question when the person goes on (the words are in the field by now).
    cx.update_window(handle, |_, window, cx| {
        let held = view.read(cx).ask.files.paths();
        view.update(cx, |view, cx| view.ask_act(Act::Step(1), window, cx));
        let told = said_so();
        assert!(
            matches!(
                told.as_slice(),
                [chat::Input::Attach { ask: 31, files }, chat::Input::Placed { at: 0, input }]
                    if files == &held && **input == chat::Input::Step { ask: 31, to: 1, chosen: vec![], text: Some("see this".into()) }
            ),
            "{told:?}"
        );
    })
    .unwrap();
}

/// Files that are put on the card at the middle of the row `row`, as Finder does it: the drag comes in, moves, and lets go.
fn drop_on(cx: &mut TestAppContext, handle: AnyWindowHandle, row: &str, paths: Vec<PathBuf>) {
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        let (x, y) = crate::probe::centre(row).unwrap_or_else(|| panic!("{row} is drawn"));
        let position = gpui_kit::point(px(x), px(y));
        let external = ExternalPaths(paths.into());
        window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Entered { position, paths: external }), cx);
        window.render_frame(cx);
        window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Pending { position }), cx);
        window.render_frame(cx);
        window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Submit { position }), cx);
        window.render_frame(cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn files_that_are_put_on_the_card_of_a_question_of_a_set_go_with_it(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("ask-attach-set-drop");
    let dropped = [file_of(&dir, "dropped.txt", 6), file_of(&dir, "second.txt", 7)];
    let (_guard, handle, _terminal, view) = asked(cx, of_a_set(0, &[], &[]));
    drop_on(cx, handle, "chat-ask-31-0", dropped.to_vec());
    cx.update_window(handle, |_, window, cx| {
        let held: Vec<String> = dropped.iter().map(|path| said(path)).collect();
        assert_eq!(view.read(cx).ask.files.paths(), held, "both files are on the question that was dropped on");
        let drawn = drawn_again(window, cx);
        assert!(drawn.contains_key("chat-ask-file-0") && drawn.contains_key("chat-ask-file-1"), "{:?}", names_with(&drawn, "chat-ask"));
        assert!(said_so().is_empty(), "nothing is told before the step: {:?}", said_so());
        // They go with the question when the person goes on.
        view.update(cx, |view, cx| view.ask_act(Act::Row(0), window, cx));
        view.update(cx, |view, cx| view.ask_act(Act::Step(1), window, cx));
        let told = said_so();
        assert!(
            matches!(told.as_slice(), [chat::Input::Attach { ask: 31, files }, chat::Input::Placed { at: 0, input }] if files == &held && matches!(**input, chat::Input::Step { ask: 31, to: 1, .. })),
            "{told:?}"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_question_of_a_set_with_no_row_for_words_takes_no_files_that_are_put_on_it(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("ask-attach-set-none");
    let dropped = file_of(&dir, "dropped.txt", 6);
    // Nothing for the files to go with: no button, and what is dropped on the card is nothing.
    let (_guard, handle, _terminal, view) = asked(cx, set_question(0, &[], &[], false));
    cx.update_window(handle, |_, window, cx| {
        assert!(!drawn_at(window, cx, 900.0).contains_key("chat-ask-attach"));
    })
    .unwrap();
    drop_on(cx, handle, "chat-ask-31-0", vec![dropped]);
    cx.update_window(handle, |_, _, cx| {
        assert!(view.read(cx).ask.files.paths().is_empty(), "a card that takes no files takes none that are dropped");
    })
    .unwrap();
}
