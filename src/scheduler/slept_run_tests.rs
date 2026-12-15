//! A run that goes on while the computer sleeps, or while the clock is stepped forward, is no older for it: the time limit of a run is the time that it could work, and its panes are
//! ended at twice that. The thread that finds that the wall clock went on and the steady one did not tells the engine (`slept`), and the engine takes that stretch out of the age of every
//! run that goes on. Before, a run that was going when the lid was closed was timed out at the waking, its panes were ended, and three of these in a row switched the Automation off.

use super::put_back_tests::{BEGUN, Hung, engine};
use super::*;

#[test]
fn the_stretch_that_the_wall_clock_went_on_and_the_steady_one_did_not_is_what_was_slept() {
    // (seconds on the wall clock, seconds on the steady clock, what was slept, what it is)
    let table: [(i64, u64, i64, &str); 8] = [
        (1, 1, 0, "an ordinary second"),
        (2, 1, 0, "a second over is the cost of the loop"),
        (59, 0, 0, "less than a minute is no sleep"),
        (60, 0, 60, "a minute is"),
        (3_600, 3_540, 60, "the minute that the steady clock lost in an hour"),
        (8 * 3600, 5, 8 * 3600 - 5, "a night"),
        (0, 10, 0, "a wall clock that stood still is no sleep"),
        (-3_600, 5, 0, "a wall clock that went back is the business of `put_back`"),
    ];
    for (wall, steady, slept, what) in table {
        assert_eq!(slept_by(wall, Duration::from_secs(steady)), slept, "{what}");
    }
}

#[test]
fn a_run_that_goes_on_while_the_computer_sleeps_is_not_timed_out_at_the_waking_and_its_panes_are_not_ended() {
    let mut host = Hung::default();
    let mut engine = engine();
    engine.step(BEGUN, &mut host);
    engine.step(BEGUN + 3 * 60, &mut host);
    assert_eq!(engine.runs()[0].status, Status::Running);
    // The lid is closed for eight hours: the wall clock goes on and the steady one does not.
    let night = 8 * 3600;
    engine.slept(night);
    engine.step(BEGUN + 3 * 60 + night + 1, &mut host);
    assert_eq!(host.ages.last(), Some(&(3 * 60 + 1)), "the run has worked three minutes and a second, and the seats are told so");
    assert_eq!(engine.runs()[0].status, Status::Running, "three minutes of the ten that it is given");
    // It goes on from there: its limit comes after the ten minutes it can work, and its panes are ended at twice that.
    engine.step(BEGUN + night + 9 * 60, &mut host);
    assert_eq!(engine.runs()[0].status, Status::Running);
    engine.step(BEGUN + night + 10 * 60, &mut host);
    assert_eq!(engine.runs()[0].status, Status::TimedOut);
    engine.step(BEGUN + night + 19 * 60, &mut host);
    assert!(host.closed.is_empty());
    engine.step(BEGUN + night + 20 * 60, &mut host);
    assert_eq!(host.closed, [100 + 10]);
}

#[test]
fn a_sleep_takes_nothing_from_a_run_that_began_after_it_or_that_is_over() {
    let mut host = Hung::default();
    let mut engine = engine();
    engine.step(BEGUN, &mut host);
    engine.step(BEGUN + 10 * 60, &mut host);
    assert_eq!(engine.runs()[0].status, Status::TimedOut);
    let before = engine.runs()[0].clone();
    engine.slept(3600);
    assert_eq!(engine.runs()[0], before, "a run that is over is as it was");
    // The next run of this Automation is due a hundred hours after the first, and its age is by the clock as it always was.
    engine.step(BEGUN + 100 * 3600, &mut host);
    engine.step(BEGUN + 100 * 3600 + 30, &mut host);
    assert_eq!(engine.runs().len(), 2, "the second run began");
    assert_eq!(host.ages.last(), Some(&30));
    // A sleep of no seconds, or a negative one, changes nothing.
    engine.slept(0);
    engine.slept(-5);
    engine.step(BEGUN + 100 * 3600 + 40, &mut host);
    assert_eq!(host.ages.last(), Some(&40));
}
