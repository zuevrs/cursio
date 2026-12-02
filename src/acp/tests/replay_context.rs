//! The context that Gemini CLI writes at the head of every session of its own is no message of the person. Loading a saved session, the program tells that
//! record again with the rest as a message of the user (SEEN on 0.68.0: `<session_context>`, its date, its system and a tree of the folder, between 5,454 and
//! 10,178 characters as the program patches it), then the words that the person typed as a second one, and neither chunk has a `messageId`: the Thread joined
//! them into ONE message of the person, the whole preamble with the words glued to its closing tag. The replay leaves the preamble out, as it leaves out the
//! wake report of a helper, and only when a chunk is the whole of it, both tags. A load tells a record at a time, so two chunks of it that name no message are two messages;
//! the chunks of one message that is named, and the pieces of a turn of ours, still make one. Chunks in the recorded order and of the recorded sizes, no real agent.
//!
//! The same load tells two more things that nobody typed or that the chunks do not keep apart: the placeholder that Gemini CLI writes for the answer of a tool
//! (`[Function Response: NAME]`, which its own text of a record gives for a part that is no words), and the records of the user that follow each other with no answer
//! between them (a Stop before the answer), which the transcript joined into one message because no chunk has an id. No recorded replay of a turn that used a tool is kept
//! (the one that was recorded has a typed message and its answer only): the placeholder is typed as the program writes it, and the chunks in the order of a saved record, a typed
//! message, the answers of the tool it asked for, and the next typed message.

use super::*;
use crate::vendors::VendorId;

/// A preamble of the shape that was seen: its opening tag and sentence, a tree of a folder of `files` lines, its closing tags. 200 lines are about the
/// shorter preamble that was seen, 380 the longer one.
fn gemini_preamble(files: usize) -> String {
    let tree: String = (0..files).map(|at| format!("src/part_{at}/module_{at}.rs\n")).collect();
    format!(
        "<session_context>\nThis is the Gemini CLI. We are setting up the context for our chat.\nToday's date is Saturday, November 21, 2026.\n\
         <loaded_context>\n<project_context>\n{tree}</project_context>\n</loaded_context>\n</session_context>"
    )
}

/// A `user_message_chunk` of `words` that names no message, as Gemini CLI tells every one of them.
fn user_chunk_of(words: &str) -> Value {
    json!({"sessionUpdate": "user_message_chunk", "content": {"type": "text", "text": words}})
}

/// Every draw that these updates make, in order, as the Thread of the agent whose card is `vendor` tells them (none: an agent that is not known), with the last words of the user made whole as the end of a
/// load makes them. What the agent writes that nobody typed is the card's to say (`is_replay_preamble`, `is_replay_tool_answer`: b4736).
fn drawn_by(vendor: Option<VendorId>, updates: &[Value]) -> Vec<Draw> {
    let mut transcript = Transcript::default();
    transcript.quirks = vendor.map(|id| id.spec().acp_quirks);
    let mut draws: Vec<Draw> = updates.iter().flat_map(|update| transcript.update(update)).collect();
    draws.extend(transcript.whole_asked());
    draws
}

/// The same, for a Thread of Gemini CLI, whose replay these tests tell.
fn drawn(updates: &[Value]) -> Vec<Draw> {
    drawn_by(Some(VendorId::Gemini), updates)
}

/// The words of the messages of the person among `draws`, in order.
fn messages_of_the_person(draws: &[Draw]) -> Vec<&str> {
    draws.iter().filter_map(|draw| if let Draw::Asked(words, _) = draw { Some(words.as_str()) } else { None }).collect()
}

