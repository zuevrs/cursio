//! A window that used nothing is a figure, and a window that was not told, was told wrong, or has reset since is not one: nothing is ever made into a 0%. The tests go from what an agent prints
//! (Claude Code, Codex, the documents of omp and Grok) to what the card says; each has a clock of its own and reads no file and no feed. Every document here is made up in the shape the readers
//! name, and nothing was printed by a real program.

use super::*;
use serde_json::{Value, json};

const NOW: i64 = 1_790_000_000;
const THREE_DAYS: i64 = 3 * 86_400;

/// One window as Claude Code gives it to its status line: how much is used (as the JSON of the figure) and when it resets.
fn claude_window(used: &str, resets_in: i64) -> String {
    format!(r#"{{"used_percentage":{used},"resets_at":{}}}"#, NOW + resets_in)
}

/// What Claude Code gives its status line, each window as its JSON or `null` where it says none, as it was told at `NOW`.
fn claude_says(five: &str, week: &str) -> Option<Limits> {
    parse_claude_statusline(&format!(r#"{{"rate_limits":{{"five_hour":{five},"seven_day":{week}}}}}"#)).map(|told| Limits { seen_at: NOW, ..told })
}

#[test]
fn a_window_of_claude_code_that_used_nothing_is_a_zero_on_the_card() {
    let told = claude_says(&claude_window("0", 3600), &claude_window("41.2", THREE_DAYS)).expect("two windows");
    assert_eq!((told.five_hour.map(|window| window.used), told.week.map(|window| window.used)), (Some(0.0), Some(41.2)));
    let card = said(&told, NOW, 0).expect("windows that have not reset");
    assert_eq!(card.five.as_ref().map(|part| (part.percent, part.fill)), Some((0, 0.0)), "nothing used is a figure and it is on the card");
    assert_eq!(card.pressing().map(|share| (share.period, share.part.percent)), Some((Period::Week, 41)), "and the week, which has more used, is what presses");
    // Where nothing else is told the zero is what is said, and no other window is made up beside it.
    let only = said(&claude_says(&claude_window("0", 3600), "null").expect("one window"), NOW, 0).unwrap();
    assert_eq!(only.pressing().map(|share| (share.period, share.part.percent)), Some((Period::Five, 0)));
    assert!(only.week.is_none() && only.month.is_none());
    assert_eq!(left_words(&only).as_deref(), Some("100% left"));
}

#[test]
fn a_window_of_claude_code_that_is_not_told_or_is_told_wrong_is_none_and_never_a_zero() {
    let week = claude_window("41.2", THREE_DAYS);
    for wrong in [
        r#"{"used_percentage":"0","resets_at":1790003600}"#,
        r#"{"used_percentage":null,"resets_at":1790003600}"#,
        r#"{"resets_at":1790003600}"#,
        r#"{"used_percentage":0}"#,
        r#"{"used_percentage":0,"resets_at":null}"#,
        "5",
        "[]",
        "null",
    ] {
        let told = claude_says(wrong, &week).unwrap_or_else(|| panic!("the week is told: {wrong}"));
        assert_eq!(told.five_hour, None, "{wrong}");
        assert_eq!(said(&told, NOW, 0).map(|card| card.five), Some(None), "{wrong}");
    }
    assert!(claude_says(r#"{"used_percentage":0}"#, "null").is_none(), "a figure with no time to reset says nothing at all");
}

#[test]
fn a_window_that_has_reset_is_not_a_zero_and_not_a_figure_of_the_card() {
    // The 5 hours were told at 70% and are over; the week was told at 20% and is not.
    let told = claude_says(&claude_window("70", -1), &claude_window("20", THREE_DAYS)).expect("two windows were told");
    assert_eq!(told.five_hour.map(|window| window.used), Some(70.0), "what the agent said is what it said");
    let card = said(&told, NOW, 0).unwrap();
    assert!(card.five.is_none(), "a window that is over is not a 0% of a window that has begun: nothing is known of it");
    assert_eq!(card.shares().len(), 1);
    // At the very time of the reset it is over, and a window that resets in a second is not.
    assert!(said(&claude_says(&claude_window("70", 0), "null").unwrap(), NOW, 0).is_none());
    assert!(said(&claude_says(&claude_window("70", 1), "null").unwrap(), NOW, 0).is_some());
    // A window that says its reset is the first second of 1970 is over too, whatever the figure.
    let at_epoch = claude_says(r#"{"used_percentage":0,"resets_at":0}"#, &claude_window("20", THREE_DAYS)).unwrap();
    assert!(said(&at_epoch, NOW, 0).unwrap().five.is_none());
}

/// What Codex's server says of the limits, each window as its JSON or `null`.
fn codex_says(primary: Value, secondary: Value) -> Option<Limits> {
    parse_codex_rate_limits_read(&json!({"rateLimits": {"primary": primary, "secondary": secondary}}), NOW)
}

fn codex_window(used: Value, minutes: i64, resets_in: i64) -> Value {
    json!({"usedPercent": used, "windowDurationMins": minutes, "resetsAt": NOW + resets_in})
}

#[test]
fn codex_telling_nothing_used_in_two_windows_is_two_zeros() {
    let told = codex_says(codex_window(json!(0), 300, 3600), codex_window(json!(0), 10_080, THREE_DAYS)).expect("two windows");
    assert_eq!(told.five_hour, Some(Window { used: 0.0, resets_at: NOW + 3600 }));
    assert_eq!(told.week, Some(Window { used: 0.0, resets_at: NOW + THREE_DAYS }));
    let card = said(&told, NOW, 0).unwrap();
    assert_eq!(card.shares().iter().map(|share| (share.period, share.part.percent)).collect::<Vec<_>>(), vec![(Period::Five, 0), (Period::Week, 0)]);
    assert_eq!(card.pressing().map(|share| share.period), Some(Period::Five), "at one figure the 5 hours, which the card lists first");
}

#[test]
fn a_window_of_codex_with_no_figure_or_a_figure_that_is_no_number_is_none_and_never_a_zero() {
    let week = codex_window(json!(8), 10_080, THREE_DAYS);
    for wrong in [json!(null), json!("0"), json!(""), json!([]), json!({})] {
        let told = codex_says(codex_window(wrong.clone(), 300, 3600), week.clone()).expect("the week is told");
        assert_eq!((told.five_hour, told.week.map(|window| window.used)), (None, Some(8.0)), "{wrong}");
    }
    let no_figure = json!({"windowDurationMins": 300, "resetsAt": NOW + 3600});
    assert_eq!(codex_says(no_figure, week).expect("the week is told").five_hour, None, "a window with no figure key");
    let no_reset = json!({"usedPercent": 0, "windowDurationMins": 300});
    assert_eq!(codex_says(no_reset, Value::Null), None, "a figure of 0 that cannot be put in time is not told");
}

/// A document of omp's with one limit of the 5 hours, whose amount is `amount`.
fn omp_says(amount: Value) -> Option<Limits> {
    let limit = json!({
        "id": "anthropic:5h",
        "label": "5h",
        "scope": {"provider": "anthropic", "windowId": "5h"},
        "window": {"id": "5h", "label": "5h", "durationMs": 300 * 60_000, "resetsAt": (NOW + 3600) * 1000},
        "amount": amount,
        "status": "ok"
    });
    let document = json!({"generatedAt": NOW * 1000, "reports": [{"provider": "anthropic", "fetchedAt": NOW * 1000, "limits": [limit]}], "accountsWithoutUsage": [], "disabledCredentials": [], "capacity": {}});
    usage_json::read(usage_json::Style::Omp, &document.to_string(), Some(true), NOW).ok()
}

#[test]
fn a_document_that_says_nothing_used_in_any_of_its_ways_is_a_zero_and_one_that_says_nothing_is_none() {
    for zero in [
        json!({"usedFraction": 0.0, "unit": "percent"}),
        json!({"usedPercent": 0}),
        json!({"used": 0, "limit": 200}),
        json!({"remaining": 200, "limit": 200}),
        json!({"remainingFraction": 1.0}),
        json!({"remainingPercent": 100}),
    ] {
        let told = omp_says(zero.clone()).unwrap_or_else(|| panic!("a quota that used nothing is told: {zero}"));
        assert_eq!(told.five_hour, Some(Window { used: 0.0, resets_at: NOW + 3600 }), "{zero}");
    }
    for none in [
        json!({"unit": "percent"}),
        json!({"used": 0}),
        json!({"used": 0, "limit": 0}),
        json!({"remaining": 0}),
        json!({"usedFraction": null}),
        json!({"usedFraction": "0"}),
        json!({"usedPercent": -3}),
    ] {
        assert_eq!(omp_says(none.clone()), None, "a quota that says no share of its own is no zero: {none}");
    }
}

#[test]
fn a_zero_kept_with_a_zero_is_a_zero_and_a_window_only_fills_up() {
    let window = |used: f32| Some(Window { used, resets_at: NOW + 3600 });
    let nothing = Limits { five_hour: window(0.0), seen_at: NOW, ..Limits::default() };
    let later = Limits { five_hour: window(0.0), seen_at: NOW + 5, ..Limits::default() };
    assert_eq!(merge(&nothing, later, NOW).five_hour, window(0.0), "it does not become none");
    let used = Limits { five_hour: window(30.0), seen_at: NOW, ..Limits::default() };
    let older_news = Limits { five_hour: window(0.0), seen_at: NOW + 5, ..Limits::default() };
    assert_eq!(merge(&used, older_news, NOW).five_hour, window(30.0), "a reading of the same window that says less is an older one");
    // A window that the new reading leaves out is kept while it is in the future, and not after: it is not turned into a zero either way.
    let week_only = Limits { week: Some(Window { used: 5.0, resets_at: NOW + THREE_DAYS }), seen_at: NOW + 9, ..Limits::default() };
    assert_eq!(merge(&used, week_only.clone(), NOW).five_hour, window(30.0));
    assert_eq!(merge(&used, week_only, NOW + 3600).five_hour, None);
}
