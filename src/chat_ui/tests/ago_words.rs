//! The words of the time under an answer (`pack_thread_blocks_like_cursor_1129`): how long ago the answer was said, on the window's one ladder of times (`rows::ago_words`, which is
//! `elapsed::ago` with a capital), the moment at which the label next changes, which the wake that draws it again is set for (`rows::ago_next`), and the date that the card of the time
//! says (`when::dated_words`). Arithmetic and words, never a look.

use super::*;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

#[test]
fn the_time_under_an_answer_is_the_windows_one_ladder_set_as_a_sentence() {
    let words = rows::ago_words;
    assert_eq!(words(0), "Just now");
    assert_eq!(words(59), "Just now", "under a minute");
    assert_eq!(words(MINUTE), "1m ago");
    assert_eq!(words(HOUR - 1), "59m ago");
    assert_eq!(words(HOUR), "1h ago");
    assert_eq!(words(DAY - 1), "23h ago");
    assert_eq!(words(DAY), "Yesterday", "the day after the first has a word, as everywhere else the window says a time");
    assert_eq!(words(2 * DAY), "2d ago");
    assert_eq!(words(14 * DAY), "2w ago");
    assert_eq!(words(60 * DAY), "2mo ago");
    assert_eq!(words(365 * DAY), "1y ago");
    for secs in [0, 59, MINUTE, HOUR, DAY, 3 * DAY, 20 * DAY, 100 * DAY, 400 * DAY] {
        assert_eq!(words(secs).to_lowercase(), crate::elapsed::ago(secs), "{secs}: it is `elapsed::ago` and nothing of its own but the first letter");
    }
}

#[test]
fn the_label_changes_at_the_moment_that_the_wake_is_set_for_and_not_before() {
    for secs in [0, 1, 59, MINUTE, 61, HOUR - 1, HOUR, DAY - 1, DAY, 2 * DAY, 13 * DAY, 14 * DAY, 20 * DAY, 59 * DAY, 60 * DAY, 364 * DAY, 365 * DAY, 800 * DAY] {
        let next = rows::ago_next(secs);
        assert!(next > secs, "{secs}: the wake is after now, at {next}");
        assert_ne!(rows::ago_words(secs), rows::ago_words(next), "{secs}: the words are other at the wake, {next}");
        assert_eq!(rows::ago_words(secs), rows::ago_words(next - 1), "{secs}: and are the same one second before it");
    }
    // A moment far past anything that a clock holds is words, not a panic.
    assert!(rows::ago_words(u64::MAX).ends_with("y ago"));
    assert!(rows::ago_next(u64::MAX) >= u64::MAX / 2);
}

#[test]
fn the_card_of_the_time_says_the_date_with_its_year_and_the_clock_of_the_person() {
    // 2026-11-29 10:46:00 UTC.
    let at = UNIX_EPOCH + Duration::from_secs(1_795_949_160);
    let utc = |_: SystemTime| 0_i64;
    let moscow = |_: SystemTime| 3 * 3600_i64;
    assert_eq!(when::dated_words(at, &utc), "Nov 29, 2026, 10:46");
    assert_eq!(when::dated_words(at, &moscow), "Nov 29, 2026, 13:46", "the clock of the person, three hours ahead");
    // A clock that is set across midnight is the next day.
    let late = |_: SystemTime| 14 * 3600_i64;
    assert_eq!(when::dated_words(at, &late), "Nov 30, 2026, 00:46");
}
