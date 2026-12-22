//! What `cursio schedule` and the window say of each run in the file of the history, whatever times the file has: a start or an end that no clock holds is in no
//! line of words, since the run is passed over where the file is read (`runs::load`), and no difference of seconds is taken of it. A file that was edited by hand
//! or damaged must stop no command (a test build stops where a difference wraps) and give no nonsense (the shipped build wraps without a word).

use super::*;

/// The words that the window says of the runs, which only a window has (`schedule_words`).
#[cfg(feature = "gui")]
fn the_words_of_the_window(loaded: &[Run], now: i64) {
    for run in loaded {
        let _ = crate::schedule_words::history_words(run, now);
    }
    let _ = crate::schedule_words::last_words(loaded, "nightly", now);
}

#[test]
fn a_history_with_times_that_no_clock_holds_is_told_for_the_runs_that_are_read_and_stops_nothing() {
    let path = crate::testkit::scratch::fresh("schedule-history-times").join("history.jsonl");
    let (now, last) = (1_760_000_100, crate::asked::LAST_SECOND as i64);
    for (id, started, finished) in [
        (1, 1_760_000_000, Some(1_760_000_042)),
        (2, i64::MIN, None),
        (3, 1_760_000_000, Some(i64::MAX)),
        (4, i64::MAX, Some(i64::MIN)),
        (5, 0, Some(i64::MAX)),
        (6, last + 1, None),
        // The last second that a calendar holds is a time, and the one after it (run 6) is none.
        (7, last, Some(last)),
    ] {
        let run = Run {
            id,
            schedule: "nightly".to_string(),
            started,
            finished,
            status: if finished.is_some() { Status::Done } else { Status::Running },
            why: "schedule".to_string(),
            seats: Vec::new(),
            note: None,
            read: false,
            finding: None,
            spent: None,
        };
        runs::record(&path, &run).unwrap();
    }
    let loaded = runs::load(&path);
    let lines: Vec<String> = loaded.iter().map(|run| history_line(run, now)).collect();
    assert_eq!(lines.len(), 2, "only the runs whose times a clock holds are told, the one at the last second of the calendar among them: {lines:?}");
    assert!(lines[0].contains("42s"), "{lines:?}");
    for run in &loaded {
        let _ = went(run, now);
    }
    #[cfg(feature = "gui")]
    the_words_of_the_window(&loaded, now);
}
