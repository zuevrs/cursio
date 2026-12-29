//! Claude Code's own account of its allowance reaches the chip over the field with no hook installed (`fix185` t3, b742; the study `research28`).
//!
//! The adapter (`claude-agent-acp` 0.99.0, `acp-agent.js` 6187) sends the SDK's rate-limit event after a turn as a `usage_update` that carries it
//! in `_meta["_claude/rateLimit"]`: `status`, `resetsAt` in Unix seconds, `rateLimitType` and `utilization` (a fraction). The engine read the
//! update for its context and its cost and let that part go, so the 5-hour window and the week of a subscriber showed only where the status line
//! hook of `cursio statusline` was installed. Now the card of Claude Code reads it (`VendorAcpQuirks::allowance_of`) and the engine keeps it in
//! the file that the hook keeps, which the chip reads every minute (`limits::read`, `limits::poll`); a Thread keeps nothing for another agent.

use super::*;
use crate::limits::{self, Window};

/// The program of Claude Code's adapter as a Thread starts it.
fn claude() -> Options {
    Options { command: vec!["npx".into(), "-y".into(), "@agentclientprotocol/claude-agent-acp".into()], ..chatty() }
}

/// The `usage_update` of the adapter after a turn, with the SDK's rate-limit info in it.
fn usage_with(rate: Value) -> Value {
    json!({"sessionUpdate": "usage_update", "used": 31_000, "size": 200_000, "_meta": {"model": "claude-sonnet-4-5", "_claude/rateLimit": rate}})
}

/// A Thread of Claude Code that is up, with the folder that its engine keeps what it learns in.
fn up(label: &str) -> (Talk, crate::thread_usage::TestUsageDirGuard, std::path::PathBuf) {
    let guard = crate::thread_usage::use_test_dir(label);
    let usage = limits::usage_dir_in(&crate::thread_usage::state_dir().expect("the test folder"));
    let mut talk = Talk::new(claude());
    talk.up();
    talk.heard();
    (talk, guard, usage)
}

fn five_hour_rate(utilization: f64, resets_at: i64) -> Value {
    json!({"status": "allowed_warning", "resetsAt": resets_at, "rateLimitType": "five_hour", "utilization": utilization})
}

#[test]
fn the_hours_that_the_adapter_tells_after_a_turn_are_kept_for_the_chip() {
    let (mut talk, _guard, usage) = up("rate-hours");
    let now = limits::now();
    talk.update(usage_with(five_hour_rate(0.83, now + 3 * 3600)));
    let told = limits::read_claude(&usage, now).expect("what the adapter told is kept where the chip reads it");
    let hours = told.five_hour.expect("the hours");
    assert!((hours.used - 83.0).abs() < 0.01 && hours.resets_at == now + 3 * 3600, "{hours:?}");
    assert_eq!(told.week, None);
    assert!(told.seen_at >= now, "it says when it was told: {told:?}");
    // The chip has words for it, and the window is told what it was told before: the context and nothing else changed.
    assert!(limits::said(&told, now, 0).is_some(), "{told:?}");
    let heard = talk.heard();
    assert!(heard.iter().any(|event| matches!(event, chat::Event::Usage { used: 31_000, size: 200_000, .. })), "{heard:?}");
}

#[test]
fn the_week_comes_to_the_hours_in_the_same_file_and_a_figure_only_goes_up_in_a_window() {
    let (mut talk, _guard, usage) = up("rate-week");
    let now = limits::now();
    talk.update(usage_with(five_hour_rate(0.5, now + 3600)));
    talk.update(usage_with(json!({"status": "allowed", "resetsAt": now + 4 * 86_400, "rateLimitType": "seven_day", "utilization": 0.3})));
    // A turn of another Thread that knew less says less of the same window: it is the greater that stays (`limits::merge`).
    talk.update(usage_with(five_hour_rate(0.4, now + 3600)));
    let told = limits::read_claude(&usage, now).expect("kept");
    assert_eq!(told.five_hour.map(|window| window.resets_at), Some(now + 3600));
    assert!((told.five_hour.unwrap().used - 50.0).abs() < 0.01, "{told:?}");
    assert_eq!(told.week.map(|window| window.resets_at), Some(now + 4 * 86_400));
    assert!((told.week.unwrap().used - 30.0).abs() < 0.01, "{told:?}");
}

#[test]
fn a_window_that_was_refused_is_all_used() {
    let (mut talk, _guard, usage) = up("rate-refused");
    let now = limits::now();
    talk.update(usage_with(json!({"status": "rejected", "resetsAt": now + 1800, "rateLimitType": "five_hour"})));
    assert_eq!(limits::read_claude(&usage, now).and_then(|told| told.five_hour), Some(Window { used: 100.0, resets_at: now + 1800 }));
}

#[test]
fn what_is_said_of_nothing_the_chip_has_is_not_kept() {
    let (mut talk, _guard, usage) = up("rate-nothing");
    let now = limits::now();
    for rate in [
        json!({"status": "allowed", "resetsAt": now + 3600, "rateLimitType": "five_hour"}),
        json!({"status": "allowed_warning", "resetsAt": now + 3600, "rateLimitType": "seven_day_opus", "utilization": 0.9}),
        json!({"status": "allowed_warning", "resetsAt": now + 3600, "rateLimitType": "overage", "utilization": 0.9}),
        json!({"status": "allowed_warning", "rateLimitType": "five_hour", "utilization": 0.9}),
        json!("garbage"),
    ] {
        talk.update(usage_with(rate.clone()));
        assert_eq!(limits::read_claude(&usage, now), None, "{rate}");
    }
    // An update with no rate limit in it, which is what most of them are, is the context as before.
    talk.update(json!({"sessionUpdate": "usage_update", "used": 40_000, "size": 200_000}));
    assert_eq!(limits::read_claude(&usage, now), None);
    assert!(!usage.exists(), "nothing was written: {usage:?}");
}

#[test]
fn another_agent_that_says_the_same_in_its_own_updates_is_not_taken_for_claude_code() {
    let guard = crate::thread_usage::use_test_dir("rate-other");
    let usage = limits::usage_dir_in(&crate::thread_usage::state_dir().expect("the test folder"));
    for command in [vec!["/opt/fake/agent".to_string(), "--acp".to_string()], vec!["codex-acp".to_string()], vec!["omp".to_string(), "acp".to_string()]] {
        let mut talk = Talk::new(Options { command: command.clone(), ..chatty() });
        talk.up();
        talk.heard();
        let now = limits::now();
        talk.update(usage_with(five_hour_rate(0.83, now + 3600)));
        assert_eq!(limits::read_claude(&usage, now), None, "{command:?}");
    }
    assert!(!usage.exists(), "{usage:?}");
    drop(guard);
}

#[test]
fn what_a_session_that_is_loaded_tells_again_is_the_past_and_is_not_kept() {
    let guard = crate::thread_usage::use_test_dir("rate-replay");
    let usage = limits::usage_dir_in(&crate::thread_usage::state_dir().expect("the test folder"));
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..claude() });
    up_with(&mut talk, json!({"loadSession": true}));
    let now = limits::now();
    in_session(&mut talk, "sess-9", usage_with(five_hour_rate(0.9, now + 3600)));
    assert_eq!(limits::read_claude(&usage, now), None, "the figure of an old turn is not what is used now");
    drop(guard);
}
