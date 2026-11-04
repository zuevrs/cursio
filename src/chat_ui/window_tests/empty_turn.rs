//! What the Thread draws for a turn that the agent ended with nothing said (`fix193` t5, b820). A real omp on a model that answered a picture with empty text
//! ended the turn `done`, and under the message of the person there was nothing: not a line, not a row. A turn that ended well and said nothing now has ONE quiet
//! line under the message, `{agent} ended the turn without saying anything.` (`chat-empty-turn-N`, in the row of the turn's end, `chat-footer-N`); a turn that said
//! anything has none, a turn that failed or was stopped has its own line as it had, and the live line goes at the end as at any other. The words are pinned by
//! `tests/empty_turn.rs`; the window has no text to read, so here is what stands where.

use super::follow_and_line::began;
use super::thought_line::{Drawn, at_rest, ended, height, message, tell};
use super::*;
use crate::chat::How;

fn hello() -> Event {
    Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: None }
}

fn done(how: How) -> Event {
    Event::Done { how, words: if how == How::Stopped { "cancelled".into() } else { "done".into() }, secs: 2 }
}

fn said(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: true }
}

/// The end of a turn is no row when the turn said something: a row with no height, as the footer of a turn that changed nothing always was.
fn is_no_row(boxes: &Drawn, item: usize) -> bool {
    height(boxes, &format!("chat-footer-{item}")).is_none_or(|tall| tall <= 1.0)
}

#[gpui_kit::test]
fn a_turn_that_ended_well_with_nothing_said_has_one_quiet_line_in_the_row_of_its_end(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    // Item 0 is the message, 1 the end of the turn: nothing in between.
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        tell(window, cx, &terminal, &view, vec![hello(), message("what is in this picture?"), Event::Started, done(How::Fine)]);
        let boxes = at_rest(window, cx);
        let (end, line) = (boxes.get("chat-footer-1").copied(), boxes.get("chat-empty-turn-1").copied());
        let (Some(end), Some(line)) = (end, line) else {
            panic!("the turn that said nothing has its line in the row of its end: {:?}", names_with(&boxes, "chat-"));
        };
        // It was no row (a footer of a turn with nothing to show has no height) and is a line tall now, and it stands inside the row of the end.
        assert!(end.3 >= 20.0 && line.3 >= 20.0, "the end of the turn is a line tall: {end:?} {line:?}");
        assert!(line.1 >= end.1 - 0.5 && line.1 + line.3 <= end.1 + end.3 + 0.5, "the line stands inside the row of the end: {line:?} in {end:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_turn_with_a_thought_a_call_or_words_in_it_has_no_line_and_its_end_is_still_no_row(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    // Items: 0 the message, 1 a thought, 2 its end; 3, 4 a call with no words, 5; 6, 7 words, 8.
    let mut told = vec![hello(), message("one"), Event::Started, Event::Thought { text: "Looking at the picture".into() }, done(How::Fine)];
    told.extend([message("two"), Event::Started, began("t1", "Read src/lib.rs", "read"), ended("t1", "Read src/lib.rs"), done(How::Fine)]);
    told.extend([message("three"), Event::Started, said("A cat."), done(How::Fine)]);
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        tell(window, cx, &terminal, &view, told);
        let boxes = at_rest(window, cx);
        assert!(names_with(&boxes, "chat-empty-turn-").is_empty(), "each of the three turns said something: {:?}", names_with(&boxes, "chat-"));
        for (item, why) in [(2, "a thought"), (5, "a call with no words"), (8, "words")] {
            assert!(is_no_row(&boxes, item), "{why}: the end of a turn that went well is still no row: {:?}", boxes.get(&format!("chat-footer-{item}")));
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_turn_that_failed_or_was_stopped_has_the_line_it_had_and_not_this_one(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    // Items: 0 the message, 1 the end that failed; 2 the message, 3 the end that was a stop.
    let mut told = vec![hello(), message("one"), Event::Started, Event::Done { how: How::Failed, words: "it failed".into(), secs: 1 }];
    told.extend([message("two"), Event::Started, done(How::Stopped)]);
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        tell(window, cx, &terminal, &view, told);
        let boxes = at_rest(window, cx);
        assert!(names_with(&boxes, "chat-empty-turn-").is_empty(), "a failure and a stop say what they are: {:?}", names_with(&boxes, "chat-"));
        assert!(boxes.contains_key("chat-stopped-line-3"), "the stop has its own line: {:?}", names_with(&boxes, "chat-"));
        assert!(height(&boxes, "chat-footer-1").is_some_and(|tall| tall >= 20.0), "the failure has its own: {:?}", boxes.get("chat-footer-1"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_line_comes_with_the_end_of_the_turn_and_not_while_it_goes_on(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![hello()]);
    cx.update_window(handle, |_, window, cx| {
        tell(window, cx, &terminal, &view, vec![message("what is in this picture?"), Event::Started]);
        let at_work = at_rest(window, cx);
        assert!(names_with(&at_work, "chat-empty-turn-").is_empty(), "no line while the agent works: {:?}", names_with(&at_work, "chat-"));
        // The agent ends the turn with nothing said: the line comes, and the live line, which says what the agent does now, goes as it does at any end.
        tell(window, cx, &terminal, &view, vec![done(How::Fine)]);
        let ended = at_rest(window, cx);
        assert!(ended.contains_key("chat-empty-turn-1"), "the end of the turn brings its line: {:?}", names_with(&ended, "chat-"));
        assert!(!ended.contains_key("chat-live-line"), "the live line goes with the end: {:?}", names_with(&ended, "chat-"));
        // The next message begins another turn, and it is answered: the line of the first stays where it was, and the second has none.
        tell(window, cx, &terminal, &view, vec![message("and this one?"), Event::Started, said("A dog."), done(How::Fine)]);
        let next = at_rest(window, cx);
        assert!(next.contains_key("chat-empty-turn-1"), "the first turn still says that it ended with nothing said: {:?}", names_with(&next, "chat-"));
        assert_eq!(names_with(&next, "chat-empty-turn-").len(), 1, "and the one that answered has none: {:?}", names_with(&next, "chat-empty-turn-"));
    })
    .unwrap();
}
