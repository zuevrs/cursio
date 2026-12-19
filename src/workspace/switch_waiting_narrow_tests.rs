//! The messages that waited behind a turn that ended come back in the field of the Thread that goes on with another agent (`switch_waiting_tests.rs`); here the same in a window that is narrow,
//! where the Thread's bar has little room: the words come back in the field and their file is a chip of the field that stands inside the window, what is written there is still the person's to
//! edit and goes on through a second switch once, and no message is told to an agent a second time (the old queue was the old session's own, and the new session is told none of it).
//! The panes are stand-ins and no agent runs: the Thread is told what a session would tell it.

use super::limit_continue_window_tests::{Scene, THREE, at_its_limit, controls, no_accounts, settle, thread_now};
use super::switch_waiting_tests::{choose_in, field_and_files, two_wait, waiting_now};
use super::*;
use crate::chat::Input;
use crate::chat_ui::ChatView;
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;

/// The window of the narrow composer: real points, a little over the least window the app opens across and as high as a person leaves it.
const NARROW: (f32, f32) = (380.0, 700.0);

/// The window made `NARROW` and drawn.
fn narrowed(cx: &mut TestAppContext, scene: &Scene) {
    cx.update_window(scene.handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(NARROW.0), gpui_kit::px(NARROW.1)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, scene.handle);
    settle(cx, scene.handle);
}

/// The box (left, top, width, height) of the control named `name`, as the window says it in real points, if it is drawn.
fn box_of(seen: &str, name: &str) -> Option<(f32, f32, f32, f32)> {
    seen.lines().find_map(|line| {
        let (found, rest) = line.split_once(": ")?;
        if found != name {
            return None;
        }
        let mut numbers = rest.split_whitespace().filter_map(|number| number.parse::<f32>().ok());
        Some((numbers.next()?, numbers.next()?, numbers.next()?, numbers.next()?))
    })
}

/// Whether a box stands whole in the narrow window: the point that the boxes of the probes are rounded to is let go.
fn inside(at: (f32, f32, f32, f32)) -> bool {
    at.0 >= -1.0 && at.1 >= -1.0 && at.0 + at.2 <= NARROW.0 + 1.0 && at.1 + at.3 <= NARROW.1 + 1.0
}

/// Words typed where a person writes, in the Thread of the window's one tab, as the input method would.
fn type_in_the_field(cx: &mut TestAppContext, scene: &Scene, words: &str) {
    cx.update_window(scene.handle, |_, window, cx| {
        let chat = {
            let ws = scene.ws.read(cx);
            ws.panes[&ws.tabs[0].focused].chat.clone().expect("the pane shows a Thread")
        };
        chat.update(cx, |chat, cx| chat.type_text(words, window, cx));
    })
    .expect("the window is open");
    settle(cx, scene.handle);
}

/// Whether any message that waited was told to an agent since the test began, in whole or in part.
fn waiting_was_told() -> Vec<Input> {
    ChatView::said_so()
        .into_iter()
        .filter(|input| matches!(input, Input::Say { text, files } if text.contains("run them again") || text.contains("read the notes") || !files.is_empty()))
        .collect()
}

#[gpui_kit::test]
fn in_a_narrow_window_the_messages_that_waited_come_back_in_the_field_with_their_file_inside_it_and_nothing_is_told_again(cx: &mut TestAppContext) {
    let _store = no_accounts("switch-waiting-narrow");
    let scene = at_its_limit(cx, "switch-waiting-narrow", "Claude Code", &THREE, false, true);
    let notes = scene._home.write("project/notes.md", "the notes\n");
    narrowed(cx, &scene);
    two_wait(cx, &scene, &notes);
    ChatView::forget_told();
    assert_eq!(waiting_now(cx, &scene), 2, "the two messages wait in the Thread that is about to be switched");

    let (pane, _) = thread_now(cx, &scene);
    choose_in(cx, &scene, pane, "Codex");
    let (words, files) = field_and_files(cx, &scene);
    assert_eq!(words, "run them again\n\nand read the notes", "what was sent is in the field of the Thread that goes on, a paragraph for each, as it is in a wide window");
    assert_eq!(files.len(), 1, "the file of the second message goes along, once: {files:?}");
    assert_eq!(waiting_now(cx, &scene), 0, "the old queue is not shown in the new Thread as if it still waited there");

    // The file is a chip of the field and the field a place of the window: neither runs out of it.
    let seen = controls(cx, &scene);
    let chip = box_of(&seen, "chat-file-0").unwrap_or_else(|| panic!("the file is a chip over the field:\n{seen}"));
    let field = box_of(&seen, "chat-field").unwrap_or_else(|| panic!("the field is drawn:\n{seen}"));
    assert!(inside(chip) && inside(field), "the chip {chip:?} and the field {field:?} stand inside the window of {NARROW:?}");

    // What is written is the person's to edit: words typed go after the ones that came back, and the file stays once.
    type_in_the_field(cx, &scene, " and then the tests");
    let (words, files) = field_and_files(cx, &scene);
    assert_eq!(words, "run them again\n\nand read the notes and then the tests", "the words that came back are edited as any are, and not said again");
    assert_eq!(files.len(), 1, "{files:?}");
    assert!(waiting_was_told().is_empty(), "no message that waited was told to an agent: the new session knows none of it, and the old one is gone: {:?}", waiting_was_told());
}

#[gpui_kit::test]
fn a_second_switch_in_a_narrow_window_goes_on_with_the_words_and_the_file_once(cx: &mut TestAppContext) {
    let _store = no_accounts("switch-waiting-narrow-twice");
    let scene = at_its_limit(cx, "switch-waiting-narrow-twice", "Claude Code", &THREE, false, true);
    let notes = scene._home.write("project/notes.md", "the notes\n");
    narrowed(cx, &scene);
    two_wait(cx, &scene, &notes);
    ChatView::forget_told();

    let (first, _) = thread_now(cx, &scene);
    choose_in(cx, &scene, first, "Codex");
    type_in_the_field(cx, &scene, " and then the tests");
    let (second, _) = thread_now(cx, &scene);
    assert_ne!(second, first, "the first switch gave the pane to the Thread of the other agent");

    choose_in(cx, &scene, second, "Claude Code");
    let (third, _) = thread_now(cx, &scene);
    assert_ne!(third, second, "the second switch gave it to a Thread again");
    let (words, files) = field_and_files(cx, &scene);
    assert_eq!(words, "run them again\n\nand read the notes and then the tests", "the field goes on as it was written, and what waited is not put in front of it a second time");
    assert_eq!(files.len(), 1, "the file goes on once: {files:?}");
    assert_eq!(waiting_now(cx, &scene), 0, "nothing waits in the Thread that goes on");
    let seen = controls(cx, &scene);
    let chip = box_of(&seen, "chat-file-0").unwrap_or_else(|| panic!("the file is still a chip over the field:\n{seen}"));
    assert!(inside(chip), "the chip {chip:?} stands inside the window of {NARROW:?}");
    assert!(waiting_was_told().is_empty(), "no message that waited was told to an agent: {:?}", waiting_was_told());
}
