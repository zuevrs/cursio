//! What the second hostile pass over `asked` left (b1590): a time in seconds that no clock or calendar holds is none, and never a panic where a sum
//! of it is made.

use super::*;

#[test]
fn a_time_in_seconds_that_no_clock_or_calendar_holds_is_none() {
    for secs in [u64::MAX, u64::MAX - 1, i64::MAX as u64, 1 << 62, LAST_SECOND + 1] {
        assert_eq!(time_of_secs(secs), None, "{secs} seconds is no time");
        assert_eq!(time_of(secs), UNIX_EPOCH, "{secs} seconds is 1970 where there is no time of the caller's own to go by");
    }
    assert_eq!(time_of_secs(0), Some(UNIX_EPOCH));
    assert_eq!(time_of_secs(1_759_999_000), Some(UNIX_EPOCH + Duration::from_secs(1_759_999_000)));
    assert_eq!(time_of_secs(LAST_SECOND), Some(UNIX_EPOCH + Duration::from_secs(LAST_SECOND)), "the last second of the year 9999 is a time");
    assert_eq!(time_of(1_759_999_000), UNIX_EPOCH + Duration::from_secs(1_759_999_000));
}
