//! The reason that a program gave for not running, as the first screen says it under the line that says the program cannot be run: it does not say twice that it could not be run.

use super::*;

#[test]
fn the_reason_of_a_program_that_could_not_be_run_leaves_off_the_words_that_the_line_above_says() {
    assert_eq!(broken_cause("it could not be run: it is not there"), "it is not there");
    // Every other reason says what no line before it does, and stays whole; so does one that has nothing after those words.
    for other in ["it ended with exit code 127: a program that it needs was not found", "it did not answer in 5 s", "it could not be run: ", "it could not be run:", ""] {
        assert_eq!(broken_cause(other), other);
    }
}

#[test]
fn a_window_in_russian_leaves_off_the_same_words_in_russian() {
    let _speaking = crate::i18n::forced::speak(crate::i18n::Lang::Ru);
    let said = tr_f!("it could not be run: {}", "no such file");
    assert_ne!(said, "it could not be run: no such file", "the words are in Russian");
    assert_eq!(broken_cause(&said), "no such file");
}
