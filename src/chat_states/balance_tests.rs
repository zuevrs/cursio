//! A provider whose account has nothing left (his A937: `Internal error: API Error: 402 Insufficient Balance (request_id: req_...)` stood in a Thread as the
//! program's own words, cut in the middle of the id). The line says what happened in the window's words and the one thing to do is another model; and a line of
//! any other failure that ends in the request's id loses it, because the id is a button (`Copy request ID`) and is whole behind `more`.

use super::*;

const NOW: i64 = 1_760_000_000;
const ID: &str = "req_019abcxyz99";

fn said(words: &str) -> String {
    format!("it failed: {words} (request_id: {ID})")
}

#[test]
fn a_provider_with_no_balance_is_told_in_plain_words_and_the_way_out_is_another_model() {
    for words in ["Internal error: API Error: 402 Insufficient Balance", "API Error: 402 Insufficient Balance", "HTTP 402 Payment Required", "insufficient_balance"] {
        let plain = plain_error_for(&said(words), None, None, NOW);
        assert_eq!(plain.line, "The model's provider has no balance left", "{words}");
        assert_eq!(plain.action, Some(Action::SwitchModel), "{words}");
        assert!(plain.details.contains(ID), "the program's own words, id and all, are behind `more`: {}", plain.details);
    }
    // An account of the same agent is no way out: the balance is the provider's, and so the offer is the same.
    let with_account = plain_error_for(&said("Internal error: API Error: 402 Insufficient Balance"), Some("work"), None, NOW);
    assert_eq!(with_account.action, Some(Action::SwitchModel));
    // A plan that ran out of credits is still a plan limit, which an account or an agent can get round.
    let plan = plain_error_for("it failed: Your credit balance is too low to access the Anthropic API", None, None, NOW);
    assert_eq!(plan.line, "Plan limit reached. Check your plan");
}

#[test]
fn a_line_that_ends_in_the_requests_id_loses_it_and_keeps_it_behind_more() {
    let plain = plain_error_for(&said("The tool schema is invalid"), None, None, NOW);
    assert_eq!(plain.line, "The tool schema is invalid");
    assert!(plain.details.contains(ID), "{}", plain.details);
    // Square brackets and the other spellings of the key are the same.
    let plain = plain_error_for(&format!("it failed: The tool schema is invalid [request-id: {ID}]"), None, None, NOW);
    assert_eq!(plain.line, "The tool schema is invalid");
    // Only the id is cut: other brackets, at the end or in the middle of a line, stay where they are.
    for words in ["The tool schema is invalid (code 7)", "The tool schema (see the docs) is invalid"] {
        let plain = plain_error_for(&format!("it failed: {words}"), None, None, NOW);
        assert_eq!(plain.line, words);
    }
}
