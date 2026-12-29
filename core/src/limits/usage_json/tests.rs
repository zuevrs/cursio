//! What the two programs' documents say of a plan, read from stand-ins. The two real answers (the state of an account with no plan data) are pinned as they were printed; the documents with limits are made up in
//! the shape that the names of the reader say (nothing here was printed by a real program), so what they pin is what the reader accepts and what it leaves out, never what a program says.

use super::*;
use serde_json::json;

const NOW: i64 = 1_796_829_787;

/// What `grok usage --json` printed for an account with no plan data.
const GROK_NO_DATA: &str = r#"{"status":"noBillingData"}"#;

/// What `omp usage --json --redact` printed for an account with no limits to tell (the times are epoch milliseconds).
const OMP_NO_DATA: &str = r#"{"generatedAt":1796829787391,"reports":[{"provider":"ollama","fetchedAt":1796829787388,"limits":[],"notes":["Ollama does not expose a standalone quota usage API; per-response token usage is reported during requests."]}],"accountsWithoutUsage":[],"disabledCredentials":[],"capacity":{}}"#;

fn omp(reports: Vec<Value>) -> String {
    json!({"generatedAt": NOW * 1000, "reports": reports, "accountsWithoutUsage": [], "disabledCredentials": [], "capacity": {}}).to_string()
}

fn report(provider: &str, limits: Vec<Value>) -> Value {
    json!({"provider": provider, "fetchedAt": NOW * 1000, "limits": limits})
}

/// One limit of omp's report: its window by name and length in minutes, the fraction of it that is used and when it resets (epoch milliseconds).
fn limit(provider: &str, window: &str, minutes: i64, used: f64, resets_in: i64) -> Value {
    json!({
        "id": format!("{provider}:{window}"),
        "label": window,
        "scope": {"provider": provider, "windowId": window},
        "window": {"id": window, "label": window, "durationMs": minutes * 60_000, "resetsAt": (NOW + resets_in) * 1000},
        "amount": {"usedFraction": used, "unit": "percent"},
        "status": "ok"
    })
}

fn told(style: Style, text: &str) -> Result<Limits, Failure> {
    read(style, text, Some(true), NOW)
}

fn used_of_window(window: Option<Window>) -> Option<(f32, i64)> {
    window.map(|window| (window.used, window.resets_at - NOW))
}

#[test]
fn the_two_answers_that_were_printed_say_no_limit_and_nothing_is_made_of_them() {
    assert_eq!(told(Style::Grok, GROK_NO_DATA), Err(Failure::NoQuotas(String::new())));
    assert_eq!(told(Style::Omp, OMP_NO_DATA), Err(Failure::NoQuotas(String::new())));
    // Whichever program's reader meets them: neither document holds a figure, so none is read out of it.
    assert_eq!(told(Style::Omp, GROK_NO_DATA), Err(Failure::NoQuotas(String::new())));
    assert_eq!(told(Style::Grok, OMP_NO_DATA), Err(Failure::NoQuotas(String::new())));
}

#[test]
fn omps_limits_are_the_windows_of_the_card_by_their_length_and_the_most_used_one_of_a_window_is_its_own() {
    let text = omp(vec![report(
        "anthropic",
        vec![
            limit("anthropic", "5h", 300, 0.25, 3600),
            limit("anthropic", "5h", 300, 0.5, 7200),
            limit("anthropic", "7d", 10_080, 0.125, 3 * 86_400),
            limit("anthropic", "30d", 43_200, 1.0, 20 * 86_400),
        ],
    )]);
    let found = told(Style::Omp, &text).expect("four limits of one provider");
    assert_eq!(used_of_window(found.five_hour), Some((50.0, 7200)), "of two accounts in a window the more used one");
    assert_eq!(used_of_window(found.week), Some((12.5, 3 * 86_400)));
    assert_eq!(used_of_window(found.month), Some((100.0, 20 * 86_400)));
    assert_eq!((found.seen_at, found.plan.as_deref()), (NOW, Some("anthropic")), "the provider is told where every window is its");
}

#[test]
fn two_providers_are_one_card_and_none_is_named_for_it() {
    let text = omp(vec![
        report("anthropic", vec![limit("anthropic", "5h", 300, 0.25, 3600)]),
        report("openai-codex", vec![limit("openai-codex", "5h", 300, 0.75, 1800), limit("openai-codex", "7d", 10_080, 0.5, 86_400)]),
    ]);
    let found = told(Style::Omp, &text).expect("limits of two providers");
    assert_eq!(used_of_window(found.five_hour), Some((75.0, 1800)));
    assert_eq!(used_of_window(found.week), Some((50.0, 86_400)));
    assert_eq!(found.plan, None, "the windows are of two providers");
    let only_week = omp(vec![report("anthropic", vec![limit("anthropic", "5h", 300, 0.25, 3600)]), report("openai-codex", vec![limit("openai-codex", "7d", 10_080, 0.5, 86_400)])]);
    assert_eq!(told(Style::Omp, &only_week).expect("two").plan, None, "one window each of two providers is no plan of one");
}

