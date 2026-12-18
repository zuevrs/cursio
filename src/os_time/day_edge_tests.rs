//! The offset of a clock of Windows at the edges of a day. `utc_offset` reads the date and the time of day that the C runtime says the wall clock has at a moment and takes the
//! moment away (`wall_less_instant`), so what can go wrong is the calendar between the two: a wall that reads the day before or after the day of UTC, a leap day, a century that
//! 400 does not divide, a clock that is a part of an hour off, an hour that the clock reads twice, and a moment that the runtime cannot place.
//!
//! Every row is made up: an instant, what a wall clock reads at it, and how far that clock is ahead of UTC. The rows were worked out on another calendar than the program's (the one
//! that Python has), and the sweeps count the days one by one instead of asking `days_from_civil`, so a fault of that function shows in both. Nothing here asks the clock or the
//! zone of this computer but the tests that say so (`#[cfg(windows)]`), and those only read what Windows says.

use super::{Change, ClockRule, posix_rule, utc_offset, wall_less_instant, weekday_and_week};
use crate::zone::{DAY, Wall, Zone, days_from_civil};
use std::time::{Duration, UNIX_EPOCH};

/// A date: the year, the month and the day of the month.
type Date = (i64, i64, i64);
/// A time of day: the hour, the minute and the second.
type Clock = (i64, i64, i64);
/// An instant (seconds since 1970-01-01 00:00 UTC), the date and the time of day that a wall clock reads at it, and how many seconds that clock is ahead of UTC.
type Row = (i64, Date, Clock, i64);

fn each_row_gives_its_offset(rows: &[Row]) {
    for &(at, date, time, offset) in rows {
        assert_eq!(wall_less_instant(at, date, time), offset, "at {at} UTC a wall that reads {date:?} {time:?}");
    }
}

/// How many days a month has, by the rule that a year that 4 divides is a leap year unless 100 divides it and 400 does not: counted here and not asked of `zone::days_in_month`, so
/// that what the rows are checked against is not what the program checks itself with.
fn month_length(year: i64, month: i64) -> i64 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Every date from 1970-01-01 to `last`, one after the other: the place of a date in the list is its day number, found by counting and not by `days_from_civil`.
fn calendar(last: Date) -> Vec<Date> {
    let mut dates = vec![(1970, 1, 1)];
    let (mut year, mut month, mut day) = (1970, 1, 1);
    while (year, month, day) != last {
        day += 1;
        if day > month_length(year, month) {
            (month, day) = (month + 1, 1);
        }
        if month > 12 {
            (year, month) = (year + 1, 1);
        }
        dates.push((year, month, day));
    }
    dates
}

/// What a wall clock that is `offset` seconds ahead of UTC reads at the instant `at`, by the calendar above: the date and the time of day.
fn read_by(dates: &[Date], at: i64, offset: i64) -> (Date, Clock) {
    let wall = at + offset;
    let into_day = wall.rem_euclid(DAY);
    let day = usize::try_from(wall.div_euclid(DAY)).expect("a day after 1970");
    (dates[day], (into_day / 3600, into_day % 3600 / 60, into_day % 60))
}

