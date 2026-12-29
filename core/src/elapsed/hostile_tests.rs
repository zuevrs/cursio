//! Lengths of time that are enormous or below zero (a clock that went back, a file dated far ahead), put through what says how long:
//! no panic, and something is said.

use super::*;

#[test]
fn a_length_of_time_that_is_enormous_or_below_zero_is_said_and_never_a_panic() {
    for secs in [i128::MIN, -1, 0, 1, i128::from(u64::MAX), i128::MAX] {
        for said in [span(secs), span_fine(secs), ago(secs), took_secs(secs)] {
            assert!(!said.is_empty(), "{secs}");
        }
    }
    assert!(!took(Duration::MAX).is_empty());
    assert_eq!(ago_at(SystemTime::UNIX_EPOCH, SystemTime::UNIX_EPOCH + Duration::from_secs(10)), "just now");
    let later = SystemTime::UNIX_EPOCH + Duration::from_secs(u64::from(u32::MAX));
    assert_eq!(ago_at(later, SystemTime::UNIX_EPOCH), format!("{} ago", span(u64::from(u32::MAX))));
}
