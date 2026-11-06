//! The seconds that a turn's footer says in a golden picture (b730). The engine counts a turn on the wall clock, and `Worked for 5s` in
//! `golden_chat_stop_background_*` was how long the scene's own steps took: the same scene with a wait of four seconds drew `9s`. A golden run reads
//! one told time whatever the turn took; every other run reads what the engine told.

use crate::chat::{ChatLog, Event};
use crate::chat_ui::list_slots::footer_secs_by;
use std::time::Duration;

#[test]
fn a_golden_run_reads_one_told_time_whatever_the_turn_took() {
    for took in [0, 1, 2, 5, 9, 61, 3_600] {
        assert_eq!(footer_secs_by(took, true), 1, "a turn of {took} s is one second in a golden picture, so a draw that was slower draws the same");
    }
}

#[test]
fn a_run_that_is_not_golden_reads_what_the_engine_told() {
    for took in [0, 1, 2, 5, 9, 61, 3_600] {
        assert_eq!(footer_secs_by(took, false), took);
    }
}

/// The window reads the kind of run from the clock (`widgets::deterministic_clock`: a stepped, a golden or a `ui-kit` run), nothing else.
#[cfg(feature = "offscreen")]
#[test]
fn the_window_asks_the_clock_which_kind_of_run_it_is() {
    for took in [0, 1, 7, 3_600] {
        assert_eq!(crate::chat_ui::list_slots::footer_secs(took), footer_secs_by(took, crate::widgets::deterministic_clock()));
    }
}

/// A stall and then output (`build155_thread_holds_from_tern`, C7; Tern 0.9.12: after a stall of 30 s the seconds of a turn counted down). Each
/// `Working` tells how long the turn has run at the moment the engine said it, and the window sets its clock when it HEARS it: a word that waited
/// in a stalled link or a busy window is older than what the window already counts, and said that the turn was younger than it was, so the pill
/// at the field and the live line went back from 40 s to 6 s. Every word is a later bound of when the turn began (it can only have been heard
/// after it was said), so the earliest of them is the clock, and a clock that is ahead is still followed.
#[test]
fn a_stall_then_output_never_moves_the_seconds_back() {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "A".into(), cwd: "/a".into(), ready: true, session: None });
    log.apply(Event::Started);
    log.apply(Event::Working { doing: None, secs: 40 });
    let counted = log.working.as_ref().expect("the turn is at work").for_how_long();
    assert!(counted >= Duration::from_secs(40), "told 40 s: {counted:?}");
    // The word that was said at 6 s and was held back in the stall reaches the window now.
    log.apply(Event::Working { doing: Some("Reading".into()), secs: 6 });
    let working = log.working.as_ref().expect("the turn is still at work");
    assert!(working.for_how_long() >= counted, "a word of the turn's past makes it no younger: {counted:?} and then {:?}", working.for_how_long());
    assert_eq!(working.doing.as_deref(), Some("Reading"), "what it says it does is taken all the same");
    // A clock that is ahead of the window's own is followed.
    log.apply(Event::Working { doing: None, secs: 90 });
    assert!(log.working.as_ref().unwrap().for_how_long() >= Duration::from_secs(90));
}
