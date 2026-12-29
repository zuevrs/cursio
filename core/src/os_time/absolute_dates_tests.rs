//! The day of a change of the clock that Windows writes as a date (a `SYSTEMTIME` with a year in it) and not as the `week`th `weekday` of a month:
//! the zone of Morocco is the one that has it, as its days follow the calendar of Ramadan and are not the same every year. It is told as the week and the
//! weekday that the date is, which is what the rule that `zone::Zone::posix` reads says a day by.

use super::{Change, ClockRule, posix_rule, weekday_and_week};
use crate::zone::{DAY, Zone, days_from_civil};

#[test]
fn a_day_that_is_written_as_a_date_is_the_weekday_and_the_week_of_the_month_that_it_is() {
    // 2026-03-22 is the fourth Sunday of March and 2026-03-29 the fifth (the last one), 2026-10-25 the fourth of October, 2026-02-15 the third of February,
    // 2026-12-31 the fifth Thursday of December, 2027-01-01 the first Friday of January and 2024-02-29 the fifth Thursday of February. What Windows had in
    // the weekday of such a date (here a Saturday, 6) is not read.
    for (year, month, day, weekday, week) in
        [(2026, 3, 22, 0, 4), (2026, 3, 29, 0, 5), (2026, 10, 25, 0, 4), (2026, 2, 15, 0, 3), (2026, 12, 31, 4, 5), (2027, 1, 1, 5, 1), (2024, 2, 29, 4, 5)]
    {
        assert_eq!(weekday_and_week(year, month, 6, day), (weekday, week), "{year}-{month}-{day}");
    }
}

#[test]
fn a_day_that_has_no_year_is_the_week_and_the_weekday_that_it_says() {
    assert_eq!(weekday_and_week(0, 3, 0, 5), (0, 5), "the last Sunday of March");
    assert_eq!(weekday_and_week(0, 11, 6, 2), (6, 2), "the second Saturday of November");
}

#[test]
fn a_zone_whose_changes_are_dates_of_this_year_has_its_clock_from_them() {
    let day = |year, month, day, hour| {
        let (weekday, week) = weekday_and_week(year, month, 0, day);
        Change { month, weekday, week, hour, ..Change::default() }
    };
    // The clock is an hour ahead of UTC all year but for the month of Ramadan, when it is UTC (Windows says it as an hour of summer time that is below zero).
    let rule = ClockRule { bias: -60, standard_bias: 0, daylight_bias: 60, daylight_date: day(2026, 2, 15, 3), standard_date: day(2026, 3, 22, 2) };
    let text = posix_rule(&rule);
    assert_eq!(text, "STD-1:00DST0:00,M2.3.0/3:00:00,M3.4.0/2:00:00");
    let zone = Zone::posix(&text).unwrap();
    let at = |month: i64, day: i64, hour: i64| days_from_civil(2026, month, day) * DAY + hour * 3600;
    assert_eq!(zone.offset_at(at(1, 10, 12)), 3600, "before Ramadan");
    assert_eq!(zone.offset_at(at(2, 15, 2) - 1), 3600, "a second before the clock is put back");
    assert_eq!(zone.offset_at(at(2, 15, 2)), 0, "from the Sunday that Ramadan begins");
    assert_eq!(zone.offset_at(at(3, 10, 12)), 0, "in Ramadan");
    assert_eq!(zone.offset_at(at(3, 22, 2)), 3600, "from the Sunday that it ends");
    assert_eq!(zone.offset_at(at(7, 1, 12)), 3600, "after Ramadan");
}
