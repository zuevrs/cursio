//! What the card of an ssh question says Escape does: the question is put away and not answered, and ssh goes on waiting for as long as one attempt may.

use super::*;

#[test]
fn a_question_that_is_answered_says_for_how_long_ssh_waits_when_it_is_put_away() {
    let span = crate::elapsed::span(crate::ssh_ask::ANSWERS_WITHIN.as_secs());
    for kind in [Kind::Secret, Kind::Confirm] {
        let said = away_words(kind).expect("a question that is answered says what Escape does");
        assert!(said.contains(&span), "it names the time that ssh waits ({span}): {said}");
    }
}

#[test]
fn a_note_says_nothing_of_escape_since_its_one_button_says_it() {
    assert_eq!(away_words(Kind::Note), None);
}
