//! A press for the person's words, asked of the assembly itself (`Live::press_named`) over the real adapter of the agent, the controller and a stand-in for the Mac's adapter: under which yes it is
//! made, what is asked of the window when that yes is another by the time the press is sent, and that whether to go on is asked once, after the look and before the press. No window of the system,
//! no agent and no display.

use crate::screen::attended::Authority;
use crate::screen::attended_host::tests::{Opened, THREAD, initialize, opened};
use crate::unpoisoned::Locked as _;
use std::cell::Cell;

/// An assembly with the Thread open and the window lent to it for work, and the follow-up look that tells what a press came to.
fn working() -> Opened {
    let open = opened();
    open.live.look_after_steps();
    open.live.thread_began(THREAD, "claude", &initialize(), true).expect("the Thread is bound");
    open.live.share(THREAD, 7, Authority::Do, 60_000).expect("the person's yes is taken");
    open
}

/// The yes that the Thread is lent under now.
fn yes_of(open: &Opened) -> String {
    open.live.controller().lease_facts(THREAD).expect("a window is lent").id
}

/// How many times the Mac was asked to press.
fn presses(open: &Opened) -> usize {
    open.machine.asked.locked().iter().filter(|request| request["op"] == "act").count()
}

#[test]
fn words_press_the_one_button_once_and_whether_to_go_on_is_asked_after_the_look_and_before_the_press() {
    let open = working();
    let lease = yes_of(&open);
    let asked = Cell::new(0);
    let pressed_by_then = Cell::new(usize::MAX);
    let go_on = || {
        asked.set(asked.get() + 1);
        pressed_by_then.set(presses(&open));
        true
    };
    let answer = open.live.press_named(THREAD, &lease, "Save", &go_on);
    assert_eq!(answer["ok"], true, "{answer}");
    assert_eq!(asked.get(), 1, "whether to go on is asked once");
    assert_eq!(pressed_by_then.get(), 0, "and the window was not asked to press until it was said that it should");
    assert_eq!(presses(&open), 1, "one press in all");
    assert_eq!(answer["evidence"]["result"]["status"], "unchanged", "what the press came to is told, here that the window looks as it did: {answer}");
}

#[test]
fn words_taken_back_after_the_look_ask_nothing_of_the_window() {
    let open = working();
    let lease = yes_of(&open);
    let answer = open.live.press_named(THREAD, &lease, "Save", &|| false);
    assert_eq!(answer["ok"], false, "{answer}");
    assert_eq!(answer["evidence"]["code"], "cancelled", "{answer}");
    assert_eq!(presses(&open), 0);
}

#[test]
fn a_yes_that_takes_the_place_of_the_one_the_words_were_heard_under_by_the_press_is_not_followed() {
    let open = working();
    let heard_under = yes_of(&open);
    let replace = || {
        open.live.share(THREAD, 7, Authority::Do, 60_000).expect("the person says yes again");
        true
    };
    let answer = open.live.press_named(THREAD, &heard_under, "Save", &replace);
    assert_eq!(answer["ok"], false, "the press goes out under the yes that it began under, which is over: {answer}");
    assert_eq!(presses(&open), 0, "so the window was not asked to press under the yes that took its place");
    assert_ne!(yes_of(&open), heard_under, "the yes that stands is another");
}

#[test]
fn words_under_a_yes_that_is_not_the_one_that_stands_or_is_for_looking_or_is_held_back_ask_nothing_of_the_window() {
    let open = working();
    let lease = yes_of(&open);
    let asked = Cell::new(0);
    let go_on = || {
        asked.set(asked.get() + 1);
        true
    };

    let wrong = open.live.press_named(THREAD, "another-yes", "Save", &go_on);
    assert_eq!(wrong["evidence"]["code"], "wrong_lease", "{wrong}");
    let other = open.live.press_named("thread-9", &lease, "Save", &go_on);
    assert_eq!(other["evidence"]["code"], "not_connected", "a Thread that has no window control is told so: {other}");

    open.live.hold(THREAD);
    let held = open.live.press_named(THREAD, &lease, "Save", &go_on);
    assert_eq!(held["evidence"]["code"], "paused", "{held}");

    assert_eq!((asked.get(), presses(&open)), (0, 0), "nothing was looked at, gone on with or pressed");
}

#[test]
fn words_for_a_window_that_is_lent_for_looking_only_ask_nothing_of_the_window() {
    let open = opened();
    open.live.thread_began(THREAD, "claude", &initialize(), true).expect("the Thread is bound");
    open.live.share(THREAD, 7, Authority::View, 60_000).expect("the person's yes to look is taken");
    let lease = yes_of(&open);
    let answer = open.live.press_named(THREAD, &lease, "Save", &|| true);
    assert_eq!(answer["evidence"]["code"], "view_only", "{answer}");
    assert_eq!(presses(&open), 0);
}
