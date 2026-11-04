//! The hint of a field that renames a tab (`build134_rex_small_words`, t3, row 21 of Rex's 40 small things): a field that holds a name to be cleared
//! says what an empty name does, and that is what `clean_name` does, so the words and the rule cannot part. What each field of the window is given
//! is in `workspace/card/field_dress_tests.rs` and `workspace/tab_color_tests.rs`.

use super::*;

#[test]
fn what_the_hint_says_an_empty_name_does_is_what_clean_name_does() {
    // The hint says the tab goes back to its automatic name when the field is empty: it keeps no name of its own, however the emptiness is typed
    // (nothing, blanks, a tab or a line break, a no-break space, wide spaces, a mark that has no ink, a mark that joins nothing).
    for empty in ["", " ", "     ", "\t", "\n", "\u{a0}", "\u{2003}\u{2003}", "\u{200b}", " \u{200d} ", "\u{202e}"] {
        assert_eq!(clean_name(empty), None, "{empty:?} is an empty name, and the hint says the tab goes back to its own");
    }
    // A name that is there is kept, so the hint belongs to the empty field only.
    assert_eq!(clean_name("build"), Some("build".to_string()));
    assert_eq!(clean_name("  build  "), Some("build".to_string()), "the blanks round a name are not part of it");
}

#[test]
fn a_field_that_has_a_name_to_clear_says_what_empty_does_and_one_that_has_none_says_what_it_is_for() {
    assert_eq!(tab_name_hint(true), "Empty: automatic name");
    assert_eq!(tab_name_hint(false), "Name this tab");
    assert_eq!(tab_name_hint(true), TAB_NAME_CLEARED);
    assert_eq!(tab_name_hint(false), TAB_NAME_ASKED);
    assert_eq!(SESSION_NAME_CLEARED, "Empty: its own title", "a session with no name of its own is called by what the agent calls it");
    assert_ne!(TAB_NAME_CLEARED, TAB_NAME_ASKED);
}

#[test]
fn the_hints_are_plain_words_short_enough_for_a_narrow_tab() {
    // A tab of the strip is not wide, and a hint that is cut at the edge of its field says less than none: no longer than 24 letters at 12.5 points.
    for hint in [TAB_NAME_CLEARED, SESSION_NAME_CLEARED, TAB_NAME_ASKED] {
        assert!(hint.chars().count() <= 24, "{hint:?} is {} letters", hint.chars().count());
        assert!(!hint.ends_with('.') && !hint.contains('!'), "{hint:?}");
        assert!(hint.chars().all(|ch| ch.is_ascii()), "{hint:?}");
        assert!(!hint.to_lowercase().contains("machine") && !hint.to_lowercase().contains("chat"), "{hint:?} says a banned word");
    }
}
