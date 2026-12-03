//! When the allocator is asked for its free pages after a tab or a Thread has gone (`GiveBackSoon`): once the going has stopped, never in the middle of a burst of it, and never so late
//! that a steady trickle of it keeps the asking off for good.

use super::*;
use std::time::{Duration, Instant};

const QUIET: Duration = GiveBackSoon::QUIET;
const AT_MOST: Duration = GiveBackSoon::AT_MOST;

#[test]
fn nothing_is_asked_while_nothing_has_gone() {
    let mut soon = GiveBackSoon::default();
    let start = Instant::now();
    for seconds in [0, 1, 10, 60, 3600] {
        assert!(!soon.is_due(start + Duration::from_secs(seconds)), "nothing went, so there is nothing to ask about after {seconds} s");
    }
}

#[test]
fn the_allocator_is_asked_once_the_going_has_stopped_for_the_quiet_wait_and_not_before() {
    let mut soon = GiveBackSoon::default();
    let start = Instant::now();
    soon.something_went(start);
    assert!(!soon.is_due(start), "not in the instant that it went: the pieces are still being freed");
    assert!(!soon.is_due(start + QUIET - Duration::from_millis(1)));
    assert!(soon.is_due(start + QUIET), "asked when the wait is over");
    assert!(!soon.is_due(start + QUIET + Duration::from_secs(1)), "and once: the run is over after the ask");
}

#[test]
fn each_thing_that_goes_puts_the_asking_off_while_the_going_goes_on() {
    let mut soon = GiveBackSoon::default();
    let start = Instant::now();
    // A tab closed every eight seconds never leaves the ten quiet seconds.
    for step in 0..5 {
        let now = start + Duration::from_secs(8 * step);
        soon.something_went(now);
        assert!(!soon.is_due(now + Duration::from_secs(8)), "the next close comes before the quiet wait is over (step {step})");
    }
    let last = start + Duration::from_secs(32);
    assert!(!soon.is_due(last + QUIET - Duration::from_millis(1)));
    assert!(soon.is_due(last + QUIET), "ten seconds after the last of them");
}

#[test]
fn a_going_that_never_pauses_is_asked_about_after_the_longest_wait() {
    let mut soon = GiveBackSoon::default();
    let start = Instant::now();
    let mut asked_at = None;
    // One thing goes every five seconds for ten minutes.
    for step in 0..120 {
        let now = start + Duration::from_secs(5 * step);
        if soon.is_due(now) && asked_at.is_none() {
            asked_at = Some(now - start);
        }
        soon.something_went(now);
    }
    assert_eq!(asked_at, Some(AT_MOST), "the asking is put off for a minute at the most, however steadily more goes");
}

#[test]
fn a_new_run_begins_afresh_after_the_ask() {
    let mut soon = GiveBackSoon::default();
    let start = Instant::now();
    soon.something_went(start);
    assert!(soon.is_due(start + AT_MOST));
    // The next run's clock starts at its own first thing, not at the one before.
    let later = start + AT_MOST + Duration::from_secs(500);
    soon.something_went(later);
    assert!(!soon.is_due(later + Duration::from_secs(1)));
    assert!(soon.is_due(later + QUIET));
}

#[test]
fn a_clock_that_runs_back_is_not_a_reason_to_ask() {
    let mut soon = GiveBackSoon::default();
    let start = Instant::now() + Duration::from_secs(100);
    soon.something_went(start);
    assert!(!soon.is_due(start - Duration::from_secs(50)), "a look made before the going is not later than it");
}
