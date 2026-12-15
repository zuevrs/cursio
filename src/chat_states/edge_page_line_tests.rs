//! The block page of an edge network (`403`, `Attention Required! | Cloudflare`) is the edge refusing one request, and the Thread says so whatever the agent calls it: Claude Code words it
//! `Failed to authenticate`, and a sign-in would change nothing. A refusal that is the person's own (a 403 with no mark of an edge, a key that is not taken, `/login`) is told as it was.
//! The pages are made by hand: no agent was run for them.

use super::errors_form::{Cause, cause_of, parts_of, say};
use super::*;

const NOW: i64 = 1_760_000_000;

/// What a failure that the program prefixes with its own words is told as, by the table.
fn plain(said: &str) -> Plain {
    plain_error_for(&format!("it failed: {said}"), None, None, NOW)
}

#[test]
fn the_block_page_of_an_edge_is_a_refused_request_to_try_again_whatever_the_agent_calls_it() {
    for said in [
        "Failed to authenticate. API Error: 403 Attention Required! | Cloudflare",
        "API Error: 403 <!DOCTYPE html><title>Attention Required! | Cloudflare</title> Sorry, you have been blocked",
        "403 Forbidden cf-ray: 8a1b2c3d4e5f6a7b-AMS",
        "Failed to authenticate. API Error: 403 Just a moment...",
        "Forbidden: Cloudflare",
    ] {
        assert_eq!(cause_of(&parts_of(said)), Cause::Refused, "{said}");
        let told = plain(said);
        assert_eq!(told.line, say::REQUEST_REFUSED, "{said}");
        assert_eq!(told.action, Some(Action::TryAgain), "a sign-in would change nothing: {said}");
        assert!(told.details.contains(said), "what the edge said stays whole behind more: {said}");
    }
}

#[test]
fn a_403_with_no_mark_of_an_edge_and_a_page_that_says_a_sign_in_of_its_own_are_told_as_they_were() {
    for (said, cause) in [
        ("Failed to authenticate. API Error: 403 Forbidden", Cause::SignedOut),
        ("API Error: 403 Forbidden", Cause::NoAccess),
        ("Failed to authenticate. API Error: 401 invalid x-api-key", Cause::SignedOut),
        ("API Error: 403 Attention Required! | Cloudflare invalid x-api-key", Cause::SignedOut),
        ("403 Attention Required! | Cloudflare: start the agent and use /login", Cause::SignedOut),
        ("Cloudflare: 401 Unauthorized", Cause::SignedOut),
        ("The Cloudflare tunnel of the project is up", Cause::Unknown),
        ("Just a moment, the agent is starting", Cause::Unknown),
    ] {
        assert_eq!(cause_of(&parts_of(said)), cause, "{said}");
    }
}
