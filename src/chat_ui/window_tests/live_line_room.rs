//! The room of the line of a turn at work stands, in a window (b2503): once the line has come, the room that it keeps under the last row (`ROOM`) is the same in every frame of the
//! turn, so that the end of the Thread, and with it the text of the last answer, does not move while the seconds on the line count, the line changes its words or a row takes
//! the work from it and gives it back. The data is `Live` (`tests::live_line_room`); what the line does at its coming is pinned by `window_tests::live_line`. The tests name the
//! constant `ROOM`, which a line that is a row taller (`build_working_turn_cursor_look_b`) changes, not a number.

use super::live_line::{drawn, hear, pass};
use super::*;
use crate::chat::{Event, How};
use crate::chat_ui::live_line::ROOM;
use std::collections::BTreeMap;

type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

/// A long Thread: `turns` finished turns, then a message, the first words of an answer and a call that is over with none going on: the last word of the turn is the result of a
/// call, where the line says `Planning next moves`. (MENDED to the new fact, found red on main: the line is silent under the agent's own streaming text, b2493, his A987a, and this
/// scene used to end with that text, so no line was drawn to be measured.)
fn at_work(turns: usize) -> Vec<Event> {
    let message = |text: String| Event::User { text, queued: false, files: Vec::new() };
    let mut told = Vec::new();
    for n in 0..turns {
        told.push(message(format!("question {n}")));
        told.push(Event::Started);
        told.push(Event::Said { text: format!("answer {n}\n\nthe second paragraph of answer {n}, which is a line or two long"), fresh: true });
        told.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    told.push(message("the last question".into()));
    told.push(Event::Started);
    told.push(Event::Said { text: "The first words of the answer that is being written now.".into(), fresh: true });
    told.push(Event::ToolBegan { id: "last-call".into(), title: "Read src/main.rs".into(), kind: "read".into(), parent: None, agent: None, args: None });
    told.push(Event::ToolEnded { id: "last-call".into(), title: "Read src/main.rs".into(), ok: true, details: Vec::new(), stopped: false });
    told.push(Event::Working { doing: None, secs: 2 });
    told
}

/// The top of the last answer, by the highest number among the names of the answers.
fn answer_top(boxes: &Boxes) -> f32 {
    let last = boxes.keys().filter_map(|name| name.strip_prefix("chat-said-")?.parse::<usize>().ok()).max().expect("an answer is drawn");
    boxes[&format!("chat-said-{last}")].1
}

/// A turn at work in a pane `height` points tall: the line comes, and then twenty seconds go by, a second at a time, in which the agent tells that it works and the seconds on
/// the line change. The top of the last answer and the box of the line in each of them, after the one in which the line was whole.
fn through_the_turn(cx: &mut TestAppContext, height: f32) -> (f32, Vec<(f32, f32, f32)>) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work(12));
    drawn(cx, handle, &view, 860.0, height);
    pass(250);
    drawn(cx, handle, &view, 860.0, height);
    pass(100);
    drawn(cx, handle, &view, 860.0, height);
    pass(400);
    let whole = drawn(cx, handle, &view, 860.0, height);
    let line = *whole.get("chat-live-line").unwrap_or_else(|| panic!("the line stands once it has come: {:?}", whole.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>()));
    let top = answer_top(&whole);
    assert!(line.3 <= ROOM, "the line fits the room that it keeps: {line:?} in {ROOM}");
    let mut seen = Vec::new();
    for secs in 3..23 {
        hear(cx, handle, &terminal, &view, vec![Event::Working { doing: None, secs }]);
        pass(1000);
        let boxes = drawn(cx, handle, &view, 860.0, height);
        let line = *boxes.get("chat-live-line").unwrap_or_else(|| panic!("the line stands at {secs} s: {:?}", boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>()));
        seen.push((answer_top(&boxes), line.1, line.3));
    }
    (top, seen)
}

#[gpui_kit::test]
fn where_the_rest_keeps_room_the_last_answer_and_the_line_stand_still_for_twenty_seconds_of_the_turn(cx: &mut TestAppContext) {
    let (top, seen) = through_the_turn(cx, 1000.0);
    let line = seen[0];
    for (at, (answer, from, tall)) in seen.iter().enumerate() {
        assert!((answer - top).abs() < 0.5, "the answer moved at second {}: {answer} for {top}", at + 3);
        assert!((from - line.1).abs() < 0.5 && (tall - line.2).abs() < 0.5, "the line moved at second {}: {:?} for {line:?}", at + 3, (from, tall));
    }
}

#[gpui_kit::test]
fn where_the_pane_keeps_no_room_the_last_answer_and_the_line_stand_still_for_twenty_seconds_of_the_turn(cx: &mut TestAppContext) {
    let (top, seen) = through_the_turn(cx, 560.0);
    let line = seen[0];
    for (at, (answer, from, tall)) in seen.iter().enumerate() {
        assert!((answer - top).abs() < 0.5, "the answer moved at second {}: {answer} for {top}: the room that the line took in coming is kept, and not taken again", at + 3);
        assert!((from - line.1).abs() < 0.5 && (tall - line.2).abs() < 0.5, "the line moved at second {}: {:?} for {line:?}", at + 3, (from, tall));
    }
}
