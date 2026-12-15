//! How old a list of models is, from the time it was seen to the time it is asked at (`age_since`): a table of times, no clock is read. A time that is ahead of the clock
//! is the fault that these are about: it said `Duration::ZERO`, and a list of that kind stood as new until the clock reached it, which is never for a file that came from a computer far ahead.

use super::*;

#[test]
fn a_list_that_was_seen_after_now_is_as_old_as_a_week_unless_the_two_clocks_differ_by_a_hair() {
    let seen = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    let from_seen = |secs: i64| if secs >= 0 { seen + Duration::from_secs(secs.unsigned_abs()) } else { seen - Duration::from_secs(secs.unsigned_abs()) };
    let week = crate::models_probe::STALE_AFTER;
    let table = [
        (from_seen(0), Duration::ZERO, "seen this very second"),
        (from_seen(90), Duration::from_secs(90), "an ordinary age"),
        (from_seen(3 * 86_400), Duration::from_secs(3 * 86_400), "three days"),
        (from_seen(-3), Duration::ZERO, "three seconds ahead of the clock: two clocks that differ by a hair"),
        (from_seen(-5), Duration::ZERO, "five seconds ahead is still a hair"),
        (from_seen(-6), week, "six seconds ahead is no hair: there is no age to go by"),
        (from_seen(-3_600), week, "an hour ahead: the clock was put back"),
        (from_seen(-400 * 86_400), week, "more than a year ahead: the file came from a computer that runs ahead"),
        (UNIX_EPOCH, week, "a clock that has not been set since 1970"),
    ];
    for (now, age, what) in table {
        assert_eq!(age_since(now, seen), age, "{what}");
    }
}
