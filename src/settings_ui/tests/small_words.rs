//! Small words of the settings pages that the third audit asked for: a sentence that wraps leaves no word alone (P3-16), and the folders
//! that the Projects page suggests are told as suggestions with a plus (P3-11).

use super::*;

#[test]
fn a_sentence_that_may_wrap_keeps_its_last_two_words_together() {
    let said = computers::glued_end(remote::NOT_ON_THE_COMPUTER);
    assert!(said.ends_with("where it\u{a0}is."), "{said:?}");
    // The same words to the eye and to anything that looks them up: only the one space is not a break.
    assert_eq!(said.replace('\u{a0}', " "), remote::NOT_ON_THE_COMPUTER);
    assert_eq!(computers::glued_end("Ready"), "Ready");
    assert_eq!(computers::glued_end(""), "");
}

#[test]
fn a_suggested_folder_is_said_as_one_with_a_plus_and_the_row_is_not_called_look_in() {
    assert_eq!(roots::SUGGESTED, "Suggested:");
    assert_eq!(roots::suggestion_words("~/Projects"), "+ ~/Projects");
}
