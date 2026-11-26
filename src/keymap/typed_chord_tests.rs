//! `Chord::typed`: a key as a person types it into the filter of the Keyboard page. The words and the glyphs that the page draws read as the keymap's own chord, in any order of
//! modifiers and any case, a plus or a minus is a key when it ends the text after a separator, and what has no modifier or no key stays a word for the filter's search.

use super::chord::{Chord, Mods};

fn own(text: &str) -> Chord {
    Chord::parse(text).unwrap_or_else(|| panic!("{text} is a chord"))
}

#[test]
fn a_key_is_read_whatever_joins_its_words_and_in_any_case() {
    let command_k = own("cmd-k");
    for text in ["cmd+k", "Cmd+K", "cmd-k", "cmd k", "  cmd + k  ", "command+k", "COMMAND-K", "⌘K", "⌘k", "win+k", "super+k"] {
        assert_eq!(Chord::typed(text), Some(command_k.clone()), "{text:?}");
    }
}

#[test]
fn the_order_of_the_modifiers_is_nothing_and_a_capital_letter_is_not_shift() {
    let shifted = own("cmd-shift-p");
    for text in ["cmd+shift+p", "shift+cmd+p", "Shift+Cmd+P", "⇧⌘P", "⌘⇧P", "cmd shift p", "shift-cmd-p"] {
        assert_eq!(Chord::typed(text), Some(shifted.clone()), "{text:?}");
    }
    assert_eq!(Chord::typed("cmd+P"), Some(own("cmd-p")), "a capital that was typed with the key is the letter the key types, not Shift as well");
}

#[test]
fn the_names_on_the_caps_are_the_keys_the_keymap_names() {
    assert_eq!(Chord::typed("opt+k"), Some(own("alt-k")));
    assert_eq!(Chord::typed("⌥K"), Some(own("alt-k")));
    assert_eq!(Chord::typed("ctrl+return"), Some(own("ctrl-enter")));
    assert_eq!(Chord::typed("cmd+esc"), Some(own("cmd-escape")));
    assert_eq!(Chord::typed("⌃⌥↑"), Some(own("ctrl-alt-up")));
    assert_eq!(Chord::typed("⇧⌘↩"), Some(own("cmd-shift-enter")));
    assert_eq!(Chord::typed("⌘⇥"), Some(own("cmd-tab")));
    assert_eq!(Chord::typed("shift+f10"), Some(own("shift-f10")));
    assert_eq!(Chord::typed("ctrl+pagedown"), Some(own("ctrl-pagedown")));
}

#[test]
fn a_plus_or_a_minus_that_ends_the_text_after_a_separator_is_the_key_and_a_separator_otherwise() {
    assert_eq!(Chord::typed("cmd++"), Some(own("cmd-+")));
    assert_eq!(Chord::typed("cmd+-"), Some(own("cmd--")));
    assert_eq!(Chord::typed("cmd--"), Some(own("cmd--")));
    assert_eq!(Chord::typed("⌘−"), Some(own("cmd--")));
    assert_eq!(Chord::typed("cmd + +"), Some(own("cmd-+")));
    assert_eq!(Chord::typed("ctrl+shift+,"), Some(own("ctrl-shift-,")));
    assert_eq!(Chord::typed("cmd+="), Some(own("cmd-=")));
    assert_eq!(Chord::typed("cmd+/"), Some(own("cmd-/")));
    assert_eq!(Chord::typed("cmd+1"), Some(own("cmd-1")));
}

#[test]
fn a_text_with_no_modifier_or_no_key_or_a_word_that_is_no_key_stays_a_word() {
    for text in ["", "   ", "k", "tab", "f10", "new tab", "cmd", "cmd+", "+", "-", "⌘", "cmd+shift", "cmd+kk", "cmd+new tab", "hyper+k", "tab+k", "paste"] {
        assert_eq!(Chord::typed(text), None, "{text:?}");
    }
    assert_eq!(Chord::typed("cmd+k+"), Some(own("cmd-k")), "a separator that ends the text and is no key is nothing");
}

#[test]
fn what_it_reads_always_holds_a_modifier() {
    for text in ["cmd+k", "⇧⌘P", "opt+k", "ctrl+shift+,", "cmd++", "shift+f10", "alt+tab"] {
        let chord = Chord::typed(text).unwrap_or_else(|| panic!("{text} is a key"));
        assert_ne!(chord.mods, Mods::NONE, "{text:?}");
    }
}
