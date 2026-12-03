//! The sentence for a computer with no git is window text (b4927): it is said in the language of the window, and the helper's look at a Folder still knows it for the sentence of a computer with
//! no git in whatever language it was said (it looked for the English words `git is not installed` in the line, which a Russian window never had).

use super::*;
use crate::i18n::{self, Lang};

#[test]
fn the_sentence_is_said_in_the_language_of_the_window() {
    assert_eq!(no_git(), NO_GIT, "English is the key itself");
    let _speaking = i18n::forced::speak(Lang::Ru);
    let said = no_git();
    assert_ne!(said, NO_GIT, "a window that speaks Russian is not told it in English");
    assert!(said.starts_with("git не установлен"), "{said}");
}

#[test]
fn a_line_that_holds_the_sentence_is_known_in_either_language_and_other_words_are_not() {
    for speaking in [Lang::En, Lang::Ru] {
        let _speaking = i18n::forced::speak(speaking);
        for line in [no_git().to_string(), format!("cannot look at /w: {}", no_git()), NO_GIT.to_string()] {
            assert!(is_no_git(&line), "{line}");
        }
        for other in ["git failed without saying why", "not a git repository", "git is not installed on that other computer"] {
            assert!(!is_no_git(other), "{other}");
        }
    }
}
