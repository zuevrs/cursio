//! The seconds that a turn's footer says in a golden picture (b730). The engine counts a turn on the wall clock, and `Worked for 5s` in
//! `golden_chat_stop_background_*` was how long the scene's own steps took: the same scene with a wait of four seconds drew `9s`. A golden run reads
//! one told time whatever the turn took; every other run reads what the engine told.

use crate::chat_ui::list_slots::footer_secs_by;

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
