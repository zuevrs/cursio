//! The title of a session that an agent lists is what the agent wrote, and a person reads it in a card and in the lines of the list. What turns a line round (an override, an
//! embedding, an isolate: the nine of `wire::is_turning`) is no more in it than a control character is.

use super::*;

/// The nine characters that set a stretch of text to run the other way round, from `wire::is_turning`.
fn turning() -> Vec<char> {
    ('\u{2000}'..='\u{2fff}').filter(|ch| crate::wire::is_turning(*ch)).collect()
}

#[test]
fn the_title_an_agent_gives_a_session_has_none_of_the_characters_that_turn_the_text_round() {
    let turning = turning();
    assert_eq!(turning.len(), 9, "the nine that turn a line round, in the one block of general punctuation");
    for ch in turning {
        let said = format!("report{ch}gpj.txt");
        let title = title_of(&said).expect("a title");
        assert!(!title.contains(ch), "{said:?} was given as {title:?}, which turns the text round");
        assert_eq!(title, "reportgpj.txt", "what is left of {said:?}");
        assert_eq!(one_line(&said), "reportgpj.txt");
    }
}

#[test]
fn a_title_that_is_only_the_characters_that_turn_the_text_round_is_no_title() {
    let only: String = turning().into_iter().collect();
    assert_eq!(title_of(&only), None);
    assert_eq!(title_of(&format!("{only}\n{only}")), None);
    // A line of marks is passed over for the next one that has words, as a line of blanks is.
    assert_eq!(title_of(&format!("{only}\nsecond line")).as_deref(), Some("second line"));
}

#[test]
fn a_title_that_has_a_turning_character_beside_a_blank_keeps_the_one_blank_between_its_words() {
    assert_eq!(title_of("fix \u{202e} the build").as_deref(), Some("fix the build"));
    assert_eq!(title_of("fix\u{2066}\tthe\u{2069}\u{a0}build").as_deref(), Some("fix the build"));
}
