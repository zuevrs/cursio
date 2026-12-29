//! The person's standing instructions (`system_paragraph::first_turn_note`) go to an agent that is not told them in its system prompt as a block of their own before the person's words of
//! the first turn, and an agent that tells the session again tells that block again as a message of the user. They are no message of the person: a replay shows the words that the person
//! typed and no note, and no session is titled by the note.

use super::*;
use crate::acp::system_paragraph::{after_the_note, begins_with_the_note, first_turn_note, first_turn_note_with, takes_field};
use crate::briefing::thread_briefing;
use crate::config::ChatTools;
use crate::hint::{Kept, Line};
use crate::vendors::VendorId;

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
    // A note that was sent before it had a last line, and whose briefing is none that a Thread was given (this one is a line that no Thread ever had), cannot be cut: it is left out whole, with the words
    // glued to it, as every replay did. Mended to the new fact: the notes that a Thread was given are cut where their briefing ends (`old_notes_are_cut_where_their_briefing_ends`, below).
    let old = first_turn_note_with(Some("You run in Cursio."), "").rsplit_once("\n\n").map(|(head, _)| head.to_string()).unwrap_or_default();
    assert!(begins_with_the_note(&old) && after_the_note(&old).is_none());
    assert!(messages_of_the_person(&drawn(&[user_chunk_of(&format!("{old}fix the parser"), None), said("done")])).is_empty());
    // A note and nothing after its last line is no message either, and what is no note has nothing to cut.
    assert_eq!(after_the_note(&first_turn_note_with(Some("You run in Cursio."), "")), Some(""));
    assert_eq!(after_the_note("Standing instructions are in Settings"), None);
}

/// What the note was in the hours when it carried the briefing and had no last line: the first line and the briefing of the Thread, as `first_turn_note_with` puts them, and nothing after.
fn an_old_note(briefing: &str) -> String {
    first_turn_note_with(Some(briefing), "").rsplit_once("\n\n").map(|(old, _last_line)| old.to_string()).unwrap_or_default()
}

/// The first agent that is told the briefing by a note and not in its system prompt.
fn told_by_a_note() -> VendorId {
    VendorId::ALL.into_iter().find(|agent| !takes_field(*agent)).expect("an agent that is told by a note")
}

/// A Thread on omp, pi or OpenCode that was made when the note was the briefing and no more tells its first message again as ONE chunk of the note and the words, with nothing between them (pi's adapter
/// does, b4360). The note is every briefing that a Thread was given, and it is known whole: the words that follow it are the person's first message, as they were written.
#[test]
fn old_notes_are_cut_where_their_briefing_ends_and_what_follows_is_the_first_message() {
    let mut tried = 0;
    for agent in VendorId::ALL.into_iter().filter(|agent| !takes_field(*agent)) {
        for tools in [ChatTools::None, ChatTools::Read, ChatTools::Panes, ChatTools::All] {
            for (question_tool, visuals) in [(false, false), (true, false), (true, true)] {
                for kept in [Kept::TODAY, Kept::TODAY.with(Line::Name, true), Kept::NONE] {
                    let old = an_old_note(&thread_briefing(Some(agent.spec()), tools, question_tool, visuals, kept).text());
                    for joiner in ["", "\n", " "] {
                        let joined = format!("{old}{joiner}fix the parser\nand its tests");
                        assert_eq!(
                            after_the_note(&joined),
                            Some("fix the parser\nand its tests"),
                            "{agent:?}, tools {tools:?}, question tool {question_tool}, visuals {visuals}, {kept:?}, joined by {joiner:?}"
                        );
                        tried += 1;
                    }
                }
            }
        }
    }
    assert!(tried > 200, "the notes of every agent that is told by one were tried: {tried}");
    // The replay of such a Thread shows the first message and no note, and no session is titled by the note.
    let old = an_old_note(&thread_briefing(Some(told_by_a_note().spec()), ChatTools::Panes, true, true, Kept::TODAY).text());
    let joined = format!("{old}fix the parser\nand its tests");
    let draws = drawn(&[user_chunk_of(&joined, None), said("done"), user_chunk_of("and one more", Some("m2")), said("done")]);
    assert_eq!(messages_of_the_person(&draws), ["fix the parser\nand its tests", "and one more"], "{draws:?}");
    assert!(!format!("{draws:?}").contains("Cursio"), "nothing of the note is drawn: {draws:?}");
    assert_eq!(crate::sessions::title_of(&joined).as_deref(), Some("fix the parser"));
    // A note with no words after it is no message.
    assert!(messages_of_the_person(&drawn(&[user_chunk_of(&old, None), said("done")])).is_empty());
}

/// What only begins like an old note is the person's own text and is not cut on a guess: the first line typed by a person, a note whose briefing no Thread had (a first line that is another), and an old note
/// that went with the person's instructions after the briefing, where the instructions end is theirs. None is cut, so the replay leaves each out whole as it always did with a note it cannot cut. A note that
/// has its last line is cut at the line, whatever stands before it: the briefing of an old note is the front of every note that has the line, and is not where those are cut.
#[test]
fn what_only_begins_like_an_old_note_is_not_cut_and_a_note_with_its_last_line_is_cut_at_the_line() {
    let briefing = thread_briefing(Some(told_by_a_note().spec()), ChatTools::Panes, true, false, Kept::TODAY).text();
    let old = an_old_note(&briefing);
    let first_line = old.lines().next().expect("the note begins with a line").to_string();
    let custom_head = first_turn_note("x").lines().next().expect("the note of instructions begins with a line").to_string();
    let typed = format!("{first_line} and the rest of it I wrote myself");
    let not_a_briefing = format!("{}fix the parser", an_old_note(&format!("Not the words of any briefing. {briefing}")));
    let with_instructions = format!("{old}\n\n{custom_head}\n\nAnswer in French.fix the parser");
    for text in [typed, not_a_briefing, with_instructions] {
        assert!(begins_with_the_note(&text), "{text:?}");
        assert_eq!(after_the_note(&text), None, "{text:?}");
        assert!(messages_of_the_person(&drawn(&[user_chunk_of(&text, None), said("done")])).is_empty(), "{text:?} is left out whole");
    }
    for custom in ["", "Answer in French."] {
        let note = first_turn_note_with(Some(&briefing), custom);
        assert_eq!(after_the_note(&format!("{note}fix the parser")), Some("fix the parser"), "instructions {custom:?}");
    }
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
