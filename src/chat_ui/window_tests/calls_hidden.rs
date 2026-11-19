//! The choice `Hide calls` in a Thread's window: the rows of the calls that worked, of all of them and of the thoughts go while the Thread is open and come back as they were, a
//! call that failed keeps its row whatever the word is, and the live line says what the agent does where the call that goes on has no row to say it. The rows' logic is in
//! `tests/calls_hidden.rs`.

use super::follow_and_line::began;
use super::thought_line::{Drawn, a_second, at_rest, ended, message, tell};
use super::*;
use crate::config::HideCalls;
use crate::widgets;

fn failed(id: &str, title: &str) -> Event {
    Event::ToolEnded { id: id.into(), title: title.into(), ok: false, details: Vec::new(), stopped: false }
}

/// A turn that goes on: his message (item 0), a read that worked (1), a command that failed (2), a read that worked (3), a thought (4), words (5), and a read that is at work (6),
/// the last of the list.
fn a_turn_of_every_kind() -> Vec<Event> {
    vec![
        message("fix the parser"),
        Event::Started,
        began("t1", "Read src/parser.rs", "read"),
        ended("t1", "Read src/parser.rs"),
        began("t2", "Run cargo test", "execute"),
        failed("t2", "Run cargo test"),
        began("t3", "Read src/lexer.rs", "read"),
        ended("t3", "Read src/lexer.rs"),
        Event::Thought { text: "**Checking the edge**\n\nA file that ends with no newline.".into() },
        Event::Said { text: "It stops at the first blank line.".into(), fresh: true },
        began("t4", "Read src/line.rs", "read"),
    ]
}

fn set_hide(view: &Entity<ChatView>, hide: HideCalls, cx: &mut App) {
    view.update(cx, |view, cx| view.set_hide_calls(hide, cx));
}

/// Which of the rows that the turn has are drawn, in the order of the turn: the first read that worked, the command that failed, the second read that worked, the thought, the
/// words and the read that is at work.
fn drawn_rows(boxes: &Drawn) -> [bool; 6] {
    ["chat-tool-1", "chat-tool-2", "chat-tool-3", "chat-thought-4", "chat-said-5", "chat-tool-6"].map(|name| boxes.contains_key(name))
}

