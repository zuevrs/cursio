//! What a banner about a pane says as its words (`body_of`): the words that were given, or the one word for how an agent stands, whatever raised it. Where the pane is stands in
//! the banner's first line (`banner_lead`), and who speaks goes before the words (`notify::address::said`).

use super::*;

/// A bell is a pane that wants the person: it says what an ask says, and not a word of its own (the rail says `Shell · needs you` for the same pane).
#[test]
fn a_bell_says_what_an_ask_says() {
    assert_eq!(body_of(Kind::Bell, None), body_of(Kind::Waiting, None));
    assert!(body_of(Kind::Bell, None).starts_with(crate::activity::state_word(Some(AgentState::Waiting))), "it is the word that the rail, the Board and the tabs use");
}

/// Mended to the new fact: the folder no longer follows the words (the first line of the banner is where the pane is, so the folder is said there); the words that were given are
/// kept whole and nothing is added to them, those of Cursio's own and of a test included.
#[test]
fn the_words_that_were_given_are_kept_whole_and_nothing_is_added_to_them() {
    assert_eq!(body_of(Kind::Waiting, Some("Which branch?".into())), "Which branch?");
    assert_eq!(body_of(Kind::Message, Some("Copied".into())), "Copied");
    assert_eq!(body_of(Kind::Told, Some("A test".into())), "A test");
}

/// What an agent that has said nothing of its own is told as: the word for how it stands.
#[test]
fn an_agent_with_no_words_is_said_by_its_state() {
    for kind in [Kind::Waiting, Kind::Failed, Kind::Working] {
        assert!(!body_of(kind, None).is_empty(), "{kind:?} has a word");
    }
    assert_eq!(body_of(Kind::Finished, None), "", "a finish with no words says none of its own");
}