#[test]
fn a_share_is_read_from_the_fields_that_name_it_and_from_used_or_remaining_against_the_limit() {
    let at = |amount: Value| {
        let one = json!({"window": {"durationMs": 18_000_000, "resetsAt": (NOW + 600) * 1000}, "amount": amount});
        told(Style::Omp, &omp(vec![report("anthropic", vec![one])])).ok().and_then(|found| used_of_window(found.five_hour)).map(|(used, _)| used)
    };
    assert_eq!(at(json!({"usedFraction": 0.25})), Some(25.0));
    assert_eq!(at(json!({"used_fraction": 0.25})), Some(25.0));
    assert_eq!(at(json!({"remainingFraction": 0.75})), Some(25.0));
    assert_eq!(at(json!({"usedPercent": 25})), Some(25.0));
    assert_eq!(at(json!({"percentUsed": 25.0})), Some(25.0));
    assert_eq!(at(json!({"remainingPercent": 75})), Some(25.0));
    assert_eq!(at(json!({"used": 50, "limit": 200})), Some(25.0));
    assert_eq!(at(json!({"remaining": 150, "limit": 200})), Some(25.0));
    assert_eq!(at(json!({"used": 5, "limit": 0})), None, "a limit of nothing is no share");
    assert_eq!(at(json!({"used": 5})), None, "a figure with nothing to count it against is not a share");
    assert_eq!(at(json!({"usedFraction": 1.5})), None, "a fraction past one is not one");
    assert_eq!(at(json!({"usedPercent": 250})), None, "nor is a percentage past a hundred");
    assert_eq!(at(json!({"usedFraction": "0.25"})), None, "a number that is a string is no number");
    assert_eq!(at(json!({"unit": "percent"})), None);
}

#[test]
fn an_account_past_its_limit_is_all_used_and_keeps_its_row() {
    let at = |amount: Value| {
        let one = json!({"window": {"durationMs": 18_000_000, "resetsAt": (NOW + 600) * 1000}, "amount": amount});
        told(Style::Omp, &omp(vec![report("anthropic", vec![one])])).ok().and_then(|found| used_of_window(found.five_hour)).map(|(used, _)| used)
    };
    assert_eq!(at(json!({"used": 250, "limit": 200})), Some(100.0), "used past the limit");
    assert_eq!(at(json!({"remaining": -50, "limit": 200})), Some(100.0), "remaining below nothing is the same overage");
    assert_eq!(at(json!({"used": 200, "limit": 200})), Some(100.0), "at the limit is all used as well");
    assert_eq!(at(json!({"used": 1e30, "limit": 200})), Some(100.0), "however far past it");
    assert_eq!(at(json!({"used": -50, "limit": 200})), None, "a figure below nothing is still no share");
    // A fraction or a percentage that names itself and is out of range stays out (pinned by the test above), as it may be a unit that is read wrong.
}

#[test]
fn a_reset_is_a_time_in_seconds_or_milliseconds_or_a_date_or_the_time_that_is_left() {
    let at = |window: Value| {
        let one = json!({"amount": {"usedFraction": 0.5}, "window": window});
        told(Style::Omp, &omp(vec![report("anthropic", vec![one])])).ok().and_then(|found| used_of_window(found.five_hour)).map(|(_, resets_in)| resets_in)
    };
    let length = json!(18_000_000);
    assert_eq!(at(json!({"durationMs": length, "resetsAt": (NOW + 600) * 1000})), Some(600), "milliseconds");
    assert_eq!(at(json!({"durationMs": length, "resetsAt": NOW + 600})), Some(600), "seconds");
    assert_eq!(at(json!({"durationMs": length, "resetAt": "2026-12-09T16:23:07Z"})), Some(NOW_PLUS_DATE), "a date and a time");
    assert_eq!(at(json!({"durationMs": length, "resetInMs": 90_000})), Some(90), "the time that is left, in milliseconds");
    assert_eq!(at(json!({"durationMs": length, "resetsInSeconds": 90})), Some(90), "in seconds");
    assert_eq!(at(json!({"durationMs": length})), None, "no time says no window");
    assert_eq!(at(json!({"durationMs": length, "resetsAt": -5})), None);
    assert_eq!(at(json!({"durationMs": length, "resetsAt": 9e30})), None, "a time that no calendar holds");
    assert_eq!(at(json!({"durationMs": length, "resetsAt": "soon"})), None);
    assert_eq!(at(json!({"durationMs": length, "resetInMs": -1})), None);
    assert_eq!(at(json!({"durationMs": length, "resetInMs": 1e300})), None);
    assert_eq!(at(json!({"durationMs": length, "resetsAt": NOW - 1})), None, "a window that has reset is the next one, of which nothing is known");
}

