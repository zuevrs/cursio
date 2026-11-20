//! A reading is told by another computer (`cursio --far`), and the time in it is that computer's word: a clock that is wrong, or a count of milliseconds in place of
//! seconds, gives a time that no calendar of Windows holds. It is told with no zone, and it ends nothing.

#[cfg(windows)]
use super::*;

#[cfg(windows)]
#[test]
fn the_zone_of_a_time_that_no_calendar_holds_is_none_and_not_a_panic() {
    for at in [i64::MAX, i64::MAX - 3600, 1 << 50, 10_000_000_000_000, 1_000_000_000_000] {
        assert_eq!(windows_clock_offset(at), 0, "{at}");
    }
}
