//! What a page says of itself reaches the chip of its tab, the list of the pages that were visited and the search of that list. The title is a page's own words, so it is held against the
//! characters that turn a line round (an override, an isolate), as the title of a program is; and the search of the visited pages finds a word whatever form its letters are kept in,
//! as every other search of the window does.

use super::history::History;
use super::model::{Change, PageState};

/// The nine characters that set a stretch of text to run the other way round, from `wire::is_turning`.
fn turning() -> Vec<char> {
    ('\u{2000}'..='\u{2fff}').filter(|ch| crate::wire::is_turning(*ch)).collect()
}

#[test]
fn the_title_a_page_gives_itself_has_none_of_the_characters_that_turn_the_text_round() {
    let nine = turning();
    assert_eq!(nine.len(), 9);
    for ch in nine {
        let mut page = PageState::default();
        page.apply(Change::Title(format!("report{ch}gpj.txt")));
        assert_eq!(page.title, "reportgpj.txt", "{ch:?} is no part of what the tab says");
    }
    // A title that is all of them is no title, and one that has none is as the page gave it.
    let mut page = PageState::default();
    page.apply(Change::Title(turning().into_iter().collect()));
    assert_eq!(page.title, "");
    page.apply(Change::Title("  Docs \u{2013} Example  ".to_string()));
    assert_eq!(page.title, "  Docs \u{2013} Example  ", "the words are the page's own, spaces and all");
}

#[test]
fn a_page_that_is_visited_is_kept_with_a_title_that_does_not_turn_the_text_round() {
    let mut history = History::default();
    for ch in turning() {
        history.visit("https://a.example/", &format!("report{ch}gpj.txt"), 1);
        assert_eq!(history.list("", 10)[0].title, "reportgpj.txt", "{ch:?} is no part of what the list says");
    }
}

/// The titles of the visited pages that `query` finds.
fn found(titles: &[&str], query: &str) -> Vec<String> {
    let mut history = History::default();
    for (at, title) in titles.iter().enumerate() {
        assert!(history.visit(&format!("https://site{at}.example/"), title, at as u64 + 1));
    }
    history.list(query, 50).into_iter().map(|visit| visit.title.clone()).collect()
}

#[test]
fn the_search_of_the_visited_pages_finds_a_letter_whether_it_is_kept_as_one_character_or_as_a_letter_and_its_mark() {
    // `Йод` with `й` as one character and as `и` and a breve.
    let (one, two) = ("\u{419}\u{43e}\u{434}", "\u{418}\u{306}\u{43e}\u{434}");
    for query in ["\u{439}\u{43e}\u{434}", "\u{438}\u{306}\u{43e}\u{434}", "\u{419}\u{41e}\u{414}"] {
        assert_eq!(found(&[one], query), [one], "{query:?} in the whole form");
        assert_eq!(found(&[two], query), [two], "{query:?} in the form of two parts");
    }
    // `é` in both forms, and a query for the plain `e` does not find the page that is about `é`.
    assert_eq!(found(&["Caf\u{e9}"], "cafe\u{301}"), ["Caf\u{e9}"]);
    assert_eq!(found(&["Cafe\u{301}"], "caf\u{c9}"), ["Cafe\u{301}"]);
    assert!(found(&["Caf\u{e9}"], "cafe").is_empty(), "`cafe` is not `caf\u{e9}`, as it was not");
}

#[test]
fn the_search_of_the_visited_pages_keeps_what_it_found_before() {
    let titles = ["Rust Book", "The Cargo Guide", "\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442} \u{43c}\u{438}\u{440}", "STRA\u{df}E"];
    assert_eq!(found(&titles, "rust BOOK"), ["Rust Book"], "every word, whatever the case");
    assert_eq!(found(&titles, "guide cargo"), ["The Cargo Guide"], "in any order");
    assert_eq!(found(&titles, "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}"), ["\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442} \u{43c}\u{438}\u{440}"]);
    assert_eq!(found(&titles, "site2").len(), 1, "the address is searched too");
    assert!(found(&titles, "strasse").is_empty(), "`\u{df}` is not `ss`, as it was not");
    assert_eq!(found(&titles, "").len(), 4, "no words keep every page");
}
