//! Where the boxes and the words of a Thread begin: what a person reads as the left edge of the list.
//!
//! A Thread that has every kind of row in it (his message, the line of the work, an answer, the note and the card of a switch to another agent, the
//! end of a turn) is drawn at 720, 520 and 860 points. Its boxes (his message, the card of the switch, the field, and the message that sticks to the top
//! while its answer is read) stand at the column's own left and right edge, and the words of every row begin `user_box::TEXT_IN` in from that edge, where
//! the words of his box and of the field's card begin: two edges of the Thread, the box's and the words', and no third. The strip of the history moves
//! the whole column (`history_rail::gutter`), the field with it.

use super::strip_narrow::{Boxes, boxes, size_to, turns};
use super::*;
use crate::acp::Detail;
use crate::chat::{How, Item};
use crate::chat_ui::history_rail;
use crate::handoff::{self, Where};
use std::path::Path;

/// A call with its end, as the agent tells them.
fn call(id: &str, title: &str, kind: &str) -> [Event; 2] {
    [
        Event::ToolBegan { id: id.into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details: vec![Detail::Output("ok".into())], stopped: false },
    ]
}

/// Item 0 his words, 1 to 3 the calls, 4 the answer, 5 the end of the turn, 6 the checkpoint of it, then (put in after) 7 the note of the switch and 8 the
/// card that the new agent was handed, 9 its answer, 10 the end of that turn, 11 his words, 12 the answer to them and 13 its end.
fn first_turn() -> Vec<Event> {
    let mut said = vec![Event::User { text: "fix the parser so that it goes on after an error".into(), queued: false, files: Vec::new() }];
    said.extend(call("read-a", "Read src/lexer.rs", "read"));
    said.extend(call("read-b", "Read src/parser.rs", "read"));
    said.extend(call("run-c", "Run cargo test", "execute"));
    said.push(Event::Said { text: "I read both files and ran the tests: the parser goes on after an error now and says where it began.".into(), fresh: true });
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 4 });
    said.push(Event::Checkpoint { turn: 1, scope: "chat".into(), root: "/nowhere/project".into(), files: 2 });
    said
}

fn second_turn() -> Vec<Event> {
    vec![
        Event::Said { text: "Picking it up where it stopped: the lexer has the same fault in two places.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
        Event::User { text: "and the tests?".into(), queued: false, files: Vec::new() },
        Event::Said { text: "They pass, all of them.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The window with the Thread of `first_turn`, the switch to another agent and `second_turn`, at `width` points and 900 high.
fn thread_at(cx: &mut TestAppContext, width: f32) -> (AnyWindowHandle, crate::probe::WindowGuard) {
    let (guard, handle, terminal, _view) = chat_window(cx, true, first_turn());
    let pointer = handoff::first_prompt("Alpha", "/w", Where::File(Path::new("/data/handoffs/brief.md")));
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.chat_put(Item::Note { text: "Continued with Beta \u{b7} Everything".into(), bad: false }, cx);
            terminal.hears(&[Event::User { text: pointer, queued: false, files: Vec::new() }], cx);
            terminal.hears(&second_turn(), cx);
        })
    });
    size_to(cx, handle, width, 900.0);
    (handle, guard)
}

/// The column's edges in a Thread of two messages or more in a pane `width` points wide, from the rules and not from what was drawn: the margin of each
/// side, the room the strip of the history takes at the left (`history_rail::gutter`, the same from two messages up), and what is left over when the pane
/// is wider than the column, in halves.
fn column(width: f32) -> (f32, f32) {
    let margin = 16.0;
    let gutter = history_rail::gutter_for(history_rail::LEAST, Some(width));
    let spare = ((width - 2.0 * margin - gutter - COLUMN) / 2.0).max(0.0);
    (margin + gutter + spare, width - margin - spare)
}

/// The names of the boxes of the list that this looks at, top to bottom, for a message that says what was drawn.
fn in_the_list(all: &Boxes) -> Vec<(String, (f32, f32, f32, f32))> {
    let starts = ["msg-box-", "chat-fold-", "chat-tool-", "chat-said-", "chat-note-", "chat-carried-", "chat-footer-", "chat-turn-edits-", "chat-head-", "chat-thought-"];
    let mut rows: Vec<_> = all
        .iter()
        .filter(|(name, _)| starts.iter().any(|start| name.starts_with(start)) && !name.contains("-more"))
        .map(|(name, place)| (name.clone(), *place))
        .collect();
    rows.sort_by(|a, b| a.1 .1.total_cmp(&b.1 .1));
    rows
}

/// The box with the name `name`, or a failure that lists what was drawn.
fn drawn(all: &Boxes, name: &str, width: f32) -> (f32, f32, f32, f32) {
    *all.get(name).unwrap_or_else(|| panic!("{name} is drawn at {width}: {:?}", in_the_list(all)))
}

#[test]
fn the_column_of_the_rules_is_the_one_the_rows_are_drawn_in() {
    assert_eq!(column(720.0), (40.0, 704.0), "the strip's gutter of 24 and the margin of 16 at the left, the margin at the right");
    assert_eq!(column(520.0), (40.0, 504.0));
    assert_eq!(column(860.0), (40.0, 820.0), "no gutter, and the column of 780 in the middle of what is left");
    assert_eq!(history_rail::gutter_for(1, Some(720.0)), 0.0, "a Thread of one message has no strip, and so no gutter");
}