#[test]
fn at_the_edges_of_the_day_of_utc_a_wall_that_is_ahead_or_behind_reads_another_day_and_gives_its_own_offset() {
    each_row_gives_its_offset(&[
        (1_797_551_999, (2026, 12, 17), (23, 59, 59), 0), // 2026-12-17 23:59:59 UTC, the last second of the day, UTC
        (1_797_551_999, (2026, 12, 18), (2, 59, 59), 10_800), // 2026-12-17 23:59:59 UTC, the last second of the day, Moscow
        (1_797_551_999, (2026, 12, 17), (15, 59, 59), -28_800), // 2026-12-17 23:59:59 UTC, the last second of the day, Los Angeles, winter time
        (1_797_551_999, (2026, 12, 18), (8, 59, 59), 32_400), // 2026-12-17 23:59:59 UTC, the last second of the day, Tokyo
        (1_797_551_999, (2026, 12, 18), (13, 59, 59), 50_400), // 2026-12-17 23:59:59 UTC, the last second of the day, Kiritimati, the farthest ahead
        (1_797_551_999, (2026, 12, 17), (11, 59, 59), -43_200), // 2026-12-17 23:59:59 UTC, the last second of the day, Baker Island, the farthest behind
        (1_797_552_000, (2026, 12, 18), (0, 0, 0), 0), // 2026-12-18 00:00:00 UTC, the first second of the next, UTC
        (1_797_552_000, (2026, 12, 18), (3, 0, 0), 10_800), // 2026-12-18 00:00:00 UTC, the first second of the next, Moscow
        (1_797_552_000, (2026, 12, 17), (16, 0, 0), -28_800), // 2026-12-18 00:00:00 UTC, the first second of the next, Los Angeles, winter time
        (1_797_552_000, (2026, 12, 18), (9, 0, 0), 32_400), // 2026-12-18 00:00:00 UTC, the first second of the next, Tokyo
        (1_797_552_000, (2026, 12, 18), (14, 0, 0), 50_400), // 2026-12-18 00:00:00 UTC, the first second of the next, Kiritimati, the farthest ahead
        (1_797_552_000, (2026, 12, 17), (12, 0, 0), -43_200), // 2026-12-18 00:00:00 UTC, the first second of the next, Baker Island, the farthest behind
        (1_796_083_199, (2026, 12, 1), (8, 59, 59), 32_400), // 2026-11-30 23:59:59 UTC, the last second of November, Tokyo
        (1_796_083_199, (2026, 11, 30), (15, 59, 59), -28_800), // 2026-11-30 23:59:59 UTC, the last second of November, Los Angeles, winter time
        (1_796_083_200, (2026, 12, 1), (9, 0, 0), 32_400), // 2026-12-01 00:00:00 UTC, the first second of December, Tokyo
        (1_796_083_200, (2026, 11, 30), (16, 0, 0), -28_800), // 2026-12-01 00:00:00 UTC, the first second of December, Los Angeles, winter time
        (1_798_761_599, (2026, 12, 31), (23, 59, 59), 0), // 2026-12-31 23:59:59 UTC, the last second of 2026, UTC
        (1_798_761_599, (2027, 1, 1), (2, 59, 59), 10_800), // 2026-12-31 23:59:59 UTC, the last second of 2026, Moscow
        (1_798_761_599, (2027, 1, 1), (13, 59, 59), 50_400), // 2026-12-31 23:59:59 UTC, the last second of 2026, Kiritimati, the farthest ahead
        (1_798_761_599, (2026, 12, 31), (18, 59, 59), -18_000), // 2026-12-31 23:59:59 UTC, the last second of 2026, New York, winter time
        (1_798_761_599, (2026, 12, 31), (11, 59, 59), -43_200), // 2026-12-31 23:59:59 UTC, the last second of 2026, Baker Island, the farthest behind
        (1_798_761_600, (2027, 1, 1), (0, 0, 0), 0), // 2027-01-01 00:00:00 UTC, the first second of 2027, UTC
        (1_798_761_600, (2027, 1, 1), (3, 0, 0), 10_800), // 2027-01-01 00:00:00 UTC, the first second of 2027, Moscow
        (1_798_761_600, (2027, 1, 1), (14, 0, 0), 50_400), // 2027-01-01 00:00:00 UTC, the first second of 2027, Kiritimati, the farthest ahead
        (1_798_761_600, (2026, 12, 31), (19, 0, 0), -18_000), // 2027-01-01 00:00:00 UTC, the first second of 2027, New York, winter time
        (1_798_761_600, (2026, 12, 31), (12, 0, 0), -43_200), // 2027-01-01 00:00:00 UTC, the first second of 2027, Baker Island, the farthest behind
    ]);
}

