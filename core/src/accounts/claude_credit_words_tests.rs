//! The refusals that Claude words as an account that cannot pay for the call (`Fable 5 requires usage credits`, `Your organization's prepaid balance is insufficient`, `The Claude account
//! has no available quota`) are limits like the ones the card of a failed turn already knows (`says_limit_hit`), and a warning word beside them does not turn them back into a warning.

use super::*;

const NOW: i64 = 1_760_000_000;

#[test]
fn an_account_that_cannot_pay_for_the_call_is_a_limit_and_a_warning_word_beside_it_does_not_turn_it_back() {
    for msg in [
        "Fable 5 requires usage credits",
        "Your organization's prepaid balance is insufficient",
        "Your organization\u{2019}s prepaid balance is insufficient.",
        "The Claude account has no available quota.",
        "Warning: Fable 5 requires usage credits",
        "Warning: your organization's prepaid balance is insufficient",
    ] {
        assert!(is_rate_limit_error(msg), "expected a limit: {msg}");
        assert!(matches!(QuotaStatus::from_error_message(msg, NOW), Some(QuotaStatus::Exhausted { reset_at: None })), "expected Exhausted with no time said: {msg}");
    }
}

#[test]
fn words_that_only_look_like_those_refusals_are_no_limit() {
    for msg in ["Your prepaid balance is $20.00", "The plan requires usage of the credits page", "This folder has available quota for the next run"] {
        assert!(!is_rate_limit_error(msg), "unexpected limit: {msg}");
    }
}
