//! A certificate that was refused for its dates says to look at the clock. After a sleep, with a dead battery in the clock, or in a virtual machine that was restored, every call of
//! the network meets a certificate that has run out or has not begun, and the person looks for a proxy. The refusals of a certificate that the clock has nothing to do with (an
//! issuer that nobody knows, a key of ssh that changed) say nothing of it. What is told is which texts get the note and that the card is the one that carries it: the line stays
//! the title it was. The sentences are the window's and are not told over again here.

use super::errors_form::{Cause, cause_of, clock_note, parts_of, say};
use super::*;

const NOW: i64 = 1_760_000_000;

/// Every refusal of a certificate that a program says, as it says it, and whether the dates are what it says is wrong.
const CERTIFICATES: &[(&str, bool)] = &[
    // The dates: OpenSSL and curl, Node, rustls (with and without its context), Go (one sentence for both), Python and the system's own.
    ("SSL certificate problem: certificate has expired", true),
    ("curl: (60) SSL certificate problem: certificate is not yet valid", true),
    ("Error: certificate has expired\n    at TLSSocket.onConnectSecure (node:_tls_wrap:1600:34) {\n  code: 'CERT_HAS_EXPIRED'\n}", true),
    ("API Error: Unable to connect to API (CERT_HAS_EXPIRED)", true),
    ("API Error: Unable to connect to API (CERT_NOT_YET_VALID)", true),
    ("error sending request for url (https://api.openai.com/v1/responses): error trying to connect: invalid peer certificate: Expired", true),
    ("error sending request for url (https://api.openai.com/v1/responses): error trying to connect: invalid peer certificate: NotValidYet", true),
    (
        "error sending request for url (https://api.openai.com/v1/responses): error trying to connect: invalid peer certificate: ExpiredContext { time: UnixTime { since_epoch: 1797080000s }, not_after: UnixTime { since_epoch: 1790000000s } }",
        true,
    ),
    (
        "Post \"https://api.openai.com/v1/chat/completions\": tls: failed to verify certificate: x509: certificate has expired or is not yet valid: current time 2026-12-12T09:00:00Z is after 2025-01-01T00:00:00Z",
        true,
    ),
    ("[SSL: CERTIFICATE_VERIFY_FAILED] certificate verify failed: certificate has expired (_ssl.c:1006)", true),
    ("NSURLErrorDomain error -1201: The certificate for this server has expired.", true),
    // Not the dates: a chain that ends in an issuer that nobody knows or that signed itself, a revoked certificate and the key of an ssh host.
    ("API Error: Unable to connect to API (SELF_SIGNED_CERT_IN_CHAIN)", false),
    ("request to https://api.openai.com/v1/chat/completions failed, reason: unable to verify the first certificate", false),
    ("UNABLE_TO_GET_ISSUER_CERT_LOCALLY", false),
    ("error sending request for url (https://api.openai.com/v1/responses): error trying to connect: invalid peer certificate: UnknownIssuer", false),
    ("error sending request for url (https://api.openai.com/v1/responses): error trying to connect: invalid peer certificate: Revoked", false),
    ("x509: certificate signed by unknown authority", false),
    ("[SSL: CERTIFICATE_VERIFY_FAILED] certificate verify failed: unable to get local issuer certificate (_ssl.c:1006)", false),
    ("Host key verification failed.", false),
    ("@@@ WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED! @@@", false),
];

/// What a failure that the program prefixes with its own words is told as, by the table.
fn plain(said: &str) -> Plain {
    plain_error_for(&format!("it failed: {said}"), None, None, NOW)
}

/// The note that the card has for a certificate out of its dates, made of the window's own two sentences.
fn clock(local: bool) -> String {
    let step = if local { tr!(say::CHECK_CLOCK) } else { tr!(say::CHECK_CLOCK_THERE) };
    crate::io_words::with_next(tr!(say::OUT_OF_DATE), step)
}

#[test]
fn a_certificate_out_of_its_dates_says_to_look_at_the_clock_and_no_other_refusal_of_a_certificate_does() {
    for &(said, dates) in CERTIFICATES {
        assert_eq!(cause_of(&parts_of(said)), Cause::NotVerified, "the same refusal of a certificate either way: {said}");
        let table = plain(said);
        assert_eq!(table.note, None, "the table of failures has no note of its own: {said}");
        let told = plain_here(table.clone(), "Helper", true);
        assert_eq!(told.line, table.line, "the line is the title it was: {said}");
        assert_eq!(told.action, table.action, "the one button is the same: {said}");
        assert_eq!(told.details, table.details, "what was said is whole behind more: {said}");
        assert_eq!(told.note, dates.then(|| clock(true)), "{said}");
    }
}

#[test]
fn a_thread_on_another_computer_is_sent_to_the_clock_of_that_computer_and_not_to_a_page_of_this_macs_settings() {
    for &(said, dates) in CERTIFICATES {
        let here = plain_here(plain(said), "Helper", true);
        let there = plain_here(plain(said), "Helper", false);
        assert_eq!(there.note, dates.then(|| clock(false)), "{said}");
        assert_eq!(here.line, there.line, "the line is the same here and there: {said}");
        if dates {
            assert_ne!(here.note, there.note, "the clock is the one of the computer that the agent runs on: {said}");
        }
    }
}

#[test]
fn the_note_stands_under_the_line_that_names_the_servers_of_an_agent_too() {
    let expired = "error sending request for url (https://api.openai.com/v1/responses): error trying to connect: invalid peer certificate: Expired";
    let untrusted = "error sending request for url (https://api.openai.com/v1/responses): error trying to connect: invalid peer certificate: UnknownIssuer";
    let table = plain(expired);
    let told = plain_here(table.clone(), "Codex", true);
    assert_ne!(told.line, table.line, "the servers of the agent are named in the line");
    assert_eq!(told.note, Some(clock(true)));
    assert_eq!(plain_here(plain(untrusted), "Codex", true).note, None);
}

#[test]
fn a_word_of_expiry_that_is_no_certificate_says_nothing_of_the_clock() {
    for said in [
        "Your access token has expired. Please sign in again.",
        "401 Unauthorized: token_expired",
        "The session expired",
        "The offer is not yet valid",
        "The license has expired",
        "request timed out",
        "",
    ] {
        assert_eq!(clock_note(said, true), None, "{said}");
        assert_eq!(plain_here(plain(said), "Helper", true).note, None, "{said}");
    }
}
