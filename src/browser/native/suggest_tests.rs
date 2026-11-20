//! The rows under the address field (`suggest.rs`): what Enter would do first, then the pages of the person's own history that the line is part of. The window that draws them and takes
//! their keys is in `workspace/browser_view/native_tests.rs`.
use super::history::History;
use super::suggest::*;

/// A history that saw these pages in this order: the last is the newest.
fn seen(pages: &[(&str, &str)]) -> History {
    let mut history = History::default();
    for (at, (url, title)) in pages.iter().enumerate() {
        history.visit(url, title, at as u64 + 1);
    }
    history
}

fn urls(rows: &[Row]) -> Vec<Option<&str>> {
    rows.iter().map(Row::url).collect()
}

#[test]
fn what_enter_would_do_is_the_first_row_a_page_for_an_address_and_a_search_for_words() {
    let none = History::default();
    assert_eq!(rows("example.com/docs", &none), [Row::Go("https://example.com/docs".to_string())]);
    assert_eq!(rows("localhost:3000", &none), [Row::Go("http://localhost:3000".to_string())]);
    assert_eq!(rows("how to cook rice", &none), [Row::Search("how to cook rice".to_string())]);
    assert_eq!(rows("rust", &none), [Row::Search("rust".to_string())], "one word that is no host is a question");
    assert_eq!(rows("  example.com  ", &none), [Row::Go("https://example.com".to_string())], "the blanks round a line are not part of it");
}

#[test]
fn a_line_that_cannot_be_opened_has_no_first_row() {
    let none = History::default();
    for line in ["javascript:alert(1)", "file:///etc/hosts", "mailto:a@b.example", "data:text/html,hi"] {
        assert!(rows(line, &none).is_empty(), "{line} is not offered");
    }
}

#[test]
fn pages_seen_before_follow_the_first_row_with_the_pages_of_that_address_first_and_the_newest_first_among_the_rest() {
    let history = seen(&[
        ("https://news.example/rust-release", "Release notes"),
        ("https://rust.example/", "Home"),
        ("https://blog.example/post", "About rust and others"),
    ]);
    let found = rows("rust", &history);
    assert_eq!(
        urls(&found),
        [None, Some("https://rust.example/"), Some("https://blog.example/post"), Some("https://news.example/rust-release")],
        "the search, the page whose address starts with it, then the others newest first: {found:?}"
    );
}

#[test]
fn a_page_whose_host_has_the_words_comes_before_one_that_has_them_only_in_its_path() {
    let history = seen(&[("https://a.example/docs/rust", "Docs"), ("https://learn-rust.example/", "Learn")]);
    let found = rows("rust", &history);
    assert_eq!(urls(&found)[1..], [Some("https://learn-rust.example/"), Some("https://a.example/docs/rust")]);
}

#[test]
fn the_page_that_is_the_first_row_is_not_listed_again() {
    let history = seen(&[("https://example.com/", "Example Domain"), ("https://example.com/more", "More")]);
    let found = rows("example.com", &history);
    assert_eq!(urls(&found), [Some("https://example.com"), Some("https://example.com/more")], "the home page is the first row and the other page follows");
}

#[test]
fn at_most_six_rows_stand_under_the_field() {
    let names: Vec<(String, String)> = (0..20).map(|n| (format!("https://site{n}.example/"), format!("Site {n}"))).collect();
    let pages: Vec<(&str, &str)> = names.iter().map(|(url, title)| (url.as_str(), title.as_str())).collect();
    let found = rows("site", &seen(&pages));
    assert_eq!(found.len(), MOST);
    assert!(matches!(found[0], Row::Search(_)), "the first row is still what Enter does");
    assert_eq!(found[1].url(), Some("https://site19.example/"), "the newest of the pages is next");
}

#[test]
fn nothing_is_suggested_for_no_words_and_nothing_for_a_paste_of_a_page() {
    let history = seen(&[("https://example.com/", "Example")]);
    assert!(rows("", &history).is_empty());
    assert!(rows("   ", &history).is_empty());
    assert!(rows(&"example ".repeat(60), &history).is_empty(), "a line of that size is not a word being typed");
}

#[test]
fn the_words_of_a_row() {
    let go = Row::Go("https://www.example.com/docs/".to_string());
    assert_eq!((go.title().as_str(), go.detail().as_str()), ("example.com/docs", "Open address"));
    let search = Row::Search("rust   async".to_string());
    assert_eq!((search.title().as_str(), search.detail().as_str()), ("rust async", "Search the web"));
    let titled = Row::Visit { url: "https://example.com/a".to_string(), title: "A page".to_string() };
    assert_eq!((titled.title().as_str(), titled.detail().as_str()), ("A page", "example.com/a"), "the title first and the address after it");
    let bare = Row::Visit { url: "https://example.com/a".to_string(), title: String::new() };
    assert_eq!((bare.title().as_str(), bare.detail().as_str()), ("example.com/a", ""), "a page that has no title is said by its address, once");
}

#[test]
fn only_the_pages_of_the_history_are_the_windows_to_open_and_the_first_row_is_the_fields() {
    assert!(Row::Go("https://example.com".to_string()).is_enter());
    assert!(Row::Search("rust".to_string()).is_enter());
    assert!(!Row::Visit { url: "https://example.com".to_string(), title: String::new() }.is_enter());
}

#[test]
fn a_title_that_turns_the_reading_round_is_shown_without_it() {
    let history = seen(&[("https://pay.example/", "Pay\u{202e}lap")]);
    let found = rows("pay", &history);
    let Some(Row::Visit { .. }) = found.get(1) else { panic!("{found:?}") };
    assert!(!found[1].title().contains('\u{202e}'), "{:?}", found[1].title());
}

#[test]
fn an_address_is_read_without_its_scheme_its_www_and_its_closing_slash() {
    assert_eq!(plain_address("https://www.example.com/"), "example.com");
    assert_eq!(plain_address("http://localhost:3000/a/"), "localhost:3000/a");
    assert_eq!(plain_address("example.com"), "example.com");
    assert_eq!(plain_address("  https://example.com/path?q=1  "), "example.com/path?q=1");
}
