//! What the adapter of Claude Code says of the person's allowance with the `usage_update` that follows a turn (`fix185` t3, b742): the SDK's
//! rate-limit event in `_meta["_claude/rateLimit"]` (`claude-agent-acp` 0.99.0, `acp-agent.js` 6187): `status` (`allowed`, `allowed_warning`,
//! `rejected`), `resetsAt` in Unix seconds, `rateLimitType` (`five_hour`, `seven_day`, `seven_day_opus`, `seven_day_sonnet`, `overage`) and
//! `utilization`, a fraction from 0 to 1 that Claude Code's own screen multiplies by a hundred. Only the two windows that the chip has are read.
//! What an engine does with it is in `acp/tests/claude_rate_limit.rs`.

use super::*;

const NOW: i64 = 1_790_000_000;

/// The `usage_update` of the adapter with `rate` as the SDK's rate-limit info.
fn update(rate: Value) -> Value {
    json!({"sessionUpdate": "usage_update", "used": 12_000, "size": 200_000, "_meta": {"model": "claude-sonnet-4-5", "_claude/rateLimit": rate}})
}

fn five_hours(used: f32) -> Option<Window> {
    Some(Window { used, resets_at: NOW + 10_000 })
}

#[test]
fn the_five_hours_are_a_window_and_the_fraction_that_the_adapter_says_is_a_percentage() {
    let told = parse_claude_rate_limit(&update(json!({"status": "allowed_warning", "resetsAt": NOW + 10_000, "rateLimitType": "five_hour", "utilization": 0.83})), NOW).unwrap();
    let used = told.five_hour.expect("the hours").used;
    assert!((used - 83.0).abs() < 0.01, "{used}");
    assert_eq!((told.five_hour.unwrap().resets_at, told.week, told.seen_at, told.plan), (NOW + 10_000, None, NOW, None));
}

#[test]
fn the_week_is_its_own_window() {
    let told = parse_claude_rate_limit(&update(json!({"status": "allowed", "resetsAt": NOW + 400_000, "rateLimitType": "seven_day", "utilization": 0.4})), NOW).unwrap();
    assert!(told.five_hour.is_none());
    let week = told.week.expect("the week");
    assert!((week.used - 40.0).abs() < 0.01 && week.resets_at == NOW + 400_000, "{week:?}");
}

#[test]
fn a_window_that_was_refused_is_all_used_with_a_figure_or_none() {
    for rate in [
        json!({"status": "rejected", "resetsAt": NOW + 10_000, "rateLimitType": "five_hour"}),
        json!({"status": "rejected", "resetsAt": NOW + 10_000, "rateLimitType": "five_hour", "utilization": 0.4}),
        json!({"status": "rejected", "resetsAt": NOW + 10_000, "rateLimitType": "five_hour", "utilization": 1}),
    ] {
        assert_eq!(parse_claude_rate_limit(&update(rate.clone()), NOW).and_then(|told| told.five_hour), five_hours(100.0), "{rate}");
    }
}

#[test]
fn what_is_allowed_with_no_figure_says_nothing_of_how_much_is_used() {
    for status in ["allowed", "allowed_warning"] {
        let rate = json!({"status": status, "resetsAt": NOW + 10_000, "rateLimitType": "five_hour"});
        assert_eq!(parse_claude_rate_limit(&update(rate.clone()), NOW), None, "{rate}");
    }
}

#[test]
fn the_other_kinds_of_limit_are_not_a_window_of_the_chip() {
    for kind in ["seven_day_opus", "seven_day_sonnet", "overage", "daily", "", "FIVE_HOUR"] {
        let rate = json!({"status": "allowed_warning", "resetsAt": NOW + 10_000, "rateLimitType": kind, "utilization": 0.9});
        assert_eq!(parse_claude_rate_limit(&update(rate.clone()), NOW), None, "{rate}");
    }
    assert_eq!(parse_claude_rate_limit(&update(json!({"status": "allowed_warning", "resetsAt": NOW + 10_000, "utilization": 0.9})), NOW), None, "no kind is no window");
}

