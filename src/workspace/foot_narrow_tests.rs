//! The words of the foot's filter (`b3343`): how many a row must have to be listed, in what order and in what case, and how they join the words of the Sessions panel. No window; the
//! list that they narrow is in `foot_narrow_window_tests`.

use super::foot_narrow::{all_found, any_form_found, forms_of, joined, words_of};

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

#[test]
fn the_words_are_asked_as_they_were_typed_and_as_the_same_keys_on_the_other_layout() {
    // The first form is the words as typed; the second is what the same keys make on the other layout (`ыкс` is `src`, `ghbdtn` is `привет`), where the query reads so.
    assert_eq!(forms_of("ыкс Ьфшт"), [vec!["ыкс", "ьфшт"], vec!["src", "main"]]);
    assert_eq!(forms_of("ghbdtn"), [vec!["ghbdtn"], vec!["привет"]]);
    let places = ["src/main.rs", "Привет, мир"];
    assert!(any_form_found(&forms_of("ыкс"), &places));
    assert!(any_form_found(&forms_of("ghbdtn"), &places));
    assert!(any_form_found(&forms_of("src"), &places), "the words as typed go with a place as they always did");
    assert!(!any_form_found(&forms_of("zzz"), &places));
    // A query that has the letters of both layouts is not widened: every word of it has to be found as typed.
    assert!(!any_form_found(&forms_of("ыкс ghbdtn"), &places));
}

#[test]
fn a_query_that_cannot_be_read_as_the_other_layout_is_asked_as_typed_alone() {
    for typed in ["", "   ", "123", "ыкс main", "[];',."] {
        assert_eq!(forms_of(typed).len(), 1, "{typed:?}");
    }
    assert!(any_form_found(&forms_of(""), &["anything"]), "no word lets everything through");
}