#[test]
fn a_leap_day_and_a_century_that_has_none_are_counted_as_the_calendar_counts_them() {
    each_row_gives_its_offset(&[
        (951_782_399, (2000, 2, 29), (2, 59, 59), 10_800), // 2000-02-28 23:59:59 UTC, Moscow: 2000 is a leap year, a century that 400 divides, so the 29th is next
        (951_868_799, (2000, 3, 1), (2, 59, 59), 10_800), // 2000-02-29 23:59:59 UTC, Moscow: and the day after the leap day is the 1st of March
        (951_868_800, (2000, 2, 29), (16, 0, 0), -28_800), // 2000-03-01 00:00:00 UTC, Los Angeles: the day before the 1st of March 2000 is the leap day
        (4_107_531_600, (2100, 3, 1), (0, 0, 0), 10_800), // 2100-02-28 21:00:00 UTC, Moscow: 2100 is no leap year, a century that 400 does not divide: this is the midnight of the 1st of March
        (4_107_542_399, (2100, 3, 1), (2, 59, 59), 10_800), // 2100-02-28 23:59:59 UTC, Moscow: so the 28th is followed by the 1st of March
        (4_107_542_400, (2100, 2, 28), (16, 0, 0), -28_800), // 2100-03-01 00:00:00 UTC, Los Angeles: the day before the 1st of March 2100 is the 28th of February
        (1_709_164_800, (2024, 2, 28), (19, 0, 0), -18_000), // 2024-02-29 00:00:00 UTC, New York: the 28th of February of a year that 4 divides
        (1_709_251_199, (2024, 3, 1), (13, 59, 59), 50_400), // 2024-02-29 23:59:59 UTC, Kiritimati: the 1st of March of the same year
        (1_772_323_199, (2026, 3, 1), (2, 59, 59), 10_800), // 2026-02-28 23:59:59 UTC, Moscow: a year that 4 does not divide has no 29th
        (946_684_799, (2000, 1, 1), (2, 59, 59), 10_800), // 1999-12-31 23:59:59 UTC, Moscow: the turn of the century and of the thousand years
        (946_684_800, (1999, 12, 31), (16, 0, 0), -28_800), // 2000-01-01 00:00:00 UTC, Los Angeles: the last day of the old century
        (4_102_444_799, (2100, 1, 1), (13, 59, 59), 50_400), // 2099-12-31 23:59:59 UTC, Kiritimati: the turn to 2100
        (4_102_444_800, (2099, 12, 31), (12, 0, 0), -43_200), // 2100-01-01 00:00:00 UTC, Baker Island: the last day of 2099
        (7_258_118_399, (2200, 1, 1), (2, 59, 59), 10_800), // 2199-12-31 23:59:59 UTC, Moscow: the turn to 2200
        (10_418_889_600, (2300, 2, 28), (19, 0, 0), -18_000), // 2300-03-01 00:00:00 UTC, New York: 2300 is no leap year either
        (13_569_465_599, (2400, 1, 1), (2, 59, 59), 10_800), // 2399-12-31 23:59:59 UTC, Moscow: the turn to 2400
        (13_574_563_199, (2400, 2, 29), (2, 59, 59), 10_800), // 2400-02-28 23:59:59 UTC, Moscow: 2400 is a leap year again, so the 29th is next
        (13_574_649_600, (2400, 2, 29), (16, 0, 0), -28_800), // 2400-03-01 00:00:00 UTC, Los Angeles: the day before the 1st of March 2400 is the 29th
        (32_503_679_999, (3000, 1, 1), (13, 59, 59), 50_400), // 2999-12-31 23:59:59 UTC, Kiritimati: the turn to the year 3000
        (32_508_777_599, (3000, 3, 1), (2, 59, 59), 10_800), // 3000-02-28 23:59:59 UTC, Moscow: 3000 is no leap year
        (32_508_777_600, (3000, 2, 28), (12, 0, 0), -43_200), // 3000-03-01 00:00:00 UTC, Baker Island: the day before the 1st of March 3000
        (32_535_215_999, (3001, 1, 1), (2, 59, 59), 10_800), // 3000-12-31 23:59:59 UTC, Moscow: the last second of the year 3000 is the next year on its wall
        (32_535_215_999, (3000, 12, 31), (15, 59, 59), -28_800), // 3000-12-31 23:59:59 UTC, Los Angeles: and it is the same day on that one
    ]);
}

#[test]
fn the_arithmetic_holds_before_1970_too_though_the_call_on_windows_is_never_asked_for_a_moment_so_early() {
    each_row_gives_its_offset(&[
        (-1, (1970, 1, 1), (2, 59, 59), 10_800), // 1969-12-31 23:59:59 UTC, Moscow: the last second before the epoch is the first day of 1970 on the wall
        (0, (1969, 12, 31), (16, 0, 0), -28_800), // 1970-01-01 00:00:00 UTC, Los Angeles: and the epoch itself is the day before
        (-2_203_891_201, (1900, 3, 1), (2, 59, 59), 10_800), // 1900-02-28 23:59:59 UTC, Moscow: 1900 is no leap year, a century that 400 does not divide
        (-2_203_891_200, (1900, 2, 28), (16, 0, 0), -28_800), // 1900-03-01 00:00:00 UTC, Los Angeles: the day before the 1st of March 1900
        (-11_670_955_200, (1600, 2, 29), (12, 0, 0), 0), // 1600-02-29 12:00:00 UTC, UTC: 1600 is a leap year
        (-11_670_912_000, (1600, 2, 29), (19, 0, 0), -18_000), // 1600-03-01 00:00:00 UTC, New York: and the day before the 1st of March 1600 is the 29th
    ]);
}

