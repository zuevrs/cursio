//! The pin of `wall_now()` that a window test takes (b671): the day, the time of day and the age that a test reads are those of an instant that the test
//! chooses, and not of the hour that it happens to be run in. The window tests that read the day (`chat_ui::window_tests::day_line`, `message_time`,
//! `replay_times`) hold a pin through `widgets::step_clock_in_test()`, which is a GUI module; these tests are here because this file is built in the
//! headless shape too, where the pin's functions would otherwise have no user and the Linux job of the CI (`clippy --all-targets --no-default-features`)
//! would call them dead code.

use super::*;

/// The local time of day of an instant, in seconds since the local midnight, and the local day (days since 1970-01-01), by the offset that the place
/// had at that instant: what the window's `when::local_secs` does.
fn local_of(at: SystemTime) -> (u64, u64) {
    let secs = at.duration_since(UNIX_EPOCH).expect("after 1970").as_secs() as i64 + utc_offset(at);
    ((secs.rem_euclid(86_400)) as u64, (secs.div_euclid(86_400)) as u64)
}

/// 2026-10-14 as a count of days since 1970-01-01 (1_791_936_000 s of UTC midnight, 86_400 s a day).
const FIXED_DAY: u64 = 20_740;

#[test]
fn a_pin_is_what_wall_now_says_until_it_is_dropped_and_then_the_clock_is_the_one_it_was() {
    let before = wall_now();
    let long_ago = UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    {
        let _pin = pin_wall_in_test(long_ago);
        assert_eq!(wall_now(), long_ago, "the pin is the clock");
        assert_eq!(wall_now(), long_ago, "and it does not move by itself: a test that reads it twice reads one instant");
    }
    let drift = wall_now().duration_since(before).unwrap_or_else(|error| error.duration());
    assert!(drift < crate::testkit::slack_for(Duration::from_secs(5)), "after the pin the clock is the one it was before: {drift:?} away from it");
}

#[test]
fn a_pin_taken_inside_another_gives_back_the_first_when_it_is_dropped_also_by_a_panic() {
    let (first, second) = (UNIX_EPOCH + Duration::from_secs(1_000_000_000), UNIX_EPOCH + Duration::from_secs(1_500_000_000));
    let _outer = pin_wall_in_test(first);
    {
        let _inner = pin_wall_in_test(second);
        assert_eq!(wall_now(), second);
    }
    assert_eq!(wall_now(), first, "the outer pin is back");
    let caught = std::panic::catch_unwind(|| {
        let _inner = pin_wall_in_test(second);
        assert_eq!(wall_now(), second);
        panic!("a test that fails while it holds a pin");
    });
    assert!(caught.is_err());
    assert_eq!(wall_now(), first, "a panic drops the pin too: the next test on this thread finds the clock it would have found");
}

#[test]
fn a_pin_is_of_the_thread_that_took_it_and_of_no_other() {
    let pinned = UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    let _pin = pin_wall_in_test(pinned);
    let there = std::thread::spawn(wall_now).join().expect("the thread ends");
    assert_ne!(there, pinned, "another thread of the same process (another test) reads the system's clock");
    assert_eq!(wall_now(), pinned);
}

#[test]
fn the_noon_that_window_tests_start_at_reads_twelve_o_clock_on_the_fixed_day_wherever_the_mac_is() {
    let noon = test_noon();
    let (time_of_day, day) = local_of(noon);
    assert_eq!(time_of_day, 12 * 3_600, "twelve o'clock by the clock of this place");
    assert_eq!(day, FIXED_DAY, "on 2026-10-14");
    // A Thread of a few hours stays in that day and one of a day and a half does not: the two halves of the rule that the day line tests hold.
    assert_eq!(local_of(noon + Duration::from_secs(5 * 3_600)).1, FIXED_DAY, "five hours later is still the day");
    assert_eq!(local_of(noon + Duration::from_secs(25 * 3_600)).1, FIXED_DAY + 1, "and 25 hours later is the next one");
}
