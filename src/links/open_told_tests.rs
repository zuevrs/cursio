//! What `links::is_address` lets through to the system (b3397): a scheme and something after it, and no space or control character in it; for a web address also a host. `open_told` says
//! that an address was not handed over where this is not so (and, on a Mac, where the system itself says no), so that a press on a link is never answered with nothing.

use super::*;

#[test]
fn an_address_has_a_scheme_and_something_after_it_and_no_space() {
    for good in [
        "https://github.com/o/r/pull/12",
        "http://localhost:3000",
        "http://[::1]:8080/a",
        "https://example.com/a?b=c#d",
        "mailto:me@example.com",
        "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone",
        "file:///Users/me/a.txt",
    ] {
        assert!(is_address(good), "{good:?} can be handed to the system");
    }
    for bad in ["", "github.com/o/r", "://x", "1http://a.com", "ht tp://a.com", "mailto:", "https://exa mple.com/a", "https://a.com/\n", "https://a.com/\u{7}"] {
        assert!(!is_address(bad), "{bad:?} cannot be");
    }
}

#[test]
fn a_web_address_needs_a_host_after_the_two_slashes() {
    for bad in ["https://", "http://", "https:///x", "http:///", "https://?q=1", "https://#top", "HTTPS://"] {
        assert!(!is_address(bad), "{bad:?} has no host");
    }
    assert!(is_address("HTTPS://Example.com"), "the scheme is not read for its case");
}
