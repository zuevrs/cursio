//! The pace of the replies to the probe, with times that the tests make up: no test sleeps and none reads a clock.

use super::pace::*;
use std::time::{Duration, Instant};

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

#[test]
fn a_pane_answers_four_probes_at_once_and_then_four_in_a_second() {
    let start = Instant::now();
    let mut asked = Asked::default();
    let first: Vec<bool> = (0..6).map(|_| asked.allow(start)).collect();
    assert_eq!(first, [true, true, true, true, false, false], "the first four are answered and the rest are not");
    assert!(!asked.allow(start + ms(100)), "a quarter of a second has not passed");
    assert!(asked.allow(start + ms(250)), "one comes back every quarter of a second");
    assert!(!asked.allow(start + ms(251)));
    // A program that stopped asking for a long time has the four again, and no more than four.
    let later = start + Duration::from_secs(60);
    let burst: Vec<bool> = (0..6).map(|_| asked.allow(later)).collect();
    assert_eq!(burst, [true, true, true, true, false, false]);
}

#[test]
fn a_program_that_asks_in_a_loop_for_ten_seconds_is_answered_about_forty_times_and_four_besides() {
    let start = Instant::now();
    let mut asked = Asked::default();
    // One probe every millisecond, ten thousand of them: a loop at the speed of the pty.
    let answered = (0..10_000u64).filter(|n| asked.allow(start + ms(*n))).count();
    assert!((43..=45).contains(&answered), "{answered} replies in ten seconds: four at once and four a second after");
    // And a million in one instant is four.
    let mut asked = Asked::default();
    assert_eq!((0..1_000_000).filter(|_| asked.allow(start)).count(), 4);
}

#[test]
fn a_clock_that_goes_back_gives_nothing_and_breaks_nothing() {
    let start = Instant::now() + Duration::from_secs(10);
    let mut asked = Asked::default();
    for _ in 0..4 {
        assert!(asked.allow(start));
    }
    assert!(!asked.allow(start - Duration::from_secs(5)), "an earlier time is no time passed");
}
