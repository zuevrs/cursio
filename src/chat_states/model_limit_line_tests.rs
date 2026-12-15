//! A limit that names one model (`You've hit your Opus limit`) is told as that model's: the line of the failure says which model is out, since the account's other models work, and
//! the words that the agent said stay whole behind `more`. A limit that is the account's, and every other failure, is told as it was. The words are the ones that Claude Code says,
//! made by hand: no agent was run for them.

use super::errors_form::{Cause, cause_of, parts_of};
use super::*;
use crate::i18n::Lang;

const NOW: i64 = 1_760_000_000;

/// What a failure that the program prefixes with its own words is told as, by the table.
fn plain(said: &str) -> Plain {
    plain_error_for(&format!("it failed: {said}"), None, None, NOW)
}

#[test]
fn a_limit_of_one_model_is_told_by_the_model_and_what_was_said_stays_whole_behind_more() {
    for (said, model) in [
        ("You've hit your Opus limit", "Opus"),
        ("You\u{2019}ve hit your Opus limit \u{b7} resets 6:20pm (UTC)", "Opus"),
        ("You've reached your Fable limit. Resets tomorrow 9am (UTC)", "Fable"),
        ("You've hit your Sonnet 4.5 limit", "Sonnet 4.5"),
    ] {
        assert_eq!(cause_of(&parts_of(said)), Cause::Limit, "{said}");
        let told = plain(said);
        assert!(told.line.contains(model), "{said}: {:?}", told.line);
        assert!(told.details.contains(said), "the agent's own words are behind more: {said}");
        assert_eq!(told.action, Some(Action::TryAgain), "no other account and no other agent: the way is to try again: {said}");
    }
    // The time that its words give is told, as it is for any limit.
    assert_ne!(plain("You've hit your Opus limit").line, plain("You've hit your Opus limit \u{b7} resets 6:20pm (UTC)").line);
    // The refusal that the adapter words by the kind of the week of one model is told by the model too.
    let by_kind = r#"API Error: 429 {"type":"error","error":{"type":"rate_limit_error","message":"rateLimitType seven_day_sonnet"}}"#;
    assert_eq!(cause_of(&parts_of(by_kind)), Cause::Limit);
    assert!(plain(by_kind).line.contains("Sonnet"), "{:?}", plain(by_kind).line);
}

#[test]
fn the_limit_of_the_account_and_a_limit_that_names_a_model_only_in_passing_name_no_model() {
    for said in [
        "You've hit your limit",
        "You've hit your spend limit",
        "You've hit your weekly limit \u{b7} resets 6:20pm (UTC)",
        "Rate limit reached",
        "Error: rate_limit_error: 5-hour limit reached",
        r#"API Error: 429 {"type":"error","error":{"type":"rate_limit_error","message":"This request would exceed your organization's rate limit of 50 requests per minute"}}"#,
        // A model in one sentence and the limit of the account in the next: the account is out.
        "You've hit your Opus limit. You've also hit your weekly limit.",
    ] {
        let told = plain(said);
        for model in ["Opus", "Sonnet", "Fable"] {
            assert!(!told.line.contains(model), "{said}: {:?}", told.line);
        }
    }
}

#[test]
fn the_line_of_a_limit_of_one_model_has_its_words_in_russian_and_the_name_of_the_model_stays() {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    for wait in [None, Some("2h")] {
        let line = words::model_limit("Opus 4.1", wait);
        assert!(line.contains("Opus 4.1"), "{line}");
        assert!(!line.is_ascii(), "a row of the table is what the window says: {line}");
    }
    assert!(words::model_limit("Opus", Some("2h")).contains("2h"));
}
