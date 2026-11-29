//! The band and the card of a Thread whose adapter could not be put on the computer (`adapters::Ready::Stopped`), drawn in GPUI's test window: a new Thread has its band with
//! the one `Try again` where `Resume Thread` stood over nothing, a Thread that was asked for a session has its card, and both have what npm printed behind `Details`. The
//! words are the ones that `adapter_words` says: no test here says one out loud (`adapter_words_tests` holds what is true of every line).

use super::adapter_words_tests::told_for;
use super::window_tests::{room_of, spots};
use super::*;
use crate::adapters::Reason;
use crate::chat::Event;
use gpui_kit::TestAppContext;

const ID: &str = "00000000-0000-4000-8000-0000000000a1";

/// What the program tells of a start that ended for its adapter, after the reset that every pane begins with.
fn start_that_ended(reason: Reason, session: Option<&str>) -> Vec<Event> {
    let mut events = vec![Event::Reset];
    events.extend(told_for(reason, session));
    events
}

#[gpui_kit::test]
fn a_new_thread_whose_adapter_could_not_be_downloaded_is_a_band_that_says_why_and_offers_to_try_again(cx: &mut TestAppContext) {
    let room = room_of(cx, true, start_that_ended(Reason::Certificate, None));
    let seen = spots(cx, room.handle);
    for name in ["chat-ended", "chat-ended-line", "chat-ended-resume", "chat-ended-terminal", "chat-ended-details"] {
        assert!(seen.contains_key(name), "{name} is not drawn: {seen:?}");
    }
    cx.update(|cx| {
        let said = room.states.read(cx).line(cx);
        assert_eq!(said, format!("ended: {}", adapter_words::line("Codex", Reason::Certificate)));
        assert!(!said.contains("exit code") && !said.contains("npm"), "{said}");
    });
}

#[gpui_kit::test]
fn the_card_of_a_session_that_could_not_be_asked_for_says_why_and_has_the_ways_it_always_had(cx: &mut TestAppContext) {
    let room = room_of(cx, true, start_that_ended(Reason::Offline, Some(ID)));
    let seen = spots(cx, room.handle);
    for name in ["chat-state-card", "chat-state-title", "chat-state-reason", "chat-state-retry", "chat-state-terminal", "chat-state-details"] {
        assert!(seen.contains_key(name), "{name} is not drawn: {seen:?}");
    }
    cx.update(|cx| {
        let said = room.states.read(cx).line(cx);
        assert!(said.starts_with("failed: ") && said.contains(&adapter_words::line("Codex", Reason::Offline)), "{said}");
        assert!(!said.contains("the adapter could not be put in place"), "the note that tells the window is no line of the card: {said}");
    });
}

#[gpui_kit::test]
fn a_cause_that_no_start_ends_for_is_the_band_of_a_start_that_was_given_up_on(cx: &mut TestAppContext) {
    let room = room_of(cx, true, start_that_ended(Reason::TooSlow, None));
    cx.update(|cx| assert_eq!(room.states.read(cx).line(cx), format!("ended: {}", did_not_start_line("Codex"))));
}
