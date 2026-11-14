//! The time of a row of a preview is what the agent's own file said, and a file is written by programs that crash and by people (the audit
//! `night_hostile_sessions`, second pass). A number of milliseconds that no clock holds is no time, and the window goes on with a row that shows
//! none: `UNIX_EPOCH` plus such a number panics on Windows, whose moments are a count of tenths of a microsecond from 1601 in 64 bits (it ends in the
//! year 30828), where a Unix holds the same number without a word; and a number past the year 9999 is one that no calendar of the window counts days on
//! (`asked::time_of`).

use super::*;
use std::time::UNIX_EPOCH;

/// 2026-03-01 10:00:00 UTC in milliseconds: the time of the row that is read right.
const FILE_START: u64 = 1_772_359_200_000;

/// The last millisecond of the year 9999, which is the last that a calendar holds.
const LAST_MILLI: u64 = 253_402_300_799_999;

/// A session that was told by a preview of two rows: a question at `at` and an answer that has a time that reads.
fn told_with(at: Option<u64>) -> ChatLog {
    let mut log = ChatLog::default();
    log.apply(Event::Reset);
    log.apply(Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: Some("s-1".into()) });
    log.apply(Event::Preview {
        rows: vec![
            PreviewRow { user: true, text: "a question".into(), at },
            PreviewRow { user: false, text: "an answer".into(), at: Some(FILE_START) },
        ],
    });
    log
}

#[test]
fn a_row_that_the_file_gave_a_time_that_no_clock_holds_shows_none_and_the_row_after_it_keeps_its_own() {
    for at in [u64::MAX, u64::MAX / 2, i64::MAX as u64, 1 << 55, 1_000_000_000_000_000, LAST_MILLI + 1] {
        let log = told_with(Some(at));
        assert_eq!(log.told_time(0), None, "{at} milliseconds are no moment that a calendar holds");
        assert_eq!(log.told_time(1), Some(UNIX_EPOCH + Duration::from_millis(FILE_START)), "{at}: the next row is read as it was");
    }
}

#[test]
fn the_last_moment_of_the_year_9999_and_the_first_of_1970_are_times() {
    for at in [1, FILE_START, LAST_MILLI] {
        assert_eq!(told_with(Some(at)).told_time(0), Some(UNIX_EPOCH + Duration::from_millis(at)), "{at}");
    }
    assert_eq!(told_with(None).told_time(0), None, "a file that gave no time gives none");
}
