//! A 403 that the network's edge in front of the service gave (a Cloudflare block page: `Attention Required!`, `Just a moment...`, a `cf-ray`
//! header) is not the agent's way of saying that the person is not signed in. The page comes from the edge and not from the service, a
//! minute later the same request may pass, and nothing was done by the agent, so the table sends it again as it does the service's other
//! failures. A 403 with no such mark stays what it was: a sign-in, never sent again. The pages below are made by hand, from how a block page
//! words itself and from the way Codex's refusal line carries `cf-ray`: no agent was seen saying them, so they are no row of the table
//! (`Row::seen` is the proof that one was). What the agent calls the page does not change that: Claude Code says `Failed to authenticate` and
//! `authentication_failed` for it, under the code of "authentication is required", and it is still the edge and not the person.

use super::*;

fn failure(message: &str, details: Option<&str>) -> Failure {
    Failure { code: INTERNAL_ERROR, message: message.to_string(), data: details.map(|details| json!({"details": details})) }
}

fn facts(failure: &Failure) -> Facts<'_> {
    Facts { agent: None, failure, cause: None, did_something: false, stopped: false, tried: 0 }
}

fn decided(message: &str) -> Verdict {
    decide(&facts(&failure(message, None)))
}

const EIGHT: Verdict = Verdict::Retry(Duration::from_secs(8));

/// What a model's failure says when the request was stopped by a block page: the status, and a mark of the edge somewhere in what the page says.
const BLOCKED: &[&str] = &[
    "403 Forbidden: <title>Attention Required! | Cloudflare</title> Sorry, you have been blocked",
    "unexpected status 403 Forbidden: <title>Just a moment...</title>, url: https://api.example.test/v1/responses, cf-ray: 8a1b2c3d4e5f6a7b-AMS",
    "HTTP 403: Cloudflare Ray ID: 8f2c4d3e9b1a4c50",
    "Error 403 (Forbidden) - the request was blocked by cloudflare",
];

#[test]
fn a_block_page_of_the_edge_is_sent_again_and_is_the_service_not_answering() {
    for page in BLOCKED {
        assert_eq!(decided(page), EIGHT, "{page:?}");
        let said = failure(page, None);
        assert_eq!(kind_of(None, &said), Some(Kind::Server), "{page:?}: the wait line says what it is");
        // Which agent met it does not matter: the edge is in front of all of them.
        for agent in [VendorId::Claude, VendorId::Codex, VendorId::Omp] {
            assert_eq!(decide(&Facts { agent: Some(agent), ..facts(&said) }), EIGHT, "{page:?} by {agent:?}");
        }
    }
    // The page may be in what the agent adds to its message and not in the message.
    let details = failure("Internal error", Some("403 Forbidden <title>Just a moment...</title>"));
    assert_eq!(decide(&facts(&details)), EIGHT);
    assert_eq!(decided("403 FORBIDDEN: ATTENTION REQUIRED! | CLOUDFLARE"), EIGHT, "upper and lower case are one");
}

#[test]
fn a_block_page_is_sent_again_as_often_as_the_other_failures_of_the_service_and_no_more() {
    let said = failure(BLOCKED[0], None);
    let after = |tried: u32| decide(&Facts { tried, ..facts(&said) });
    assert_eq!(after(0), Verdict::Retry(WAITS[0]));
    assert_eq!(after(2), Verdict::Retry(WAITS[2]));
    assert_eq!(after(TRIES), Verdict::Never(Why::TriesUsed));
    assert_eq!(decide(&Facts { did_something: true, ..facts(&said) }), Verdict::Never(Why::Did));
    assert_eq!(decide(&Facts { stopped: true, ..facts(&said) }), Verdict::Never(Why::Stopped));
}

#[test]
fn a_403_with_no_mark_of_the_edge_is_still_a_sign_in_and_a_mark_with_no_403_is_still_not_known() {
    let never = |message: &str, why: Why| assert_eq!(decided(message), Verdict::Never(why), "{message:?}");
    // The plain 403 of a service that does not know the key.
    never("403 Forbidden", Why::SignedOut);
    never("HTTP 403", Why::SignedOut);
    never("403 Forbidden: the request was not allowed", Why::SignedOut);
    // The edge's marks with no 403: nothing says it was refused, and nothing says it is the service's, so it is not known.
    never("Attention Required! | Cloudflare", Why::Unknown);
    never("<title>Just a moment...</title>", Why::Unknown);
    never("cf-ray: 8a1b2c3d4e5f6a7b-AMS", Why::Unknown);
    never("it failed behind cloudflare", Why::Unknown);
}

#[test]
fn only_the_403_is_let_through_and_what_else_the_page_says_still_counts() {
    let never = |message: &str, why: Why| assert_eq!(decided(message), Verdict::Never(why), "{message:?}");
    // A 401 is the service not knowing the person, whoever's page it is on; so are the words of a key that is not taken.
    never("401 Unauthorized: <title>Attention Required! | Cloudflare</title>", Why::SignedOut);
    never("403 Forbidden, cloudflare: invalid x-api-key", Why::SignedOut);
    never("403 Forbidden, cloudflare: claude is not signed in: use /login", Why::SignedOut);
    // A limit, a model that is gone, a refusal and a request that is not taken are what they say, on a page of the edge too.
    never("403 Forbidden, cloudflare: you have hit your usage limit", Why::Limit);
    never("403 Forbidden, cloudflare: model_not_found", Why::ModelGone);
    never("403 Forbidden, cloudflare: blocked by the content policy", Why::Refused);
    never("403 Forbidden, cloudflare: invalid_request_error", Why::BadRequest);
    // Where the agent's own field says it was a limit, a model or a bad request, that is what counts, and its words are not looked at (a kind is read first).
    let said = failure(BLOCKED[0], None);
    assert_eq!(decide(&Facts { cause: Some(FailureCause::RateLimit), ..facts(&said) }), Verdict::Never(Why::Limit));
    // Mended to the new fact: a kind of SignedOut was read first here too and was never sent again, and it no longer outweighs a page of the edge that says
    // no other word of a sign-in (`a_block_page_that_the_agent_calls_a_sign_in_is_sent_again...` below). A page that says one of its own still is a sign-in.
    let said = failure("403 Forbidden, cloudflare: invalid x-api-key", None);
    assert_eq!(decide(&Facts { cause: Some(FailureCause::SignedOut), ..facts(&said) }), Verdict::Never(Why::SignedOut));
}