#[test]
fn a_figure_out_of_range_is_what_it_meant_at_the_end_of_it_and_a_time_in_milliseconds_is_one() {
    let told = parse_claude_rate_limit(&update(json!({"status": "allowed_warning", "resetsAt": (NOW + 10_000) * 1000, "rateLimitType": "five_hour", "utilization": 1.4})), NOW).unwrap();
    assert_eq!(told.five_hour, five_hours(100.0));
    let told = parse_claude_rate_limit(&update(json!({"status": "allowed_warning", "resetsAt": NOW + 10_000, "rateLimitType": "five_hour", "utilization": -0.2})), NOW).unwrap();
    assert_eq!(told.five_hour, five_hours(0.0));
    let told = parse_claude_rate_limit(&update(json!({"status": "allowed_warning", "resetsAt": (NOW + 10_000) as f64 + 0.6, "rateLimitType": "five_hour", "utilization": 0.5})), NOW).unwrap();
    assert_eq!(told.five_hour.map(|window| window.resets_at), Some(NOW + 10_000), "a reset with a fraction of a second");
}

#[test]
fn nothing_is_made_up_of_garbage_or_of_an_update_that_has_no_such_meta() {
    for rate in [
        json!(null),
        json!([]),
        json!("allowed"),
        json!({}),
        json!({"rateLimitType": "five_hour", "utilization": 0.5}),
        json!({"rateLimitType": "five_hour", "utilization": 0.5, "resetsAt": "soon"}),
        json!({"rateLimitType": "five_hour", "utilization": 0.5, "resetsAt": -4}),
        json!({"rateLimitType": "five_hour", "utilization": "a lot", "resetsAt": NOW + 10_000}),
        json!({"rateLimitType": "five_hour", "utilization": null, "resetsAt": NOW + 10_000}),
        json!({"rateLimitType": 5, "utilization": 0.5, "resetsAt": NOW + 10_000}),
        json!({"status": 5, "rateLimitType": "five_hour", "resetsAt": NOW + 10_000}),
    ] {
        assert_eq!(parse_claude_rate_limit(&update(rate.clone()), NOW), None, "{rate}");
    }
    for plain in [
        json!({"sessionUpdate": "usage_update", "used": 1, "size": 2}),
        json!({"sessionUpdate": "usage_update", "used": 1, "size": 2, "_meta": null}),
        json!({"sessionUpdate": "usage_update", "used": 1, "size": 2, "_meta": []}),
        json!({"sessionUpdate": "usage_update", "used": 1, "size": 2, "_meta": {"model": "x"}}),
        json!(null),
        json!("usage_update"),
    ] {
        assert_eq!(parse_claude_rate_limit(&plain, NOW), None, "{plain}");
    }
}

#[test]
fn what_the_adapter_told_is_kept_where_the_chip_reads_it_and_the_two_windows_come_together() {
    let dir = std::env::temp_dir().join(format!("cursio-limits-adapter-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let usage = usage_dir_in(&dir);
    let five = parse_claude_rate_limit(&update(json!({"status": "allowed_warning", "resetsAt": NOW + 10_000, "rateLimitType": "five_hour", "utilization": 0.5})), NOW).unwrap();
    save_claude(&usage, &five, NOW).unwrap();
    assert_eq!(read_claude(&usage, NOW).map(|told| (told.five_hour, told.week)), Some((five_hours(50.0), None)));
    let week = parse_claude_rate_limit(&update(json!({"status": "allowed", "resetsAt": NOW + 400_000, "rateLimitType": "seven_day", "utilization": 0.25})), NOW + 5).unwrap();
    save_claude(&usage, &week, NOW + 5).unwrap();
    let kept = read_claude(&usage, NOW + 6).expect("both are kept");
    assert_eq!(kept.five_hour, five_hours(50.0), "the hours that were told before stay");
    assert_eq!(kept.week, Some(Window { used: 25.0, resets_at: NOW + 400_000 }));
    // A window that has reset is not what is used now.
    assert_eq!(read_claude(&usage, NOW + 20_000).map(|told| (told.five_hour, told.week.map(|window| window.used))), Some((None, Some(25.0))));
    // The chip has words for what was kept.
    assert!(said(&kept, NOW + 6, 0).is_some());
    let _ = fs::remove_dir_all(&dir);
}
