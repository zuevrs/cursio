//! What a screen reader is told of a choice among a few (`choice_spoken`, `announce_choice`): its words, then whether it is the one that is chosen. GPUI's tree of the window for a screen reader
//! cannot be read in a test, so the choices that were given to it are read from the list that `announce_choice` keeps (`spoken_choices`). What the pages of the Settings give is in
//! `settings_ui/window_tests/spoken_choices.rs`.

use super::*;

#[test]
fn a_choice_says_its_words_and_then_whether_it_is_the_one_that_is_chosen() {
    assert_eq!(choice_spoken("Dark", true), "Dark, Selected");
    assert_eq!(choice_spoken("Dark", false), "Dark, Not selected");
}

#[test]
fn the_words_of_a_choice_are_kept_whole_whatever_they_hold() {
    for words in ["Light, with a comma", "Ünïcode ✓", "日本語", "A name that goes on and on, for the width of a narrow row and then some more words after it"] {
        assert_eq!(choice_spoken(words, true), format!("{words}, Selected"));
        assert_eq!(choice_spoken(words, false), format!("{words}, Not selected"));
    }
}

#[test]
fn a_segment_and_a_picture_to_choose_by_are_given_to_the_screen_reader_with_whether_they_are_chosen() {
    let theme = Theme::new(crate::theme::Appearance::Dark);
    forget_spoken();
    let _ = segment("spoken-test-left", "Left", true, theme);
    let _ = segment("spoken-test-right", "Right", false, theme);
    let _ = picture_choice("spoken-test-dark", "Dark", false, div(), &theme);
    let _ = picture_choice("spoken-test-light", "Light", true, div(), &theme);
    assert_eq!(
        spoken_choices(),
        [("Left".to_string(), true), ("Right".to_string(), false), ("Dark".to_string(), false), ("Light".to_string(), true)],
        "each choice was given once, in the order it was made, with its state"
    );
    forget_spoken();
}

#[test]
fn a_choice_with_no_words_of_its_own_is_left_to_be_named_by_its_caller() {
    let theme = Theme::new(crate::theme::Appearance::Dark);
    forget_spoken();
    let _ = segment("spoken-test-icon", "", true, theme);
    assert!(spoken_choices().is_empty(), "a name that is the state alone tells nothing: {:?}", spoken_choices());
    forget_spoken();
}
