//! What a site's challenge is answered with (`challenge.rs`): who is asked for a name and a password, whose certificate the person may go on to, and what is left to the system. The sheets are
//! looked at in a real window.
use super::challenge::*;

const BASIC: &str = "NSURLAuthenticationMethodHTTPBasic";
const DIGEST: &str = "NSURLAuthenticationMethodHTTPDigest";
const TRUST: &str = "NSURLAuthenticationMethodServerTrust";

#[test]
fn a_site_that_asks_for_a_name_and_a_password_is_asked_of_the_person_whatever_its_host() {
    for host in ["staging.example.com", "localhost", "192.168.1.20", "::1", ""] {
        for method in [BASIC, DIGEST] {
            assert_eq!(reply(host, Method::of(method)), Reply::Ask, "{host:?}: {method}");
        }
    }
}

#[test]
fn a_certificate_that_cannot_be_checked_may_be_gone_on_from_only_where_the_server_is_the_computer_itself() {
    for host in ["localhost", "LocalHost", "localhost.", "127.0.0.1", "127.1.2.3", "::1", "[::1]", "app.localhost", "a.b.localhost"] {
        assert_eq!(reply(host, Method::of(TRUST)), Reply::TrustLoopback, "{host:?}");
    }
    for host in [
        "example.com",
        "localhost.example.com",
        "notlocalhost",
        "evil-localhost",
        "127.0.0.1.example.com",
        "128.0.0.1",
        "10.0.0.5",
        "192.168.1.20",
        "my-mac.local",
        "::2",
        "",
    ] {
        assert_eq!(reply(host, Method::of(TRUST)), Reply::Default, "{host:?}: the system's refusal stands");
    }
}

#[test]
fn a_method_that_is_neither_a_password_nor_the_check_of_a_certificate_is_the_systems_to_answer() {
    for method in ["NSURLAuthenticationMethodClientCertificate", "NSURLAuthenticationMethodNTLM", "NSURLAuthenticationMethodNegotiate", "NSURLAuthenticationMethodDefault", "", "something else"] {
        for host in ["localhost", "staging.example.com"] {
            assert_eq!(reply(host, Method::of(method)), Reply::Default, "{host}: {method:?}");
        }
    }
}

#[test]
fn a_method_is_known_by_the_name_the_system_gives_it_and_by_no_other() {
    assert_eq!(Method::of(BASIC), Method::Basic);
    assert_eq!(Method::of(DIGEST), Method::Digest);
    assert_eq!(Method::of(TRUST), Method::ServerTrust);
    assert_eq!(Method::of("basic"), Method::Other, "a word that looks like the name is not it");
}
