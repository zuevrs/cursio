//! A company proxy between the agent and its provider (b3383). It says two things that the table read as other causes: it wants a sign-in of its own (407, `Proxy
//! Authentication Required`: the line said that the agent was not signed in and the button was the agent's sign-in, which is not the one that is asked for), and it blocks
//! the tunnel that the agent opens through it (`403` of a `CONNECT`: the line said that the account had no access, and offered another model). Each is a row of
//! the table with a sentence of ours. The word `proxy` in an address (`https://proxy.example.com/...`, the name of a host) says nothing of a proxy that spoke.
//! What is told is the cause that a text lands on and the one button of it: the sentences are the table's own and are not told over again here.

use super::errors_form::{Cause, cause_of, parts_of};
use super::*;

const NOW: i64 = 1_760_000_000;

/// What a failure that the program prefixes with its own words is told as.
fn plain(said: &str) -> Plain {
    plain_error_for(&format!("it failed: {said}"), None, None, NOW)
}

/// The cause that `said` lands on.
fn cause(said: &str) -> Cause {
    cause_of(&parts_of(&format!("it failed: {said}")))
}

/// What a cause says as its line, with nothing else said.
fn line_of(cause: Cause) -> String {
    cause.line(&parts_of(""))
}

#[test]
fn a_proxy_that_wants_a_sign_in_or_blocked_the_connection_is_told_so_and_a_proxy_in_an_address_is_not() {
    for said in [
        "HTTP/1.1 407 Proxy Authentication Required",
        "Request failed with status code 407",
        "ProxyError: Cannot connect to proxy. Tunnel connection failed: 407 Proxy Authentication Required",
        "Proxy-Authenticate: Basic realm=\"corp\"",
        "tunneling socket could not be established, statusCode=407",
    ] {
        assert_eq!(cause(said), Cause::ProxySignIn, "{said}");
        let told = plain(said);
        assert_eq!(told.line, line_of(Cause::ProxySignIn), "{said}");
        assert_eq!(told.action, Some(Action::TryAgain), "the proxy is signed in to outside, and then the same message goes again: {said}");
        assert_eq!(told.details, said, "what was said is whole behind more: {said}");
    }
    for said in [
        "CONNECT api.anthropic.com:443 blocked by proxy",
        "curl: (56) Received HTTP code 403 from proxy after CONNECT",
        "Proxy blocked the request: this site is not allowed",
        "Unable to connect to proxy: Tunnel connection failed: 403 Forbidden",
    ] {
        assert_eq!(cause(said), Cause::ProxyBlocked, "{said}");
        let told = plain(said);
        assert_eq!(told.line, line_of(Cause::ProxyBlocked), "{said}");
        assert_eq!(told.action, Some(Action::TryAgain), "{said}");
        assert_eq!(told.details, said, "{said}");
    }
    // The two are told apart from each other and from the stop that nothing says.
    assert_ne!(line_of(Cause::ProxySignIn), line_of(Cause::ProxyBlocked));
    assert_ne!(line_of(Cause::ProxySignIn), line_of(Cause::Unknown));
    // The word in an address is a name and not a word about a proxy: these are the causes that they always were.
    for (said, expected) in [
        ("Connection reset by peer talking to https://proxy.example.com/v1/messages", Cause::Lost),
        ("Authentication failed for https://llm-proxy.corp.example/v1", Cause::SignedOut),
        ("403 Forbidden: https://proxy.example.com/v1/messages", Cause::NoAccess),
        ("401 Unauthorized", Cause::SignedOut),
        ("403 Forbidden", Cause::NoAccess),
    ] {
        assert_eq!(cause(said), expected, "{said}");
    }
}
