//! What the second line of an account says when the rotation passes it over (`accounts_page::status_words_in_turn`): the same fact as the plain line, and what it comes to. Logic only; no word is pinned.

use super::*;
use crate::accounts::tried::Skip;
use crate::accounts::QuotaStatus;
use accounts_page::{status_words, status_words_in_turn};

const NOW: i64 = 1_000_000;

#[test]
fn a_close_account_that_is_passed_over_says_more_than_one_that_is_not_and_in_the_same_mood() {
    let (plain, mood) = status_words(QuotaStatus::Warning, NOW).expect("an account close to its limit has a line");
    let (passed, passed_mood) = status_words_in_turn(QuotaStatus::Warning, Some(Skip::Close), NOW).expect("so has one that is passed over");
    assert_ne!(plain, passed, "being passed over is said");
    assert_eq!(mood, passed_mood, "it is the same warning");
    assert_eq!(status_words_in_turn(QuotaStatus::Warning, None, NOW), status_words(QuotaStatus::Warning, NOW), "one that is not passed over says what it always said");
}

#[test]
fn a_skip_that_the_status_has_moved_on_from_says_nothing_of_it() {
    // The page was read while the account was close to its limit; the row is drawn from a status that is ready now (a window reset). The old skip makes no words.
    assert_eq!(status_words_in_turn(QuotaStatus::Ok, Some(Skip::Close), NOW), None);
    // An account that was out until a time that has come is ready again, and says nothing either.
    let lapsed = QuotaStatus::Exhausted { reset_at: Some(NOW - 5) };
    assert_eq!(status_words_in_turn(lapsed, Some(Skip::Out { reset_at: Some(NOW - 5) }), NOW), None);
}

#[test]
fn an_account_that_is_out_says_what_it_always_said_whether_or_not_the_rotation_passed_it_over() {
    let out = QuotaStatus::Exhausted { reset_at: Some(NOW + 3600) };
    let said = status_words(out, NOW);
    assert!(said.is_some(), "its line says that it is at its limit and when it is back");
    assert_eq!(status_words_in_turn(out, Some(Skip::Out { reset_at: Some(NOW + 3600) }), NOW), said);
    assert_eq!(status_words_in_turn(out, None, NOW), said);
    assert_eq!(status_words_in_turn(QuotaStatus::Exhausted { reset_at: None }, Some(Skip::Out { reset_at: None }), NOW), status_words(QuotaStatus::Exhausted { reset_at: None }, NOW));
}
