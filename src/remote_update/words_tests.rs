//! The words of an update that a row of the Computers page and the command line show (`Step::words`, `Outcome::words`) are the language of the window (b5384): each sentence has a
//! row in `i18n/ru.tsv`, and in English each is what it always was, to the letter.

use super::*;
use crate::i18n::{self, Lang};

const AGAIN: &str = "Reconnect to use it: what is open now still runs the one before, and nothing there was ended.";

fn outcome(rolled_back: bool, previous: Option<&str>, nothing: bool) -> Outcome {
    Outcome { build: "aaa".to_string(), previous: previous.map(str::to_string), sent: true, nothing, rolled_back, pruned: 0 }
}

/// Every way that an update ends, and every step on the way, as the words say it for the Computer `devbox`.
fn all_the_words() -> Vec<String> {
    let steps = [Step::Asking, Step::Sending { sent: 3 << 20, of: 12 << 20 }, Step::Switching];
    let outcomes = [outcome(false, Some("bbb"), false), outcome(false, None, false), outcome(true, Some("bbb"), false), outcome(true, None, false), outcome(false, None, true)];
    steps.iter().map(|step| step.words()).chain(outcomes.iter().map(|outcome| outcome.words("devbox"))).collect()
}

#[test]
fn in_english_the_words_of_an_update_are_what_they_always_were() {
    assert_eq!(Step::Asking.words(), "Asking what is there\u{2026}");
    assert_eq!(Step::Sending { sent: 3 << 20, of: 12 << 20 }.words(), "Sending Cursio\u{2026} 3.0 MB of 12 MB");
    assert_eq!(Step::Switching.words(), "Checking it runs there, and switching\u{2026}");
    assert_eq!(
        outcome(false, Some("bbb"), false).words("devbox"),
        format!("Put build aaa on devbox. The one before (bbb) is kept, to go back to. {AGAIN}")
    );
    assert_eq!(outcome(false, None, false).words("devbox"), format!("Put build aaa on devbox. {AGAIN}"));
    assert_eq!(outcome(true, Some("bbb"), false).words("devbox"), format!("Went back to build aaa on devbox. The one before (bbb) is kept, to go back to. {AGAIN}"));
    assert_eq!(outcome(true, None, false).words("devbox"), format!("Went back to build aaa on devbox. {AGAIN}"));
    assert_eq!(outcome(false, None, true).words("devbox"), "devbox runs this build (aaa) already: nothing was changed.");
}

#[test]
fn in_russian_every_sentence_of_an_update_has_its_words_and_only_the_names_are_left_as_they_are() {
    let english = all_the_words();
    let _speaking = i18n::forced::speak(Lang::Ru);
    let russian = all_the_words();
    assert_eq!(english.len(), russian.len());
    for (english, russian) in english.iter().zip(&russian) {
        assert_ne!(english, russian, "no row of the table for: {english}");
        assert!(russian.chars().any(|letter| ('\u{400}'..='\u{4ff}').contains(&letter)), "{russian}");
        assert!(!russian.contains(['{', '}']), "a hole of the row was not filled: {russian}");
        // The words are the table's: what is left of Latin letters is the names (the program, the Computer, the builds) and nothing else.
        let left = russian.replace("Cursio", "").replace("devbox", "").replace("aaa", "").replace("bbb", "");
        assert!(!left.chars().any(|letter| letter.is_ascii_alphabetic()), "English is left in: {russian}");
    }
    // What is said of the Computer and the build is in the sentence that it belongs to.
    assert!(russian[3].contains("devbox") && russian[3].contains("aaa") && russian[3].contains("bbb"), "{}", russian[3]);
    assert!(russian[1].contains(&crate::figures::size_words(3u64 << 20)) && russian[1].contains(&crate::figures::size_words(12u64 << 20)), "{}", russian[1]);
}
