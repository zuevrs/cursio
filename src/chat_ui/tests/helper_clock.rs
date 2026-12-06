//! The time of a helper's row and panel (`subagent_card::helper_time`): a row that says `Working` counts although the call of its card ended, a call that was only the launch of
//! a helper is timed to the last step the helper made, and a helper that is over keeps the time it had. The tests give the clock the time they want it to read, so none of them waits.

use super::*;
use crate::chat_ui::subagent_card::helper_time;
use std::time::{Duration, Instant};

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// A clock that was seen at work from `began` and was closed after `took` of work.
fn closed(began: Instant, took: Duration) -> Took {
    Took { took: Some(took), ..Took::begun(1, began, false) }
}

#[test]
fn a_helper_shown_at_work_counts_although_the_call_of_its_card_ended() {
    // Codex ends the call that spawned a child as soon as the child has started: the clock of the card stopped at 2 s, and the child works on.
    let start = Instant::now();
    let card = closed(start, secs(2));
    assert_eq!(helper_time(&card, &[], true, start + secs(40)), secs(40), "the row says Working, so the time is the time since it began");
    assert_eq!(helper_time(&card, &[], true, start + secs(95)), secs(95), "and it goes on with the row");
}

#[test]
fn a_helper_that_is_set_to_work_again_in_its_card_counts_again() {
    // The card was closed at 12 s by the helper's first idle, and the helper is told to work again at 30 s: the card stands at work, and so does its time.
    let start = Instant::now();
    let card = closed(start, secs(12));
    assert_eq!(helper_time(&card, &[], true, start + secs(31)), secs(31));
    // When it is over again the card is closed again at its own time and the helper's row keeps that.
    let again = closed(start, secs(45));
    assert_eq!(helper_time(&again, &[], false, start + secs(600)), secs(45));
}

#[test]
fn a_helper_that_is_over_keeps_the_time_it_had() {
    let start = Instant::now();
    let card = closed(start, Duration::from_millis(4300));
    assert_eq!(helper_time(&card, &[], false, start + secs(5)), Duration::from_millis(4300));
    assert_eq!(helper_time(&card, &[], false, start + secs(3 * 3600)), Duration::from_millis(4300), "an hour later the time is the same");
}

#[test]
fn a_helper_whose_card_is_open_and_not_shown_at_work_is_read_as_it_runs() {
    // A card that stands as stopped or failed before its clock was closed (the turn's end closes it at the next look): what is shown is what it has been so far.
    let start = Instant::now();
    let open = Took::begun(1, start, false);
    assert_eq!(helper_time(&open, &[], false, start + secs(7)), secs(7));
}

#[test]
fn the_call_that_only_launched_a_helper_is_timed_to_the_last_step_that_helper_ended() {
    // Claude Code's background `Agent` call ends at once ("launched"), and the helper's steps come after it.
    let start = Instant::now();
    let card = closed(start, Duration::from_millis(100));
    let steps = [closed(start + secs(3), secs(7)), closed(start + secs(12), secs(13))];
    assert_eq!(helper_time(&card, &steps, false, start + secs(60)), secs(25), "from the launch to the end of the last step");
    assert_eq!(helper_time(&card, &steps, false, start + secs(3 * 3600)), secs(25), "and it is kept");
}

#[test]
fn a_step_that_is_still_open_makes_no_time_that_grows_for_ever() {
    // The end of a step never came: it is left out, so the time is what the steps that did end make, and the time does not run with the clock.
    let start = Instant::now();
    let card = closed(start, Duration::from_millis(100));
    let steps = [closed(start + secs(2), secs(8)), Took::begun(2, start + secs(15), false)];
    assert_eq!(helper_time(&card, &steps, false, start + secs(30)), secs(10));
    assert_eq!(helper_time(&card, &steps, false, start + secs(7200)), secs(10));
}

#[test]
fn steps_that_ended_before_the_call_do_not_change_its_time() {
    let start = Instant::now();
    let card = closed(start, secs(30));
    let steps = [closed(start + secs(1), secs(9)), closed(start + secs(11), secs(9))];
    assert_eq!(helper_time(&card, &steps, false, start + secs(90)), secs(30));
}

#[test]
fn the_wait_for_a_yes_stays_out_of_the_time_of_a_helper() {
    // The person took 5 s to say yes to the card's call: the call took 20 s of work, and its last step ended 40 s after the card began, so the helper worked for 35 s.
    let start = Instant::now();
    let mut card = closed(start, secs(20));
    card.waited = secs(5);
    let steps = [closed(start + secs(30), secs(10))];
    assert_eq!(helper_time(&card, &steps, false, start + secs(100)), secs(35));
    // At work, the same waits are left out of the live time.
    let open = Took { waited: secs(5), ..Took::begun(1, start, false) };
    assert_eq!(helper_time(&open, &[], true, start + secs(50)), secs(45));
}

#[test]
fn a_step_that_ended_earlier_than_the_card_began_does_not_wrap_the_time() {
    // The clock of a step that belongs to another card (the places moved) must never make a negative time or a panic.
    let start = Instant::now();
    let card = closed(start + secs(10), secs(5));
    let steps = [closed(start, secs(2))];
    assert_eq!(helper_time(&card, &steps, false, start + secs(60)), secs(5));
}
