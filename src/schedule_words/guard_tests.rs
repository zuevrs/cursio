//! An Automation that the guard switched off says so where the others say when they come, on its card, and in its history. The words are read against the plain "Off" and against
//! each other, never as letters: what the guard tells is the number of failures, taken from the one constant that the scheduler counts with.

use super::*;
use crate::config::Config;

fn entry(enabled: bool) -> ScheduleConfig {
    Config::parse(&format!("[[schedule]]\nname = \"nightly\"\nwhen = \"every 30m\"\ntz = \"UTC\"\ncommand = \"make\"\nenabled = {enabled}\n")).unwrap().schedules.list.remove(0)
}

fn line(id: u64, status: Status, why: &str) -> Run {
    Run { id, schedule: "nightly".into(), started: 9_000 + id as i64, finished: Some(9_005 + id as i64), status, why: why.into(), seats: Vec::new(), note: Some("exit 3".into()), read: true, finding: None, spent: None }
}

#[test]
fn an_automation_that_the_guard_switched_off_says_why_where_it_would_say_off() {
    let now = 10_000;
    let plain = next_words(&entry(false), &[], now);
    let failed = [line(1, Status::Failed, "schedule"), line(2, Status::Failed, "schedule"), line(3, Status::Failed, "schedule")];
    assert_eq!(next_words(&entry(false), &failed, now), plain, "three failures and no line of the guard: someone switched it off");
    let mut history = failed.to_vec();
    history.push(line(4, Status::Skipped, runs::GUARD));
    let guarded = next_words(&entry(false), &history, now);
    assert_ne!(guarded, plain, "the line of the guard is what says it");
    assert!(guarded.contains(&runs::GUARD_AFTER.to_string()), "{guarded}");
    assert!(guard_words().contains(&runs::GUARD_AFTER.to_string()), "{}", guard_words());
    // Switched on again by a person, it is on and says when: the line of the guard is the last word of an Automation that stays off.
    assert_ne!(next_words(&entry(true), &history, now), guarded);
}

#[test]
fn the_line_of_the_guard_is_in_the_history_as_what_it_is_and_the_last_run_is_the_one_before_it() {
    let now = 10_000;
    let history = [line(1, Status::Failed, "schedule"), line(2, Status::Skipped, runs::GUARD)];
    let said = history_words(&history[1], now);
    assert!(said.contains(&runs::GUARD_AFTER.to_string()), "{said}");
    assert_ne!(said, history_words(&Run { why: "schedule".into(), ..history[1].clone() }, now), "it is told as the switch-off and not as a skipped run");
    assert_eq!(last_words(&history, "nightly", now), last_words(&history[..1], "nightly", now), "the guard's line is no run");
}
