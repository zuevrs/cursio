//! What a banner about a pane says under its title (`body_of`): the words that were given, or the one word for how an agent stands, with the folder after it, whatever raised it.

use super::*;

/// A bell is a pane that wants the person: it says what an ask says, and not a word of its own (the rail says `Shell · needs you` for the same pane).
#[test]
fn a_bell_says_what_an_ask_says() {
    for folder in [None, Some("api")] {
        assert_eq!(body_of(Kind::Bell, None, folder), body_of(Kind::Waiting, None, folder), "folder {folder:?}");
    }
    assert!(body_of(Kind::Bell, None, None).starts_with(crate::activity::state_word(Some(AgentState::Waiting))), "it is the word that the rail, the Board and the tabs use");
}

/// The folder goes after the words of an agent's state, and the words that were given are kept whole; the words of Cursio's own and of a test have no folder.
#[test]
fn the_folder_follows_the_words_and_never_replaces_them() {
    let said = body_of(Kind::Waiting, Some("Which branch?".into()), Some("api"));
    assert!(said.starts_with("Which branch?") && said.ends_with("api"), "{said}");
    assert_eq!(body_of(Kind::Waiting, Some("Which branch?".into()), None), "Which branch?");
    assert_eq!(body_of(Kind::Message, Some("Copied".into()), Some("api")), "Copied");
    assert_eq!(body_of(Kind::Told, Some("A test".into()), Some("api")), "A test");
}

/// What an agent that has said nothing of its own is told as: the word for how it stands, once, with the folder when there is one.
#[test]
fn an_agent_with_no_words_is_said_by_its_state_with_the_folder_after_it() {
    for kind in [Kind::Waiting, Kind::Failed, Kind::Working] {
        let alone = body_of(kind, None, None);
        let with_folder = body_of(kind, None, Some("api"));
        assert!(!alone.is_empty(), "{kind:?} has a word");
        assert!(with_folder.starts_with(&alone) && with_folder.ends_with("api") && with_folder.len() > alone.len(), "{kind:?}: {with_folder}");
    }
}
