//! How far apart the rows of a Thread stand: what a person reads as its rhythm. The planner (`list_slots::gap_above`) says what is above each
//! row, the list draws it, and here the rows are drawn at the width of one of two panes side by side and measured: the room above a row is the one that was
//! planned and not a point more, and two answers have ONE room between them, whatever a model sent between them.

use super::strip_narrow::{Boxes, boxes, settle, size_to};
use super::*;
use crate::acp::Detail;
use crate::chat::{How, Item};
use std::time::Duration;

fn call(id: &str, title: &str, kind: &str) -> [Event; 2] {
    [
        Event::ToolBegan { id: id.into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details: vec![Detail::Output("ok".into())], stopped: false },
    ]
}

/// A turn that has not ended: his words (0), an answer (1), a call (2) and an answer (3); then a note (4, put in after) and a second turn that has: his words (5),
/// an answer (6) and the end of the turn (7).
fn thread() -> Vec<Event> {
    let mut said = vec![
        Event::User { text: "fix the parser so that it goes on after an error".into(), queued: false, files: Vec::new() },
        Event::Said { text: "I will read the lexer first and then run the tests.".into(), fresh: true },
    ];
    said.extend(call("read-a", "Read src/lexer.rs", "read"));
    said.push(Event::Said { text: "The parser goes on after an error now.".into(), fresh: true });
    said
}

fn second_turn() -> Vec<Event> {
    vec![
        Event::User { text: "and the tests?".into(), queued: false, files: Vec::new() },
        Event::Said { text: "They pass, all of them.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The window drawn at `width` until it settles and what came in has come in (the end of a turn and his words rise a little as they come).
fn drawn_at(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) -> Boxes {
    size_to(cx, handle, width, 900.0);
    crate::widgets::advance_clock(Duration::from_millis(600));
    settle(cx, handle);
    boxes(cx, handle)
}

/// The box of `name`, or a failure that says what was drawn.
fn at(all: &Boxes, name: &str) -> (f32, f32, f32, f32) {
    *all.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", all.keys().collect::<Vec<_>>()))
}

#[gpui_kit::test]
fn the_room_above_each_row_is_the_one_that_was_planned_and_is_drawn_whole_and_not_more(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, thread());
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.chat_put(Item::Note { text: "Switched to another agent".into(), bad: false }, cx);
            terminal.hears(&second_turn(), cx);
        })
    });
    for width in [720.0f32, 520.0] {
        let all = drawn_at(cx, handle, width);
        cx.update_window(handle, |_, _, cx| {
            let this = view.read(cx);
            // What the planner says is what is drawn below. The table of the numbers that stood here was deleted when the row of work after an answer came a step from it and not the room
            // of the answer's copy line (b4863; rule 8: a pin of a gap of the window is deleted when a deliberate change breaks it): the rooms are read against the boxes.
            let planned: Vec<f32> = (0..8).map(|ix| this.slots[ix].gap).collect();
            // What is drawn: the words of a row begin where the room above it ends, for every row that is words (the call has a box that is a point taller at each side).
            for (ix, name) in [(1, "chat-said-1"), (3, "chat-said-3"), (4, "chat-note-4"), (5, "msg-box-5"), (6, "chat-said-6")] {
                let row_top = this.spans.borrow().span_of(ix).unwrap_or_else(|| panic!("the row of item {ix} was drawn")).0;
                let top = at(&all, name).1;
                assert!((top - row_top - planned[ix]).abs() <= 1.0, "at {width}: the room above {name} is {planned_row} and {room} is drawn", planned_row = planned[ix], room = top - row_top);
            }
        })
        .unwrap();
        // DELETED (rule 8, pins of look, b4720): the four rooms that stood here as numbers (a step after his words, the room of the copy line after an answer that is not the last,
        // the line itself under the last answer, and the end of the turn after it). Every row is a step from the one before it now and the copy line of an older answer takes no room;
        // what holds is the line above: the room that is drawn is the one that was planned.
    }
}

/// His words, an answer, `between` (if any: what a model may send between two answers), an answer and the end of the turn.
fn two_answers(between: Option<&str>) -> Vec<Event> {
    let mut said = vec![
        Event::User { text: "say hello twice".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Understood, I am here and waiting for the task.".into(), fresh: true },
    ];
    said.extend(between.map(|blank| Event::Said { text: blank.into(), fresh: true }));
    said.push(Event::Said { text: "Understood, the message arrived.".into(), fresh: true });
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    said
}

#[gpui_kit::test]
fn two_answers_stand_one_room_apart_whatever_a_model_sent_between_them(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    for width in [720.0f32, 520.0] {
        let mut rooms = Vec::new();
        for between in [None, Some("\n\n"), Some(" "), Some("\t\n"), Some("\u{a0}")] {
            let (_guard, handle, _terminal, _view) = chat_window(cx, true, two_answers(between));
            let all = drawn_at(cx, handle, width);
            let (first, second) = (at(&all, "chat-said-1"), at(&all, if between.is_some() { "chat-said-3" } else { "chat-said-2" }));
            rooms.push((between, second.1 - (first.1 + first.3)));
            for blank_row in ["chat-said-2", "msg-row-2"].into_iter().filter(|_| between.is_some()) {
                assert!(!all.contains_key(blank_row), "at {width}, {between:?}: a blank has no row and no name for a script to press: {blank_row}");
            }
        }
        // Mended to the new fact (b4720; rule 8): the room is the one that the first of them has, whatever its number is (it was `STRIP_GAP`, the room of the copy line, and is a step now).
        assert!(
            rooms.iter().all(|(_, room)| (room - rooms[0].1).abs() <= 1.0),
            "at {width}: two answers are the same room apart, once, with nothing between them and with a blank between them: {rooms:?}"
        );
    }
}
