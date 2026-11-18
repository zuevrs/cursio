//! The live line says nothing where its call is a row in sight, and no `Writing` where the agent's text streams (b2490 and b2493, his A987a «они не упираются прямо в чат»; Cursor draws no
//! status where a row shows the call that goes on, and none while the answer is written): a lone call that goes on is a row, and so is a running row of a group that is open; a call
//! inside a group that is shut has no row in sight, so the line still says it. While the text of the answer streams the line says no word, and it speaks again where nothing says the work:
//! the gap between two calls. What each state says as data is in `tests/say_it_once.rs`, `tests/live_line_not_writing.rs` and `tests/one_call_group.rs`.

use super::follow_and_line::began;
use super::thought_line::{Drawn, at_rest, ended, message, tell};
use super::*;
use crate::chat::Event;
use crate::widgets;
use std::time::Duration;

/// A message that has just been sent to an agent that has said nothing.
fn at_send() -> Vec<Event> {
    vec![message("fix the build"), Event::Started, Event::Working { doing: None, secs: 0 }]
}

/// The boxes of a frame drawn `ms` of the clock after the last.
fn at(window: &mut Window, cx: &mut App, ms: u64) -> Drawn {
    widgets::advance_clock(Duration::from_millis(ms));
    frames_of(window, cx)
}

/// What the line says, if there is a line (`chat-live-says-reading-src-main-rs`).
fn says(boxes: &Drawn) -> Option<&str> {
    boxes.keys().find_map(|name| name.strip_prefix("chat-live-says-"))
}

/// The names that begin with `prefix`, for a failure to say what stood.
fn named(boxes: &Drawn, prefix: &str) -> Vec<String> {
    boxes.keys().filter(|name| name.starts_with(prefix)).cloned().collect()
}

/// Whether anything of the line is drawn: its box, its words, its mark.
fn line_is_drawn(boxes: &Drawn) -> bool {
    boxes.keys().any(|name| name.starts_with("chat-live"))
}

#[gpui_kit::test]
fn a_lone_call_that_goes_on_is_a_row_and_the_line_says_nothing_all_the_while(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let told = vec![message("fix the build"), Event::Started, began("t1", "cargo test", "execute")];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        for ms in [0, 300, 1_200, 5_000, 20_000] {
            let boxes = at(window, cx, ms);
            assert!(boxes.contains_key("chat-tool-1"), "{ms} ms: the call is a row of the list: {:?}", named(&boxes, "chat-"));
            assert!(!line_is_drawn(&boxes), "{ms} ms: the row says the call that goes on, so the line says nothing: {:?}", named(&boxes, "chat-live"));
            assert!(!boxes.contains_key("chat-fold-1"), "{ms} ms: a lone call has no line over it");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_lone_call_that_goes_on_is_a_row_where_the_calls_are_grouped_too(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let told = vec![message("fix the build"), Event::Started, began("t1", "cargo test", "execute")];
    let (_guard, handle, _terminal, _view) = grouped_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        for ms in [0, 1_200, 5_000] {
            let boxes = at(window, cx, ms);
            assert!(boxes.contains_key("chat-tool-1"), "{ms} ms: a run of one row is the row: {:?}", named(&boxes, "chat-"));
            assert!(!line_is_drawn(&boxes), "{ms} ms: {:?}", named(&boxes, "chat-live"));
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_running_row_of_a_group_that_is_open_says_the_work_and_the_line_says_nothing(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    // A thought with ONE call after it is a group line (b2494); while the turn goes on and the person has not set the calls as grouped, it stands open with the two rows under it.
    let told = vec![message("fix the build"), Event::Started, Event::Thought { text: "**Mapping the loader**\n\nI should read the parser first.".into() }, began("t1", "cargo build", "execute")];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        for ms in [0, 300, 1_200, 5_000] {
            let boxes = at(window, cx, ms);
            assert!(boxes.contains_key("chat-fold-1"), "{ms} ms: the thought and the call are one line: {:?}", named(&boxes, "chat-"));
            assert!(boxes.contains_key("chat-tool-2"), "{ms} ms: and the group is open, so the row of the call is in sight: {:?}", named(&boxes, "chat-"));
            assert!(!line_is_drawn(&boxes), "{ms} ms: its row says the call that goes on: {:?}", named(&boxes, "chat-live"));
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_call_in_a_group_that_is_shut_has_no_row_in_sight_and_the_line_still_says_it(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let told = vec![message("fix the build"), Event::Started, Event::Thought { text: "**Mapping the loader**\n\nI should read the parser first.".into() }, began("t1", "cargo build", "execute")];
    let (_guard, handle, _terminal, _view) = grouped_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        let boxes = at(window, cx, 0);
        assert!(boxes.contains_key("chat-fold-1"), "the thought and the call are one shut line: {:?}", named(&boxes, "chat-"));
        assert!(named(&boxes, "chat-tool-").is_empty(), "no row of the call is in sight: {:?}", named(&boxes, "chat-"));
        assert_eq!(says(&boxes), Some("running-cargo-build"), "so the line says it: {:?}", named(&boxes, "chat-live"));
        let later = at(window, cx, 5_000);
        assert_eq!(says(&later), Some("running-cargo-build"), "and goes on saying it");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_text_of_the_answer_is_no_word_of_the_line_and_the_words_between_the_calls_stay(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        let first = at(window, cx, 0);
        assert_eq!(says(&first), Some("planning-next-moves"), "nothing has come since the message: {:?}", named(&first, "chat-live"));
        // The first words of the answer come: the text says that the agent works (Cursor draws no status then), and the line goes in the frame in which the text comes.
        tell(window, cx, &terminal, &view, vec![Event::Said { text: "Here is the first paragraph of the answer, and it goes on.".into(), fresh: true }]);
        for step in 0..30 {
            if step > 0 {
                tell(window, cx, &terminal, &view, vec![Event::Said { text: format!(" and the word {step}"), fresh: false }]);
            }
            let boxes = at(window, cx, 100);
            assert!(!line_is_drawn(&boxes), "step {step}: the answer is being written, and the line says nothing, not `Writing` either: {:?}", named(&boxes, "chat-live"));
        }
        // A call begins under the text: its row says the work. It ends: no row and no text says it, and the line says that the agent plans.
        tell(window, cx, &terminal, &view, vec![began("t1", "Read src/main.rs", "read")]);
        assert!(!line_is_drawn(&at(window, cx, 0)), "the row of the call says it");
        tell(window, cx, &terminal, &view, vec![ended("t1", "Read src/main.rs")]);
        assert!(!at(window, cx, 299).contains_key("chat-live-line"), "the gap is a moment old, and the line waits its 300 ms as it always did");
        let gap = at(window, cx, 1);
        assert_eq!(says(&gap), Some("planning-next-moves"), "in the gap between two calls the line says what the agent does: {:?}", named(&gap, "chat-live"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thought_after_the_text_is_said_by_its_row_and_not_by_the_line(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        tell(window, cx, &terminal, &view, vec![Event::Said { text: "Let me look at the parser.".into(), fresh: true }]);
        tell(window, cx, &terminal, &view, vec![Event::Thought { text: "**Reading the loop**\n\nThe blank line is looked for here.".into() }]);
        for ms in [0, 300, 1_200] {
            let boxes = at(window, cx, ms);
            assert!(!named(&boxes, "chat-thought-").is_empty(), "{ms} ms: the thought has its row: {:?}", named(&boxes, "chat-"));
            assert!(!line_is_drawn(&boxes), "{ms} ms: and its shimmer says the work: {:?}", named(&boxes, "chat-live"));
        }
    })
    .unwrap();
}
