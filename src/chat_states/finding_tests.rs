//! What a Thread says while the conversation of its screen is looked for, and what it says of why it began anew (his A1135b).
//!
//! A pane that was switched from an agent's own screen is held until the agent says which conversation the screen was in (`Terminal::hold_for_switch_lookup`), for as long
//! as the agent needs, up to `asked::WITHIN_SWITCH`. A held pane drew nothing, which looks like a window that has frozen: it has one quiet line now. And the line of a Thread that
//! began anew is true of what happened: an agent that said it has none of the earlier messages is not the one that did not say in time.

use super::window_tests::{Room, room, room_of, spots};
use super::*;
use crate::chat::Event;
use gpui_kit::TestAppContext;
use std::time::Duration;

/// The Thread of a switch before its agent has said a word: the starting one, held while the agent is asked which conversation the screen was in (`looks`). `used` is a screen
/// that a line was sent on: the press marks its Thread as one that begins anew where nothing is found (`began_anew`, `switch_form_with`), and one that nothing was sent on is not.
fn held(cx: &mut TestAppContext, looks: bool, used: bool) -> Room {
    let told = vec![Event::Reset, Event::Hello { who: "Antigravity".into(), cwd: "/w".into(), ready: false, session: None }];
    let room = room_of(cx, true, told);
    cx.update(|cx| {
        room.terminal.update(cx, |terminal, _| {
            terminal.hold_for_switch_lookup();
            if looks {
                terminal.finds_the_conversation();
            }
            if used {
                terminal.begins_anew();
            }
        });
        room.states.update(cx, |_, cx| cx.notify());
    });
    room
}

#[gpui_kit::test]
fn a_thread_that_is_held_while_the_agent_says_which_conversation_the_screen_was_in_has_one_line_that_says_it_looks(cx: &mut TestAppContext) {
    let room = held(cx, true, true);
    let seen = spots(cx, room.handle);
    assert!(seen.contains_key("chat-state-finding"), "the held Thread says that it looks for the conversation: {seen:?}");
    assert!(!seen.contains_key("chat-state-loading") && !seen.contains_key("chat-state-room"), "it is one line, and no card of a wait: {seen:?}");
    cx.update(|cx| assert_eq!(room.states.read(cx).line(cx), format!("finding: {}", finding_line())));
    // The lookup is over and nothing was found: the pane goes on as a Thread, and the line is gone with the wait.
    cx.update(|cx| {
        room.terminal.update(cx, |terminal, cx| terminal.finish_switch_lookup(None, None, cx));
        room.states.update(cx, |_, cx| cx.notify());
    });
    let seen = spots(cx, room.handle);
    assert!(!seen.contains_key("chat-state-finding"), "the line goes when the pane is let go: {seen:?}");
    cx.update(|cx| assert_eq!(room.states.read(cx).line(cx), "plain"));
}

#[gpui_kit::test]
fn a_held_thread_does_not_say_that_its_agent_is_starting_and_counts_the_start_from_the_moment_it_is_let_go(cx: &mut TestAppContext) {
    // The line of a start that is slow (`Starting Antigravity… 7 s`, after six seconds) would be said of seconds that were spent asking which conversation the screen was in.
    let _clock = crate::widgets::step_clock_in_test();
    let room = held(cx, true, true);
    crate::widgets::advance_clock(Duration::from_secs(10));
    cx.update(|cx| assert_eq!(room.terminal.read(cx).start_age(), Duration::ZERO, "ten seconds of asking are no start"));
    cx.update(|cx| room.terminal.update(cx, |terminal, cx| terminal.finish_switch_lookup(None, None, cx)));
    cx.update(|cx| assert_eq!(room.terminal.read(cx).start_age(), Duration::ZERO, "the start begins at the moment the pane is let go"));
    crate::widgets::advance_clock(Duration::from_secs(7));
    cx.update(|cx| assert_eq!(room.terminal.read(cx).start_age(), Duration::from_secs(7)));
}