#[test]
fn the_context_that_gemini_wrote_is_no_message_of_the_person_and_is_not_glued_to_the_first_one() {
    // The sizes of the two preambles that were seen: the shorter is under what is kept of a message of the user (the words of the person came out glued to
    // its end), the longer is over it (a check that read what is kept of the message, and not the chunk, would not find its closing tag).
    for (files, longer) in [(200, false), (380, true)] {
        let preamble = gemini_preamble(files);
        assert_eq!(preamble.len() > 10_000, longer, "the helper makes the size that is meant: {} bytes", preamble.len());
        // The order of the real replay: the preamble, the words of the person, the answer, and no id on any of them.
        let draws = drawn(&[user_chunk_of(&preamble), user_chunk_of("Reply with the single word ready."), said("ready")]);
        assert_eq!(messages_of_the_person(&draws), ["Reply with the single word ready."], "{files} lines: the first message is what the person typed");
        assert!(!format!("{draws:?}").contains("session_context"), "{files} lines: nothing of the preamble is drawn");
        assert!(
            matches!(draws.as_slice(), [Draw::Asked(..), Draw::Said { text, .. }] if text == "ready"),
            "{files} lines: the answer is drawn after the message and nothing else is: {draws:?}"
        );
    }
}

#[test]
fn words_that_only_mention_the_tag_are_a_message_and_stay_whole() {
    for words in [
        // The tag inside a sentence.
        "please explain the <session_context> block of this log",
        // The end of a sentence is not the end of a preamble: both tags are wanted.
        "the log ends with </session_context>",
    ] {
        let draws = drawn(&[user_chunk_of(words)]);
        assert_eq!(messages_of_the_person(&draws), [words], "{draws:?}");
    }
}

#[test]
fn a_chunk_that_begins_with_the_tag_and_is_cut_before_its_end_stays_whole() {
    for cut in [
        // Cut in the tree of the folder.
        "<session_context>\nThis is the Gemini CLI. We are setting up the context for our chat.\n<project_context>\nsrc/part_0/module_0.rs\nsrc/part_1/mod",
        // Cut in the closing tag itself.
        "<session_context>\nThis is the Gemini CLI.\n</project_context>\n</session_con",
    ] {
        let draws = drawn(&[user_chunk_of(cut)]);
        assert_eq!(messages_of_the_person(&draws), [cut], "{draws:?}");
    }
}

/// What Gemini CLI writes in the place of the answer of a tool where it tells a record of the user again: its placeholder for a part that is no words.
fn tool_answer_of(name: &str) -> String {
    format!("[Function Response: {name}]")
}

#[test]
fn the_placeholder_for_the_answer_of_a_tool_is_no_message_of_the_person_and_ends_the_message_before_it() {
    // The words of the person, the placeholder of the answer of a tool, other words of the person, the reply: no id on any of them.
    let draws = drawn(&[
        user_chunk_of("Read notes.txt and tell me its first word."),
        user_chunk_of(&tool_answer_of("read_file")),
        user_chunk_of("Now say it twice."),
        said("alpha alpha"),
    ]);
    assert_eq!(messages_of_the_person(&draws), ["Read notes.txt and tell me its first word.", "Now say it twice."], "two messages, as typed: {draws:?}");
    assert!(!format!("{draws:?}").contains("Function Response"), "nothing of the placeholder is drawn: {draws:?}");
}

#[test]
fn placeholders_of_several_tools_in_one_chunk_or_in_several_are_no_message_either() {
    for chunks in [
        // Two tools that answered together, as the program writes parts: run together, then with a blank, then one chunk each.
        vec![format!("{}{}", tool_answer_of("read_file"), tool_answer_of("list_directory"))],
        vec![format!("{} {}", tool_answer_of("read_file"), tool_answer_of("list_directory"))],
        vec![tool_answer_of("read_file"), tool_answer_of("list_directory")],
    ] {
        let mut updates: Vec<Value> = chunks.iter().map(|words| user_chunk_of(words)).collect();
        updates.push(user_chunk_of("Reply with the single word ready."));
        updates.push(said("ready"));
        let draws = drawn(&updates);
        assert_eq!(messages_of_the_person(&draws), ["Reply with the single word ready."], "{chunks:?}: {draws:?}");
    }
}

#[test]
fn words_that_only_mention_a_placeholder_are_a_message_and_stay_whole() {
    for words in [
        // Inside a sentence, at the head of one, with no name, cut before its end, and without the brackets: all of them are the person's.
        "what does [Function Response: read_file] mean in the log?",
        "[Function Response: read_file] came back empty, why?",
        "[Function Response: ]",
        "[Function Response: read_file",
        "Function Response: read_file",
    ] {
        let draws = drawn(&[user_chunk_of(words), said("ok")]);
        assert_eq!(messages_of_the_person(&draws), [words], "{draws:?}");
    }
}

