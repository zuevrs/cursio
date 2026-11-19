//! The find of a Thread looks where the rows are, in a Thread that is made under the choices as in one that is told them after it is made (`find_update`): a call that `Hide calls` leaves
//! out of the rows and a thought that `Show thinking` leaves out are not counted or stepped to, for there is no row to light. What the find makes of its items is in `tests/calls_hidden.rs`.

use super::follow_and_line::began;
use super::thought_line::{Drawn, at_rest, ended, message};
use super::*;
use crate::config::{Config, HideCalls};
use crate::widgets;

/// Whether the list draws a row for the call that is item `at`: its own, or the fold that it is the first of (a command alone in its run is a fold that is shut until it is opened).
fn has_call_row(rows: &Drawn, at: usize) -> bool {
    rows.contains_key(&format!("chat-tool-{at}")) || rows.contains_key(&format!("chat-fold-{at}"))
}

/// A turn that is over: his message (item 0), a read that worked (1), a command that failed (2), a thought (3), words (4) and the footer (5).
fn a_turn_that_is_over() -> Vec<Event> {
    vec![
        message("fix the parser"),
        Event::Started,
        began("t1", "Read src/parser.rs", "read"),
        ended("t1", "Read src/parser.rs"),
        began("t2", "Run cargo test", "execute"),
        Event::ToolEnded { id: "t2".into(), title: "Run cargo test".into(), ok: false, details: Vec::new(), stopped: false },
        Event::Thought { text: "**Checking the edge**\n\nA file that ends with no newline.".into() },
        Event::Said { text: "It stops at the first blank line.".into(), fresh: true },
        Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The field is emptied and `text` is typed, and the bar is told as the field tells it after the update that typed in it is over: how many items the find then counts.
fn found(view: &Entity<ChatView>, window: &mut Window, cx: &mut App, text: &str) -> usize {
    view.update(cx, |view, cx| view.find_field.update(cx, |field, cx| field.clear(window, cx)));
    view.update(cx, |view, cx| {
        view.find_type(text, window, cx);
        view.find_changed(cx);
    });
    view.read(cx).find.count()
}

#[gpui_kit::test]
fn a_thread_made_under_hide_calls_has_a_find_that_does_not_count_a_call_that_has_no_row(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let config = Config { hide_calls: Some(HideCalls::Worked), ..Config::default() };
    let (_guard, handle, _terminal, view) = with_test_config(config, || chat_window(cx, true, a_turn_that_is_over()));
    cx.update_window(handle, |_, window, cx| {
        let rows = at_rest(window, cx);
        assert!(
            !has_call_row(&rows, 1) && has_call_row(&rows, 2),
            "the read that worked has no row from the first frame, and the command that failed has one: {:?}",
            rows.keys().collect::<Vec<_>>()
        );
        view.update(cx, |view, cx| view.open_find(window, cx));
        assert_eq!(found(&view, window, cx, "cargo"), 1, "the command that failed has its row, so the find counts it");
        assert_eq!(found(&view, window, cx, "parser.rs"), 0, "the read that worked has no row to light: the find does not count it");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thread_made_with_thoughts_left_out_has_a_find_that_does_not_count_a_thought(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let config = Config { show_thoughts: Some(false), ..Config::default() };
    let (_guard, handle, _terminal, view) = with_test_config(config, || chat_window(cx, true, a_turn_that_is_over()));
    cx.update_window(handle, |_, window, cx| {
        let rows = at_rest(window, cx);
        assert!(
            !rows.contains_key("chat-thought-3") && rows.contains_key("chat-said-4"),
            "the thought has no row from the first frame, and the words have one: {:?}",
            rows.keys().collect::<Vec<_>>()
        );
        view.update(cx, |view, cx| view.open_find(window, cx));
        assert_eq!(found(&view, window, cx, "blank line"), 1, "the words have their row, so the find counts them");
        assert_eq!(found(&view, window, cx, "newline"), 0, "the thought has no row to light: the find does not count it");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_choice_that_came_while_a_thread_was_not_caught_up_is_taken_up_by_its_find_when_the_find_is_used(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_turn_that_is_over());
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        // The agent says one more thing and the choice comes in the same update, before the Thread has looked at what was said: the Thread keeps the choice and sets its rows when it syncs.
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Said { text: "One more thing.".into(), fresh: true }], cx));
        view.update(cx, |view, cx| view.set_hide_calls(HideCalls::Worked, cx));
        view.update(cx, |view, cx| view.set_thoughts_shown(false, cx));
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.sync(cx));
        let rows = at_rest(window, cx);
        assert!(
            !has_call_row(&rows, 1) && has_call_row(&rows, 2) && !rows.contains_key("chat-thought-3"),
            "the read that worked and the thought have no row, the command that failed has one: {:?}",
            rows.keys().collect::<Vec<_>>()
        );
        view.update(cx, |view, cx| view.open_find(window, cx));
        assert_eq!(found(&view, window, cx, "parser.rs"), 0, "the read that worked has no row to light: the find does not count it");
        assert_eq!(found(&view, window, cx, "newline"), 0, "the thought has no row to light: the find does not count it");
        assert_eq!(found(&view, window, cx, "cargo"), 1, "the command that failed has its row, so the find counts it");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_choice_told_to_a_thread_that_is_open_changes_what_its_find_counts_and_a_choice_taken_back_changes_it_again(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_is_over());
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        view.update(cx, |view, cx| view.open_find(window, cx));
        assert_eq!(found(&view, window, cx, "parser.rs"), 1, "every call has its row: the read is counted");
        view.update(cx, |view, cx| view.set_hide_calls(HideCalls::Worked, cx));
        assert_eq!(view.read(cx).find.count(), 0, "the read that worked has no row now, and the words that are looked for stay in the bar");
        view.update(cx, |view, cx| view.set_hide_calls(HideCalls::Nothing, cx));
        assert_eq!(view.read(cx).find.count(), 1, "and its row is back, so it is counted again");
        assert_eq!(found(&view, window, cx, "newline"), 1, "the thought has its row");
        view.update(cx, |view, cx| view.set_thoughts_shown(false, cx));
        assert_eq!(view.read(cx).find.count(), 0, "the thought has none now");
        view.update(cx, |view, cx| view.set_thoughts_shown(true, cx));
        assert_eq!(view.read(cx).find.count(), 1, "and it is counted again with its row");
    })
    .unwrap();
}
