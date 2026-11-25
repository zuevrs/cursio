//! Where the host of a web address ends (`link_ask::is_this_computer`): a browser reads a backslash in a web address as a slash, so the host ends at it, and what stands after it is the path.
//! The question that a link of another computer asks first (`Open external link?`) has to read the address as the browser does, or an address like `http://evil.example\@localhost/` is the page of
//! `localhost` for the question and the page of `evil.example` for the browser.

use crate::chat_ui::link_ask::asks_first;

#[test]
fn a_backslash_ends_the_host_of_a_web_address_as_a_slash_does_so_what_stands_after_it_is_never_the_host() {
    for url in [
        r"http://evil.example\@localhost/",
        r"https://evil.example\.localhost/",
        r"http://evil.example\@127.0.0.1:8080/",
        r"https://evil.example\@[::1]/",
        r"http://evil.example:80\@0.0.0.0/",
    ] {
        assert!(asks_first(url), "{url}: the host is `evil.example`, a page of another computer");
    }
}

#[test]
fn a_backslash_after_the_host_of_this_computer_is_the_start_of_its_path_and_asks_nothing() {
    for url in [r"http://localhost\a\b", r"https://app.localhost:8080\x", r"http://127.0.0.1\", r"http://[::1]:8000\path?q=1"] {
        assert!(!asks_first(url), "{url}: the host is this computer's and the rest is its path");
    }
}
