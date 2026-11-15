//! How long ago a turn ended, in the menu of the turns (`turn_group::ago_of`, b1590): a checkpoint that kept a time no clock holds has a row with no
//! words for it, and the sum that makes the moment never panics.

use super::*;
use std::time::{Duration, SystemTime};

const NOW: u64 = 1_790_000_000;

fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(NOW)
}

#[test]
fn a_turn_that_ended_at_a_time_no_clock_holds_has_no_words_for_how_long_ago() {
    for at in [i64::MAX, i64::MAX - 1, 1 << 62, crate::asked::LAST_SECOND as i64 + 1] {
        assert_eq!(ago_of(now(), at), "", "{at} seconds");
    }
}

#[test]
fn a_turn_that_ended_while_a_clock_held_is_told_as_it_was() {
    assert_eq!(ago_of(now(), NOW as i64 - 7_200), "2h ago");
    assert_eq!(ago_of(now(), NOW as i64), "just now");
    assert_eq!(ago_of(now(), NOW as i64 + 600), "just now", "a turn that ended on a clock that is ahead is just now");
    assert_eq!(ago_of(now(), -5), ago_of(now(), 0), "a time before 1970 is the first moment of it, as it was");
}
