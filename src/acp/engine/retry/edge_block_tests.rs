//! A 403 that the network's edge in front of the service gave (a Cloudflare block page: `Attention Required!`, `Just a moment...`, a `cf-ray`
//! header) is not the agent's way of saying that the person is not signed in. The page comes from the edge and not from the service, a
//! minute later the same request may pass, and nothing was done by the agent, so the table sends it again as it does the service's other
//! failures. A 403 with no such mark stays what it was: a sign-in, never sent again. The pages below are made by hand, from how a block page
//! words itself and from the way Codex's refusal line carries `cf-ray`: no agent was seen saying them, so they are no row of the table
//! (`Row::seen` is the proof that one was).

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
    // Where the agent's own field says it was a sign-in, that is what counts, and its words are not looked at (a kind is read first).
    let said = failure(BLOCKED[0], None);
    assert_eq!(decide(&Facts { cause: Some(FailureCause::SignedOut), ..facts(&said) }), Verdict::Never(Why::SignedOut));
}
