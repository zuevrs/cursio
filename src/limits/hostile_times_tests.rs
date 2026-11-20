//! A reset time that no calendar holds (the audit `night_hostile_sessions`, second pass). The time that an agent says its window resets at is a number
//! of its own: Claude Code's status line says it, the adapter of Claude Code and the rate limits of Codex say it, and it is told as a time of day in the
//! card of the plan and in the plan of a Thread that goes on when the limit is reset. The sum of 1970 and a number of seconds past the year 30828
//! panics on Windows, and past the year 9999 it is no date. Such a number is no window, and the window beside it is still one.

use super::*;

const NOW: i64 = 1_790_000_000;
const WEEK_AT: i64 = 1_790_600_000;

/// What no clock or calendar holds, written as a file may write it: seconds, milliseconds, past what a 64-bit number holds as a whole number.
const NO_TIME: [&str; 6] = ["253402300800000", "1000000000000000", "1e19", "9223372036854775807", "18446744073709551615", "1.7976931348623157e308"];

fn statusline(five_hour_at: &str) -> String {
    format!(
        r#"{{"rate_limits":{{"five_hour":{{"used_percentage":12,"resets_at":{five_hour_at}}},"seven_day":{{"used_percentage":3,"resets_at":{WEEK_AT}}}}}}}"#
    )
}

#[test]
fn a_status_line_that_says_a_reset_that_no_calendar_holds_has_no_five_hours_and_keeps_its_week() {
    for resets_at in NO_TIME {
        let told = parse_claude_statusline(&statusline(resets_at)).unwrap_or_else(|| panic!("{resets_at}: the week is a window"));
        assert_eq!(told.five_hour, None, "{resets_at}");
        assert_eq!(told.week, Some(Window { used: 3.0, resets_at: WEEK_AT }), "{resets_at}");
    }
    let alone = format!(r#"{{"rate_limits":{{"five_hour":{{"used_percentage":12,"resets_at":{}}}}}}}"#, NO_TIME[0]);
    assert!(parse_claude_statusline(&alone).is_none(), "a status line with no window left says nothing");
}

#[test]
fn the_last_second_of_the_year_9999_is_a_time_and_a_second_more_is_milliseconds_of_an_early_year() {
    let told = parse_claude_statusline(&statusline("253402300799999")).expect("a window");
    assert_eq!(told.five_hour, Some(Window { used: 12.0, resets_at: 253_402_300_799 }), "the last millisecond that a calendar of four digits holds");
    let told = parse_claude_statusline(&statusline("253402300800")).expect("a window");
    assert_eq!(told.five_hour, Some(Window { used: 12.0, resets_at: 253_402_300 }), "past 100,000,000,000 is milliseconds, as it was");
}

#[test]
fn the_rate_limits_of_codex_that_say_a_reset_that_no_calendar_holds_have_no_such_window() {
    for resets_at in NO_TIME {
        let said = format!(
            r#"{{"rateLimits":{{"primary":{{"usedPercent":42,"windowDurationMins":300,"resetsAt":{resets_at}}},"secondary":{{"usedPercent":15,"windowDurationMins":10080,"resetsAt":{WEEK_AT}}}}}}}"#
        );
        let value: Value = serde_json::from_str(&said).unwrap();
        let told = parse_codex_rate_limits_read(&value, NOW).unwrap_or_else(|| panic!("{resets_at}: the week is a window"));
        assert_eq!(told.five_hour, None, "{resets_at}");
        assert_eq!(told.week, Some(Window { used: 15.0, resets_at: WEEK_AT }), "{resets_at}");
        // The reset that is told as a time after it was written has no more to go by than the one that is told as a moment.
        let after = format!(r#"{{"rateLimits":{{"primary":{{"used_percent":42,"window_minutes":300,"resets_in_seconds":{resets_at}}}}}}}"#);
        let value: Value = serde_json::from_str(&after).unwrap();
        assert!(parse_codex_rate_limits_read(&value, NOW).is_none(), "{resets_at}: after it was told");
    }
}

#[test]
fn the_adapter_of_claude_code_that_says_a_reset_that_no_calendar_holds_says_no_window() {
    for resets_at in [json!(u64::MAX), json!(i64::MAX), json!(253_402_300_800_000_u64), json!(1e19)] {
        let update = json!({"sessionUpdate": "usage_update", "used": 12_000, "size": 200_000, "_meta": {"model": "claude-sonnet-4-5", "_claude/rateLimit": {
            "status": "allowed", "resetsAt": resets_at, "rateLimitType": "five_hour", "utilization": 0.4}}});
        let told = parse_claude_rate_limit(&update, NOW);
        assert!(told.as_ref().is_none_or(|told| told.five_hour.is_none()), "{resets_at}: {told:?}");
    }
}

#[test]
fn a_time_written_with_more_digits_than_a_calendar_holds_is_no_time() {
    // The sum of the days of seventeen digits of years is past what a 64-bit number holds: it wrapped, and it panicked where the sums are checked.
    for text in [
        "99999999999999999-01-01T00:00:00Z",
        "10000-01-01T00:00:00Z",
        "2026-10-12T99999999999999999:00:00Z",
        "2026-10-12T10:99999999999999999:00Z",
        "2026-10-12T10:00:99999999999999999Z",
        "2026-10-12T10:00:00+99999999999999999:00",
        "2026-10-12T10:00:00+03:99999999999999999",
    ] {
        assert_eq!(rfc3339(text), None, "{text}");
    }
    assert_eq!(rfc3339("9999-12-31T23:59:59Z"), Some(253_402_300_799), "the last second that a calendar of four digits holds is one");
    assert_eq!(rfc3339("0001-01-01T00:00:00Z"), Some(-62_135_596_800), "and the first of the years is");
}