#[test]
fn a_clock_that_is_a_part_of_an_hour_off_turns_its_day_at_the_second_that_its_own_offset_says() {
    each_row_gives_its_offset(&[
        (1_797_532_200, (2026, 12, 18), (0, 0, 0), 19_800), // 2026-12-17 18:30:00 UTC, Kolkata, +5:30: the second that the wall turns to the date
        (1_797_532_199, (2026, 12, 17), (23, 59, 59), 19_800), // 2026-12-17 18:29:59 UTC, Kolkata, +5:30: the second before
        (1_797_531_300, (2026, 12, 18), (0, 0, 0), 20_700), // 2026-12-17 18:15:00 UTC, Kathmandu, +5:45: the second that the wall turns to the date
        (1_797_531_299, (2026, 12, 17), (23, 59, 59), 20_700), // 2026-12-17 18:14:59 UTC, Kathmandu, +5:45: the second before
        (1_797_520_500, (2026, 12, 18), (0, 0, 0), 31_500), // 2026-12-17 15:15:00 UTC, Eucla, +8:45: the second that the wall turns to the date
        (1_797_520_499, (2026, 12, 17), (23, 59, 59), 31_500), // 2026-12-17 15:14:59 UTC, Eucla, +8:45: the second before
        (1_797_502_500, (2026, 12, 18), (0, 0, 0), 49_500), // 2026-12-17 10:15:00 UTC, Chatham in summer time, +13:45: the second that the wall turns to the date
        (1_797_502_499, (2026, 12, 17), (23, 59, 59), 49_500), // 2026-12-17 10:14:59 UTC, Chatham in summer time, +13:45: the second before
        (1_781_694_900, (2026, 6, 18), (0, 0, 0), 45_900), // 2026-06-17 11:15:00 UTC, Chatham in winter time, +12:45: the second that the wall turns to the date
        (1_781_694_899, (2026, 6, 17), (23, 59, 59), 45_900), // 2026-06-17 11:14:59 UTC, Chatham in winter time, +12:45: the second before
        (1_797_512_400, (2026, 12, 18), (0, 0, 0), 39_600), // 2026-12-17 13:00:00 UTC, Lord Howe in summer time, +11:00: the second that the wall turns to the date
        (1_797_512_399, (2026, 12, 17), (23, 59, 59), 39_600), // 2026-12-17 12:59:59 UTC, Lord Howe in summer time, +11:00: the second before
        (1_781_703_000, (2026, 6, 18), (0, 0, 0), 37_800), // 2026-06-17 13:30:00 UTC, Lord Howe in winter time, +10:30: the second that the wall turns to the date
        (1_781_702_999, (2026, 6, 17), (23, 59, 59), 37_800), // 2026-06-17 13:29:59 UTC, Lord Howe in winter time, +10:30: the second before
        (1_797_564_600, (2026, 12, 18), (0, 0, 0), -12_600), // 2026-12-18 03:30:00 UTC, St John's in winter time, -3:30: the second that the wall turns to the date
        (1_797_564_599, (2026, 12, 17), (23, 59, 59), -12_600), // 2026-12-18 03:29:59 UTC, St John's in winter time, -3:30: the second before
        (1_781_749_800, (2026, 6, 18), (0, 0, 0), -9_000), // 2026-06-18 02:30:00 UTC, St John's in summer time, -2:30: the second that the wall turns to the date
        (1_781_749_799, (2026, 6, 17), (23, 59, 59), -9_000), // 2026-06-18 02:29:59 UTC, St John's in summer time, -2:30: the second before
        (1_797_586_200, (2026, 12, 18), (0, 0, 0), -34_200), // 2026-12-18 09:30:00 UTC, Marquesas, -9:30: the second that the wall turns to the date
        (1_797_586_199, (2026, 12, 17), (23, 59, 59), -34_200), // 2026-12-18 09:29:59 UTC, Marquesas, -9:30: the second before
        (1_797_535_800, (2026, 12, 18), (0, 0, 0), 16_200), // 2026-12-17 19:30:00 UTC, Kabul, +4:30: the second that the wall turns to the date
        (1_797_535_799, (2026, 12, 17), (23, 59, 59), 16_200), // 2026-12-17 19:29:59 UTC, Kabul, +4:30: the second before
        (1_797_539_400, (2026, 12, 18), (0, 0, 0), 12_600), // 2026-12-17 20:30:00 UTC, Tehran, +3:30: the second that the wall turns to the date
        (1_797_539_399, (2026, 12, 17), (23, 59, 59), 12_600), // 2026-12-17 20:29:59 UTC, Tehran, +3:30: the second before
        (1_797_528_600, (2026, 12, 18), (0, 0, 0), 23_400), // 2026-12-17 17:30:00 UTC, Yangon, +6:30: the second that the wall turns to the date
        (1_797_528_599, (2026, 12, 17), (23, 59, 59), 23_400), // 2026-12-17 17:29:59 UTC, Yangon, +6:30: the second before
        (1_797_517_800, (2026, 12, 18), (0, 0, 0), 34_200), // 2026-12-17 14:30:00 UTC, Darwin, +9:30: the second that the wall turns to the date
        (1_797_517_799, (2026, 12, 17), (23, 59, 59), 34_200), // 2026-12-17 14:29:59 UTC, Darwin, +9:30: the second before
        (1_797_552_000, (2026, 12, 18), (5, 30, 0), 19_800), // 2026-12-18 00:00:00 UTC, Kolkata: the first second of the day of UTC
        (1_797_551_999, (2026, 12, 18), (5, 29, 59), 19_800), // 2026-12-17 23:59:59 UTC, Kolkata: the last second of the day before
        (1_797_552_000, (2026, 12, 18), (5, 45, 0), 20_700), // 2026-12-18 00:00:00 UTC, Kathmandu: the first second of the day of UTC
        (1_797_551_999, (2026, 12, 18), (5, 44, 59), 20_700), // 2026-12-17 23:59:59 UTC, Kathmandu: the last second of the day before
        (1_797_552_000, (2026, 12, 17), (20, 30, 0), -12_600), // 2026-12-18 00:00:00 UTC, St John's: the first second of the day of UTC
        (1_797_551_999, (2026, 12, 17), (20, 29, 59), -12_600), // 2026-12-17 23:59:59 UTC, St John's: the last second of the day before
        (1_797_552_000, (2026, 12, 17), (14, 30, 0), -34_200), // 2026-12-18 00:00:00 UTC, Marquesas: the first second of the day of UTC
        (1_797_551_999, (2026, 12, 17), (14, 29, 59), -34_200), // 2026-12-17 23:59:59 UTC, Marquesas: the last second of the day before
    ]);
}

