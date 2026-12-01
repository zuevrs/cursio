//! A day field of a cron line that BEGINS with a star (`*`, or `*/2`, which names every second day) is a star to cron, and the line then runs on the days that are in BOTH day fields:
//! `0 9 */2 * fri` is the Fridays that are odd days of the month, and `0 9 */2 * *` is the odd days. Only when neither field begins with a star is a day that is in EITHER of them
//! a day of the line (`0 9 1,15 * fri`: the 1st, the 15th and every Friday). Vixie cron says it so (`entry.c` marks a day field by its first character, and `cron.c` asks for both
//! masks when either mark is set), and the cron of every system has followed it. The step of such a field used to be read by nobody: `*/2` was a plain star.

use super::*;
use crate::zone::{DAY, days_from_civil};

/// An instant on the clock of UTC, in 2026.
fn at(month: i64, day: i64, hour: i64, minute: i64) -> Unix {
    days_from_civil(2026, month, day) * DAY + hour * 3600 + minute * 60
}

/// The month and the day of the next `count` runs of a line after `from`; each of them is at 09:00.
fn days_of(line: &str, from: Unix, count: usize) -> Vec<(i64, i64)> {
    let spec = Spec::parse(line).unwrap_or_else(|error| panic!("{line}: {error}"));
    upcoming(&spec, from, &Zone::utc(), count)
        .into_iter()
        .map(|run| {
            assert_eq!(run.rem_euclid(DAY), 9 * 3600, "{line}: a run at 09:00");
            let (_, month, day) = civil_from_days(run.div_euclid(DAY));
            (month, day)
        })
        .collect()
}

#[test]
fn a_star_with_a_step_in_the_day_of_the_month_is_the_days_of_the_step_and_not_every_day() {
    // 2026-10-13 is a Tuesday. The odd days of the month, which run on the 31st and on the 1st that follows it.
    assert_eq!(days_of("0 9 */2 * *", at(10, 13, 9, 0), 3), [(10, 15), (10, 17), (10, 19)]);
    assert_eq!(days_of("0 9 */2 * *", at(10, 29, 9, 0), 3), [(10, 31), (11, 1), (11, 3)]);
    assert_eq!(days_of("0 9 */2 * *", at(10, 31, 9, 0), 2), [(11, 1), (11, 3)]);
    // The first, and a step that steps out of the month at once.
    assert_eq!(days_of("0 9 */15 * *", at(10, 2, 0, 0), 3), [(10, 16), (10, 31), (11, 1)]);
}

#[test]
fn a_star_with_a_step_in_the_day_of_the_week_is_the_days_of_the_step_and_not_every_day() {
    // Sunday, Tuesday, Thursday and Saturday: 0, 2, 4 and 6.
    assert_eq!(days_of("0 9 * * */2", at(10, 13, 9, 0), 4), [(10, 15), (10, 17), (10, 18), (10, 20)]);
}

#[test]
fn a_day_of_the_month_with_a_star_and_a_step_and_a_day_of_the_week_are_both_asked_for_a_day() {
    // The Fridays that are odd days: not every Friday (the 16th is one) and not every odd day.
    assert_eq!(days_of("0 9 */2 * fri", at(10, 13, 9, 0), 5), [(10, 23), (11, 13), (11, 27), (12, 11), (12, 25)]);
    // Both with a step: the odd days that are a Sunday, a Tuesday, a Thursday or a Saturday.
    assert_eq!(
        days_of("0 9 */2 * */2", at(10, 13, 9, 0), 8),
        [(10, 15), (10, 17), (10, 25), (10, 27), (10, 29), (10, 31), (11, 1), (11, 3)]
    );
}

#[test]
fn a_date_that_comes_round_less_than_once_in_eight_years_is_found_and_is_not_taken_for_one_that_never_comes() {
    let zone = Zone::utc();
    let nine = |year, month, day| days_from_civil(year, month, day) * DAY + 9 * 3600;
    // The 1st of February that is a Friday: 2030, 2036, 2041, 2047 and then 2058. After the one of 2047 the next is eleven years off, which a search that stopped at eight years never reached: the
    // line was kept, never ran again and said nothing (b4607).
    let friday = Spec::parse("0 9 */31 2 fri").unwrap();
    assert_eq!(upcoming(&friday, nine(2036, 2, 1), &zone, 3), [nine(2041, 2, 1), nine(2047, 2, 1), nine(2058, 2, 1)], "each run is found from the one before it, the eleven years too");
    // The 29th of February that is a Sunday (a step of seven names Sunday alone): 2032 and 2060, twenty-eight years apart.
    let sunday = Spec::parse("0 9 29 2 */7").unwrap();
    assert_eq!(upcoming(&sunday, nine(2032, 2, 29), &zone, 1), [nine(2060, 2, 29)], "twenty-eight years on is a run and not none");
}

#[test]
fn a_day_of_the_month_and_a_day_of_the_week_that_neither_begins_with_a_star_are_either() {
    // The 1st, the 15th and every Friday.
    assert_eq!(
        days_of("0 9 1,15 * fri", at(10, 13, 9, 0), 6),
        [(10, 15), (10, 16), (10, 23), (10, 30), (11, 1), (11, 6)]
    );
    // A range with a step does not begin with a star, whatever the step names: the odd days and every Friday.
    assert_eq!(
        days_of("0 9 1-31/2 * fri", at(10, 13, 9, 0), 7),
        [(10, 15), (10, 16), (10, 17), (10, 19), (10, 21), (10, 23), (10, 25)]
    );
}

#[test]
fn a_plain_star_still_leaves_the_day_to_the_other_field() {
    assert_eq!(days_of("0 9 * * fri", at(10, 13, 9, 0), 4), [(10, 16), (10, 23), (10, 30), (11, 6)]);
    assert_eq!(days_of("0 9 13 * *", at(10, 13, 9, 0), 3), [(11, 13), (12, 13), (1, 13)]);
    assert_eq!(days_of("0 9 * * *", at(10, 13, 9, 0), 3), [(10, 14), (10, 15), (10, 16)]);
}
