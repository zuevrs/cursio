//! The arithmetic of the circuit breaker that stands in front of every plugin: how long a plugin that failed waits before it is started again, and when it is not
//! started again at all. A plugin that is a program (`Engine::fail_plugin`) and a plugin that is Luau code in the window (`luau_host::runner`) are both held to this
//! one function, so that "the same breaker" is a fact of the code and not a promise made in two places.

use std::time::{Duration, Instant};

use super::Budgets;

/// What a failure comes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Start the plugin again after this long.
    Restart(Duration),
    /// Do not start it again until it is turned off and on, or the plugins are loaded again.
    Trip,
}

/// Writes a failure at `now` into `times`, the instants of the failures that still count, and says what it comes to: the first failure within `failure_window` waits
/// `backoff_first`, the second `backoff_second`, and the `max_failures`th (the third, unless a test shortens it) trips the breaker. A failure that is `permanent` trips
/// it at once (what a restart cannot mend: the program is not there, the code does not load); it is counted all the same.
pub fn strike(times: &mut Vec<Instant>, budgets: &Budgets, now: Instant, permanent: bool) -> Verdict {
    times.retain(|then| now.saturating_duration_since(*then) <= budgets.failure_window);
    times.push(now);
    let count = times.len() as u32;
    if permanent || count >= budgets.max_failures {
        Verdict::Trip
    } else if count == 1 {
        Verdict::Restart(budgets.backoff_first)
    } else {
        Verdict::Restart(budgets.backoff_second)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn the_first_failure_waits_a_second_the_second_two_and_the_third_in_a_minute_trips() {
        let (budgets, start) = (Budgets::default(), Instant::now());
        let mut times = Vec::new();
        assert_eq!(strike(&mut times, &budgets, start, false), Verdict::Restart(SECOND));
        assert_eq!(strike(&mut times, &budgets, start + 10 * SECOND, false), Verdict::Restart(2 * SECOND));
        assert_eq!(strike(&mut times, &budgets, start + 20 * SECOND, false), Verdict::Trip);
        assert_eq!(times.len(), 3);
    }

    #[test]
    fn a_failure_that_is_older_than_the_window_is_forgotten() {
        let (budgets, start) = (Budgets::default(), Instant::now());
        let mut times = Vec::new();
        strike(&mut times, &budgets, start, false);
        strike(&mut times, &budgets, start + 10 * SECOND, false);
        // The first is 61 seconds old by now and the second 51: only the second still counts, so this is the second failure again.
        assert_eq!(strike(&mut times, &budgets, start + 61 * SECOND, false), Verdict::Restart(2 * SECOND));
        assert_eq!(times.len(), 2);
        // Exactly a window old still counts: the rule keeps what is not older than the window.
        let mut edge = Vec::new();
        strike(&mut edge, &budgets, start, false);
        assert_eq!(strike(&mut edge, &budgets, start + budgets.failure_window, false), Verdict::Restart(2 * SECOND));
        assert_eq!(edge.len(), 2);
    }

    #[test]
    fn a_failure_that_cannot_be_mended_trips_at_once_and_is_counted() {
        let (budgets, start) = (Budgets::default(), Instant::now());
        let mut times = Vec::new();
        assert_eq!(strike(&mut times, &budgets, start, true), Verdict::Trip);
        assert_eq!(times, [start]);
    }

    #[test]
    fn the_waits_and_the_count_are_the_budgets_and_not_numbers_of_this_function() {
        let budgets = Budgets { max_failures: 4, backoff_first: Duration::from_millis(30), backoff_second: Duration::from_millis(70), ..Budgets::default() };
        let start = Instant::now();
        let mut times = Vec::new();
        let verdicts: Vec<Verdict> = (0..4).map(|n| strike(&mut times, &budgets, start + Duration::from_millis(n), false)).collect();
        assert_eq!(
            verdicts,
            [Verdict::Restart(Duration::from_millis(30)), Verdict::Restart(Duration::from_millis(70)), Verdict::Restart(Duration::from_millis(70)), Verdict::Trip]
        );
    }
}