#[gpui_kit::test]
fn a_pane_that_is_held_for_another_reason_does_not_say_that_it_looks_for_a_conversation(cx: &mut TestAppContext) {
    // The stagger of a restart, the copy of a Cursor Agent conversation to the other store and the wait for omp to end hold a pane too, and each knows its conversation.
    let room = held(cx, false, true);
    let seen = spots(cx, room.handle);
    assert!(!seen.contains_key("chat-state-finding"), "only the pane that asks the agent says so: {seen:?}");
    cx.update(|cx| assert_eq!(room.states.read(cx).line(cx), "plain"));
}

#[gpui_kit::test]
fn a_held_thread_of_a_screen_that_nothing_was_sent_on_is_not_told_twice(cx: &mut TestAppContext) {
    // Its room is the plain new Thread, with the field in the middle and the start that every new Thread shows hung under it: that is what the pane draws while it waits.
    let room = held(cx, true, false);
    let seen = spots(cx, room.handle);
    assert!(!seen.contains_key("chat-state-finding"), "the start of a plain new Thread is what it shows: {seen:?}");
    cx.update(|cx| assert_eq!(room.states.read(cx).line(cx), "plain"));
}

#[gpui_kit::test]
fn a_thread_that_began_anew_because_the_agent_did_not_say_in_time_says_that_and_not_that_the_agent_has_none(cx: &mut TestAppContext) {
    let room = room(cx, true, "/w", Vec::new());
    cx.update(|cx| {
        room.terminal.update(cx, |terminal, _| terminal.begins_anew());
        room.states.update(cx, |_, cx| cx.notify());
    });
    let seen = spots(cx, room.handle);
    assert!(seen.contains_key("chat-state-anew"), "{seen:?}");
    // An agent that said it has no earlier messages for the screen: the words that were always there.
    cx.update(|cx| assert_eq!(room.states.read(cx).line(cx), format!("new: {}", anew_line("Claude Code"))));
    // An agent that did not say which conversation the screen was in (it ended, or the time ran out): the words that say so.
    cx.update(|cx| {
        room.terminal.update(cx, |terminal, _| terminal.lookup_unanswered());
        room.states.update(cx, |_, cx| cx.notify());
    });
    let seen = spots(cx, room.handle);
    assert!(seen.contains_key("chat-state-anew"), "the line is the same line of the room: {seen:?}");
    cx.update(|cx| {
        let line = room.states.read(cx).line(cx);
        assert_eq!(line, "new: Claude Code did not say in time which earlier messages this screen had, so this Thread starts a new one.");
        assert!(!line.contains("could not find"), "the agent is not blamed for what it was not asked long enough: {line}");
    });
}

#[gpui_kit::test]
fn an_unanswered_lookup_says_nothing_of_a_thread_that_did_not_begin_anew(cx: &mut TestAppContext) {
    // A screen that had no line sent into it begins no Thread anew (`begins_anew` is not called), and a Thread that found its conversation clears the mark.
    let room = room(cx, true, "/w", Vec::new());
    cx.update(|cx| {
        room.terminal.update(cx, |terminal, _| terminal.lookup_unanswered());
        room.states.update(cx, |_, cx| cx.notify());
    });
    let seen = spots(cx, room.handle);
    assert!(!seen.contains_key("chat-state-anew"), "{seen:?}");
    cx.update(|cx| {
        assert!(!room.terminal.read(cx).was_unanswered(), "no Thread began anew, so nothing is told of its reason");
        assert_eq!(room.states.read(cx).line(cx), "plain");
    });
}

#[test]
fn the_words_of_a_thread_that_began_anew_name_the_agent_and_the_reason() {
    assert_eq!(anew_words("Codex", false), anew_line("Codex"));
    assert_eq!(anew_words("Codex", true), "Codex did not say in time which earlier messages this screen had, so this Thread starts a new one.");
    assert_eq!(anew_words("", true), "The agent did not say in time which earlier messages this screen had, so this Thread starts a new one.");
    assert_eq!(finding_line(), "Finding the earlier messages…");
}
