//! The size of the words of a Thread, apart from the window (`thread_text`: `small`, `normal` or `large`; Normal is what a Thread always was): the agent's own words, which are most of a Thread, are set a
//! step smaller or a step larger and their rows are as tall as the words are, while the person's message, the code, the rows of work and the field keep their size. A Thread that is open is told with no
//! restart. A stand-in session, never a real agent.

use super::*;
use crate::chat::How;
use crate::config::{Config, ThreadText};

type Boxes = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

/// A turn whose answer is one long paragraph, so that the height of its row is the height of its lines, and so says how large the words are.
fn an_answer() -> Vec<Event> {
    let paragraph = "The change is in the settings window: it keeps the size of the words in one place and every row reads it. ".repeat(8);
    vec![
        Event::Hello { who: "Codex".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s1".into()) },
        Event::User { text: "what changed".into(), queued: false, files: Vec::new() },
        Event::Said { text: paragraph.trim().into(), fresh: true },
        Event::Done { how: How::Fine, words: String::new(), secs: 3 },
    ]
}

/// What a Thread that is made under this file draws of the answer: the height of its row.
fn answer_height(cx: &mut TestAppContext, file: &str) -> f32 {
    let config = Config::parse(file).unwrap_or_else(|error| panic!("{file:?} is a file: {error}"));
    let (_guard, handle, _terminal, _view) = with_test_config(config, || chat_window(cx, true, an_answer()));
    let boxes: Boxes = cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 760.0)).expect("the window is open");
    let row = boxes.iter().find(|(name, _)| name.starts_with("chat-said-")).unwrap_or_else(|| panic!("the answer is drawn: {:?}", boxes.keys().collect::<Vec<_>>()));
    row.1.3
}

#[gpui_kit::test]
fn the_words_of_an_answer_are_a_step_smaller_or_larger_where_the_file_says_so_and_as_they_were_where_it_says_normal_or_nothing(cx: &mut TestAppContext) {
    let (said_nothing, normal) = (answer_height(cx, ""), answer_height(cx, "thread_text = \"normal\""));
    assert_eq!(said_nothing, normal, "a file that says nothing is Normal, which is what a Thread always was");
    let (small, large) = (answer_height(cx, "thread_text = \"small\""), answer_height(cx, "thread_text = \"large\""));
    assert!(small < normal && normal < large, "small {small}, normal {normal}, large {large}: the rows are as tall as their words");
}

/// The height of the answer's row in a window that is drawn now.
fn said_row_height(cx: &mut TestAppContext, handle: AnyWindowHandle) -> f32 {
    let boxes: Boxes = cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 760.0)).expect("the window is open");
    let row = boxes.iter().find(|(name, _)| name.starts_with("chat-said-")).unwrap_or_else(|| panic!("the answer is drawn: {:?}", boxes.keys().collect::<Vec<_>>()));
    row.1.3
}

/// A Thread that is open takes the step with no restart: its rows are measured again, and a step back to Normal is the height that it had.
#[gpui_kit::test]
fn a_thread_that_is_open_takes_the_step_with_no_restart_and_goes_back_to_the_height_it_had(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, an_answer());
    // Mended to the new fact (his A1083a, b4001; rule 8): the one message of this Thread keeps the strip's room at its left, which the words take one frame after the pane is measured, so the pane is
    // drawn once before the first height is read (it was read a frame early, with no room kept, and every height after it with it: 264 against 288).
    said_row_height(cx, handle);
    let normal = said_row_height(cx, handle);
    cx.update(|cx| view.update(cx, |view, cx| view.set_thread_text(ThreadText::Large, cx)));
    let large = said_row_height(cx, handle);
    assert!(large > normal, "told that the words are large, the row is taller: {normal} then {large}");
    cx.update(|cx| view.update(cx, |view, cx| view.set_thread_text(ThreadText::Small, cx)));
    let small = said_row_height(cx, handle);
    assert!(small < normal, "told that they are small, it is lower: {small} against {normal}");
    cx.update(|cx| view.update(cx, |view, cx| view.set_thread_text(ThreadText::Normal, cx)));
    assert_eq!(said_row_height(cx, handle), normal, "told Normal again, it is the height that it had");
}

/// What the step leaves alone: the message of the person is not the agent's words, so the box of it is as high at every step.
#[gpui_kit::test]
fn the_message_of_the_person_keeps_its_height_at_every_step(cx: &mut TestAppContext) {
    let mut seen: Vec<Vec<(String, f32)>> = Vec::new();
    for file in ["thread_text = \"small\"", "", "thread_text = \"large\""] {
        let config = Config::parse(file).unwrap_or_else(|error| panic!("{file:?} is a file: {error}"));
        let (_guard, handle, _terminal, _view) = with_test_config(config, || chat_window(cx, true, an_answer()));
        let boxes: Boxes = cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 760.0)).expect("the window is open");
        seen.push(boxes.iter().filter(|(name, _)| name.starts_with("msg-box-")).map(|(name, spot)| (name.clone(), spot.3)).collect());
    }
    assert_eq!(seen[0], seen[1], "small: the boxes of the person's messages are as high as at Normal");
    assert_eq!(seen[2], seen[1], "large: the same");
}
