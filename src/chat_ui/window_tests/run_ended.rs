//! The line that says a program the agent left running has ended (`b2043`, R28, sketch 8): ONE quiet line at the end of the Thread, the program's name first and then what
//! happened, with no box, no button and no colour of its own except `failed` in the warning's. A Thread that is loaded later has no such line for a program that ended before
//! it was opened (`chat_kept` does not keep it: the engine tells it once, to the windows that are there).

use super::*;
use crate::chat::How;
use crate::running::End;

/// A turn that started a server and ended, and the server that then ended on its own.
fn a_server_that_ended(how: End, secs: u64, exit: Option<i32>) -> Vec<Event> {
    vec![
        Event::User { text: "start the server".into(), queued: false, files: Vec::new() },
        Event::Said { text: "It is running.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
        Event::RunEnded { name: "npm run dev".into(), how, secs, exit },
    ]
}

/// Where the line is among the items of the Thread.
fn line_at(terminal: &Entity<Terminal>, cx: &App) -> usize {
    let log = terminal.read(cx).chat().expect("a conversation");
    log.items.iter().position(|item| matches!(item, Item::RunEnded { .. })).expect("the line is an item of the Thread")
}

#[gpui_kit::test]
fn a_program_that_ended_is_one_quiet_line_under_what_came_before_it_with_its_name_first(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, _view) = chat_window(cx, true, a_server_that_ended(End::Ended, 720, None));
    handle
        .update(cx, |_, window, cx| {
            let ix = line_at(&terminal, cx);
            for width in [300.0, 420.0, 700.0] {
                let boxes = drawn_at(window, cx, width);
                let get = |name: String| *boxes.get(&name).unwrap_or_else(|| panic!("{name} is drawn at {width}: {:?}", names_with(&boxes, "chat-")));
                let (line, name, verb, words, said) = (get(format!("chat-run-ended-{ix}")), get(format!("chat-run-ended-name-{ix}")), get(format!("chat-run-ended-verb-{ix}")), get(format!("chat-run-ended-words-{ix}")), get("chat-said-1".to_string()));
                assert!(line.3 <= 30.0, "at {width}: ONE line, as tall as a row of the Thread: {line:?}");
                assert!(line.1 >= said.1 + said.3 - 0.5, "at {width}: it stands under what came before it: {line:?} {said:?}");
                assert!(line.0 + line.2 <= width + 0.5, "at {width}: inside the pane: {line:?}");
                assert!(name.0 + name.2 <= verb.0 + 0.5 && verb.0 + verb.2 <= words.0 + 0.5, "at {width}: the name comes first, then how it ended, then what follows: {name:?} {verb:?} {words:?}");
                for (what, part) in [("verb", verb), ("words", words)] {
                    assert!((name.1 - part.1).abs() < 0.5 && (name.3 - part.3).abs() < 0.5, "at {width}: the {what} is on the baseline of the name: {name:?} {part:?}");
                }
                assert!(boxes.keys().all(|key| !key.starts_with("chat-run-ended-stop") && !key.starts_with("chat-run-ended-button")), "it is a line and has no button: {:?}", names_with(&boxes, "chat-run-ended"));
            }
        })
        .unwrap();
}

#[gpui_kit::test]
fn a_program_that_failed_is_the_same_line_with_its_code_and_the_stopped_one_has_no_words_after_it(cx: &mut TestAppContext) {
    for (how, exit, has_words) in [(End::Ended, Some(1), true), (End::Stopped, None, false)] {
        let (_guard, handle, terminal, _view) = chat_window(cx, true, a_server_that_ended(how, 720, exit));
        handle
            .update(cx, |_, window, cx| {
                let ix = line_at(&terminal, cx);
                let boxes = drawn_at(window, cx, 700.0);
                assert!(boxes.contains_key(&format!("chat-run-ended-{ix}")), "{how:?}: the line is drawn");
                assert_eq!(boxes.contains_key(&format!("chat-run-ended-words-{ix}")), has_words, "{how:?}: {:?}", names_with(&boxes, "chat-run-ended"));
            })
            .unwrap();
    }
}

#[gpui_kit::test]
fn a_thread_that_has_no_such_event_has_no_line(cx: &mut TestAppContext) {
    let mut events = a_server_that_ended(End::Ended, 720, None);
    events.pop();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, events);
    handle
        .update(cx, |_, window, cx| {
            let boxes = drawn_at(window, cx, 700.0);
            assert!(names_with(&boxes, "chat-run-ended").is_empty(), "a Thread opened after the program ended is told nothing of it: {:?}", names_with(&boxes, "chat-run-ended"));
        })
        .unwrap();
}