#[test]
fn an_ordinary_moment_in_the_middle_of_a_day_gives_the_offset_of_its_clock_as_it_always_did() {
    each_row_gives_its_offset(&[
        (0, (1970, 1, 1), (0, 0, 0), 0), // 1970-01-01 00:00:00 UTC, the epoch, on a clock that is UTC
        (1_000_000_000, (2001, 9, 9), (1, 46, 40), 0), // 2001-09-09 01:46:40 UTC, a billion seconds, on a clock that is UTC
        (1_700_000_000, (2023, 11, 15), (1, 13, 20), 10_800), // 2023-11-14 22:13:20 UTC, Moscow, a moment in the evening
        (1_782_907_200, (2026, 7, 1), (14, 0, 0), 7_200), // 2026-07-01 12:00:00 UTC, Berlin in summer time, at noon
        (1_768_478_400, (2026, 1, 15), (7, 0, 0), -18_000), // 2026-01-15 12:00:00 UTC, New York in winter time, at noon
        (2_000_000_000, (2033, 5, 18), (9, 3, 20), 19_800), // 2033-05-18 03:33:20 UTC, Kolkata, two billion seconds
        (1_781_537_445, (2026, 6, 15), (8, 30, 45), -25_200), // 2026-06-15 15:30:45 UTC, Los Angeles in summer time, in the afternoon
    ]);
}

#[test]
fn an_hour_that_the_clock_reads_twice_is_two_moments_with_two_offsets_and_the_reading_alone_does_not_say_which() {
    // The place, its rule, the date and the time of day that its wall reads twice, and the two moments with the offset that the clock has at each.
    for (place, rule, date, time, (first, early), (second, late)) in [
        ("Berlin", "CET-1CEST,M3.5.0,M10.5.0/3", (2026, 10, 25), (2, 30, 0), (1_792_888_200, 7_200), (1_792_891_800, 3_600)), // 2026-10-25 00:30:00 and 2026-10-25 01:30:00 UTC
        ("Berlin, at the edges of the hour", "CET-1CEST,M3.5.0,M10.5.0/3", (2026, 10, 25), (2, 0, 0), (1_792_886_400, 7_200), (1_792_890_000, 3_600)), // 2026-10-25 00:00:00 and 2026-10-25 01:00:00 UTC
        ("Berlin, in the last second of it", "CET-1CEST,M3.5.0,M10.5.0/3", (2026, 10, 25), (2, 59, 59), (1_792_889_999, 7_200), (1_792_893_599, 3_600)), // 2026-10-25 00:59:59 and 2026-10-25 01:59:59 UTC
        ("New York", "EST5EDT,M3.2.0,M11.1.0", (2026, 11, 1), (1, 30, 0), (1_793_511_000, -14_400), (1_793_514_600, -18_000)), // 2026-11-01 05:30:00 and 2026-11-01 06:30:00 UTC
        ("Lord Howe", "<+1030>-10:30<+11>-11,M10.1.0,M4.1.0", (2026, 4, 5), (1, 45, 0), (1_775_313_900, 39_600), (1_775_315_700, 37_800)), // 2026-04-04 14:45:00 and 2026-04-04 15:15:00 UTC
        ("Chatham", "<+1245>-12:45<+1345>,M9.5.0/2:45,M4.1.0/3:45", (2026, 4, 5), (3, 15, 0), (1_775_309_400, 49_500), (1_775_313_000, 45_900)), // 2026-04-04 13:30:00 and 2026-04-04 14:30:00 UTC
    ] {
        assert_ne!(first, second, "{place}");
        // The same date and the same time of day, and an offset that is each moment's own.
        assert_eq!(wall_less_instant(first, date, time), early, "{place}: the first time that the wall reads it");
        assert_eq!(wall_less_instant(second, date, time), late, "{place}: the second time");
        // The clock was put back by as much as the two moments are apart.
        assert_eq!(early - late, second - first, "{place}");
        // And a zone that is made from the rule agrees that this reading is two moments, which two, and what the clock is at each.
        let wall = days_from_civil(date.0, date.1, date.2) * DAY + time.0 * 3600 + time.1 * 60 + time.2;
        let zone = Zone::posix(rule).unwrap_or_else(|why| panic!("{place}: {why}"));
        assert_eq!(zone.resolve(wall), Wall::Twice(first, second), "{place}");
        assert_eq!((zone.offset_at(first), zone.offset_at(second)), (early, late), "{place}");
    }
}

