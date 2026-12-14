//! The clock of the row `Server` of About. A server that was asked to turn into this build, or said that it begins, and has said nothing since is waited for as long as a turn takes (`TURN_LASTS`) and no
//! longer: the row used to say that it turned for as long as the window lived. The ends of the wait are a table, and what the row is in after each is its state; no word of it is pinned.

use super::hostile_kit::info;
use super::*;
use crate::remote::Build;

fn another() -> Build {
    Build::Other("a build before this one".to_string())
}

/// A window whose server is of another build than its own.
fn with_another_server() -> Session {
    let session = Session::from_panes_for_test(1, vec![info(1)]);
    *lock(&session.shared.build) = Some("a build before this one".to_string());
    session
}

#[test]
fn a_server_that_says_nothing_is_waited_for_the_time_of_a_turn_and_no_longer_and_one_of_this_build_never() {
    let began = Instant::now();
    // (what is told, when the wait began, how long after that it is looked at, the server's build, whether the wait is over)
    let table = [
        ("no wait was begun", None, Duration::from_secs(3600), another(), false),
        ("just asked", Some(began), Duration::ZERO, another(), false),
        ("a moment after", Some(began), Duration::from_secs(1), another(), false),
        ("the last moment of the turn", Some(began), TURN_LASTS, another(), false),
        ("a moment past it", Some(began), TURN_LASTS + Duration::from_millis(1), another(), true),
        ("an hour on", Some(began), Duration::from_secs(3600), another(), true),
        ("a server that names no build is another one", Some(began), TURN_LASTS * 3, Build::Older, true),
        ("a server of this build is not one that was to turn", Some(began), TURN_LASTS * 3, Build::Same, false),
    ];
    for (what, since, after, build, over) in table {
        assert_eq!(turn_unanswered(since, began + after, &build), over, "{what}");
    }
}

#[test]
fn a_server_that_was_asked_and_never_answered_is_turning_for_a_turn_and_then_it_is_said_that_it_did_not_answer() {
    let session = with_another_server();
    let asked = Instant::now();
    // The window asked once, as `ask_to_turn` does, and nothing came back.
    session.shared.turning.asked.store(1, Ordering::Release);
    *lock(&session.shared.turning.asked_at) = Some(asked);
    assert_eq!(session.turn_at(asked), Turn::Turning, "the answer is on its way");
    assert_eq!(session.turn_at(asked + TURN_LASTS), Turn::Turning, "and is waited for as long as a turn takes");
    let later = session.turn_at(asked + TURN_LASTS + Duration::from_secs(1));
    assert!(matches!(&later, Turn::Refused(said) if !said.is_empty()), "after that the row stops saying that it turns: {later:?}");
    // What the server says late is what is told, as it was before the clock.
    heard_swap(&session.shared, wire::SwapNews::Off("a pane is being replaced".to_string()));
    assert_eq!(session.turn_at(asked + TURN_LASTS * 2), Turn::Refused("a pane is being replaced".to_string()));
    heard_swap(&session.shared, wire::SwapNews::Begins);
    let began = (*lock(&session.shared.turning.since)).expect("the time that it began is kept");
    assert_eq!(session.turn_at(began), Turn::Turning, "a turn that begins late is a turn");
}

#[test]
fn a_turn_that_begins_is_waited_for_from_the_word_that_said_so_and_not_from_the_ask_before_it() {
    let session = with_another_server();
    let asked = Instant::now();
    let begins = asked + Duration::from_secs(15);
    session.shared.turning.asked.store(1, Ordering::Release);
    *lock(&session.shared.turning.asked_at) = Some(asked);
    // The server answered after fifteen seconds that it begins, and has not come back.
    session.shared.turning.on.store(true, Ordering::Release);
    *lock(&session.shared.turning.since) = Some(begins);
    assert_eq!(session.turn_at(begins + TURN_LASTS), Turn::Turning, "twenty seconds after the ask is not twenty after the word that it begins");
    let later = session.turn_at(begins + TURN_LASTS + Duration::from_secs(1));
    assert!(matches!(&later, Turn::Refused(said) if !said.is_empty()), "a server that began and never came back is no more turning: {later:?}");
}

#[test]
fn a_server_that_was_never_asked_is_at_rest_however_long_the_window_lives() {
    let session = with_another_server();
    assert_eq!(session.turn_at(Instant::now() + Duration::from_secs(86_400)), Turn::Rest);
    let this_build = Session::from_panes_for_test(1, vec![info(1)]);
    *lock(&this_build.shared.build) = Some(crate::BUILD.to_string());
    this_build.shared.turning.asked.store(1, Ordering::Release);
    *lock(&this_build.shared.turning.asked_at) = Some(Instant::now());
    assert_eq!(this_build.turn_at(Instant::now() + Duration::from_secs(86_400)), Turn::Rest, "a server of this build has nothing to turn into");
}
