//! `cursio screen attended` on a system that is not a Unix. The usage of the screen is one text for every system and names the command, so a system that has none must not answer for it as for a word that no
//! screen command has. A Unix has the command and `attended_help_tests` is its test; a program of Windows is never asked (`main` refuses the verb with 3 first), so this is what the module itself says.

use super::*;

fn said(words: &[&str]) -> Done {
    dispatch(&mut RealDesktop, "attended", &words.iter().map(|word| word.to_string()).collect::<Vec<_>>())
}

#[test]
fn the_usage_names_attended_and_a_system_without_it_answers_as_it_does_for_the_other_screen_commands() {
    assert!(USAGE.contains("cursio screen attended"), "the usage does not name the command any more, and there is nothing to answer for");
    // What a screen command says where this is not a Mac: it works nothing, and says why.
    let other = dispatch(&mut RealDesktop, "windows", &[]);
    assert!(other.is_err(), "{other:?}");
    for words in [&[][..], &["--help"], &["-h"], &["help"], &["--help", "now"], &["now", "--help"], &["--HELP"], &["{}"]] {
        assert_eq!(said(words), other, "{words:?}");
    }
}

#[test]
fn a_word_that_is_no_screen_command_is_still_told_so_and_a_case_variant_of_attended_is_one() {
    let other = dispatch(&mut RealDesktop, "windows", &[]);
    for word in ["nonesuch", "Attended", "ATTENDED"] {
        let told = dispatch(&mut RealDesktop, word, &[]);
        assert_ne!(told, other, "{word}");
        assert!(told.unwrap_err().contains(word), "{word}: the word that was typed is named");
    }
}
