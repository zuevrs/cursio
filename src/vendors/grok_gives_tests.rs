//! What the first screen promises of Grok (b3249). The sentence that most cards have is true of Grok once its folder is trusted: Grok does not run the hooks of a folder that it has not been told to
//! trust (`grok inspect --json` lists none before the answer, `grok_trust_screen_tests.rs`), so a pane there shows no `Working` and no `Done` until the person has answered the question that Grok asks on
//! the screen of its first run in that folder (`fixtures/grok_trust_first.txt`). The sentence says so in one clause, in a word of that question.

use super::VendorId;
use super::first_hour::FirstScreen;

const TRUST: &str = include_str!("fixtures/grok_trust_first.txt");

/// The first five letters of each word of five letters or more in the question that Grok asks on a first run in a folder (`Do you trust the contents of this directory?`): a clause that says
/// `trusted` has `trust` in it, and a person who reads it knows the question by that word.
fn stems_of_the_question() -> Vec<String> {
    let row = TRUST.lines().find(|row| row.contains('?')).expect("the screen has its question");
    row.split(|ch: char| !ch.is_alphabetic()).filter(|word| word.chars().count() >= 5).map(|word| word.to_lowercase().chars().take(5).collect()).collect()
}

#[test]
fn the_first_screen_of_grok_says_in_a_clause_that_it_shows_state_once_the_folder_is_trusted() {
    let gives = VendorId::Grok.spec().first_screen.gives;
    let standard = FirstScreen::STANDARD.gives;
    assert!(gives.starts_with(standard) && gives.len() > standard.len(), "it says what the others say, and one clause more: {gives:?}");
    let clause = gives[standard.len()..].to_lowercase();
    let stems = stems_of_the_question();
    assert!(!stems.is_empty());
    assert!(clause.split(|ch: char| !ch.is_alphabetic()).any(|word| stems.iter().any(|stem| word.starts_with(stem.as_str()))), "the clause is in a word of Grok's own question: {clause:?}");
    assert!(!gives.contains('\n'), "it is one line: {gives:?}");
}
