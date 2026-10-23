//! The words of the hint, pinned: what the key cap says, where a suggestion came from, and the keys that take it.

use crate::typeahead::{words, Why};

#[test]
fn the_hint_says_where_it_came_from_in_plain_words() {
    assert_eq!(words::origin(&Why::Folder { times: 1 }), "From this folder, once");
    assert_eq!(words::origin(&Why::Folder { times: 2 }), "From this folder, 2 times");
    assert_eq!(words::origin(&Why::Folder { times: 12 }), "From this folder, 12 times");
    assert_eq!(words::origin(&Why::History), "From your history");
}

#[test]
fn the_cap_says_accept_and_the_keys_say_what_each_takes() {
    assert_eq!(words::ACCEPT, "accept");
    assert_eq!(words::KEYS, [("\u{2192}", "all"), ("\u{2325}\u{2192}", "a word")]);
}
