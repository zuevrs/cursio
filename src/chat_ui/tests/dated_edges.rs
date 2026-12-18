//! The card of the time (`when::dated_words`) at the edges of a day, a month, a year and a leap day: the date and the clock of the person at the very second that the wall turns, however far
//! ahead of UTC that wall is or behind it, and with a part of an hour in the offset. The card says the minute and cuts the seconds, so the last second of a day is still that day's 23:59.
//! Arithmetic and words, never a look.

use super::*;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[test]
fn the_card_of_the_time_turns_to_the_next_date_at_the_very_second_that_the_wall_turns() {
    let at = |secs: i64| if secs >= 0 { UNIX_EPOCH + Duration::from_secs(secs as u64) } else { UNIX_EPOCH - Duration::from_secs(secs.unsigned_abs()) };
    // The moment (seconds since 1970 UTC), how far ahead of UTC the wall is at it, and what the card says: the edges of a day, a month, a year and a leap day first, then the night that a
    // clock is put back and the hour that it jumps over (the card of the two moments that the clock reads alike says the same words), then moments that no edge touches.
    for (secs, offset, words) in [
        (1_797_551_999, 0, "Dec 17, 2026, 23:59"), // 2026-12-17 23:59:59 UTC, the last second of the 17th, UTC
        (1_797_551_999, 10_800, "Dec 18, 2026, 02:59"), // 2026-12-17 23:59:59 UTC, the last second of the 17th, Moscow
        (1_797_551_999, -28_800, "Dec 17, 2026, 15:59"), // 2026-12-17 23:59:59 UTC, the last second of the 17th, Los Angeles, winter time
        (1_797_551_999, 50_400, "Dec 18, 2026, 13:59"), // 2026-12-17 23:59:59 UTC, the last second of the 17th, Kiritimati, +14
        (1_797_551_999, -43_200, "Dec 17, 2026, 11:59"), // 2026-12-17 23:59:59 UTC, the last second of the 17th, Baker Island, -12
        (1_797_552_000, 0, "Dec 18, 2026, 00:00"), // 2026-12-18 00:00:00 UTC, the first second of the 18th, UTC
        (1_797_552_000, 10_800, "Dec 18, 2026, 03:00"), // 2026-12-18 00:00:00 UTC, the first second of the 18th, Moscow
        (1_797_552_000, -28_800, "Dec 17, 2026, 16:00"), // 2026-12-18 00:00:00 UTC, the first second of the 18th, Los Angeles, winter time
        (1_797_552_000, 50_400, "Dec 18, 2026, 14:00"), // 2026-12-18 00:00:00 UTC, the first second of the 18th, Kiritimati, +14
        (1_797_552_000, -43_200, "Dec 17, 2026, 12:00"), // 2026-12-18 00:00:00 UTC, the first second of the 18th, Baker Island, -12
        (1_797_531_300, 20_700, "Dec 18, 2026, 00:00"), // 2026-12-17 18:15:00 UTC, Kathmandu, +5:45: the second that the wall turns to the 18th
        (1_797_531_299, 20_700, "Dec 17, 2026, 23:59"), // 2026-12-17 18:14:59 UTC, Kathmandu, +5:45: the second before, still the 17th
        (1_797_502_500, 49_500, "Dec 18, 2026, 00:00"), // 2026-12-17 10:15:00 UTC, Chatham in summer time, +13:45: the second that the wall turns to the 18th
        (1_797_502_499, 49_500, "Dec 17, 2026, 23:59"), // 2026-12-17 10:14:59 UTC, Chatham in summer time, +13:45: the second before, still the 17th
        (1_797_564_600, -12_600, "Dec 18, 2026, 00:00"), // 2026-12-18 03:30:00 UTC, St John's in winter time, -3:30: the second that the wall turns to the 18th
        (1_797_564_599, -12_600, "Dec 17, 2026, 23:59"), // 2026-12-18 03:29:59 UTC, St John's in winter time, -3:30: the second before, still the 17th
        (1_797_586_200, -34_200, "Dec 18, 2026, 00:00"), // 2026-12-18 09:30:00 UTC, Marquesas, -9:30: the second that the wall turns to the 18th
        (1_797_586_199, -34_200, "Dec 17, 2026, 23:59"), // 2026-12-18 09:29:59 UTC, Marquesas, -9:30: the second before, still the 17th
        (1_796_083_199, 0, "Nov 30, 2026, 23:59"), // 2026-11-30 23:59:59 UTC, the last second of November, UTC
        (1_796_083_200, 0, "Dec 1, 2026, 00:00"), // 2026-12-01 00:00:00 UTC, the first second of December, UTC
        (1_798_761_599, 0, "Dec 31, 2026, 23:59"), // 2026-12-31 23:59:59 UTC, the last second of 2026, UTC
        (1_798_761_600, 0, "Jan 1, 2027, 00:00"), // 2027-01-01 00:00:00 UTC, the first second of 2027, UTC
        (1_798_711_200, 50_400, "Jan 1, 2027, 00:00"), // 2026-12-31 10:00:00 UTC, 2027 begins on a wall that is 14 hours ahead
        (1_798_761_600, -18_000, "Dec 31, 2026, 19:00"), // 2027-01-01 00:00:00 UTC, and is a year behind on a wall that is 5 hours behind
        (951_782_399, 10_800, "Feb 29, 2000, 02:59"), // 2000-02-28 23:59:59 UTC, a leap day, Moscow
        (951_868_799, 0, "Feb 29, 2000, 23:59"), // 2000-02-29 23:59:59 UTC, the last second of a leap day, UTC
        (951_868_800, 0, "Mar 1, 2000, 00:00"), // 2000-03-01 00:00:00 UTC, and the day after it, UTC
        (4_107_542_399, 0, "Feb 28, 2100, 23:59"), // 2100-02-28 23:59:59 UTC, the last second of February 2100, UTC
        (4_107_542_399, 10_800, "Mar 1, 2100, 02:59"), // 2100-02-28 23:59:59 UTC, and the same second in Moscow, which is the 1st of March: 2100 has no leap day
        (4_107_542_400, 0, "Mar 1, 2100, 00:00"), // 2100-03-01 00:00:00 UTC, the first second of March 2100, UTC
        (-1, 0, "Dec 31, 1969, 23:59"), // 1969-12-31 23:59:59 UTC, the last second before the epoch
        (1_793_511_000, -14_400, "Nov 1, 2026, 01:30"), // 2026-11-01 05:30:00 UTC, New York, the first time that 01:30 is read on the night that the clock is put back
        (1_793_514_600, -18_000, "Nov 1, 2026, 01:30"), // 2026-11-01 06:30:00 UTC, New York, the second time: the same words, for a moment an hour later
        (1_772_953_199, -18_000, "Mar 8, 2026, 01:59"), // 2026-03-08 06:59:59 UTC, New York, the last second before the clock jumps forward
        (1_772_953_200, -14_400, "Mar 8, 2026, 03:00"), // 2026-03-08 07:00:00 UTC, New York, the first second after the jump, which reads 03:00
        (1_782_907_200, 7_200, "Jul 1, 2026, 14:00"), // 2026-07-01 12:00:00 UTC, Berlin in summer time, at noon
        (1_768_478_400, -18_000, "Jan 15, 2026, 07:00"), // 2026-01-15 12:00:00 UTC, New York in winter time, at noon
        (1_000_000_000, 0, "Sep 9, 2001, 01:46"), // 2001-09-09 01:46:40 UTC, a billion seconds, on a clock that is UTC
    ] {
        assert_eq!(when::dated_words(at(secs), &move |_: SystemTime| offset), words, "{secs} UTC on a wall {offset} seconds ahead");
    }
}
