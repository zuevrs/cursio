//! The pointer that waits for the person's first words (`fix176_thread_across_agents`, t7): a switch of agent that does not say the pointer to the
//! brief at once gives it to the next message of the person, and the window cuts that message in two again, the card of the pointer and the person's
//! words, wherever it meets it (the echo of the message, the session told again from its beginning). What is read as such a message has to be exactly
//! that and nothing else, since a message that is taken for one has half of its words made into a card.

use super::*;
use crate::chat_restart::take_prelude;
use crate::testkit::hostile;
use std::path::Path;

const BRIEF: &str = "/data/handoffs/2026-11-03-claude-code-to-codex.md";

fn pointer() -> String {
    first_prompt("Claude Code", "/work/app", Where::File(Path::new(BRIEF)))
}

#[test]
fn the_prelude_of_a_quiet_switch_is_read_back_and_the_message_that_carries_it_is_cut_in_two() {
    let pointer = pointer();
    let prelude = quiet_prelude(&pointer);
    assert_eq!(pointer_of_prelude(&prelude), Some(pointer.as_str()));
    let mut waiting = Some(prelude);
    let sent = take_prelude(&mut waiting, "And the lexer too?");
    assert!(waiting.is_none(), "the pointer goes once");
    assert_eq!(split_pointer(&sent), Some((pointer.as_str(), "And the lexer too?")), "{sent:?}");
    // The agent reads the pointer first, then the line that says whose words come next, then the words.
    assert!(sent.starts_with(&pointer) && sent.ends_with("follows.\n\nAnd the lexer too?"), "{sent:?}");
}

#[test]
fn the_form_that_has_the_brief_in_the_words_is_cut_where_the_person_begins() {
    let inline = first_prompt("Codex", "/work/app", Where::Inline("# Handoff brief\n\n## Goal\n\nfix the parser\n\n---\n\nnot the line"));
    let mut waiting = Some(quiet_prelude(&inline));
    let sent = take_prelude(&mut waiting, "line one\n\nline two");
    assert_eq!(split_pointer(&sent), Some((inline.as_str(), "line one\n\nline two")), "a brief with rules of its own inside it, and words of several paragraphs");
}

#[test]
fn what_is_not_such_a_message_is_not_cut() {
    let pointer = pointer();
    for text in [
        String::new(),
        "hello".to_string(),
        pointer.clone(),
        format!("{pointer}{FIRST_WORDS_MARK}"),
        format!("{pointer}{FIRST_WORDS_MARK}\n\n  \n"),
        "words\n\n---\nThe person's first message to you follows.\n\nmore".to_string(),
        format!("You are continuing{FIRST_WORDS_MARK}\n\nwords"),
        format!("{FIRST_WORDS_MARK}\n\nwords"),
    ] {
        assert_eq!(split_pointer(&text), None, "{text:?}");
    }
    // The brief that an arrow back puts in front of a message is a prelude too, and has no pointer in it.
    assert_eq!(pointer_of_prelude("Context from earlier in this conversation before it was rewound:\n\n# brief\n\n---"), None);
    assert_eq!(pointer_of_prelude(&pointer), None, "the pointer alone is no prelude of a quiet switch: nothing says that words follow");
}

#[test]
fn a_command_is_not_given_the_pointer_and_any_other_prelude_is_taken_as_it_always_was() {
    let mut waiting = Some(quiet_prelude(&pointer()));
    for command in ["/compact", "  /model", "/"] {
        assert_eq!(take_prelude(&mut waiting, command), command, "a command stays a command");
        assert!(waiting.is_some(), "and the pointer waits for words that are none: {command:?}");
    }
    assert!(take_prelude(&mut waiting, "a path /tmp/x is not a command").starts_with("You are continuing"), "a slash inside the words is nothing");
    // The brief that an arrow back gives goes before whatever is said first, as it did: this one is no pointer.
    let mut brief = Some("Context from earlier\n\n---".to_string());
    assert_eq!(take_prelude(&mut brief, "/x"), "Context from earlier\n\n---\n\n/x");
    assert!(brief.is_none());
}

#[test]
fn no_hostile_text_makes_a_message_that_is_cut_wrongly_or_panics() {
    let pointer = pointer();
    for (name, text) in hostile::texts() {
        assert_eq!(split_pointer(&text), None, "{name}: as a message of its own");
        assert_eq!(pointer_of_prelude(&text), None, "{name}: as a prelude");
        let mut waiting = Some(quiet_prelude(&pointer));
        let sent = take_prelude(&mut waiting, &text);
        match split_pointer(&sent) {
            Some((head, words)) => assert_eq!((head, words), (pointer.as_str(), text.as_str()), "{name}: the words are the person's, whole"),
            // A command (it begins with a slash) is not given the pointer; a text of blanks has no words to follow the line.
            None => assert!(text.trim_start().starts_with('/') || text.trim().is_empty(), "{name}: {sent:?}"),
        }
    }
}
