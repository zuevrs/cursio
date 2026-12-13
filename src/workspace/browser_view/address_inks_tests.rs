//! The address at rest keeps its scheme and says which stretch of it is the host (`address_inks`): the bar draws the host in the strong ink and the rest in the faint one.
use super::*;

/// What the strong stretch of `url` reads as, and the whole line the bar draws.
fn inks(url: &str) -> (String, String) {
    let (text, host) = address_inks(url);
    let strong = text[host].to_string();
    (text, strong)
}

#[test]
fn the_scheme_stays_so_that_a_page_on_http_is_not_taken_for_one_on_https() {
    assert_eq!(inks("https://example.com/"), ("https://example.com".to_string(), "example.com".to_string()));
    assert_eq!(inks("http://example.com/"), ("http://example.com".to_string(), "example.com".to_string()));
}

#[test]
fn the_host_is_the_strong_stretch_and_the_port_the_path_and_the_query_are_not() {
    assert_eq!(inks("http://localhost:3000/a/b?c=1#top"), ("http://localhost:3000/a/b?c=1#top".to_string(), "localhost".to_string()));
    assert_eq!(inks("https://docs.example.org/guide/start"), ("https://docs.example.org/guide/start".to_string(), "docs.example.org".to_string()));
    assert_eq!(inks("https://example.com?x=1"), ("https://example.com?x=1".to_string(), "example.com".to_string()));
    assert_eq!(inks("https://[::1]:8080/x").1, "[::1]", "an address in brackets keeps its colons and loses only the port");
    assert_eq!(inks("http://127.0.0.1:8939/index.html").1, "127.0.0.1");
}

#[test]
fn a_name_before_an_at_sign_is_not_the_host() {
    assert_eq!(inks("https://example.com@elsewhere.test/x").1, "elsewhere.test", "the host that the page is at is the strong one, not the name that dresses it up");
    assert_eq!(inks("https://alice:secret@git.example.org:8443/r").1, "git.example.org");
}

#[test]
fn a_blank_page_has_no_address_and_what_has_no_host_is_one_ink() {
    assert_eq!(address_inks("about:blank"), (String::new(), 0..0));
    assert_eq!(address_inks("   "), (String::new(), 0..0));
    assert_eq!(address_inks(""), (String::new(), 0..0));
    let (text, host) = address_inks("file:///Users/a/page.html");
    assert_eq!(host, 0..text.len(), "an address with no host is drawn in one ink");
    let (text, host) = address_inks("about:srcdoc");
    assert_eq!(host, 0..text.len(), "so is one with no `://` in it");
    let (text, host) = address_inks("chrome://version");
    assert_eq!(&text[host], "version");
}

#[test]
fn an_address_in_another_alphabet_is_cut_at_its_letters() {
    let (text, host) = address_inks("https://пример.рф/путь");
    assert_eq!(&text[host], "пример.рф");
}