#[test]
fn an_hour_that_the_clock_skips_is_read_by_no_wall_and_the_two_moments_around_it_have_the_two_offsets() {
    each_row_gives_its_offset(&[
        (1_774_745_999, (2026, 3, 29), (1, 59, 59), 3_600), // 2026-03-29 00:59:59 UTC, Berlin: the last second of 01:xx, before the clock jumps
        (1_774_746_000, (2026, 3, 29), (3, 0, 0), 7_200), // 2026-03-29 01:00:00 UTC, Berlin: the first second after the jump, which reads 03:00:00
        (1_772_953_199, (2026, 3, 8), (1, 59, 59), -18_000), // 2026-03-08 06:59:59 UTC, New York: the last second of 01:xx, before the clock jumps
        (1_772_953_200, (2026, 3, 8), (3, 0, 0), -14_400), // 2026-03-08 07:00:00 UTC, New York: the first second after the jump, which reads 03:00:00
    ]);
    // 02:30 of the last Sunday of March is a time that Berlin never reads: the moment at which its wall jumps over it is 01:00 UTC.
    let berlin = Zone::posix("CET-1CEST,M3.5.0,M10.5.0/3").expect("a rule that zone.rs reads");
    let wall = days_from_civil(2026, 3, 29) * DAY + 2 * 3600 + 30 * 60;
    assert_eq!(berlin.resolve(wall), Wall::Skipped(1_774_746_000));
}

/// The offsets of the walls that the sweeps ask: a day behind and a day ahead of the day of UTC at the farthest, whole hours and parts of an hour.
const OFFSETS: [i64; 12] = [-43_200, -34_200, -12_600, -3_600, 0, 3_600, 10_800, 19_800, 20_700, 31_500, 45_900, 50_400];

#[test]
fn every_edge_of_every_day_from_1970_to_3001_reads_as_the_calendar_counts_it_on_a_wall_at_any_offset() {
    let dates = calendar((3001, 2, 1));
    // The day number of each date is its place in the list, and `days_from_civil` has to give it back for every one: the leap days and the centuries are among them.
    for (day, &(year, month, date)) in dates.iter().enumerate() {
        assert_eq!(days_from_civil(year, month, date), day as i64, "{year}-{month}-{date}");
    }
    for day in 2..dates.len() as i64 - 2 {
        for offset in OFFSETS {
            // The two edges of the day of UTC, and the two of the day on the wall of that clock.
            for at in [day * DAY, day * DAY - 1, day * DAY - offset, day * DAY - offset - 1] {
                let (date, time) = read_by(&dates, at, offset);
                assert_eq!(wall_less_instant(at, date, time), offset, "at {at} UTC a wall {offset} seconds ahead reads {date:?} {time:?}");
            }
        }
    }
}

#[test]
fn a_clock_that_changes_with_the_season_is_read_with_the_offset_that_it_has_at_each_moment_also_in_the_second_of_a_change() {
    let dates = calendar((2028, 1, 31));
    let (from, to) = (days_from_civil(2026, 1, 1) * DAY, days_from_civil(2028, 1, 1) * DAY);
    // The place, its rule, and how many times the clock changes in the two years: the sweep has to meet each change, and a place with none is an ordinary clock.
    for (place, rule, changes) in [
        ("Berlin", "CET-1CEST,M3.5.0,M10.5.0/3", 4),
        ("New York", "EST5EDT,M3.2.0,M11.1.0", 4),
        ("Sydney", "AEST-10AEDT,M10.1.0,M4.1.0/3", 4),
        ("Lord Howe", "<+1030>-10:30<+11>-11,M10.1.0,M4.1.0", 4),
        ("Chatham", "<+1245>-12:45<+1345>,M9.5.0/2:45,M4.1.0/3:45", 4),
        ("St John's", "NST3:30NDT,M3.2.0/0:01,M11.1.0/0:01", 4),
        ("Kathmandu", "<+0545>-5:45", 0),
        ("Moscow", "<+03>-3", 0),
    ] {
        let zone = Zone::posix(rule).unwrap_or_else(|why| panic!("{place}: {why}"));
        let check = |at: i64| {
            let offset = zone.offset_at(at);
            let (date, time) = read_by(&dates, at, offset);
            assert_eq!(wall_less_instant(at, date, time), offset, "{place} at {at} UTC, on a wall that reads {date:?} {time:?}");
        };
        let mut met = 0;
        for cell in (from..to).step_by(900) {
            check(cell);
            // A quarter of an hour in which the clock changes is read at each of its seconds: the second of the change and the one before it are among them.
            if zone.offset_at(cell + 900) != zone.offset_at(cell) {
                met += 1;
                for at in cell..=cell + 900 {
                    check(at);
                }
            }
        }
        assert_eq!(met, changes, "{place}: the changes of the clock that the sweep met");
    }
}

