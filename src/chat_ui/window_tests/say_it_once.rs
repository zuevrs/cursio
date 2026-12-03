//! Say it once (b2032, R01 of the study of how an agent's work is said; `sketch_01_say_it_once`): while the newest row of a Thread at work is a thought or a call that has its
//! row in sight, that row says the work by its own shimmer and the live line under it keeps quiet; where no row can say it (the first moments, the gap between two calls, a call inside
//! a run that is shut, a thought that the Thread leaves out, the agent's silence) the line speaks as it always did. The pill at the field is gone in every case (the owner's A933a: it said the work a
//! second time, as a still dot), and the room under the last row is kept while the line is quiet, so the Thread does not move when the work passes between a row and the line.
//! The data is in `tests/say_it_once.rs`.

use super::follow_and_line::began;
use super::thought_line::{Drawn, a_second, at_rest, ended, message, tell};
use super::*;
use crate::chat::{Event, How};
use crate::widgets;
use std::time::Duration;

/// A message that has just been sent to an agent that has said nothing.
fn at_send() -> Vec<Event> {
    vec![message("fix the build"), Event::Started, Event::Working { doing: None, secs: 0 }]
}

/// The boxes of a frame drawn `ms` of the clock after the last, with nothing left in them from an earlier frame.
fn at(window: &mut Window, cx: &mut App, ms: u64) -> Drawn {
    widgets::advance_clock(Duration::from_millis(ms));
    frames_of(window, cx)
}

/// The name that says what the line says, if there is a line.
fn says(boxes: &Drawn) -> Option<&str> {
    boxes.keys().find_map(|name| name.strip_prefix("chat-live-says-"))
}

/// The names that begin with `prefix`, for a failure to say what stood.
fn named(boxes: &Drawn, prefix: &str) -> Vec<String> {
    boxes.keys().filter(|name| name.starts_with(prefix)).cloned().collect()
}

