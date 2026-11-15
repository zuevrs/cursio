//! The time of a turn in omp's `/tree` (b1590): a session file that says a turn was asked at a time that no clock holds gives a row with no
//! time, and the sum that makes the moment never panics.

use super::*;
use std::time::{Duration, UNIX_EPOCH};

const NOW: u64 = 1_790_000_000;

fn now() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(NOW)
}

fn turn_at(at: Option<u64>) -> TreeTurn {
    TreeTurn { id: "u1".to_string(), parent: None, text: "first".to_string(), at, on_path: true }
}

#[test]
fn a_turn_asked_at_a_time_no_clock_holds_is_a_row_without_its_time() {
    for millis in [u64::MAX, u64::MAX - 1, i64::MAX as u64, (crate::asked::LAST_SECOND + 1) * 1000] {
        let item = row(&turn_at(Some(millis)), 0, false, now());
        assert_eq!(item.facts, [String::new()], "{millis} ms is no time, and the column of it is empty");
        assert_eq!(item.tip, "", "{millis} ms says nothing of how long ago");
        assert_eq!(item.label, "first", "the words of the row are what they were");
    }
}

#[test]
fn a_turn_asked_while_a_clock_held_has_its_time_and_one_with_none_has_none() {
    let item = row(&turn_at(Some((NOW - 7_200) * 1000)), 0, false, now());
    assert_eq!(item.facts, ["2h".to_string()]);
    assert_eq!(item.tip, "2h ago");
    let none = row(&turn_at(None), 0, false, now());
    assert_eq!(none.facts, [String::new()]);
    assert_eq!(none.tip, "");
}
