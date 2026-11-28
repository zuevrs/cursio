//! The person's standing instructions (`system_paragraph::first_turn_note`) go to an agent that is not told them in its system prompt as a block of their own before the person's words of
//! the first turn, and an agent that tells the session again tells that block again as a message of the user. They are no message of the person: a replay shows the words that the person
//! typed and no note, and no session is titled by the note.

use super::*;
use crate::acp::system_paragraph::{after_the_note, begins_with_the_note, first_turn_note, first_turn_note_with};

/// A `user_message_chunk` of `words`, with the id of its message where the agent tells one.
fn user_chunk_of(words: &str, message: Option<&str>) -> Value {
    let mut update = json!({"sessionUpdate": "user_message_chunk", "content": {"type": "text", "text": words}});
    if let Some(id) = message {
        update["messageId"] = json!(id);
    }
    update
}

/// Every draw that these updates make, in order, with the last words of the user made whole as the end of a load makes them.
fn drawn(updates: &[Value]) -> Vec<Draw> {
    let mut transcript = Transcript::default();
    let mut draws: Vec<Draw> = updates.iter().flat_map(|update| transcript.update(update)).collect();
    draws.extend(transcript.whole_asked());
    draws
}

/// The words of the messages of the person among `draws`, in order.
fn messages_of_the_person(draws: &[Draw]) -> Vec<&str> {
    draws.iter().filter_map(|draw| if let Draw::Asked(words, _) = draw { Some(words.as_str()) } else { None }).collect()
}

#[test]
fn a_replay_that_tells_the_note_again_shows_only_the_words_of_the_person() {
    let note = first_turn_note("Answer in French.\n\nNever use the word \"delve\".");
    // The block that was sent first comes first, and the words after it: with no id on either (the replay joins such chunks into one message), with the same id (one message of two blocks)
    // and with an id each (two messages, of which the first is the note alone).
    let both = [(None, None), (Some("m1"), Some("m1")), (Some("m1"), Some("m2"))];
    for (note_id, words_id) in both {
        let draws = drawn(&[user_chunk_of(&note, note_id), user_chunk_of("fix the parser", words_id), said("done")]);
        assert_eq!(messages_of_the_person(&draws), ["fix the parser"], "{note_id:?} {words_id:?}: the note is no message of the person: {draws:?}");
        assert!(!format!("{draws:?}").contains("Standing instructions"), "{note_id:?} {words_id:?}: nothing of the note is drawn: {draws:?}");
    }
    // A note and no words after it (the turn that carried it was a picture, or the replay stops there) draws no message at all.
    assert!(messages_of_the_person(&drawn(&[user_chunk_of(&note, None), said("done")])).is_empty());
    // The later messages are the person's own, each as it was.
    let draws = drawn(&[user_chunk_of(&note, Some("m1")), user_chunk_of("fix the parser", Some("m2")), said("done"), user_chunk_of("and its tests", Some("m3")), said("done")]);
    assert_eq!(messages_of_the_person(&draws), ["fix the parser", "and its tests"]);
}

/// What pi's adapter tells of a first prompt of two blocks (checked with the real adapter on 2026-11-28, b4360): ONE chunk with no message id, the note and the words glued with no separator at all.
#[test]
fn a_replay_that_joins_the_note_and_the_words_into_one_chunk_shows_the_words_and_no_note() {
    for custom in ["", "Answer in French.\n\nNever use the word \"delve\"."] {
        let note = first_turn_note_with(Some("You run in Cursio. You can read the panes beside you."), custom);
        for joiner in ["", "\n", "\n\n", " "] {
            let joined = format!("{note}{joiner}fix the parser\nand its tests");
            let draws = drawn(&[user_chunk_of(&joined, None), said("done"), user_chunk_of("and one more", Some("m2")), said("done")]);
            assert_eq!(messages_of_the_person(&draws), ["fix the parser\nand its tests", "and one more"], "{custom:?} joined by {joiner:?}: {draws:?}");
            assert!(!format!("{draws:?}").contains("Cursio"), "{custom:?} joined by {joiner:?}: nothing of the note is drawn: {draws:?}");
        }
        // The words are cut at the note's last line and no further: a message that quotes it later is the person's own.
        let joined = format!("{note}please write \"{}\" into the readme", "End of Cursio's note.");
        assert_eq!(messages_of_the_person(&drawn(&[user_chunk_of(&joined, None)])), ["please write \"End of Cursio's note.\" into the readme"]);
    }
    // A note that was sent before it had a last line cannot be cut: it is left out whole, with the words glued to it, as every replay did.
    let old = first_turn_note_with(Some("You run in Cursio."), "").rsplit_once("\n\n").map(|(head, _)| head.to_string()).unwrap_or_default();
    assert!(begins_with_the_note(&old) && after_the_note(&old).is_none());
    assert!(messages_of_the_person(&drawn(&[user_chunk_of(&format!("{old}fix the parser"), None), said("done")])).is_empty());
    // A note and nothing after its last line is no message either, and what is no note has nothing to cut.
    assert_eq!(after_the_note(&first_turn_note_with(Some("You run in Cursio."), "")), Some(""));
    assert_eq!(after_the_note("Standing instructions are in Settings"), None);
}

#[test]
fn words_that_only_mention_standing_instructions_are_a_message_and_stay_whole() {
    for words in [
        "Standing instructions are in Settings, are they not?",
        "please write the standing instructions from the user, set in Cursio's Settings, into the readme",
        "Cursio's Settings has standing instructions for every agent.",
        "What are the standing instructions from the user?",
    ] {
        let draws = drawn(&[user_chunk_of(words, None)]);
        assert_eq!(messages_of_the_person(&draws), [words], "{draws:?}");
        assert!(!begins_with_the_note(words), "{words}");
    }
    // A message that carries the line of the note after other words is the person's own too.
    let quoted = format!("This is what Cursio sends: {}", first_turn_note("Be brief."));
    assert_eq!(messages_of_the_person(&drawn(&[user_chunk_of(&quoted, None)])), [quoted.as_str()]);
}

#[test]
fn a_session_is_titled_by_the_words_after_the_note_and_never_by_the_note() {
    let note = first_turn_note("Answer in French.");
    // The first message of the session of an agent that was told the note: two blocks of text, the note and then the words.
    let content = json!([{"type": "text", "text": note}, {"type": "text", "text": "fix the parser\nand its tests"}]);
    assert_eq!(crate::sessions::asked(&content).as_deref(), Some("fix the parser"));
    // A message of one text that begins with the note has no title of its own, and no first line of it is taken for one.
    assert_eq!(crate::sessions::title_of(&note), None);
    assert_eq!(crate::sessions::asked(&json!(note)), None);
    // The same message as ONE text (pi's adapter tells it so, b4360, with no separator between the two) is titled by the first line of the words after the note's last line.
    for joiner in ["", "\n\n"] {
        let joined = format!("{note}{joiner}fix the parser\nand its tests");
        assert_eq!(crate::sessions::title_of(&joined).as_deref(), Some("fix the parser"), "joined by {joiner:?}");
        assert_eq!(crate::sessions::asked(&json!(joined)).as_deref(), Some("fix the parser"), "joined by {joiner:?}");
    }
    // The name that an agent made of that message is no name that a person chose.
    assert_eq!(crate::sessions::name_of(&note), None);
    // What only mentions standing instructions is a title, as it was.
    assert_eq!(crate::sessions::title_of("Standing instructions are in Settings").as_deref(), Some("Standing instructions are in Settings"));
    assert_eq!(crate::sessions::name_of("Standing instructions in Settings").as_deref(), Some("Standing instructions in Settings"));
}
