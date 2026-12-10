//! The working line of a turn that is sent again by itself (`build53_retry_after_failure`), as data with no window: what it says while the turn
//! waits (`Retrying`, `in 8s`, `Retry 1 of 3`, and a Stop), what it says once the try has gone, that it is there in the frame that it is told
//! in (the 300 ms that a line waits for are for work that may be short, not for a wait that a person must be able to stop) and that the count
//! goes down on the line itself. `window_tests::retrying_line` draws it.

use crate::chat::Retrying;
use crate::chat_ui::live_line::{Facts, Live, words, words_with};
use std::time::{Duration, Instant};

fn at(base: Instant, ms: u64) -> Instant {
    base + Duration::from_millis(ms)
}

fn tries(attempt: u32, left: Option<u64>) -> Option<Retrying> {
    Some(Retrying { attempt, of: 3, left })
}

fn facts(doing: Option<&str>, secs: u64) -> Facts {
    Facts { doing: doing.map(str::to_string), secs, ..Facts::default() }
}

#[test]
fn a_turn_that_is_not_sent_again_has_the_line_it_had() {
    for doing in [None, Some("Reading src/main.rs"), Some("Thinking")] {
        for secs in [0, 9, 10, 95] {
            assert_eq!(words_with(true, doing, secs, None), words(true, doing, secs), "{doing:?} at {secs} s");
        }
    }
}

#[test]
fn a_wait_says_retrying_how_long_is_left_and_which_try_it_is_and_has_a_stop() {
    let line = words_with(true, None, 0, tries(1, Some(8))).expect("an agent at work has a line");
    assert_eq!((line.verb.as_str(), line.rest.as_str()), ("Retrying", ""));
    assert_eq!(line.count.as_deref(), Some("in 8s"));
    assert!(line.tries.as_deref().is_some_and(|tries| tries.contains("1 of 3")), "{:?}", line.tries);
    assert!(line.stop, "the wait can be stopped from the line");
    let second = words_with(true, None, 0, tries(2, Some(16))).unwrap();
    assert_eq!(second.count.as_deref(), Some("in 16s"));
    assert!(second.tries.as_deref().is_some_and(|tries| tries.contains("2 of 3")), "{:?}", second.tries);
}

#[test]
fn a_wait_says_nothing_of_what_the_agent_did_before_or_of_how_long_the_turn_has_gone_on() {
    let line = words_with(true, Some("Reading src/main.rs"), 95, tries(1, Some(8))).unwrap();
    assert_eq!((line.verb.as_str(), line.rest.as_str(), line.time), ("Retrying", "", None));
}

#[test]
fn the_last_second_of_a_wait_is_one_second_and_never_none() {
    assert_eq!(words_with(true, None, 0, tries(1, Some(0))).unwrap().count.as_deref(), Some("in 1s"));
}

#[test]
fn the_try_that_has_gone_says_what_the_agent_does_and_which_try_it_is_and_has_no_stop_of_its_own() {
    let line = words_with(true, None, 3, tries(2, None)).unwrap();
    assert_eq!((line.verb.as_str(), line.rest.as_str()), ("Working", ""));
    assert_eq!((line.count.as_deref(), line.stop), (None, false));
    assert!(line.tries.as_deref().is_some_and(|tries| tries.contains("2 of 3")), "{:?}", line.tries);
    assert!(words_with(true, None, 12, tries(2, None)).unwrap().time.is_some(), "a long turn says how long, as any does");
    let reading = words_with(true, Some("Reading src/main.rs"), 3, tries(2, None)).unwrap();
    assert_eq!((reading.verb.as_str(), reading.rest.as_str()), ("Reading", "src/main.rs"));
}

#[test]
fn nothing_is_said_where_the_agent_is_not_at_work_wait_or_none() {
    assert_eq!(words_with(false, None, 0, tries(1, Some(8))), None);
    assert_eq!(words_with(false, Some("Thinking"), 0, None), None);
}

#[test]
fn a_turn_at_work_has_its_line_after_three_hundred_milliseconds_and_a_wait_has_it_at_once() {
    let base = Instant::now();
    let now = facts(None, 0);
    let mut work = Live::default();
    assert!(work.lay(Some(&now), base, false).line.is_none(), "work that has just begun has no line yet");
    let mut wait = Live::default();
    let laid = wait.lay_with(Some(&now), tries(1, Some(8)), base, false);
    let shown = laid.line.expect("a wait has its line in the frame that it is told in");
    assert_eq!((shown.line.verb.as_str(), shown.line.count.as_deref(), shown.line.stop), ("Retrying", Some("in 8s"), true));
    assert!((shown.alpha - 1.0).abs() < f32::EPSILON, "where motion is not wanted it is whole");
}

#[test]
fn the_count_goes_down_on_the_line_in_the_frame_that_it_is_told_in() {
    let base = Instant::now();
    let now = facts(None, 0);
    let mut live = Live::default();
    live.lay_with(Some(&now), tries(1, Some(8)), base, false);
    for (ms, left) in [(1000, 7), (2000, 6), (2900, 5)] {
        let shown = live.lay_with(Some(&now), tries(1, Some(left)), at(base, ms), false).line.unwrap();
        assert_eq!(shown.line.count, Some(format!("in {left}s")), "at {ms} ms");
        assert_eq!(shown.line.verb, "Retrying", "the words stand while the count goes down");
    }
}

#[test]
fn the_try_that_goes_takes_the_agent_s_words_at_once_and_the_tries_go_when_the_agent_goes_on() {
    let base = Instant::now();
    let now = facts(None, 0);
    let mut live = Live::default();
    live.lay_with(Some(&now), tries(1, Some(1)), base, false);
    let went = live.lay_with(Some(&now), tries(1, None), at(base, 1000), false).line.unwrap();
    assert_eq!((went.line.verb.as_str(), went.line.stop, went.line.count.as_deref()), ("Working", false, None));
    assert!(went.line.tries.as_deref().is_some_and(|tries| tries.contains("1 of 3")), "{:?}", went.line.tries);
    let on = live.lay_with(Some(&now), None, at(base, 1100), false).line.unwrap();
    assert_eq!((on.line.verb.as_str(), on.line.tries, on.line.stop), ("Working", None, false), "the agent went on: only what it does is said");
}

#[test]
fn a_thread_that_may_not_have_the_line_has_none_in_a_wait_either() {
    let mut live = Live::default();
    let laid = live.lay_with(None, tries(1, Some(8)), Instant::now(), false);
    assert!(laid.line.is_none());
    assert!(laid.room.abs() < f32::EPSILON, "and keeps no room for it");
}
