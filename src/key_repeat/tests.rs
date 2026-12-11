//! The table of the keys that are down: what is a press of a hand and what is the system's repeat of a key that is held. A repeat is told by the key being down still and by the system having said
//! once, with `is_held`, that it repeats keys; a scripted run, which sends presses and no releases, is never taken for a hand that holds a key.

use super::*;

fn at(base: Instant, ms: u64) -> Instant {
    base + Duration::from_millis(ms)
}

fn stroke(words: &str) -> Keystroke {
    crate::testkit::keys::parse(words).expect("a keystroke")
}

fn plain() -> Modifiers {
    Modifiers::default()
}

fn command() -> Modifiers {
    stroke("cmd-p").modifiers
}

/// A table that has heard the system repeat a key once, as any person's session has before the key that matters is held.
fn armed(base: Instant) -> Keys {
    let mut keys = Keys::default();
    keys.held("down", plain(), base);
    keys.released("down");
    keys
}

#[test]
fn presses_with_no_release_between_are_presses_until_the_system_has_said_it_repeats_keys() {
    let base = Instant::now();
    let mut keys = Keys::default();
    assert!(!keys.press("escape", plain(), base));
    assert!(!keys.press("escape", plain(), at(base, 20)), "a script sends presses and no releases: the second Escape is a press of its own");
    assert!(!keys.press("escape", plain(), at(base, 40)));
}

#[test]
fn a_press_of_a_key_that_is_down_is_the_systems_repeat() {
    let base = Instant::now();
    let mut keys = armed(base);
    assert!(!keys.press("escape", plain(), at(base, 100)), "the first press is a press");
    assert!(keys.press("escape", plain(), at(base, 500)), "the first repeat comes after the pause of the system");
    assert!(keys.press("escape", plain(), at(base, 590)), "and the ones after it every few tens of milliseconds");
    assert!(!keys.press("tab", plain(), at(base, 600)), "another key is a press of its own");
    assert!(keys.press("escape", plain(), at(base, 700)), "and Escape is still down for all that");
}

#[test]
fn a_key_that_was_let_go_of_is_pressed_again_by_a_hand() {
    let base = Instant::now();
    let mut keys = armed(base);
    assert!(!keys.press("escape", plain(), at(base, 100)));
    keys.released("escape");
    assert!(!keys.press("escape", plain(), at(base, 180)), "a quick second press after a release is a second press: Escape twice puts two things away");
}

#[test]
fn a_release_that_was_never_heard_costs_a_second_and_not_a_key_that_does_nothing() {
    let base = Instant::now();
    let mut keys = armed(base);
    assert!(!keys.press("escape", plain(), at(base, 100)));
    assert!(keys.press("escape", plain(), at(base, 600)));
    assert!(!keys.press("escape", plain(), at(base, 600 + 1_000)), "nothing was heard of the key for a second: it is a press of its own");
    assert!(keys.press("escape", plain(), at(base, 600 + 1_000 + 90)), "and a hold that goes on from there is a hold again");
}

#[test]
fn a_chord_is_told_by_its_rhythm_for_a_window_is_not_told_that_it_was_let_go_of() {
    let base = Instant::now();
    let mut keys = armed(base);
    assert!(!keys.press("p", command(), at(base, 100)));
    assert!(keys.press("p", command(), at(base, 500)), "the first repeat of a held chord");
    assert!(keys.press("p", command(), at(base, 590)));
    assert!(!keys.press("p", command(), at(base, 590 + 700)), "no release is heard while Command is held: a press that comes late is a press of its own");
    assert!(!keys.press("p", stroke("cmd-shift-p").modifiers, at(base, 590 + 700 + 20)), "another chord of the same key is a press of its own");
}

#[test]
fn a_press_that_the_system_calls_held_puts_the_key_down_whatever_the_table_heard() {
    let base = Instant::now();
    let mut keys = Keys::default();
    keys.held("escape", plain(), base);
    assert!(keys.armed, "the system repeats keys");
    assert!(keys.press("escape", plain(), at(base, 80)), "the first press of the hold was never heard, and the key is down for all that");
}

#[test]
fn a_persons_session_is_judged_from_the_first_press_of_a_window_that_hears_the_keys() {
    let base = Instant::now();
    let mut keys = Keys::of_a_run(false);
    keys.wire();
    assert!(!keys.press("escape", plain(), base), "the first press is a press");
    assert!(keys.press("escape", plain(), at(base, 450)), "the first repeat of the very first hold of the session is the system's, though it has not said so yet");
    assert!(keys.press("escape", plain(), at(base, 540)));
    keys.released("escape");
    assert!(!keys.press("escape", plain(), at(base, 600)), "a hand that lets go and presses again presses twice");
}

#[test]
fn a_chord_that_is_held_for_the_first_time_in_a_session_is_taken_by_its_rhythm_too() {
    let base = Instant::now();
    let mut keys = Keys::of_a_run(false);
    keys.wire();
    assert!(!keys.press("p", command(), base));
    assert!(keys.press("p", command(), at(base, 450)), "the first repeat of a held chord");
    assert!(!keys.press("p", command(), at(base, 450 + 700)), "a press that comes late is a press of its own");
}

#[test]
fn a_window_whose_root_tells_the_table_nothing_is_never_judged_in_a_persons_session() {
    let base = Instant::now();
    let mut keys = Keys::of_a_run(false);
    assert!(!keys.press("escape", plain(), base));
    assert!(!keys.press("escape", plain(), at(base, 450)), "no release of a key is heard in such a window, so no press of it is a repeat");
}

#[test]
fn a_scripted_run_waits_to_be_told_that_the_system_repeats_keys_in_a_window_that_hears_the_keys_too() {
    let base = Instant::now();
    let mut keys = Keys::of_a_run(true);
    keys.wire();
    assert!(!keys.press("escape", plain(), base));
    assert!(!keys.press("escape", plain(), at(base, 20)), "a script sends presses and no releases: the second Escape is a press of its own");
    keys.held("escape", plain(), at(base, 40));
    assert!(keys.press("escape", plain(), at(base, 60)), "and once the system has said it repeats keys, the next press of a key that is down is a repeat");
}

#[test]
fn what_the_others_ask_is_the_press_that_the_interceptor_heard_last_and_that_key_only() {
    let base = Instant::now();
    let mut keys = armed(base);
    keys.press("escape", plain(), at(base, 10));
    keys.press("escape", plain(), at(base, 400));
    assert!(keys.repeats("escape"));
    assert!(!keys.repeats("backspace"), "the repeat is Escape's");
    keys.press("backspace", plain(), at(base, 410));
    assert!(!keys.repeats("escape"), "the last press was another key's");
    assert!(!keys.repeats("backspace"), "and a first press of a key is no repeat");
}

#[test]
fn a_press_that_the_app_makes_itself_is_marked_while_it_is_given_and_not_after() {
    assert!(!SYNTHETIC.with(Cell::get));
    let inside = synthetic(|| {
        let outer = SYNTHETIC.with(Cell::get);
        let nested = synthetic(|| SYNTHETIC.with(Cell::get));
        (outer, nested, SYNTHETIC.with(Cell::get))
    });
    assert_eq!(inside, (true, true, true), "also inside a press that is given inside another");
    assert!(!SYNTHETIC.with(Cell::get));
}

#[test]
fn only_a_plain_escape_is_escape() {
    assert!(is_escape(&stroke("escape")));
    assert!(!is_escape(&stroke("shift-escape")));
    assert!(!is_escape(&stroke("cmd-escape")));
    assert!(!is_escape(&stroke("backspace")));
}
