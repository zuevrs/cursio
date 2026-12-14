//! The second line of the wait for a session (`b1425`, `cold.rs`): a Claude session that has been quiet for an hour says, in one dim line under the words of the
//! wait, that going back to it reads the whole session again. Any other age, an age that is not known and any other agent have nothing under the words.
//! No agent runs: what the program of the pane would tell is told by hand, and the age is what the Sessions list would say, given by a closure.

use super::window_tests::{Room, room_of, spots};
use super::*;
use crate::chat::Event;
use gpui_kit::TestAppContext;
use std::rc::Rc;
use std::time::Duration;

/// What the program tells when a session is asked for and is not up yet.
fn asked_for_by(who: &str, session: &str) -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: who.into(), cwd: "/w".into(), ready: false, session: Some(session.into()) }]
}

/// The age that the Sessions list gives the session `old-1`: it has none for any other.
fn quiet_for(room: &Room, cx: &mut TestAppContext, age: Option<Duration>) {
    cx.update(|cx| {
        room.states.update(cx, |states, cx| {
            states.set_age_source(Rc::new(move |_, session| if session == "old-1" { age } else { None }));
            cx.notify();
        })
    });
}

fn minutes(n: u64) -> Option<Duration> {
    Some(Duration::from_secs(n * 60))
}

/// What a script reads of the state of the room.
fn line_of(room: &Room, cx: &mut TestAppContext) -> String {
    cx.update(|cx| room.states.read(cx).line(cx))
}

/// Whether a room that has been told of a resume of `session` of `who`, and is given `age`, draws the line. The clause comes with the words of the wait, at `SAYS_AT` (mended to the new fact:
/// the page was drawn with its words from its first frame).
fn says_it(cx: &mut TestAppContext, who: &str, age: Option<Duration>) -> bool {
    let _clock = crate::widgets::step_clock_in_test();
    let room = room_of(cx, true, asked_for_by(who, "old-1"));
    crate::widgets::advance_clock(crate::wait_ladder::SAYS_AT);
    quiet_for(&room, cx, age);
    spots(cx, room.handle).contains_key("chat-state-cold")
}

#[gpui_kit::test]
fn a_claude_session_quiet_for_an_hour_says_what_its_resume_costs_in_one_line_under_the_words_of_the_wait_which_are_under_the_spinner(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let room = room_of(cx, true, asked_for_by("Claude Code", "old-1"));
    let before = line_of(&room, cx);
    // The words of the wait come at the third second, and the clause with them.
    crate::widgets::advance_clock(crate::wait_ladder::SAYS_AT);
    quiet_for(&room, cx, minutes(61));
    for width in [900.0, 220.0] {
        room.resize(cx, width, 640.0);
        let seen = spots(cx, room.handle);
        let cold = *seen.get("chat-state-cold").unwrap_or_else(|| panic!("no line at {width}: {seen:?}"));
        let (pane, spinner, words) = (seen["chat-state-loading"], seen["chat-state-skeleton"], seen["chat-state-words"]);
        assert!(cold[0] >= pane[0] + S5 - 0.5 && cold[0] + cold[2] <= pane[0] + pane[2] - S5 + 0.5, "at {width}: inside the room's own sides: {cold:?} in {pane:?}");
        // Mended to the new fact: the page is one block with the spinner first, the words of the wait under it and the clause under those. (The pin that the clause was set where the bars began is
        // deleted: the bars are gone, the block is set in its middle, and where a line begins is a look.)
        assert!(words[1] >= spinner[1] + spinner[3] - 0.5 && cold[1] >= words[1] + words[3] - 0.5, "at {width}: under the spinner and under the words of the wait: {cold:?} {words:?} {spinner:?}");
    }
    assert_eq!(line_of(&room, cx), before, "what a script reads of the state is as it was: the wait is the wait");
}

#[gpui_kit::test]
fn a_session_of_59_minutes_has_no_line(cx: &mut TestAppContext) {
    assert!(!says_it(cx, "Claude Code", minutes(59)), "59 minutes: the cache is held");
}

#[gpui_kit::test]
fn a_session_of_60_minutes_has_the_line_and_so_has_one_of_61(cx: &mut TestAppContext) {
    assert!(says_it(cx, "Claude Code", minutes(60)), "60 minutes: the hour is over, and the edge is cold");
    assert!(says_it(cx, "Claude Code", minutes(61)));
}

#[gpui_kit::test]
fn an_age_that_is_not_known_and_a_wait_with_no_source_have_no_line(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let room = room_of(cx, true, asked_for_by("Claude Code", "old-1"));
    // Where the words of the wait are, the clause would be (mended to the new fact: the words come at `SAYS_AT`).
    crate::widgets::advance_clock(crate::wait_ladder::SAYS_AT);
    cx.update(|cx| room.states.update(cx, |_, cx| cx.notify()));
    let seen = spots(cx, room.handle);
    assert!(seen.contains_key("chat-state-words") && !seen.contains_key("chat-state-cold"), "no source of ages was given: the window says nothing of what it does not know: {seen:?}");
    quiet_for(&room, cx, None);
    assert!(!spots(cx, room.handle).contains_key("chat-state-cold"), "the Sessions list has not been read, or has no such session");
}

#[gpui_kit::test]
fn another_agents_resume_has_no_line_whatever_its_age(cx: &mut TestAppContext) {
    assert!(!says_it(cx, "Codex", minutes(60 * 24)), "a day old, and not Claude Code's: an hour of quiet does not price its resume");
}

#[gpui_kit::test]
fn a_wait_that_was_found_cold_keeps_its_line_while_the_list_is_read_again(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let room = room_of(cx, true, asked_for_by("Claude Code", "old-1"));
    let age: Rc<std::cell::Cell<Option<Duration>>> = Rc::new(std::cell::Cell::new(minutes(90)));
    let given = age.clone();
    cx.update(|cx| {
        room.states.update(cx, |states, cx| {
            states.set_age_source(Rc::new(move |_, session| if session == "old-1" { given.get() } else { None }));
            cx.notify();
        })
    });
    // The first frame decides, while the spinner stands alone; the clause comes with the words of the wait, at `SAYS_AT` (mended to the new fact).
    spots(cx, room.handle);
    crate::widgets::advance_clock(crate::wait_ladder::SAYS_AT);
    cx.update(|cx| room.states.update(cx, |_, cx| cx.notify()));
    assert!(spots(cx, room.handle).contains_key("chat-state-cold"));
    // The program writes the file as it comes up and the list is read again: the session is a moment old now, and what was decided stays.
    age.set(minutes(0));
    cx.update(|cx| room.states.update(cx, |_, cx| cx.notify()));
    assert!(spots(cx, room.handle).contains_key("chat-state-cold"), "decided once for this wait");
}

#[gpui_kit::test]
fn a_session_that_another_program_holds_has_its_own_card_and_no_line(cx: &mut TestAppContext) {
    let mut told = asked_for_by("Claude Code", "old-1");
    told.push(Event::Note { text: "waiting for the program that has this session open to let go of it (it can take a minute)\u{2026}".into(), bad: false });
    let room = room_of(cx, true, told);
    quiet_for(&room, cx, minutes(120));
    let seen = spots(cx, room.handle);
    assert!(seen.contains_key("chat-state-loading") && !seen.contains_key("chat-state-cold"), "{seen:?}");
}