#[test]
fn a_moment_before_1970_is_asked_as_1970_itself_and_the_offset_of_an_ordinary_moment_is_a_whole_number_of_quarter_hours() {
    let at = |secs: u64| UNIX_EPOCH + Duration::from_secs(secs);
    let epoch = utc_offset(UNIX_EPOCH);
    assert_eq!(utc_offset(UNIX_EPOCH - Duration::from_secs(1)), epoch, "a second before the epoch");
    assert_eq!(utc_offset(UNIX_EPOCH - Duration::from_secs(100 * 366 * 86_400)), epoch, "a hundred years before it");
    for secs in [1_000_000_000, 1_700_000_000, 1_797_552_000, 2_000_000_000, 4_102_444_800] {
        let offset = utc_offset(at(secs));
        assert_eq!(offset % 900, 0, "{secs}: {offset}");
        assert!(offset.abs() <= 14 * 3600, "{secs}: {offset}");
    }
}

/// What this computer says that its clock follows, as a zone, and whether that zone has summer time. None where the C runtime is told another zone than the one of the computer
/// (`TZ`, which the runtime reads and the rule does not).
#[cfg(windows)]
fn the_zone_of_this_computer() -> Option<(String, Zone, bool)> {
    if std::env::var_os("TZ").is_some() {
        return None;
    }
    let (key, rule) = super::system_zone()?;
    let summer = rule.standard_date.month != 0 && rule.daylight_date.month != 0;
    Some((key, Zone::posix(&posix_rule(&rule)).ok()?, summer))
}

#[cfg(windows)]
#[test]
fn the_c_runtime_of_windows_places_the_last_second_of_the_year_3000_and_a_moment_far_beyond_its_range_has_no_offset() {
    let Some((key, zone, _)) = the_zone_of_this_computer() else { return };
    let at = |secs: u64| UNIX_EPOCH + Duration::from_secs(secs);
    // 3000-12-31 23:59:59 UTC is a moment that the runtime says, and the offset is the one that the rule of the zone gives for it.
    assert_eq!(utc_offset(at(32_535_215_999)), zone.offset_at(32_535_215_999), "{key}: the last second of the year 3000");
    // The runtime says no moment past its range (its last is in January of the year 3001), and `SystemTime` of Windows holds moments up to the year 30 thousand: the end of the
    // year 9999 and one in the year 27 thousand have no offset, which is 0 as a Unix has it when its call fails, and nothing panics.
    for secs in [253_402_300_799, 800_000_000_000] {
        assert_eq!(utc_offset(at(secs)), 0, "{secs}");
    }
}

#[cfg(windows)]
#[test]
fn the_offset_of_this_computer_at_the_edges_of_its_days_is_the_one_that_the_rule_of_its_zone_gives() {
    let Some((key, zone, summer)) = the_zone_of_this_computer() else { return };
    // A zone with summer time has the days of its changes for the year that Windows is asked in (Morocco's, which follow Ramadan, are dates and not weekdays), so it is asked about
    // the days of that year; a zone with none is one offset all the time and is asked about every day from 1970 to the end of the year 3000.
    let this_year = std::time::SystemTime::now().duration_since(UNIX_EPOCH).map_or(2026, |after| Zone::utc().civil(after.as_secs() as i64).year);
    let (first, last) = if summer { (days_from_civil(this_year, 1, 1), days_from_civil(this_year + 1, 1, 1)) } else { (1, days_from_civil(3001, 1, 1)) };
    let mut asked = 0;
    for day in first..last {
        for at in [day * DAY - 1, day * DAY, day * DAY - zone.offset_at(day * DAY) - 1, day * DAY - zone.offset_at(day * DAY)] {
            // A second on either side of a change of the clock is left out: where the rule and the runtime put the very second of a change is their own affair.
            let steady = [at - 3, at, at + 3].map(|near| zone.offset_at(near));
            if steady[0] != steady[1] || steady[1] != steady[2] {
                continue;
            }
            let said = utc_offset(UNIX_EPOCH + Duration::from_secs(at as u64));
            assert_eq!(said, steady[1], "{key}: at {at} UTC");
            asked += 1;
        }
    }
    assert!(asked >= 4 * 360, "{key}: only {asked} moments were asked");
}