/// The date in the test above, as seconds after `NOW` (which is 2026-12-09T15:23:07Z).
const NOW_PLUS_DATE: i64 = 3600;

#[test]
fn a_quota_of_another_span_or_with_less_to_say_is_left_out_and_never_put_under_a_window_that_is_not_its() {
    let one = |window: Value| {
        let limit = json!({"amount": {"usedFraction": 0.5}, "window": window});
        told(Style::Omp, &omp(vec![report("anthropic", vec![limit])]))
    };
    let resets = (NOW + 600) * 1000;
    assert!(one(json!({"durationMs": 86_400_000, "resetsAt": resets})).is_err(), "a window of a day is none of the three");
    assert!(one(json!({"durationMs": 3_600_000, "resetsAt": resets})).is_err(), "nor an hour");
    assert!(one(json!({"id": "daily", "resetsAt": resets})).is_err(), "nor a window that is named so, with no length");
    assert!(one(json!({"label": "Requests per minute", "resetsAt": resets})).is_err());
    assert!(one(json!({"label": "1 hour", "resetsAt": resets})).is_err());
    assert!(one(json!({"durationMs": 18_000_000})).is_err(), "no reset");
    let no_share = json!({"window": {"durationMs": 18_000_000, "resetsAt": resets}, "amount": {"unit": "tokens"}, "status": "unknown"});
    assert!(told(Style::Omp, &omp(vec![report("anthropic", vec![no_share])])).is_err(), "no share");
    // A length that is a little off the span is still it: five hours as 299 minutes, a week as 168 hours, a month as 30 days.
    assert!(one(json!({"durationMs": 299 * 60_000, "resetsAt": resets})).expect("five hours").five_hour.is_some());
    assert!(one(json!({"windowHours": 168, "resetsAt": resets})).expect("a week").week.is_some());
    assert!(one(json!({"windowMinutes": 43_200, "resetsAt": resets})).expect("a month").month.is_some());
}

#[test]
fn a_window_that_gives_no_length_is_told_by_its_name_and_where_it_has_none_by_when_it_resets() {
    let by = |name: Option<&str>, resets_in: i64| {
        let mut one = json!({"amount": {"usedFraction": 0.5}, "window": {"resetsAt": (NOW + resets_in) * 1000}});
        if let Some(name) = name {
            one["label"] = json!(name);
        }
        let found = told(Style::Omp, &omp(vec![report("anthropic", vec![one])])).ok()?;
        [found.five_hour.map(|_| "5h"), found.week.map(|_| "week"), found.month.map(|_| "month")].into_iter().flatten().next()
    };
    for name in ["5h", "5 Hour limit", "five_hour", "Five-Hour"] {
        assert_eq!(by(Some(name), 30 * 86_400), Some("5h"), "{name}");
    }
    for name in ["weekly", "7d", "7 day", "Week", "seven days"] {
        assert_eq!(by(Some(name), 3600), Some("week"), "{name}");
    }
    for name in ["monthly", "30d", "30 days", "Month"] {
        assert_eq!(by(Some(name), 3600), Some("month"), "{name}");
    }
    assert_eq!(by(None, 3600), Some("5h"));
    assert_eq!(by(None, 3 * 86_400), Some("week"));
    assert_eq!(by(None, 20 * 86_400), Some("month"));
    assert_eq!(by(Some("Sonnet"), 3600), Some("5h"), "a name that says no window leaves it to the reset");
}