/// What Claude Code 2.1.341 says when a firewall's block page answers the request it had signed: its words for an authentication that failed, and the
/// page's title after the status.
const CLAUDE_PAGE: &str = "Failed to authenticate. API Error: 403 Attention Required! / Cloudflare";

fn coded(code: i64, message: &str, details: Option<&str>) -> Failure {
    Failure { code, message: message.to_string(), data: details.map(|details| json!({"details": details})) }
}

#[test]
fn a_block_page_that_the_agent_calls_a_sign_in_is_sent_again_and_signing_in_is_not_offered_for_it() {
    let pages = [
        CLAUDE_PAGE,
        "Failed to authenticate. API Error: 403 Attention Required! | Cloudflare",
        "Failed to authenticate. API Error: 403 <title>Just a moment...</title>",
        "Authentication failed: 403 Forbidden, cf-ray: 8a1b2c3d4e5f6a7b-AMS",
    ];
    for page in pages {
        // Under the code of "authentication is required" with the page as the message and as the details after the protocol's own words, and under the
        // code of an internal error, where only the word `authenticate` says a sign-in.
        for said in [coded(AUTH_REQUIRED, page, None), coded(AUTH_REQUIRED, "Authentication required", Some(page)), coded(INTERNAL_ERROR, page, None)] {
            assert_eq!(decide(&facts(&said)), EIGHT, "{page:?} under {}", said.code);
            // And where the agent's own field says signed out (Claude Code's `authentication_failed`), which is read before the words are.
            let kind = Facts { cause: Some(FailureCause::SignedOut), ..facts(&said) };
            assert_eq!(decide(&kind), EIGHT, "{page:?} under {} as a kind", said.code);
            assert_eq!(decide(&Facts { tried: TRIES, ..kind }), Verdict::Never(Why::TriesUsed), "{page:?}: as often as the service's other failures");
            assert_eq!(kind_of(None, &said), Some(Kind::Server), "{page:?}: the wait line says what it is");
        }
    }
}

#[test]
fn a_sign_in_is_still_a_sign_in_where_the_403_is_no_page_of_the_edge_or_the_page_says_one_of_its_own() {
    let signed_out = |said: Failure| {
        assert_eq!(decide(&facts(&said)), Verdict::Never(Why::SignedOut), "{:?} under {}", said.message, said.code);
        let kind = Facts { cause: Some(FailureCause::SignedOut), ..facts(&said) };
        assert_eq!(decide(&kind), Verdict::Never(Why::SignedOut), "{:?} under {} as a kind", said.message, said.code);
    };
    for code in [AUTH_REQUIRED, INTERNAL_ERROR] {
        // A 403 with no mark of the edge: the service does not take the key.
        signed_out(coded(code, "Failed to authenticate. API Error: 403 Forbidden", None));
        signed_out(coded(code, "Failed to authenticate. API Error: 401 invalid x-api-key", None));
        // The page of the edge that also says a word of a sign-in that is no part of its status.
        signed_out(coded(code, "Failed to authenticate. API Error: 403 Attention Required! / Cloudflare: invalid x-api-key", None));
        signed_out(coded(code, "Failed to authenticate. API Error: 403 Attention Required! / Cloudflare: claude is not signed in: use /login", None));
        // A 401 is the service not knowing the person, whoever's page it is on.
        signed_out(coded(code, "Failed to authenticate. API Error: 401 Unauthorized: <title>Attention Required! | Cloudflare</title>", None));
    }
    // The marks of the edge with no 403 say nothing of a refusal: the agent's own code is believed.
    signed_out(coded(AUTH_REQUIRED, "Authentication required: Attention Required! | Cloudflare", None));
    signed_out(coded(AUTH_REQUIRED, "Authentication required", Some("cf-ray: 8a1b2c3d4e5f6a7b-AMS")));
}

#[test]
fn the_engine_reads_a_page_of_the_edge_as_no_sign_in_by_the_same_words_that_send_it_again() {
    for page in BLOCKED.iter().copied().chain([CLAUDE_PAGE]) {
        assert!(is_edge_refusal(&coded(AUTH_REQUIRED, page, None)), "{page:?}");
        assert!(is_edge_refusal(&coded(INTERNAL_ERROR, "Authentication required", Some(page))), "{page:?} as the details");
    }
    for said in [
        "Failed to authenticate. API Error: 403 Forbidden",
        "Failed to authenticate. API Error: 401 invalid x-api-key",
        "403 Forbidden, cloudflare: invalid x-api-key",
        "403 Forbidden, cloudflare: claude is not signed in: use /login",
        "401 Unauthorized: <title>Attention Required! | Cloudflare</title>",
        "Attention Required! | Cloudflare",
    ] {
        assert!(!is_edge_refusal(&coded(AUTH_REQUIRED, said, None)), "{said:?}");
    }
}