#[test]
fn a_date_in_the_rule_of_a_zone_is_told_as_the_weekday_and_the_week_that_it_is_on_every_day_of_four_years() {
    // The weekday that the 1st of January has in each year and in the year after it (0 is Sunday): 2000 begins on a Saturday and 2001 on a Monday, 2024 on a Monday and 2025 on a
    // Wednesday, 2026 on a Thursday and 2027 on a Friday, 2100 on a Friday and 2101 on a Saturday. 2000 and 2024 have a leap day, and 2100 is a century that has none.
    for (year, first, next) in [(2000, 6, 1), (2024, 1, 3), (2026, 4, 5), (2100, 5, 6)] {
        let mut weekday = first;
        for month in 1..=12 {
            let length = month_length(year, month);
            let mut seen = [0_u16; 7];
            for day in 1..=length {
                seen[weekday as usize] += 1;
                // A weekday that Windows had written in the date (a Wednesday, 3) is not read: the date says it.
                let (said_weekday, said_week) = weekday_and_week(year as u16, month as u16, 3, day as u16);
                assert_eq!(i64::from(said_weekday), weekday, "{year}-{month}-{day}");
                // The week-th such weekday of the month is this day: the first, the second, the third or the fourth counted from the 1st, and the fifth is the last of its kind.
                if said_week < 5 {
                    assert_eq!(said_week, seen[weekday as usize], "{year}-{month}-{day}");
                } else {
                    assert!(day + 7 > length, "{year}-{month}-{day} is told as the last of its weekday and is not");
                }
                weekday = (weekday + 1) % 7;
            }
        }
        assert_eq!(weekday, next, "{year} ends on the day before the weekday that {} begins with", year + 1);
    }
}

#[test]
fn a_change_of_the_clock_that_windows_puts_on_a_date_comes_at_the_second_that_the_date_begins_or_ends() {
    let on = |year: u16, month: u16, day: u16, hour: u16, minute: u16, second: u16, millis: u16| {
        let (weekday, week) = weekday_and_week(year, month, 0, day);
        Change { month, weekday, week, hour, minute, second, millis }
    };
    // An hour ahead of UTC all year but for a month in which the clock is put back to UTC (Morocco's, in the month of Ramadan of 2026): back at the very beginning of Sunday the
    // 15th of February, and forward again at the very end of Saturday the 21st of March, which Windows says as 23:59:59.999 and the rule as 24:00.
    let rule = ClockRule { bias: -60, standard_bias: 0, daylight_bias: 60, daylight_date: on(2026, 2, 15, 0, 0, 0, 0), standard_date: on(2026, 3, 21, 23, 59, 59, 999) };
    let text = posix_rule(&rule);
    assert_eq!(text, "STD-1:00DST0:00,M2.3.0/0:00:00,M3.3.6/24:00:00");
    let zone = Zone::posix(&text).expect("a rule that zone.rs reads");
    let at = |month: i64, day: i64, hour: i64| days_from_civil(2026, month, day) * DAY + hour * 3600;
    // The change back is said in the standard time of the place, which is an hour ahead of UTC: the 15th begins there at 23:00 UTC of the 14th.
    assert_eq!(zone.offset_at(at(2, 14, 23) - 1), 3600, "the last second of the 14th on the wall");
    assert_eq!(zone.offset_at(at(2, 14, 23)), 0, "the first second of the 15th");
    // The change forward is said in the summer time, which is UTC: the 22nd begins there at 00:00 UTC.
    assert_eq!(zone.offset_at(at(3, 22, 0) - 1), 0, "the last second of the 21st");
    assert_eq!(zone.offset_at(at(3, 22, 0)), 3600, "the first second of the 22nd");
}

#[test]
fn the_rule_of_a_zone_that_is_a_part_of_an_hour_off_is_written_and_read_back_with_its_minutes() {
    let change = |month: u16, week: u16, hour: u16, minute: u16| Change { month, week, hour, minute, ..Change::default() };
    let noon = |year: i64, month: i64, day: i64| days_from_civil(year, month, day) * DAY + 12 * 3600;
    // The place, the rule as Windows keeps it, the rule as `zone.rs` reads it, and the offset at noon UTC on the 18th of June and on the 18th of December of 2026.
    for (place, rule, text, june, december) in [
        ("Chatham", ClockRule { bias: -765, standard_bias: 0, daylight_bias: -60, standard_date: change(4, 1, 3, 45), daylight_date: change(9, 5, 2, 45) }, "STD-12:45DST-13:45,M9.5.0/2:45:00,M4.1.0/3:45:00", 45_900, 49_500),
        ("St John's", ClockRule { bias: 210, standard_bias: 0, daylight_bias: -60, standard_date: change(11, 1, 0, 1), daylight_date: change(3, 2, 0, 1) }, "STD3:30DST2:30,M3.2.0/0:01:00,M11.1.0/0:01:00", -9_000, -12_600),
        ("Kathmandu", ClockRule { bias: -345, ..ClockRule::default() }, "STD-5:45", 20_700, 20_700),
        ("Marquesas", ClockRule { bias: 570, ..ClockRule::default() }, "STD9:30", -34_200, -34_200),
        ("Eucla", ClockRule { bias: -525, ..ClockRule::default() }, "STD-8:45", 31_500, 31_500),
    ] {
        assert_eq!(posix_rule(&rule), text, "{place}");
        let zone = Zone::posix(text).unwrap_or_else(|why| panic!("{place}: {why}"));
        assert_eq!(zone.offset_at(noon(2026, 6, 18)), june, "{place} in June");
        assert_eq!(zone.offset_at(noon(2026, 12, 18)), december, "{place} in December");
    }
}
