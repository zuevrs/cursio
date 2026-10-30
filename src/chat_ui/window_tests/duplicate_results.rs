//! Results that name the same thing twice (b473): a Glob that lists one file twice, and an agent that numbers its tools from `b1` again in each turn
//! (the log looks for a tool's id in the turn that is at work only: `Log::tool_mut`). No test named a duplicate before; what each of these reads is
//! what a person sees, that every message of the Thread is drawn and that a call is a row of its own, with its own words.

use super::follow_and_line::{began, hear};
use super::*;
use crate::chat::{Detail, Event, How};

/// A Glob that found `src/main.rs` twice and `src/lib.rs` once, told under the id `id`.
fn glob_that_names_two_files_alike(id: &str, title: &str) -> Vec<Event> {
    vec![
        began(id, title, "search"),
        Event::ToolEnded {
            id: id.into(),
            title: title.into(),
            ok: true,
            details: vec![Detail::File("src/main.rs".into()), Detail::File("src/main.rs".into()), Detail::File("src/lib.rs".into())],
            stopped: false,
        },
    ]
}

fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn said(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: true }
}

fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 1 }
}

/// Three turns: the first and the second each have a Glob under the id `b1` that names two files alike, and the third is a plain answer.
fn three_turns_of_the_same_id() -> Vec<Event> {
    let mut told = vec![user("find the sources")];
    told.extend(glob_that_names_two_files_alike("b1", "Glob src/**/*.rs"));
    told.extend([said("Found three names."), done(), user("and the tests")]);
    told.extend(glob_that_names_two_files_alike("b1", "Glob tests/**/*.rs"));
    told.extend([said("Found them too."), done(), user("thanks"), said("You are welcome."), done()]);
    told
}

/// The items of `three_turns_of_the_same_id`: 0 his words, 1 the call, 2 the answer, 3 the footer, 4 his words, 5 the call, 6 the answer, 7 the footer,
/// 8 his words, 9 the answer, 10 the footer.
fn every_message_is_drawn(boxes: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>, what: &str) {
    for ix in [0, 4, 8] {
        assert!(boxes.contains_key(&format!("msg-box-{ix}")), "{what}: his message {ix} is drawn: {:?}", boxes.keys().collect::<Vec<_>>());
    }
    for ix in [2, 6, 9] {
        assert!(boxes.contains_key(&format!("chat-said-{ix}")), "{what}: the answer {ix} is drawn: {:?}", boxes.keys().collect::<Vec<_>>());
    }
    for ix in [1, 5] {
        assert!(boxes.contains_key(&format!("chat-tool-{ix}")), "{what}: the call {ix} is a row of its own: {:?}", boxes.keys().collect::<Vec<_>>());
    }
}

#[gpui_kit::test]
fn a_glob_that_names_two_files_alike_under_an_id_that_the_next_turn_uses_again_leaves_every_message_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, three_turns_of_the_same_id());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(1000.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        every_message_is_drawn(&boxes, "a Thread that was opened with it");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_glob_that_names_two_files_alike_told_while_the_window_is_open_leaves_the_next_message_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(1000.0)));
        window.bounds_changed(cx);
    })
    .unwrap();
    let mut shown = std::collections::BTreeMap::new();
    for told in [
        vec![user("find the sources")],
        glob_that_names_two_files_alike("b1", "Glob src/**/*.rs"),
        vec![said("Found three names."), done(), user("and the tests")],
        glob_that_names_two_files_alike("b1", "Glob tests/**/*.rs"),
        vec![said("Found them too."), done(), user("thanks"), said("You are welcome."), done()],
    ] {
        shown = hear(cx, handle, &terminal, &view, told);
    }
    every_message_is_drawn(&shown, "a Thread that heard it");
}

#[gpui_kit::test]
fn the_same_call_told_twice_in_a_turn_is_one_row_and_the_answer_after_it_is_drawn(cx: &mut TestAppContext) {
    // An agent that tells a call's end again (a result and then the whole of what it printed) names the call by the same id: one row, with the last words.
    let mut told = vec![user("find the sources")];
    told.extend(glob_that_names_two_files_alike("b1", "Glob src/**/*.rs"));
    told.extend(glob_that_names_two_files_alike("b1", "Glob src/**/*.rs"));
    told.extend([said("Found them."), done()]);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key("chat-tool-1"), "the call is a row: {:?}", boxes.keys().collect::<Vec<_>>());
        assert!(!boxes.contains_key("chat-tool-2"), "and only one: {:?}", boxes.keys().collect::<Vec<_>>());
        assert!(boxes.contains_key("chat-said-2"), "the answer after it is drawn: {:?}", boxes.keys().collect::<Vec<_>>());
    })
    .unwrap();
}
