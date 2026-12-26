//! What wakes a trigger, and the moments of a time, with a computer that slept and a clock that was put back.

use super::Fault;
use super::event::{Moment, ON_TIME, Source, files_key, github_key, moment, next_due, time_key};
use super::fixtures::T0;
use crate::gitops::PrEvent;
use crate::schedule::{self, Spec};
use crate::zone::Zone;

fn zone() -> Zone {
    Zone::named("+03:00").unwrap()
}

fn spec_of(words: &str) -> Spec {
    Spec::parse(words).unwrap()
}

#[test]
fn an_assistant_does_not_wake_when_another_agent_ends_or_fails() {
    for words in ["on agent_done \"review/builder\"", "on agent_failed \"review/builder\""] {
        assert!(matches!(Source::parse(words), Err(Fault::Unsupported(_))), "{words}");
    }
}

#[test]
fn a_time_a_change_of_files_and_a_pull_request_are_what_it_waits_for() {
    assert!(matches!(Source::parse("every 6h"), Ok(Source::Time(_))));
    assert!(matches!(Source::parse("daily 09:00"), Ok(Source::Time(_))));
    assert!(matches!(Source::parse("on github pr_opened"), Ok(Source::Github(PrEvent::Opened))));
    match Source::parse("on file_changed \"src/**/*.rs\" debounce 30s").unwrap() {
        Source::Files { glob, .. } => assert_eq!(glob, "src/**/*.rs"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_glob_names_files_inside_the_project_and_nothing_outside_it() {
    for glob in ["../other/**/*.rs", "/etc/**", "~/notes/*.md", "src/../../x/*", "C:/work/*.rs", "src\\\\*.rs"] {
        let words = format!("on file_changed \"{glob}\" debounce 30s");
        assert!(matches!(Source::parse(&words), Err(Fault::Text(_))), "{glob}");
    }
}

#[test]
fn a_one_time_moment_that_has_gone_by_is_refused_when_a_trigger_is_made() {
    let made = Source::parse_new("at 2020-01-01 09:00", T0, &zone());
    assert!(matches!(made, Err(Fault::Text(_))), "{made:?}");
    assert!(Source::parse("at 2020-01-01 09:00").is_ok(), "one that is read back from the file is still read");
}

#[test]
fn only_a_time_is_a_time() {
    assert!(Source::parse("every 1h").unwrap().is_time());
    assert!(!Source::parse("on github pr_opened").unwrap().is_time());
}

#[test]
fn the_moment_that_is_due_is_the_one_after_the_last_handled() {
    let spec = spec_of("every 1h");
    assert_eq!(moment(&spec, &zone(), T0, T0 + 3599), None, "not yet");
    assert_eq!(moment(&spec, &zone(), T0, T0 + 3600), Some(Moment { due: T0 + 3600, late: 0, passed: 0 }));
    let late = moment(&spec, &zone(), T0, T0 + 3600 + 120).unwrap();
    assert_eq!((late.due, late.late), (T0 + 3600, 120));
    assert!(late.on_time(), "a scheduler that was busy for two minutes is still on time");
}

#[test]
fn a_computer_that_slept_has_one_moment_and_a_count_of_those_it_passed() {
    let spec = spec_of("every 1h");
    let found = moment(&spec, &zone(), T0, T0 + 10 * 3600 + 1800).unwrap();
    assert_eq!(found.due, T0 + 10 * 3600, "the latest, and not each of ten");
    assert_eq!(found.passed, 9);
    assert_eq!(found.late, 1800);
    assert!(!found.on_time(), "half an hour late is a moment that was missed ({ON_TIME} seconds is the most)");
}

#[test]
fn a_clock_that_is_put_back_hands_out_no_moment_again() {
    let spec = spec_of("every 1h");
    let handled = T0 + 7200;
    assert_eq!(moment(&spec, &zone(), handled, T0 + 3600), None, "the clock stands before the last moment that was handled");
    assert_eq!(moment(&spec, &zone(), handled, handled), None);
    assert_eq!(moment(&spec, &zone(), handled, handled + 3600).unwrap().due, handled + 3600, "and counts on from where it was when the clock catches up");
}

#[test]
fn a_calendar_time_counts_the_days_that_were_passed() {
    let spec = spec_of("daily 09:00");
    let midnight = T0 - T0 % 86_400;
    let nine = |day: i64| midnight + day * 86_400 + 6 * 3600;
    let found = moment(&spec, &zone(), nine(0), nine(3) + 3600).unwrap();
    assert_eq!(found.due, nine(3));
    assert_eq!(found.passed, 2);
    assert!(!found.on_time());
    assert_eq!(moment(&spec, &zone(), nine(3), nine(3) + 3600), None, "a moment that was handled is not due again");
}

#[test]
fn a_one_time_moment_is_due_once() {
    let spec = spec_of("at 2027-03-01 09:00");
    let at = schedule::instant_of(&spec, &zone()).unwrap();
    assert_eq!(moment(&spec, &zone(), at - 100, at - 1), None);
    assert_eq!(moment(&spec, &zone(), at - 100, at + 10), Some(Moment { due: at, late: 10, passed: 0 }));
    assert_eq!(moment(&spec, &zone(), at, at + 10), None, "handled");
    assert_eq!(next_due(&spec, &zone(), at, at + 10), None, "nothing is left to wait for");
    assert_eq!(next_due(&spec, &zone(), at - 100, at - 50), Some(at));
}

#[test]
fn file_changes_wait_again_after_a_clock_correction_or_another_edit() {
    let mut pending = None;
    let mut ready = |key, now| super::event::stable_change(&mut pending, key, now, 30);
    assert!(!ready("first", T0 + 3600));
    assert!(!ready("first", T0));
    assert!(!ready("first", T0 + 29));
    assert!(!ready("second", T0 + 30));
    assert!(!ready("second", T0 + 59));
    assert!(ready("second", T0 + 60));
    assert!(super::event::stable_change(&mut None, "fresh", T0, 0));
}

#[test]
fn a_restart_at_the_grace_boundary_keeps_only_the_latest_due_time() {
    let hourly = spec_of("every 1h");
    let due = T0 + 4 * 3600;
    let last = moment(&hourly, &zone(), T0, due + ON_TIME).unwrap();
    assert_eq!((last.due, last.passed), (due, 3));
    assert!(last.on_time());
    assert!(!moment(&hourly, &zone(), T0, due + ON_TIME + 1).unwrap().on_time());
    assert_eq!(moment(&hourly, &zone(), last.due, due + ON_TIME + 1), None);

    let once = spec_of("at 2027-01-15 11:01");
    assert_eq!(moment(&once, &zone(), T0, T0 + 131).unwrap().due, T0 + 60);
}

#[test]
fn what_a_screen_says_is_next_counts_from_where_the_cursor_stands() {
    let spec = spec_of("every 1h");
    assert_eq!(next_due(&spec, &zone(), T0, T0 + 10), Some(T0 + 3600));
    assert_eq!(next_due(&spec, &zone(), T0 + 7200, T0), Some(T0 + 10800), "the driver cannot claim either consumed moment again");
}

#[test]
fn the_key_of_an_event_is_the_event_itself() {
    assert_eq!(time_key(5), "time:5");
    assert_eq!(github_key(PrEvent::Opened, 7), "github:pr_opened:#7");
    let one = "0123456789abcdef0123456789abcdef0123456789abcdef";
    assert_eq!(files_key(one), "files:0123456789abcdef01234567");
    assert_eq!(files_key("short"), "files:short");
}

#[test]
fn a_restart_midweek_finds_the_missed_monday_without_replaying_it() {
    let weekly = spec_of("weekly mon 09:00");
    let monday = schedule::next_after(&weekly, T0, &zone()).unwrap();
    let thursday = monday + 3 * crate::zone::DAY;
    let missed = moment(&weekly, &zone(), monday - 3600, thursday).unwrap();
    assert_eq!((missed.due, missed.passed, missed.on_time()), (monday, 0, false));
    assert_eq!(moment(&weekly, &zone(), missed.due, thursday), None);
    assert_eq!(moment(&weekly, &zone(), missed.due, monday + 7 * crate::zone::DAY).unwrap().passed, 0);
}

#[test]
fn an_extreme_gap_saturates_the_count_but_never_replays_a_partial_batch() {
    let spec = Spec::Every(973);
    let now = i64::MAX - 135;
    let last = moment(&spec, &zone(), i64::MIN + 91, now).unwrap();
    assert_eq!(last.passed, u32::MAX);
    assert!((0..973).contains(&last.late));
    assert_eq!(last.due + last.late, now);
    assert!(moment(&spec, &zone(), last.due, now).is_none());
    assert_eq!(next_due(&spec, &zone(), i64::MAX - 26, now), None);
    for invalid in [0, -17, i64::MIN] {
        assert!(moment(&Spec::Every(invalid), &zone(), T0, now).is_none());
    }
}

#[test]
fn separate_days_before_the_dense_window_are_counted_without_replaying_them() {
    let daily = spec_of("daily 13:47");
    let first = schedule::next_after(&daily, T0, &zone()).unwrap();
    let later = first + 19 * crate::zone::DAY;
    let last = moment(&daily, &zone(), first - 61, later + 401).unwrap();
    assert_eq!((last.due, last.passed), (later, 19));
    assert!(moment(&daily, &zone(), last.due, later + 402).is_none());
}
