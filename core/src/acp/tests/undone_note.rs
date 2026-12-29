//! What an agent is told when the person takes a turn back (`Input::Undone`, `engine/undone.rs`): which files are back as they were before that turn, once, in a block of its own before the words
//! of the next message that can carry it. The note goes to the agent the person goes on with, in the session that had the turn, and to no other. It is no message of the person: the window is
//! told the person's own words, and a replay of the session leaves the block out (`system_paragraph::after_the_note`).
//!
//! No test here starts a real agent: the stand-in says what an agent says in `initialize`.

use super::custom_instructions::{bare_thread_of, begun, blocks_sent, finish, mine, note_of, say, takes_none};
use super::*;
use crate::acp::system_paragraph::{after_the_note, begins_with_the_note, undone_note};
use crate::vendors::VendorId;

const FILE: &str = "/home/p/.omp/agent/sessions/--work-project--/2026-10-27T01-00-00_beef.jsonl";

/// A Thread of an agent that tells nothing of where it runs and has no instructions of the person's, with its session answered: ready for a message.
fn ready() -> Talk {
    let mut talk = Talk::new(bare_thread_of("omp"));
    up_with(&mut talk, takes_none());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk
}

/// The same, after a turn that was said and ended well.
fn after_a_turn() -> Talk {
    let mut talk = ready();
    say(&mut talk, "fix the build");
    finish(&mut talk);
    talk.heard();
    talk
}

fn back(files: &[&str], more: usize) -> chat::Input {
    chat::Input::Undone { files: files.iter().map(|name| name.to_string()).collect(), more }
}

#[test]
fn an_undo_is_told_to_the_agent_once_with_the_next_message_and_never_in_a_message_of_its_own() {
    let mut talk = after_a_turn();
    let before = talk.sent.len();
    talk.says(back(&["src/a.rs", "src/b.rs"], 0));
    assert_eq!(talk.sent.len(), before, "nothing goes to the agent until the person says something: {:?}", talk.sent_methods());
    assert!(talk.heard().is_empty(), "the window is told nothing: it said it itself");
    say(&mut talk, "and now the tests");
    let sent = blocks_sent(&talk);
    assert_eq!(sent[1].len(), 2, "the note is a block before the person's words: {:?}", sent[1]);
    assert_eq!(sent[1][1], "and now the tests", "the words are the person's own, to the byte");
    let note = &sent[1][0];
    assert!(begins_with_the_note(note) && after_the_note(note) == Some(""), "it is a note that a replay can tell from the person's words: {note}");
    assert!(note.contains("src/a.rs, src/b.rs"), "it names the files: {note}");
    assert!(note.contains("back as they were before that turn"), "it says what became of them: {note}");
    // What the window shows of the message is the person's words.
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, .. } if text == "and now the tests")), "{told:?}");
    assert!(told.iter().all(|event| !format!("{event:?}").contains("back as they were")), "no note in what the window is told: {told:?}");
    // Once: the turn after that is the person's words alone.
    finish(&mut talk);
    say(&mut talk, "once more");
    assert_eq!(blocks_sent(&talk)[2], ["once more"]);
}

#[test]
fn three_names_and_the_count_of_the_rest_are_told_and_a_hundred_files_are_no_longer_a_note() {
    let mut talk = after_a_turn();
    talk.says(back(&["a.rs", "b.rs", "c.rs"], 4));
    say(&mut talk, "go on");
    let note = &blocks_sent(&talk)[1][0];
    assert!(note.contains("These files are back as they were before that turn: a.rs, b.rs, c.rs and 4 more"), "{note}");
    // A window that sent every name of a hundred files, or a count that means to overflow, tells a note of the same length.
    let mut talk = after_a_turn();
    let hundred: Vec<String> = (0..100).map(|n| format!("src/part_{n}.rs")).collect();
    talk.says(chat::Input::Undone { files: hundred, more: usize::MAX });
    say(&mut talk, "go on");
    let note = &blocks_sent(&talk)[1][0];
    assert!(note.len() < 600, "{} bytes: {note}", note.len());
    assert!(note.contains("part_0.rs, src/part_1.rs, src/part_2.rs and "), "{note}");
}

