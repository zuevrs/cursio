//! The leaf whose `--help` is its own: `cursio screen attended --help` prints the contract of the call (`screen::attended_help`), as the usage of the screen and the commands that tell an agent of it say, and a word beside
//! `--help` is refused by the leaf. `rest_of` is what `main` hands a module: a module reads `--help` only as its first word, so the help of any other leaf is the verb's. The leaf is a Unix's (`screen::attended_command`); on
//! Windows `main` ends the verb with 3 before any word is read, and what is handed over is the same on every system.

use crate::testkit::small::strings as words;
use crate::{asks_for_help, rest_of, usage_of};

#[test]
fn the_words_of_the_leaf_that_has_a_help_of_its_own_reach_it_as_they_were_typed() {
    assert!(usage_of("screen").is_some(), "the verb has a usage, which is what `--help` of a leaf would be turned into");
    for line in [
        &["screen", "attended", "--help"][..],
        &["screen", "attended", "-h"],
        &["screen", "attended", "help"],
        &["screen", "attended", "--help", "now"],
        &["screen", "attended", "now", "--help"],
        &["screen", "attended", "--", "--help"],
        &["screen", "attended", "--HELP"],
        &["screen", "attended"],
    ] {
        assert_eq!(rest_of(&words(line)), words(&line[1..]), "{line:?}");
    }
}

#[test]
fn the_help_of_any_other_leaf_is_still_the_usage_of_its_verb_and_a_case_variant_is_another_leaf() {
    for line in [
        &["screen", "shot", "--help"][..],
        &["screen", "windows", "--json", "--help"],
        &["screen", "click", "10", "20", "--help"],
        &["screen", "ATTENDED", "--help"],
        &["screen", "Attended", "--help"],
        &["screen", "attendedx", "--help"],
        &["tab", "attended", "--help"],
        &["tab", "go", "--help"],
        &["machine", "update", "build", "--help"],
    ] {
        assert!(asks_for_help(&words(&line[1..])), "{line:?}");
        assert_eq!(rest_of(&words(line)), words(&["--help"]), "{line:?}");
    }
}

#[test]
fn a_verb_with_no_usage_and_a_help_that_is_not_beside_a_leaf_are_handed_over_whole() {
    for line in [&["nonesuch", "a", "--help"][..], &["screen", "--help"], &["screen", "-h"], &["screen", "shot", "-h"], &["screen", "shot", "--", "--help"], &["tab", "go"]] {
        assert_eq!(rest_of(&words(line)), words(&line[1..]), "{line:?}");
    }
    assert_eq!(rest_of(&[]), Vec::<String>::new());
}