#[gpui_kit::test]
fn each_word_takes_the_rows_it_says_out_of_the_open_thread_and_none_brings_every_one_back_where_it_was(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_turn_of_every_kind());
    cx.update_window(handle, |_, window, cx| {
        let before = at_rest(window, cx);
        // The first read, the command, the second read, the thought, the words and the call at work: as it always was, each has its row.
        assert_eq!(drawn_rows(&before), [true; 6], "{:?}", before.keys().collect::<Vec<_>>());
        let tells = |cx: &mut App| view.read(cx).row_tells_the_work(terminal.read(cx).chat().expect("a conversation"));
        assert!(tells(cx), "the call that goes on has its row, which says the work");

        set_hide(&view, HideCalls::Worked, cx);
        let worked = at_rest(window, cx);
        assert_eq!(drawn_rows(&worked), [false, true, false, true, true, true], "the two reads that worked have no row: the one that failed, the thought, the words and the call at work have");
        assert!(tells(cx), "the call at work is a row, so the line keeps quiet");
        assert!(worked["chat-said-5"].1 < before["chat-said-5"].1, "the words came up by the rows that went");

        set_hide(&view, HideCalls::All, cx);
        let all = at_rest(window, cx);
        assert_eq!(drawn_rows(&all), [false, true, false, true, true, false], "the call at work has no row either, and the one that failed still has it");
        assert!(!tells(cx), "so the live line is the one that says what the agent does");

        set_hide(&view, HideCalls::Answers, cx);
        let answers = at_rest(window, cx);
        assert_eq!(drawn_rows(&answers), [false, true, false, false, true, false], "the thought has none now, and the words and the call that failed stay");
        assert!(answers["chat-said-5"].1 < all["chat-said-5"].1, "the words came up again by the thought's row");

        // Nothing is taken out of the session: the calls are in its items.
        let calls = terminal.read(cx).chat().unwrap().items.iter().filter(|item| matches!(item, Item::Tool(_))).count();
        assert_eq!(calls, 4, "the session keeps every call");

        set_hide(&view, HideCalls::Nothing, cx);
        let again = at_rest(window, cx);
        assert_eq!(again.keys().collect::<Vec<_>>(), before.keys().collect::<Vec<_>>(), "the rows are all there again");
        for (name, was) in &before {
            let now = again[name];
            assert!((now.0 - was.0).abs() <= 0.5 && (now.1 - was.1).abs() <= 0.5 && (now.2 - was.2).abs() <= 0.5 && (now.3 - was.3).abs() <= 0.5, "{name} is where it was: {now:?} against {was:?}");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_call_that_ends_while_the_word_is_worked_loses_its_row_as_it_ends_and_one_that_fails_keeps_it(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![message("fix the parser"), Event::Started, began("t1", "Read src/parser.rs", "read"), began("t2", "Run cargo test", "execute")]);
    cx.update_window(handle, |_, window, cx| {
        set_hide(&view, HideCalls::Worked, cx);
        let going = at_rest(window, cx);
        assert!(going.contains_key("chat-tool-1") && going.contains_key("chat-tool-2"), "both calls are at work, so both have their rows: {:?}", going.keys().collect::<Vec<_>>());
        tell(window, cx, &terminal, &view, vec![ended("t1", "Read src/parser.rs"), failed("t2", "Run cargo test")]);
        a_second(window, cx);
        let after = frames_of(window, cx);
        assert!(!after.contains_key("chat-tool-1"), "the call that worked has no row now: {:?}", after.keys().collect::<Vec<_>>());
        assert!(after.contains_key("chat-tool-2"), "the call that failed keeps its row");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_line_of_a_group_counts_the_calls_that_have_rows_and_not_the_ones_that_have_none(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let read = |n: usize| (format!("c{n}"), format!("Read src/file{n}.rs"));
    let mut told = vec![message("read the loader"), Event::Started];
    for n in 1..=6 {
        let (id, title) = read(n);
        told.push(began(&id, &title, "read"));
        // The second and the fourth read fail, the sixth goes on.
        match n {
            2 | 4 => told.push(failed(&id, &title)),
            6 => {}
            _ => told.push(ended(&id, &title)),
        }
    }
    let (_guard, handle, _terminal, view) = grouped_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        assert_eq!(view.read(cx).runs_describe(cx), vec!["run 1: Explored 6 files | failed: 2".to_string()], "as it was: the six reads are one line");
        set_hide(&view, HideCalls::Worked, cx);
        at_rest(window, cx);
        // The first read has no row and is before the line; the third is inside it and has none; the fifth is after the fourth and has none; the sixth is at work.
        assert_eq!(view.read(cx).runs_describe(cx), vec!["run 2: Explored 3 files | failed: 2".to_string()], "the line says the three that have rows");
        set_hide(&view, HideCalls::Nothing, cx);
        at_rest(window, cx);
        assert_eq!(view.read(cx).runs_describe(cx), vec!["run 1: Explored 6 files | failed: 2".to_string()], "and says all six again when they have");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thread_that_is_open_with_nothing_to_leave_out_keeps_its_rows_for_every_word(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![message("hello"), Event::Said { text: "Hello.".into(), fresh: true }]);
    cx.update_window(handle, |_, window, cx| {
        let before = at_rest(window, cx);
        for hide in [HideCalls::Worked, HideCalls::All, HideCalls::Answers, HideCalls::Nothing] {
            set_hide(&view, hide, cx);
            let now = at_rest(window, cx);
            assert_eq!(now.keys().collect::<Vec<_>>(), before.keys().collect::<Vec<_>>(), "{hide:?}: a Thread with no call is as it was");
        }
    })
    .unwrap();
}