#[test]
fn a_telling_of_nothing_takes_the_note_back_and_a_later_telling_replaces_an_earlier_one() {
    let mut talk = after_a_turn();
    talk.says(back(&["a.rs"], 0));
    talk.says(back(&[], 0));
    say(&mut talk, "go on");
    assert_eq!(blocks_sent(&talk)[1], ["go on"], "the person took the undo back: the agent is told nothing");
    finish(&mut talk);
    talk.says(back(&["old.rs"], 0));
    talk.says(back(&["new.rs"], 0));
    say(&mut talk, "again");
    let note = &blocks_sent(&talk)[2][0];
    assert!(note.contains("new.rs") && !note.contains("old.rs"), "the last undo is the one that is told: {note}");
}

#[test]
fn a_command_of_the_agent_goes_as_it_is_and_the_note_waits_for_the_next_message() {
    let mut talk = after_a_turn();
    talk.says(back(&["a.rs"], 0));
    say(&mut talk, "/compact");
    assert_eq!(blocks_sent(&talk)[1], ["/compact"], "a command is read from the first character of what is sent, so nothing goes before it");
    finish(&mut talk);
    say(&mut talk, "go on");
    let sent = blocks_sent(&talk);
    assert_eq!(sent[2].len(), 2, "{:?}", sent[2]);
    assert!(sent[2][0].contains("a.rs") && sent[2][1] == "go on", "{:?}", sent[2]);
    finish(&mut talk);
    say(&mut talk, "!ls");
    talk.says(back(&["b.rs"], 0));
    assert_eq!(blocks_sent(&talk)[3], ["!ls"]);
}

#[test]
fn the_note_of_the_first_turn_is_told_once_and_is_not_told_again_in_the_note_of_an_undo() {
    // The first message of an agent that is told by a note carries the briefing and the person's instructions; the turn that the person takes back is that one.
    let mut talk = begun(bare_thread_of("omp"), takes_none(), mine);
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    say(&mut talk, "fix the build");
    finish(&mut talk);
    assert_eq!(blocks_sent(&talk)[0], [note_of(VendorId::Omp, crate::config::ChatTools::None, super::custom_instructions::TEXT), "fix the build".to_string()]);
    talk.says(back(&["a.rs"], 0));
    say(&mut talk, "and now the tests");
    let second = &blocks_sent(&talk)[1];
    assert_eq!(second.len(), 2, "one note, and the words: {second:?}");
    assert!(second[0].contains("a.rs") && !second[0].contains("Standing instructions"), "{second:?}");
    assert_eq!(second[1], "and now the tests");
}

#[test]
fn an_agent_that_is_asked_to_try_again_is_sent_the_same_note_and_not_a_second_one() {
    let mut talk = after_a_turn();
    talk.engine.tries_again_by(|| true, None);
    talk.says(back(&["a.rs"], 0));
    say(&mut talk, "and now the tests");
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "529 overloaded_error: Overloaded"}}));
    talk.later(Duration::from_secs(10));
    talk.ev(Ev::Tick);
    let sent = blocks_sent(&talk);
    assert_eq!(sent.len(), 3, "sent again: {:?}", talk.sent_methods());
    assert_eq!(sent[2], sent[1], "as it was, with the note in it");
    assert!(sent[1][0].contains("a.rs"), "{:?}", sent[1]);
}

#[test]
fn a_telling_before_the_session_exists_is_no_note_at_all() {
    let mut talk = Talk::new(bare_thread_of("omp"));
    up_with(&mut talk, takes_none());
    talk.says(back(&["a.rs"], 0));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    say(&mut talk, "hello");
    assert_eq!(blocks_sent(&talk), [["hello"]], "a session that had no turn has nothing taken back");
}

/// An omp Thread that is up, with one turn done in it.
fn omp_after_a_turn() -> Talk {
    let mut talk = omp_thread();
    talk.says(chat::Input::Say { text: "hello".into(), files: vec![] });
    talk.update(said("Hi there."));
    finish(&mut talk);
    talk.heard();
    talk
}

