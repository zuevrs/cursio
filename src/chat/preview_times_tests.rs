//! The times of a session that was told again (b570). A preview's rows carry the time that the agent's own file gave each of them
//! (`PreviewRow::at`); the replay that takes their place gets those times for the rows that say the same, found from the end as the rows are
//! (`align_rows`), and a row of the replay that no row of the preview said has none. A replay that no file was read for has none at all. What
//! a window shows as the time of such a row is `ChatLog::told_time` or nothing, and never the moment that it loaded the session.

use super::*;
use std::time::UNIX_EPOCH;

/// 2026-03-01 10:00:00 UTC in milliseconds: the moment of the first row of a file in these tests, a minute for each one after it.
const FILE_START: u64 = 1_772_359_200_000;

fn at(minute: u64) -> u64 {
    FILE_START + minute * 60_000
}

fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn said(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: true }
}

fn row(user: bool, text: &str, minute: Option<u64>) -> PreviewRow {
    PreviewRow { user, text: text.into(), at: minute.map(at) }
}

fn hello(ready: bool) -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready, session: Some("s-1".into()) }
}

fn up() -> Vec<Event> {
    vec![hello(true), Event::Resumed { loaded: true, told: 0 }]
}

fn log_of(events: Vec<Event>) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event);
    }
    log
}

#[test]
fn a_preview_keeps_the_time_of_each_row_that_the_file_gave_and_no_time_for_one_it_did_not() {
    let log = log_of(vec![
        Event::Reset,
        hello(false),
        Event::Preview { rows: vec![row(true, "first", Some(0)), row(false, "one", None), row(true, "second", Some(5)), row(false, "two", Some(6))] },
    ]);
    assert_eq!(log.told_time(0), Some(UNIX_EPOCH + Duration::from_millis(at(0))));
    assert_eq!(log.told_time(1), None, "the file gave the first answer no time, and none is made up for it");
    assert_eq!(log.told_time(2), Some(UNIX_EPOCH + Duration::from_millis(at(5))));
    assert_eq!(log.told_time(3), Some(UNIX_EPOCH + Duration::from_millis(at(6))));
    assert_eq!(log.told_time(4), None, "a row that is not there has no time");
}

#[test]
fn a_time_that_no_clock_holds_is_no_time_for_the_row_and_not_a_panic() {
    // What a file of Pi or omp may say as the time of a message: microseconds that were counted as milliseconds, and the largest number there is.
    // `UNIX_EPOCH` plus any of them is more than the clock of Windows holds, and the sum panicked there on every frame that drew the row.
    let raw = [u64::MAX, 920_000_000_000_000, 1_700_000_000_000_000, 253_402_300_800_000, 253_402_300_799_999];
    let rows = raw.iter().map(|millis| PreviewRow { user: true, text: format!("said at {millis}"), at: Some(*millis) }).collect();
    let log = log_of(vec![Event::Reset, hello(false), Event::Preview { rows }]);
    for (ix, millis) in raw.iter().enumerate().take(4) {
        assert_eq!(log.told_time(ix), None, "{millis}");
    }
    assert_eq!(log.told_time(4), Some(UNIX_EPOCH + Duration::from_millis(253_402_300_799_999)), "the last millisecond of the year 9999 is still a time");
}

#[test]
fn the_replay_gets_the_times_of_the_rows_it_says_again_and_the_rows_before_them_have_none() {
    let log = log_of(
        [
            vec![
                Event::Reset,
                hello(false),
                Event::Preview { rows: vec![row(true, "second question", Some(5)), row(false, "second answer", Some(6))] },
                user("first question"),
                said("first answer"),
                user("second question"),
                said("second answer"),
            ],
            up(),
        ]
        .concat(),
    );
    assert!(!log.previewing());
    assert_eq!(log.items.len(), 4);
    assert_eq!(log.told_time(0), None, "the first exchange was not in the preview: the file was not read for it, and the load is no time of its");
    assert_eq!(log.told_time(1), None);
    assert_eq!(log.told_time(2), Some(UNIX_EPOCH + Duration::from_millis(at(5))), "the second question stands now where the replay put it");
    assert_eq!(log.told_time(3), Some(UNIX_EPOCH + Duration::from_millis(at(6))));
}

#[test]
fn a_row_of_the_preview_that_the_replay_does_not_say_gives_its_time_to_no_other_row() {
    let log = log_of(
        [
            vec![
                Event::Reset,
                hello(false),
                Event::Preview { rows: vec![row(true, "what the file said", Some(1)), row(false, "an answer the agent worded again", Some(2))] },
                user("what the file said"),
                said("the same answer, but not in the same words"),
            ],
            up(),
        ]
        .concat(),
    );
    assert_eq!(log.items.len(), 2);
    assert_eq!(log.told_time(0), Some(UNIX_EPOCH + Duration::from_millis(at(1))), "the question is the same words and has its time");
    assert_eq!(log.told_time(1), None, "an answer that is not the same words is a row of its own: it takes no time that was not its");
}

#[test]
fn a_session_told_from_its_start_with_no_preview_has_no_times() {
    let log = log_of([vec![Event::Reset, hello(false), user("hello"), said("hi")], up()].concat());
    assert_eq!(log.items.len(), 2);
    assert!(log.told_at.is_empty(), "nothing gave the replay a time: {:?}", log.told_at);
    assert_eq!(log.told_time(0), None);
}

#[test]
fn a_session_that_is_told_again_loses_the_times_of_the_old_rows_and_a_cut_loses_those_past_it() {
    let mut log = log_of(vec![
        Event::Reset,
        hello(false),
        Event::Preview { rows: vec![row(true, "a", Some(0)), row(false, "b", Some(1)), row(true, "c", Some(2)), row(false, "d", Some(3))] },
    ]);
    log.apply(Event::Truncated { keep: 2 });
    assert!(log.told_time(1).is_some() && log.told_time(2).is_none() && log.told_time(3).is_none(), "{:?}", log.told_at);
    log.apply(Event::Reset);
    assert!(log.told_at.is_empty(), "the rows are gone, and so are their times: {:?}", log.told_at);
}

#[test]
fn the_times_of_a_preview_cross_the_wire_and_an_old_peer_that_says_none_is_read() {
    let with = PreviewRow { user: true, text: "x".into(), at: Some(at(3)) };
    let json = serde_json::to_string(&with).unwrap();
    assert_eq!(serde_json::from_str::<PreviewRow>(&json).unwrap(), with);
    let none = PreviewRow { user: false, text: "y".into(), at: None };
    assert!(!serde_json::to_string(&none).unwrap().contains("\"at\""), "a row with no time says nothing of it");
    let old: PreviewRow = serde_json::from_str(r#"{"user":true,"text":"from a peer that has no times"}"#).unwrap();
    assert_eq!(old.at, None);
}
