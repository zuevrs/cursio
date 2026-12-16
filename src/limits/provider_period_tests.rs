//! What each agent's own words make of the period of a window, from what it prints to the window that presses: Codex with the week alone (8% used), Codex with a window that says no length, and Antigravity
//! with both windows at nothing used. The documents are made up in the shapes the readers name, each has a clock of its own, and no program is asked and no file read.

use super::*;
use serde_json::json;

/// 2026-09-21T14:13:20Z.
const NOW: i64 = 1_790_000_000;
const THREE_DAYS: i64 = 3 * 86_400;

/// A line of a Codex rollout that tells the limits, written at `NOW`.
fn token_count(rates: &str) -> String {
    format!(r#"{{"timestamp":"2026-09-21T14:13:20Z","type":"event_msg","payload":{{"type":"token_count","info":null,"rate_limits":{rates}}}}}"#)
}

/// The period and the whole figure of the window that presses, and the periods that were told at all.
fn pressing_of(told: &Limits) -> (Option<(Period, u32)>, Vec<Period>) {
    let card = said(told, NOW, 0).expect("a window that has not reset");
    (card.pressing().map(|share| (share.period, share.part.percent)), card.shares().iter().map(|share| share.period).collect())
}

#[test]
fn codex_with_the_week_alone_at_eight_percent_has_the_week_at_eight_and_no_five_hours() {
    let week = NOW + THREE_DAYS;
    // As a rollout writes it: the week comes as the first window, and the second is null.
    let first = token_count(&format!(r#"{{"limit_id":"codex","primary":{{"used_percent":8.0,"window_minutes":10080,"resets_at":{week}}},"secondary":null,"plan_type":"plus"}}"#));
    // The same in the second place, with nothing in the first.
    let second = token_count(&format!(r#"{{"primary":null,"secondary":{{"used_percent":8.0,"window_minutes":10080,"resets_at":{week}}}}}"#));
    for line in [first, second] {
        let told = parse_codex_token_count(&line).expect("the week is told");
        assert_eq!((told.five_hour, told.week), (None, Some(Window { used: 8.0, resets_at: week })), "{line}");
        assert_eq!(told.seen_at, NOW);
        assert_eq!(pressing_of(&told), (Some((Period::Week, 8)), vec![Period::Week]), "{line}");
        assert_eq!(said(&told, NOW, 0).unwrap().brief(), "week 8%");
    }
    // As its server answers when it is asked.
    let answer = json!({"rateLimits": {"primary": {"usedPercent": 8, "windowDurationMins": 10_080, "resetsAt": week}, "secondary": null}});
    let told = parse_codex_rate_limits_read(&answer, NOW).expect("the week is told");
    assert_eq!(pressing_of(&told), (Some((Period::Week, 8)), vec![Period::Week]));
}

#[test]
fn codex_with_both_windows_has_the_one_that_is_nearer_to_its_limit_and_says_which_it_is() {
    let rates = |five: u32, week: u32| {
        token_count(&format!(
            r#"{{"primary":{{"used_percent":{five},"window_minutes":300,"resets_at":{}}},"secondary":{{"used_percent":{week},"window_minutes":10080,"resets_at":{}}}}}"#,
            NOW + 3600,
            NOW + THREE_DAYS
        ))
    };
    let at = |five: u32, week: u32| pressing_of(&parse_codex_token_count(&rates(five, week)).unwrap()).0;
    assert_eq!(at(78, 41), Some((Period::Five, 78)), "a high short window");
    assert_eq!(at(10, 55), Some((Period::Week, 55)));
    assert_eq!(at(8, 8), Some((Period::Five, 8)), "the two say the same: the 5 hours");
    assert_eq!(at(0, 0), Some((Period::Five, 0)));
}

#[test]
fn a_codex_window_that_says_no_length_is_not_the_five_hours_when_its_reset_is_days_away() {
    let at = |reset_in: i64| {
        let line = token_count(&format!(r#"{{"primary":{{"used_percent":8,"resets_at":{}}},"secondary":null}}"#, NOW + reset_in));
        parse_codex_token_count(&line).map(|told| (told.five_hour.is_some(), told.week.is_some(), told.month.is_some()))
    };
    assert_eq!(at(THREE_DAYS), Some((false, true, false)), "the first window of an account that has the week alone is the week");
    assert_eq!(at(20 * 86_400), Some((false, false, true)), "and one that resets in twenty days is a month");
    // The ordinary account is as it was: the first window with no length that resets inside the 5 hours is the 5 hours, up to the ten minutes that a window that was just renewed says more.
    assert_eq!(at(3 * 3600), Some((true, false, false)));
    assert_eq!(at(FIVE_HOURS + 600), Some((true, false, false)));
    assert_eq!(at(FIVE_HOURS + 601), Some((false, true, false)));
    // The time to the reset may be said in seconds from the time of the event, as Codex's older files do.
    let after = token_count(r#"{"primary":{"used_percent":8,"resets_in_seconds":259200},"secondary":null}"#);
    assert_eq!(parse_codex_token_count(&after).map(|told| (told.five_hour.is_some(), told.week.map(|window| window.resets_at))), Some((false, Some(NOW + THREE_DAYS))));
}

#[test]
fn a_length_that_a_codex_window_says_decides_before_its_reset_and_a_second_window_with_none_stays_the_week() {
    // A length of 300 minutes is the 5 hours whatever the reset says (the length is what the agent said, the reset only where it is).
    let line = token_count(&format!(r#"{{"primary":{{"used_percent":8,"window_minutes":300,"resets_at":{}}},"secondary":null}}"#, NOW + THREE_DAYS));
    assert_eq!(parse_codex_token_count(&line).map(|told| (told.five_hour.is_some(), told.week.is_some())), Some((true, false)));
    // The second window with no length is the longer of the two, by its place, as it always was.
    let both = token_count(&format!(
        r#"{{"primary":{{"used_percent":1,"window_minutes":300,"resets_at":{}}},"secondary":{{"used_percent":2,"resets_at":{}}}}}"#,
        NOW + 3600,
        NOW + 2 * 86_400
    ));
    assert_eq!(parse_codex_token_count(&both).map(|told| (told.five_hour.is_some(), told.week.is_some())), Some((true, true)));
}

/// 4 hours 59 minutes after `NOW`.
const FIVE_RESETS: &str = "2026-09-21T19:12:20Z";
/// 6 days 23 hours after `NOW`.
const WEEK_RESETS: &str = "2026-09-28T13:13:20Z";

/// What `agy -p /usage` prints: a record to a line, four fields parted by tabs. A group that was not used says the first day of 1970.
fn records(five_figure: &str, week_figure: &str) -> String {
    format!(
        "Gemini Models\tFive Hour Limit {five_figure}\t{FIVE_RESETS}\n\
         Gemini Models\tWeekly Limit {week_figure}\t{WEEK_RESETS}\n\
         Claude and GPT models\tFive Hour Limit Remaining\t100%\t1970-01-01T00:00:00Z\n\
         Claude and GPT models\tWeekly Limit Remaining\t100%\t1970-01-01T00:00:00Z\n"
    )
}

#[test]
fn antigravity_with_nothing_used_in_both_windows_has_two_zeros_and_the_five_hours_press() {
    // The figure of a record is what is left (`Remaining`), and a name that says `Used` is what is used: both say nothing used.
    for (five, week) in [("Remaining\t100%", "Remaining\t100%"), ("Used\t0%", "Used\t0%"), ("Remaining\t100%", "Used\t0%")] {
        let report = records(five, week);
        let told = antigravity_ask::read_report(&report, NOW).unwrap_or_else(|| panic!("two windows that are counting: {report}"));
        assert_eq!(told.five_hour, Some(Window { used: 0.0, resets_at: NOW + 17_940 }), "{report}");
        assert_eq!(told.week, Some(Window { used: 0.0, resets_at: NOW + 601_200 }), "{report}");
        assert_eq!(told.month, None, "the groups that were not used are no window of the card");
        assert_eq!(told.seen_at, NOW);
        let card = said(&told, NOW, 0).unwrap();
        assert_eq!(card.shares().iter().map(|share| (share.period, share.part.percent)).collect::<Vec<_>>(), vec![(Period::Five, 0), (Period::Week, 0)], "{report}");
        assert_eq!(card.pressing().map(|share| share.period), Some(Period::Five), "at one figure the 5 hours");
        assert_eq!(left_words(&card).as_deref(), Some("100% left"));
    }
}

#[test]
fn antigravity_with_one_window_at_nothing_and_the_other_used_has_the_used_one_press() {
    // The 5 hours are untouched (100% left) and the week has 10% used: it is the week that presses, and the zero is still on the card.
    let report = format!(
        "Gemini Models\tFive Hour Limit Remaining\t100%\t{FIVE_RESETS}\n\
         Gemini Models\tWeekly Limit Remaining\t90%\t{WEEK_RESETS}\n"
    );
    let told = antigravity_ask::read_report(&report, NOW).expect("two windows that are counting");
    assert_eq!(pressing_of(&told), (Some((Period::Week, 10)), vec![Period::Five, Period::Week]));
    let card = said(&told, NOW, 0).unwrap();
    assert_eq!(card.five.as_ref().map(|part| part.percent), Some(0));
    // A report in which every group is as it was never used says no window at all, and nothing is made up.
    let unused = "Gemini Models\tFive Hour Limit Remaining\t100%\t1970-01-01T00:00:00Z\nGemini Models\tWeekly Limit Remaining\t100%\t1970-01-01T00:00:00Z\n";
    assert_eq!(antigravity_ask::read_report(unused, NOW), None);
}
