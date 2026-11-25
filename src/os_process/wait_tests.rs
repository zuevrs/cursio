//! The wait that the handler of a signal keeps to a time (`wait_by_the_clock`), tried with a clock of its own: it moves only when a sleep is taken, by as much as the
//! test says that the sleep took, so that the machine that runs the test is not in it, and a sleep that takes thirty times what it was asked for is as easy to have as
//! one that takes what it was asked for. What the wait does must be the same by both: it gives the time that it was told to give, and no more.

use super::wait_by_the_clock;
use std::cell::Cell;

const SECOND: u64 = 1_000_000_000;
const MILLISECOND: u64 = 1_000_000;

/// A clock that stands at nothing until a sleep is taken, and then moves by `each` for every one; it counts the sleeps that were taken.
struct Moves {
    each: u64,
    at: Cell<u64>,
    slept: Cell<usize>,
}

impl Moves {
    fn new(each: u64) -> Moves {
        Moves { each, at: Cell::new(0), slept: Cell::new(0) }
    }

    fn now(&self) -> u64 {
        self.at.get()
    }

    fn sleep(&self) {
        self.slept.set(self.slept.get() + 1);
        self.at.set(self.at.get() + self.each);
    }
}

#[test]
fn sleeps_that_take_thirty_times_what_they_were_asked_for_do_not_make_the_second_thirty_seconds() {
    // A hundred sleeps of 10 ms were the second that the handler gave, and where each of them takes 300 ms they are thirty seconds: the clock is past the second after four.
    let clock = Moves::new(300 * MILLISECOND);
    let ended = wait_by_the_clock(SECOND, 1000, || clock.now(), || false, || clock.sleep());
    assert!(!ended, "nothing ended, so the time ran out");
    assert_eq!(clock.slept.get(), 4);
}

#[test]
fn sleeps_that_take_what_they_were_asked_for_give_the_second_in_a_hundred_of_them() {
    let clock = Moves::new(10 * MILLISECOND);
    let ended = wait_by_the_clock(SECOND, 1000, || clock.now(), || false, || clock.sleep());
    assert!(!ended);
    assert_eq!(clock.slept.get(), 100);
}

#[test]
fn what_ends_in_the_time_is_told_at_the_first_look_that_says_so_and_is_not_slept_for_after_it() {
    let clock = Moves::new(10 * MILLISECOND);
    let asked = Cell::new(0);
    let ended = wait_by_the_clock(
        SECOND,
        1000,
        || clock.now(),
        || {
            asked.set(asked.get() + 1);
            asked.get() == 3
        },
        || clock.sleep(),
    );
    assert!(ended);
    assert_eq!(clock.slept.get(), 2, "it slept between the looks, and not after the one that said yes");
}

#[test]
fn what_has_ended_before_the_wait_begins_is_not_waited_for() {
    let clock = Moves::new(10 * MILLISECOND);
    assert!(wait_by_the_clock(SECOND, 1000, || clock.now(), || true, || clock.sleep()));
    assert_eq!(clock.slept.get(), 0);
}

#[test]
fn a_clock_that_stands_still_does_not_make_the_wait_endless_for_the_count_of_looks_ends_it() {
    let slept = Cell::new(0);
    let ended = wait_by_the_clock(SECOND, 50, || 0, || false, || slept.set(slept.get() + 1));
    assert!(!ended);
    assert_eq!(slept.get(), 50);
}

#[test]
fn a_time_that_is_added_to_the_end_of_the_clock_is_not_a_wrap_to_the_start_of_it() {
    // The clock reads a little under what a number holds and the time given is more than there is left: the end is the end of the clock, and not a small number that
    // the first look finds passed.
    let clock = Moves::new(MILLISECOND);
    clock.at.set(u64::MAX - 5 * MILLISECOND);
    let ended = wait_by_the_clock(u64::MAX, 3, || clock.now(), || false, || clock.sleep());
    assert!(!ended);
    assert_eq!(clock.slept.get(), 3, "the three looks that were allowed were all slept through: the time was not found to be over at the first");
}

#[cfg(unix)]
#[test]
fn the_monotonic_clock_does_not_go_back_and_counts_at_least_the_time_that_was_slept() {
    let before = super::monotonic_nanos();
    std::thread::sleep(std::time::Duration::from_millis(20));
    let after = super::monotonic_nanos();
    assert!(after >= before + 20 * MILLISECOND, "{before} then {after}");
}