#[gpui_kit::test]
fn a_call_with_a_row_of_its_own_is_said_by_the_row_and_the_line_comes_where_no_row_can_say_it(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        let first = at(window, cx, 0);
        // MENDED to the new fact (fix450, his A937c): no row has the work yet and nothing has come since the message, so the line says `Planning next moves` (it said `Working`).
        assert_eq!(says(&first), Some("planning-next-moves"), "no row has the work yet, so the line says it: {:?}", named(&first, "chat-"));
        // A call begins and its row shimmers: the line goes in that frame, and the pill is not there either (A933a).
        tell(window, cx, &terminal, &view, vec![began("t1", "Read src/main.rs", "read")]);
        for ms in [0, 300, 5000] {
            let boxes = at(window, cx, ms);
            assert!(!boxes.keys().any(|name| name.starts_with("chat-live")), "{ms} ms into a call that has a row: the row says it, not the line: {:?}", named(&boxes, "chat-live"));
            assert!(!named(&boxes, "chat-tool-").is_empty(), "the row of the call stands: {:?}", named(&boxes, "chat-"));
            assert!(!boxes.contains_key("chat-edge"), "and the pill at the field is not drawn: the row says the work (A933a)");
        }
        // The call ends: no row is at work, and the line comes 300 ms after, as it does after Send.
        tell(window, cx, &terminal, &view, vec![ended("t1", "Read src/main.rs")]);
        assert!(!at(window, cx, 299).contains_key("chat-live-line"), "a gap that is a moment old has no line");
        let gap = at(window, cx, 1);
        // MENDED to the new fact (fix450): the last row is the result of the call that ended, so the gap says `Planning next moves` (it said `Working`).
        assert_eq!(says(&gap), Some("planning-next-moves"), "in the gap between two calls the line says that the agent plans its next moves: {:?}", named(&gap, "chat-live"));
        assert!(!gap.contains_key("chat-edge"), "the line says it and the pill does not (A933a)");
        // The next call begins: the line goes at once and the new row is the one that moves.
        tell(window, cx, &terminal, &view, vec![began("t2", "cargo test", "execute")]);
        let next = at(window, cx, 0);
        assert!(!next.keys().any(|name| name.starts_with("chat-live")), "{:?}", named(&next, "chat-live"));
        assert!(named(&next, "chat-tool-").len() == 2, "{:?}", named(&next, "chat-tool-"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_call_inside_a_run_that_is_shut_is_said_by_the_line_and_a_run_that_is_opened_says_it_by_its_row(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let told = vec![message("fix the build"), Event::Started, began("a", "Read src/a.rs", "read"), ended("a", "Read src/a.rs"), began("b", "cargo build", "execute")];
    let (_guard, handle, _terminal, _view) = grouped_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        let shut = at(window, cx, 0);
        assert!(shut.contains_key("chat-fold-1"), "the two calls are one shut line: {:?}", named(&shut, "chat-"));
        assert_eq!(says(&shut), Some("running-cargo-build"), "the fold line says how many, not which, so the line says the call that goes on");
        // A press opens the run: the call's own row is in sight and shimmers, so the line keeps quiet.
        super::edit_and_revert::click_named(window, cx, "chat-fold-1");
        a_second(window, cx);
        let open = frames_of(window, cx);
        assert!(!named(&open, "chat-tool-").is_empty(), "the run is open: {:?}", named(&open, "chat-"));
        assert!(!open.keys().any(|name| name.starts_with("chat-live")), "its row says the call, and the line is quiet: {:?}", named(&open, "chat-live"));
        // A second press shuts it, and the line has the words again after its 300 ms.
        super::edit_and_revert::click_named(window, cx, "chat-fold-1");
        a_second(window, cx);
        let again = frames_of(window, cx);
        assert!(named(&again, "chat-tool-").is_empty(), "{:?}", named(&again, "chat-"));
        assert_eq!(says(&again), Some("running-cargo-build"), "{:?}", named(&again, "chat-live"));
        assert!(!again.contains_key("chat-edge"), "the line says it and the pill does not (A933a)");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thought_with_a_row_is_said_by_the_row_and_one_that_the_thread_leaves_out_is_said_by_the_line(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let told = vec![message("fix the build"), Event::Started, Event::Thought { text: "**Mapping the loader**\n\nI should read the parser first.".into() }];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        let shown = at(window, cx, 300);
        assert!(!named(&shown, "chat-thought-").is_empty(), "the thought has its row: {:?}", named(&shown, "chat-"));
        assert!(!shown.keys().any(|name| name.starts_with("chat-live")), "and its shimmer says it: {:?}", named(&shown, "chat-live"));
        assert!(!shown.contains_key("chat-edge"), "the pill is not drawn: the shimmer of the thought says the work (A933a)");
        // The Thread is set not to show thoughts: no row can say it, so the line does, 300 ms after the row went.
        view.update(cx, |view, cx| view.set_thoughts_shown(false, cx));
        assert!(!at(window, cx, 0).contains_key("chat-live-line"), "the line waits its 300 ms");
        let left_out = at(window, cx, 300);
        assert!(named(&left_out, "chat-thought-").is_empty(), "{:?}", named(&left_out, "chat-"));
        // MENDED to the new fact (b4864, Cursor's live row is the action alone): the thought has a title, which neither its row nor the line says while it thinks; the line is `Thinking` alone.
        assert_eq!(says(&left_out), Some("thinking"), "{:?}", named(&left_out, "chat-live"));
        // And it is quiet again where the row comes back.
        view.update(cx, |view, cx| view.set_thoughts_shown(true, cx));
        let back = at(window, cx, 0);
        assert!(!back.keys().any(|name| name.starts_with("chat-live")), "{:?}", named(&back, "chat-live"));
    })
    .unwrap();
}

/// A long Thread: `turns` finished turns, then a message, the first words of an answer and a call that goes on.
fn long_thread(turns: usize) -> Vec<Event> {
    let mut told = Vec::new();
    for n in 0..turns {
        told.push(message(&format!("question {n}")));
        told.push(Event::Started);
        told.push(Event::Said { text: format!("answer {n}\n\nthe second paragraph of answer {n}, which is a line or two long"), fresh: true });
        told.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    told.push(message("the last question"));
    told.push(Event::Started);
    told.push(Event::Said { text: "The first words of the answer that is being written now.".into(), fresh: true });
    told.push(Event::Working { doing: None, secs: 2 });
    told.push(began("t0", "Read src/lib.rs", "read"));
    told.push(ended("t0", "Read src/lib.rs"));
    told.push(began("t1", "Read src/main.rs", "read"));
    told
}

/// The top of the last answer, by the highest number among the names of the answers.
fn last_answer(boxes: &Drawn) -> (f32, f32, f32, f32) {
    let last = boxes.keys().filter_map(|name| name.strip_prefix("chat-said-")?.parse::<usize>().ok()).max().expect("an answer is drawn");
    boxes[&format!("chat-said-{last}")]
}

#[gpui_kit::test]
fn the_end_of_a_thread_in_a_short_pane_does_not_move_as_the_work_passes_between_a_row_and_the_line(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, long_thread(12));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(560.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
            widgets::advance_clock(Duration::from_millis(200));
        }
        // A call has a row at the end and the line is quiet: the room that the line would keep is kept all the same.
        let working = at(window, cx, 300);
        assert!(!working.keys().any(|name| name.starts_with("chat-live")), "{:?}", named(&working, "chat-live"));
        let held = last_answer(&working).1;
        let later = at(window, cx, 5000);
        assert!((last_answer(&later).1 - held).abs() < 0.5, "the end stays while the row works");
        // The call ends and the line comes in the gap: the end does not move for it.
        tell(window, cx, &terminal, &view, vec![ended("t1", "Read src/main.rs")]);
        let gap = at(window, cx, 300);
        // MENDED to the new fact (fix450): the gap says `Planning next moves` (it said `Working`); the room is the same.
        assert_eq!(says(&gap), Some("planning-next-moves"), "{:?}", named(&gap, "chat-live"));
        assert!((last_answer(&gap).1 - held).abs() < 0.5, "the line came in the room that was kept: {held} then {}", last_answer(&gap).1);
        // And the next call takes the line away: its row is a new row, which is the one thing that moves the end, and the room of the line is not added to it.
        tell(window, cx, &terminal, &view, vec![began("t2", "cargo test", "execute")]);
        let next = at(window, cx, 300);
        assert!(!next.keys().any(|name| name.starts_with("chat-live")), "{:?}", named(&next, "chat-live"));
        assert!(named(&next, "chat-tool-").len() == 3, "{:?}", named(&next, "chat-tool-"));
    })
    .unwrap();
}
