//! A time in the past for a test that wants "this was a long time ago" (b3026).
//!
//! An `Instant` is no date. On Windows it counts from a point that the system chooses (the performance counter, which has begun at the start of the machine), so
//! `Instant::now() - Duration::from_secs(3600)` is an overflow, and a panic, on a PC whose counter has not run for an hour yet: a test that wrote that line fails in
//! the first hour after a start and passes for the rest of the day. On a Unix the clock is a signed count that starts long before any start, so the same line
//! never panics there, and a test that only runs on a Unix cannot show the fault.
//!
//! `ago` asks the clock with `checked_sub` and, where the clock cannot name a time so far back, gives the OLDEST time that it can name. The test then has as much
//! of the age as the clock has: all of it, unless the counter has not run for `age` yet.

use std::time::{Duration, Instant};

/// The furthest back that `reach` looks, which is more than any machine has run.
const FURTHEST: Duration = Duration::from_secs(1 << 40);

/// The time that was `age` ago, or the oldest time that the clock can name where it has not run for `age` yet.
pub fn ago(age: Duration) -> Instant {
    let now = Instant::now();
    now.checked_sub(age).unwrap_or_else(|| ago_from(now, age, reach(now)))
}

/// `now` less `age`, or less `reach` where that is all the clock has behind it.
fn ago_from(now: Instant, age: Duration, reach: Duration) -> Instant {
    now.checked_sub(age.min(reach)).unwrap_or(now)
}

/// How far back from `now` the clock can name a time, to the nanosecond: an `Instant` cannot be asked, so it is found by halving between what can be named and what
/// cannot.
fn reach(now: Instant) -> Duration {
    if now.checked_sub(FURTHEST).is_some() {
        return FURTHEST;
    }
    let (mut within, mut beyond) = (Duration::ZERO, FURTHEST);
    while beyond - within > Duration::from_nanos(1) {
        let middle = within + (beyond - within) / 2;
        if now.checked_sub(middle).is_some() {
            within = middle;
        } else {
            beyond = middle;
        }
    }
    within
}

#[cfg(test)]
mod tests {
    use super::*;

    const A_MINUTE: Duration = Duration::from_secs(60);

    #[test]
    fn a_time_further_back_than_the_clock_goes_is_the_oldest_that_it_names_and_no_panic() {
        // A century is more than any clock has run. Where the clock has begun near the start of the machine (Windows, soon after a start) `Instant::now() - century` is an
        // overflow; a clock that goes back further than that names it as it is, and there this test only shows that the answer is a time that is not in the future.
        let century = Duration::from_secs(100 * 365 * 24 * 3600);
        let then = ago(century);
        assert!(then <= Instant::now(), "a time in the past is not in the future");
        assert!(then <= ago(A_MINUTE), "the older of two times that were asked for is not the newer");
        if Instant::now().checked_sub(century).is_none() {
            assert!(then.checked_sub(Duration::from_millis(1)).is_none(), "it is the oldest time that the clock names, not one that is a little newer");
        }
    }

    #[test]
    fn a_time_that_the_clock_can_name_is_named_as_it_was_asked_for() {
        let before = Instant::now();
        let then = ago(A_MINUTE);
        // A PC whose clock has not run for a minute has no minute behind it to name; any other has it, to the hair.
        if before.checked_sub(A_MINUTE).is_some() {
            assert!(then.elapsed() >= A_MINUTE, "{:?}", then.elapsed());
            assert!(then.elapsed() < A_MINUTE + crate::testkit::slack_for(Duration::from_secs(30)), "{:?}", then.elapsed());
        }
    }

    #[test]
    fn a_clock_that_has_run_for_less_than_the_age_gives_what_it_has_and_does_not_panic() {
        // The clock of a machine that was started a minute and a half ago, whatever the machine that runs the test has behind it (b3026).
        let now = Instant::now();
        let (age, reach) = (Duration::from_secs(3600), Duration::from_secs(90));
        let then = ago_from(now, age, reach);
        if now.checked_sub(reach).is_some() {
            assert_eq!(now.duration_since(then), reach, "the clock has 90 s behind it, and an hour was asked for");
        }
        // A clock that has run for longer than the age gives the age.
        let then = ago_from(now, A_MINUTE, Duration::from_secs(3600));
        if now.checked_sub(A_MINUTE).is_some() {
            assert_eq!(now.duration_since(then), A_MINUTE);
        }
    }

    #[test]
    fn the_reach_of_the_clock_is_the_furthest_back_that_it_names() {
        let now = Instant::now();
        let reach = reach(now);
        assert!(now.checked_sub(reach).is_some(), "the reach is a time that the clock names");
        if reach < FURTHEST {
            assert!(now.checked_sub(reach + Duration::from_millis(1)).is_none(), "and a millisecond more is not");
        }
    }
}
