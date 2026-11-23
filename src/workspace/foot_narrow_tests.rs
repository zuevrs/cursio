//! The words of the foot's filter (`b3343`): how many a row must have to be listed, in what order and in what case, and how they join the words of the Sessions panel. No window; the
//! list that they narrow is in `foot_narrow_window_tests`.

use super::foot_narrow::{all_found, joined, words_of};

#[test]
fn every_word_has_to_be_found_in_any_order_and_in_any_case() {
    let places = ["Build the docs", "api-server", "~/work/Alpha"];
    assert!(all_found(&words_of(""), &places), "no word lets everything through");
    assert!(all_found(&words_of("   "), &places), "blanks are no word");
    assert!(all_found(&words_of("docs"), &places));
    assert!(all_found(&words_of("ALPHA docs"), &places), "in any case and any order, each word in some place");
    assert!(all_found(&words_of("  api   build "), &places), "blanks between and round the words are no word");
    assert!(!all_found(&words_of("docs beta"), &places), "one word that is nowhere is enough to leave it out");
    assert!(!all_found(&words_of("zzz"), &places));
    assert!(all_found(&words_of("ПРИВЕТ"), &["привет, мир"]), "other alphabets fold the way the sessions' filter folds them");
}

#[test]
fn the_words_are_cut_at_blanks_and_put_in_one_case() {
    assert_eq!(words_of("  Two  WORDS "), ["two", "words"]);
    assert!(words_of("\t ").is_empty());
}

#[test]
fn the_sessions_are_asked_for_the_words_of_their_panel_and_of_the_foot_together() {
    assert_eq!(joined("", ""), "", "no words, no filter");
    assert_eq!(joined("api", ""), "api", "the panel alone is as it always was");
    assert_eq!(joined("", "web"), "web", "the foot alone narrows them");
    assert_eq!(joined("api", "web"), "api web", "both are asked, and the Sessions' filter finds every word of the two");
}