#[gpui_kit::test]
fn the_boxes_of_the_thread_stand_at_the_edges_of_the_column_and_the_words_of_its_rows_begin_at_the_text_edge(cx: &mut TestAppContext) {
    for width in [720.0f32, 520.0, 860.0] {
        let (handle, _guard) = thread_at(cx, width);
        let all = boxes(cx, handle);
        let (left, right) = column(width);
        let text = left + user_box::TEXT_IN;
        for name in ["msg-box-0", "chat-carried-8", "msg-box-11", "chat-field"] {
            let place = drawn(&all, name, width);
            assert!((place.0 - left).abs() <= 0.5, "{name} begins at the column's left edge ({left}) at {width}: {place:?}");
            assert!((place.0 + place.2 - right).abs() <= 0.5, "{name} ends at the column's right edge ({right}) at {width}: {place:?}");
        }
        for name in ["chat-said-4", "chat-said-9", "chat-said-12"] {
            let place = drawn(&all, name, width);
            assert!((place.0 - text).abs() <= 0.5, "the words of {name} begin at the text edge ({text}) at {width}: {place:?}");
            assert!((place.0 + place.2 - right).abs() <= 0.5, "and end at the column's right edge at {width}: {place:?}");
        }
        for name in ["chat-note-7", "chat-footer-5", "chat-footer-10", "chat-footer-13"] {
            let place = drawn(&all, name, width);
            assert!((place.0 - text).abs() <= 0.5, "{name} begins at the text edge ({text}) at {width}: {place:?}");
        }
        // The line that the work is folded into has the box that lights when the pointer is on it, which hangs out to the left of its words by `S2`.
        let fold = drawn(&all, "chat-fold-1", width);
        assert!((fold.0 + S2 - text).abs() <= 0.5, "the words of the fold line begin at the text edge ({text}) at {width}: {fold:?}");
    }
}

#[gpui_kit::test]
fn the_field_begins_where_the_boxes_do_and_its_first_control_stands_at_the_text_edge(cx: &mut TestAppContext) {
    for width in [720.0f32, 520.0, 860.0] {
        let (handle, _guard) = thread_at(cx, width);
        let all = boxes(cx, handle);
        let (left, _) = column(width);
        let (field, plus, input) = (drawn(&all, "chat-field", width), drawn(&all, "chat-attach", width), drawn(&all, "chat-input", width));
        assert!((field.0 - left).abs() <= 0.5, "the field is at the column's left edge at {width}: {field:?}");
        // The one-row field has the button of the card at its left and the words after it: the button is the first thing at the text edge, and the
        // words begin one button and a gap after it. (A field of two rows has its words at the text edge, as the box of his message has.)
        assert!((plus.0 - field.0).abs() <= user_box::TEXT_IN, "the button is inside the text edge at {width}: {plus:?} in {field:?}");
        assert!(input.0 > plus.0 + plus.2 && input.0 - field.0 <= 4.0 * user_box::TEXT_IN + 4.0, "the words follow the button at {width}: {input:?} {plus:?} {field:?}");
    }
}

#[gpui_kit::test]
fn the_message_that_sticks_to_the_top_has_the_edges_of_the_boxes_of_the_column(cx: &mut TestAppContext) {
    for width in [720.0f32, 520.0, 860.0] {
        let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(4, 30));
        size_to(cx, handle, width, 900.0);
        let all = boxes(cx, handle);
        let (left, right) = column(width);
        let sticky = drawn(&all, "chat-sticky-prompt", width);
        assert!((sticky.0 - left).abs() <= 0.5, "the card that sticks begins at the column's left edge ({left}) at {width}: {sticky:?}");
        assert!((sticky.0 + sticky.2 - right).abs() <= 0.5, "and ends at its right edge ({right}) at {width}: {sticky:?}");
    }
}

#[gpui_kit::test]
#[ignore = "prints the edges of the Thread at three widths for a report"]
fn the_edges_of_the_thread_are_listed(cx: &mut TestAppContext) {
    for width in [720.0f32, 520.0, 860.0] {
        let (handle, _guard) = thread_at(cx, width);
        let all = boxes(cx, handle);
        eprintln!("edges at {width} (the column is {:?}):", column(width));
        for name in ["chat-transcript", "history-rail", "chat-field", "chat-attach", "chat-input", "chat-live-line", "chat-latest"] {
            if let Some(place) = all.get(name) {
                eprintln!("edges   {name:<22} x {:>7.1} y {:>7.1} w {:>7.1} h {:>6.1}", place.0, place.1, place.2, place.3);
            }
        }
        for (name, place) in in_the_list(&all) {
            eprintln!("edges   {name:<22} x {:>7.1} y {:>7.1} w {:>7.1} h {:>6.1}", place.0, place.1, place.2, place.3);
        }
    }
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(4, 30));
    size_to(cx, handle, 720.0, 900.0);
    let all = boxes(cx, handle);
    for name in ["chat-sticky-prompt", "chat-sticky-ground"] {
        if let Some(place) = all.get(name) {
            eprintln!("edges   {name:<22} x {:>7.1} y {:>7.1} w {:>7.1} h {:>6.1}", place.0, place.1, place.2, place.3);
        }
    }
}
