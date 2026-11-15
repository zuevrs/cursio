//! When the program of a screen began, as a layout says it (`SavedAgent::began_at`, b1590): a number of seconds that no clock holds is no start
//! time, and never a panic in the sum that makes it a moment.

use super::*;

#[test]
fn a_start_time_that_no_clock_holds_is_no_start_time() {
    for secs in [u64::MAX, u64::MAX - 1, i64::MAX as u64, 1 << 62, crate::asked::LAST_SECOND + 1] {
        let saved = SavedAgent { began_at: Some(secs), ..SavedAgent::default() };
        assert_eq!(began_per_layout(&saved), None, "{secs} seconds");
    }
}

#[test]
fn a_start_time_that_a_clock_holds_is_read_for_a_screen_and_for_no_thread() {
    let saved = SavedAgent { began_at: Some(1_759_999_000), ..SavedAgent::default() };
    assert_eq!(began_per_layout(&saved), Some(UNIX_EPOCH + Duration::from_secs(1_759_999_000)));
    assert_eq!(began_per_layout(&SavedAgent { chat: true, ..saved }), None, "a Thread begins afresh");
    assert_eq!(began_per_layout(&SavedAgent::default()), None, "a layout that kept none");
}