#[test]
fn a_document_of_groks_whose_shape_is_not_known_is_looked_through_for_objects_that_say_both() {
    let text = json!({"status": "ok", "plan": {"name": "Pro"}, "usage": {"usedPercent": 37.5, "resetsAt": "2026-12-09T16:23:07Z"}}).to_string();
    let found = told(Style::Grok, &text).expect("one object that says both");
    assert_eq!((found.five_hour, found.week, found.month), (Some(Window { used: 37.5, resets_at: NOW + 3600 }), None, None));
    assert_eq!(found.plan, None, "Grok names no provider");
    let two = json!({"windows": [{"name": "weekly", "percentUsed": 10, "resetsIn": 300_000}, {"name": "5h", "percentUsed": 60, "resetsAt": NOW + 7200}], "capacity": {"note": "x"}}).to_string();
    let found = told(Style::Grok, &two).expect("two windows");
    assert_eq!(used_of_window(found.five_hour), Some((60.0, 7200)));
    assert_eq!(used_of_window(found.week), Some((10.0, 300_000)));
    // omp's reader reads only where omp keeps its limits, so a figure elsewhere in its document is not a limit.
    let elsewhere = json!({"capacity": {"anthropic": {"usedPercent": 99, "resetsAt": NOW + 3600}}, "reports": [report("anthropic", vec![])]}).to_string();
    assert_eq!(told(Style::Omp, &elsewhere), Err(Failure::NoQuotas(String::new())));
    assert!(told(Style::Grok, &elsewhere).is_ok(), "where nothing is known of the shape, every object that says both is read");
}

#[test]
fn a_document_that_wants_a_sign_in_says_so_and_what_is_no_document_is_read_as_a_report_of_text() {
    assert_eq!(told(Style::Grok, r#"{"status":"notLoggedIn"}"#), Err(Failure::SignIn));
    assert_eq!(told(Style::Grok, r#"{"status":"unauthenticated"}"#), Err(Failure::SignIn));
    assert_eq!(told(Style::Omp, "Not signed in. Run omp /login first."), Err(Failure::SignIn));
    assert_eq!(read(Style::Grok, "", None, NOW), Err(Failure::Silent));
    assert_eq!(read(Style::Omp, "error: the service is down", Some(false), NOW), Err(Failure::Refused("error: the service is down".to_string())));
    // A notice that the program printed before or after the document does not hide it.
    let text = format!("update available\n{}\nsee the notes", omp(vec![report("anthropic", vec![limit("anthropic", "5h", 300, 0.5, 600)])]));
    assert_eq!(used_of_window(told(Style::Omp, &text).expect("the document is there").five_hour), Some((50.0, 600)));
    // A document of another kind is what the report's reader makes of its text, and says what it could not read.
    assert!(matches!(told(Style::Grok, r#"{"status":"ok","note":"hello"}"#), Err(Failure::NoQuotas(_))));
    assert!(matches!(told(Style::Grok, "[1, 2, 3]"), Err(Failure::NoQuotas(_))), "an array is no document of these programs");
}

#[test]
fn hostile_documents_say_nothing_and_do_not_panic() {
    let deep = (0..40).fold(json!({"usedPercent": 10, "resetsAt": NOW + 600}), |inner, _| json!({"next": inner}));
    assert!(told(Style::Grok, &deep.to_string()).is_err(), "past the depth that is looked through");
    let wide = json!({"items": (0..9000).map(|at| json!({"usedPercent": 1, "resetsAt": NOW + 600 + at})).collect::<Vec<_>>()});
    assert!(told(Style::Grok, &wide.to_string()).is_ok(), "the first values are looked at and the rest are not");
    for odd in [json!({"usedPercent": null, "resetsAt": null}), json!({"usedFraction": 1e308, "resetsAt": 1e308}), json!({"used": 1e308, "limit": 1e-308, "resetInMs": 1e15}), json!({"window": 5, "amount": [1]})] {
        let _ = told(Style::Grok, &odd.to_string());
        let _ = told(Style::Omp, &omp(vec![report("anthropic", vec![odd])]));
    }
    for text in ["{", "}", "{}{", "\u{1b}[31m{\"status\":1}\u{1b}[0m", "{\"reports\": 5}", "{\"reports\": [5, null, \"x\", {\"limits\": 3}]}", "\u{0}\u{0}"] {
        let _ = told(Style::Omp, text);
        let _ = told(Style::Grok, text);
    }
}

#[test]
fn the_provider_is_told_only_as_a_short_plain_word() {
    let with = |provider: &str| {
        let one = json!({"amount": {"usedFraction": 0.5}, "window": {"durationMs": 18_000_000, "resetsAt": (NOW + 600) * 1000}});
        told(Style::Omp, &omp(vec![report(provider, vec![one])])).expect("a limit").plan
    };
    assert_eq!(with("github-copilot").as_deref(), Some("github-copilot"));
    assert_eq!(with("openai.codex_2").as_deref(), Some("openai.codex_2"));
    assert_eq!(with("a name with spaces"), None);
    assert_eq!(with("someone@example.com"), None, "an address is no provider's name, and none is put on a card");
    assert_eq!(with(&"x".repeat(LONGEST_PROVIDER + 1)), None);
    assert_eq!(with(""), None);
}