#[test]
fn a_session_other_than_the_one_that_had_the_turn_is_told_nothing_of_it() {
    let mut talk = omp_after_a_turn();
    talk.says(back(&["a.rs"], 0));
    // The person goes to another session of the Thread: it never saw the edits that were put back.
    talk.says(chat::Input::OpenSession { session: FILE.into() });
    let mut result = omp_session("openai/gpt-5.2", "high", &["low", "high"], "default");
    result["sessionId"] = json!("beef");
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": result}));
    say(&mut talk, "carry on");
    let sent = blocks_sent(&talk);
    assert_eq!(sent.last().unwrap(), &["carry on"], "nothing of the undo goes to a session that did not have the turn: {sent:?}");
    // And it does not wait for a later message either.
    finish(&mut talk);
    say(&mut talk, "and again");
    assert_eq!(blocks_sent(&talk).last().unwrap(), &["and again"]);
}

#[test]
fn another_thread_of_the_same_agent_is_told_nothing_of_it() {
    let mut first = after_a_turn();
    let mut second = after_a_turn();
    first.says(back(&["a.rs"], 0));
    say(&mut second, "go on");
    assert_eq!(blocks_sent(&second)[1], ["go on"], "the note is held by the engine that was told");
    say(&mut first, "go on");
    assert!(blocks_sent(&first)[1][0].contains("a.rs"));
}

// ---- what a replay of the session shows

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
fn a_replay_that_tells_the_note_of_an_undo_again_shows_only_the_words_of_the_person() {
    let note = undone_note("These files are back as they were before that turn: a.rs, b.rs and 4 more");
    // The block that was sent first comes first, and the words after it: with no id on either, with the same id and with an id each.
    for (note_id, words_id) in [(None, None), (Some("m1"), Some("m1")), (Some("m1"), Some("m2"))] {
        let draws = drawn(&[user_chunk_of("fix the build", Some("m0")), said("done"), user_chunk_of(&note, note_id), user_chunk_of("and the tests", words_id), said("done")]);
        assert_eq!(messages_of_the_person(&draws), ["fix the build", "and the tests"], "{note_id:?} {words_id:?}: {draws:?}");
        assert!(!format!("{draws:?}").contains("back as they were"), "{note_id:?} {words_id:?}: nothing of the note is drawn: {draws:?}");
    }
    // A note that an agent tells as ONE text with the words (pi's adapter does, with nothing between them) is cut at its last line.
    for joiner in ["", "\n", "\n\n", " "] {
        let joined = format!("{note}{joiner}and the tests\nand the docs");
        let draws = drawn(&[user_chunk_of(&joined, None), said("done")]);
        assert_eq!(messages_of_the_person(&draws), ["and the tests\nand the docs"], "joined by {joiner:?}: {draws:?}");
        assert_eq!(crate::sessions::title_of(&joined).as_deref(), Some("and the tests"), "joined by {joiner:?}");
    }
    // A note and no words after it draws no message at all, and a title is made of no note.
    assert!(messages_of_the_person(&drawn(&[user_chunk_of(&note, None), said("done")])).is_empty());
    assert_eq!(crate::sessions::title_of(&note), None);
}

#[test]
fn words_that_only_quote_the_note_of_an_undo_are_a_message_and_stay_whole() {
    let note = undone_note("This file is back as it was before that turn: a.rs");
    let quoted = format!("This is what Cursio sends: {note}");
    assert_eq!(messages_of_the_person(&drawn(&[user_chunk_of(&quoted, None)])), [quoted.as_str()]);
    for words in ["These files are back as they were before that turn, so redo them.", "Cursio's note said a.rs is back as it was."] {
        assert_eq!(messages_of_the_person(&drawn(&[user_chunk_of(words, None)])), [words], "{words}");
        assert!(!begins_with_the_note(words), "{words}");
    }
    // A note that lost its last line is not cut on a guess: it is left out whole, as an old note is.
    let headless = note.replace("End of Cursio's note. The user's own message follows.", "");
    assert!(begins_with_the_note(&headless) && after_the_note(&format!("{headless}fix the build")).is_none());
}