#[test]
fn the_words_that_gemini_writes_are_the_agents_only_where_its_card_says_so() {
    // What Gemini CLI writes and nobody typed is known by its card and by no other (b4736): a Thread of another agent, and one whose agent is not known, keeps the same words as messages of the person.
    let preamble = gemini_preamble(2);
    let placeholder = tool_answer_of("read_file");
    let others = [None, Some(VendorId::Claude), Some(VendorId::Codex), Some(VendorId::Omp), Some(VendorId::Pi), Some(VendorId::Cursor), Some(VendorId::OpenCode), Some(VendorId::Grok)];
    for vendor in others {
        let who = vendor.map_or("no card", |id| id.spec().key);
        let draws = drawn_by(vendor, &[user_chunk_of(&preamble), user_chunk_of(&placeholder), said("ok")]);
        let messages = messages_of_the_person(&draws);
        assert_eq!(messages.len(), 2, "{who}: two records, two messages: {draws:?}");
        assert!(messages[0].starts_with("<session_context>"), "{who}: {draws:?}");
        assert_eq!(messages[1], placeholder, "{who}: {draws:?}");
    }
}

#[test]
fn two_records_of_the_user_in_a_row_are_two_messages_where_gemini_has_told_its_own_context_first() {
    // Gemini CLI tells each record of a saved session as ONE chunk with no id (SEEN on 0.68.0: the preamble and the words of the person, one chunk each). A person who pressed Stop before
    // an answer has two records of the user in a row, and with no id on either they were joined into one message.
    let draws = drawn(&[user_chunk_of(&gemini_preamble(200)), user_chunk_of("Count to three."), user_chunk_of("Never mind, say ready."), said("ready")]);
    assert_eq!(messages_of_the_person(&draws), ["Count to three.", "Never mind, say ready."], "{draws:?}");
}

#[test]
fn chunks_with_no_id_of_a_session_that_told_no_context_are_a_record_each_in_a_load() {
    // MENDED to the new fact (the pack of the clean rows: a load tells a record at a time, whichever agent it is, and only a turn of ours tells a message in pieces: the next test): this pin said that
    // only the agent that had shown its own preamble told a record as one chunk, so two chunks with no id and no preamble before them were one message.
    let draws = drawn(&[user_chunk_of("first half, "), user_chunk_of("second half"), said("ok")]);
    assert_eq!(messages_of_the_person(&draws), ["first half,", "second half"], "{draws:?}");
}

#[test]
fn two_records_of_a_load_that_name_no_message_stay_two_messages() {
    // The words of the person twice, one record each, with nothing of the agent between them and no id on either: Gemini CLI tells a saved session so.
    let draws = drawn(&[user_chunk_of("Fix the build"), user_chunk_of("and run the tests"), said("done")]);
    assert_eq!(messages_of_the_person(&draws), ["Fix the build", "and run the tests"], "{draws:?}");
    // The record of the context before them is left out, as before, and the two that follow are still two.
    let draws = drawn(&[user_chunk_of(&gemini_preamble(200)), user_chunk_of("Fix the build"), user_chunk_of("and run the tests"), said("done")]);
    assert_eq!(messages_of_the_person(&draws), ["Fix the build", "and run the tests"], "{draws:?}");
}

#[test]
fn chunks_that_name_one_message_are_one_message_and_two_names_are_two() {
    let draws = drawn(&[user_said("m1", "fix the "), user_said("m1", "build"), user_said("m2", "and run the tests"), said("done")]);
    assert_eq!(messages_of_the_person(&draws), ["fix the build", "and run the tests"], "{draws:?}");
}

#[test]
fn the_pieces_of_a_turn_of_ours_that_name_no_message_are_still_one_message() {
    // What the agent tells back of the words that were sent in the turn comes in pieces, and the window holds them against the words as a whole.
    let mut transcript = Transcript::default();
    transcript.began_turn();
    let mut draws: Vec<Draw> = [user_chunk_of("fix the "), user_chunk_of("build")].iter().flat_map(|update| transcript.update(update)).collect();
    draws.extend(transcript.whole_asked());
    assert_eq!(messages_of_the_person(&draws), ["fix the build"], "{draws:?}");
}
