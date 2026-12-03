//! The keys of the hint, pinned: what each takes, and what the PC says in place of the Mac's.

use super::{about, card, keys, word_key};
use crate::typeahead::{Why, words};

#[test]
fn the_cap_says_accept_and_the_keys_say_what_each_takes() {
    assert_eq!(words::ACCEPT, "accept");
    assert_eq!(keys(), [("\u{2192}", "Accept all"), ("\u{2325}\u{2192}", "Accept a word")]);
    assert_eq!(about(), "\u{2192} takes it, \u{2325}\u{2192} one word");
}

/// On a PC the word is taken with Ctrl and the arrow (Alt and the arrow is the move to the pane at the right there), and nothing of a Mac's is said.
#[test]
fn on_a_pc_the_key_of_a_word_is_control_and_the_right_arrow() {
    crate::keymap::windows::as_a_pc(|| {
        assert_eq!(word_key(), "Ctrl+Right");
        assert_eq!(keys(), [("\u{2192}", "Accept all"), ("Ctrl+Right", "Accept a word")]);
        assert_eq!(about(), "\u{2192} takes it, Ctrl+Right one word");
        let said: String = card(&Why::History).into_iter().flat_map(|(words, key)| [words, key.unwrap_or_default()]).collect();
        assert!(!said.chars().any(|ch| "\u{2318}\u{2325}\u{21e7}\u{2303}".contains(ch)), "{said}");
    });
}

#[test]
fn the_card_tells_where_the_text_is_from_and_then_each_key_with_what_it_does() {
    let say = |rows: Vec<(String, Option<String>)>| -> Vec<(String, String)> {
        rows.into_iter().map(|(words, key)| (words, key.unwrap_or_default())).collect()
    };
    let (all, word) = ("\u{2192}".to_string(), "\u{2325}\u{2192}".to_string());
    assert_eq!(
        say(card(&Why::Folder { times: 12 })),
        [
            ("From this folder, 12 times".to_string(), String::new()),
            ("Accept all".to_string(), all.clone()),
            ("Accept a word".to_string(), word.clone()),
        ]
    );
    assert_eq!(
        say(card(&Why::History)),
        [("From your history".to_string(), String::new()), ("Accept all".to_string(), all), ("Accept a word".to_string(), word)]
    );
}
