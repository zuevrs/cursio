//! A message with pictures in its paragraphs, told again by the adapter of Claude Code or of Codex from the record that it kept of the session (`Transcript::whole_asked`). Both adapters save the blocks
//! of a message in the order they were given (`claude-agent-acp` writes the saved content of a user message block by block, `codex-acp` replays the saved inputs one after the other) and tell one chunk
//! for each, all under the name of the message, so a picture is put back in the paragraph it stood in: the words come back with a label where each picture was, and the passages that this computer sent
//! come back as the chips they were. Where the record does not say, nothing is said: an agent whose order was not read, a picture that comes last with nothing after it, a file that came along, words
//! that hold labels already. A message that goes back to the field, is edited, and is told again on the next start is the same message each time, and no picture is in it twice.
//! The chunks are built from what the two adapters' sources say they tell; the agents are stand-ins and nothing starts.

use super::*;

/// The agents that tell a saved message block by block in the order it was saved, and how each tells the blocks that are no words and no pictures.
const ADAPTERS: [(&[&str], fn(&Value, &str) -> Vec<Value>); 2] = [(&["claude-agent-acp"], claude_told), (&["codex-acp"], codex_told)];

/// A piece of a saved message of the person's, as an adapter tells it: every piece of one message is under its name.
fn chunk(message: &str, content: Value) -> Value {
    json!({"sessionUpdate": "user_message_chunk", "messageId": message, "content": content})
}

/// The text that an adapter writes for the address of a file that came with a message: `[@name](address)`.
fn linked(address: &str) -> String {
    let path = address.strip_prefix("file://").unwrap_or(address);
    format!("[@{}]({address})", path.rsplit('/').next().filter(|name| !name.is_empty()).unwrap_or(path))
}

/// What Claude Code's adapter tells of the saved message that `prompt` made: one chunk for each block, in the order they were saved, a link to a file as the text that names the file.
fn claude_told(prompt: &Value, message: &str) -> Vec<Value> {
    prompt
        .as_array()
        .expect("a prompt is a list of blocks")
        .iter()
        .map(|block| match block["type"].as_str() {
            Some("resource_link") => chunk(message, words(&linked(block["uri"].as_str().unwrap_or_default()))),
            _ => chunk(message, block.clone()),
        })
        .collect()
}

/// What Codex's adapter tells of the saved message that `prompt` made: one chunk for each block, in the order they were saved, a link to a file as the text that names the file by the name it had.
fn codex_told(prompt: &Value, message: &str) -> Vec<Value> {
    prompt
        .as_array()
        .expect("a prompt is a list of blocks")
        .iter()
        .map(|block| match block["type"].as_str() {
            Some("resource_link") => chunk(message, words(&format!("[@{}]({})", block["name"].as_str().unwrap_or("file"), block["uri"].as_str().unwrap_or_default()))),
            _ => chunk(message, block.clone()),
        })
        .collect()
}

/// The prompt that an agent run as `command` is given for `said`, as the first request of a new session.
fn sent_as(command: &[&str], said: &inline_media::Said) -> Value {
    let mut talk = up_as(command, true);
    talk.says(chat::Input::Say { text: said.text.clone(), files: said.files.clone() });
    prompts(&talk).remove(0)
}

/// The messages of the person that the Thread draws when the session of an agent run as `command` is gone back to and the agent tells `chunks`: the words and the files of each.
fn thread_after_load(command: &[&str], chunks: &[Value]) -> Vec<(String, Vec<String>)> {
    let mut talk = Talk::new(Options { command: command.iter().map(|word| word.to_string()).collect(), resume: Some("s1".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    for piece in chunks {
        in_session(&mut talk, "s1", piece.clone());
    }
    in_session(&mut talk, "s1", said("Looked."));
    let asked = talk.sent.iter().find(|frame| frame["method"] == "session/load").expect("the session is asked for")["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "result": {}}));
    talk.heard()
        .into_iter()
        .filter_map(|event| match event {
            chat::Event::User { text, files, queued: false } => Some((text, files)),
            _ => None,
        })
        .collect()
}

/// Whether two files hold the same bytes.
fn same_bytes(kept: &str, own: &str) -> bool {
    std::fs::read(kept).expect("the kept picture") == std::fs::read(own).expect("the picture")
}

/// What a transcript draws of `chunks` as the messages of the person, with the last words of the user made whole as the end of a load makes them: told, or not, that the agent keeps the order of the
/// blocks it saved.
fn drawn(keeps_the_order: bool, chunks: &[Value]) -> Vec<(String, Vec<String>)> {
    let mut transcript = Transcript::default();
    transcript.keeps_order = keeps_the_order;
    let mut draws: Vec<Draw> = chunks.iter().flat_map(|chunk| transcript.update(chunk)).collect();
    draws.extend(transcript.whole_asked());
    draws.into_iter().filter_map(|draw| if let Draw::Asked(words, files) = draw { Some((words, files)) } else { None }).collect()
}

#[test]
fn a_transcript_puts_the_labels_back_only_where_it_is_told_that_the_order_of_the_blocks_is_kept() {
    let fixture = fixture("replay-pictures-flag");
    let said = fixture.said();
    for (command, told) in ADAPTERS {
        let chunks = told(&sent_as(command, &said), "u1");
        let kept = drawn(true, &chunks);
        assert_eq!(kept.len(), 1, "{command:?}: {kept:?}");
        assert_eq!(kept[0].0, said.text, "{command:?}");
        assert_eq!(kept[0].1[2..].to_vec(), vec![fixture.step2.clone(), fixture.step8.clone()], "{command:?}");
        // The same chunks, with no word of the order: the words are the pieces as they came, and the files the pictures and then the passages.
        let lost = drawn(false, &chunks);
        assert_eq!(lost.len(), 1, "{command:?}: {lost:?}");
        assert_eq!(lost[0].0, "Now:\n\n\n\nWanted:\n\n\n\nWhich?", "{command:?}");
        assert_eq!(lost[0].1, kept[0].1, "{command:?}: the files are the same, only the labels are left out");
    }
    fixture.done();
}

#[test]
fn a_session_that_claude_or_codex_tells_again_has_each_picture_in_its_paragraph_and_the_passages_as_chips() {
    let fixture = fixture("replay-pictures-paragraphs");
    let said = fixture.said();
    for (command, told) in ADAPTERS {
        let sent = sent_as(command, &said);
        assert_eq!(sent, went(&fixture, true), "{command:?}: what is saved is what the agent was sent");
        let messages = thread_after_load(command, &told(&sent, "u1"));
        assert_eq!(messages.len(), 1, "{command:?}: {messages:?}");
        let (text, files) = &messages[0];
        assert_eq!(text, &said.text, "{command:?}: the words as they were sent, with a label where each picture stood");
        assert_eq!(files.len(), 4, "{command:?}: {files:?}");
        assert_eq!(files[2..].to_vec(), vec![fixture.step2.clone(), fixture.step8.clone()], "{command:?}: the passages are the chips that they were, behind the pictures");
        // Each label names the picture that stood there: the file that was kept holds the bytes that were sent.
        assert!(same_bytes(&files[0], &fixture.now) && same_bytes(&files[1], &fixture.wanted), "{command:?}: {files:?}");
    }
    fixture.done();
}

#[test]
fn pictures_with_no_passages_are_put_back_in_their_paragraphs_too() {
    let dir = crate::testkit::scratch::fresh("replay-pictures-plain");
    let (left, right) = (picture(&dir.join("a"), "shot.png", 1), picture(&dir.join("b"), "shot.png", 2));
    let said = inline_media::Said { text: "Left:\n\n[Attachment 1]\n\nRight:\n\n[Attachment 2]\n\nWhich is better?".into(), files: vec![left.clone(), right.clone()], placed: 2 };
    for (command, told) in ADAPTERS {
        let sent = sent_as(command, &said);
        let messages = thread_after_load(command, &told(&sent, "u1"));
        assert_eq!(messages.len(), 1, "{command:?}: {messages:?}");
        assert_eq!(messages[0].0, said.text, "{command:?}");
        assert!(messages[0].1.len() == 2 && same_bytes(&messages[0].1[0], &left) && same_bytes(&messages[0].1[1], &right), "{command:?}: {:?}", messages[0].1);
    }
}

#[test]
fn an_agent_whose_order_was_not_read_tells_the_words_run_together_and_no_label_is_made_up() {
    let fixture = fixture("replay-pictures-unread");
    let said = fixture.said();
    let sent = sent_as(ADAPTERS[0].0, &said);
    // The same chunks, told by an agent that no adapter was read for: the pieces of words as they came and the pictures as files, as it always was.
    let messages = thread_after_load(LOSE_THE_ORDER[1], &claude_told(&sent, "u1"));
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert_eq!(messages[0].0, "Now:\n\n\n\nWanted:\n\n\n\nWhich?", "no label is made for a picture whose place is not known");
    assert_eq!(messages[0].1.len(), 4, "nothing is lost: the pictures, then the passages: {messages:?}");
    assert_eq!(messages[0].1[2..].to_vec(), vec![fixture.step2.clone(), fixture.step8.clone()]);
    fixture.done();
}

#[test]
fn a_picture_that_comes_last_with_nothing_after_it_is_not_put_in_the_words_for_it_may_have_been_attached() {
    let fixture = fixture("replay-pictures-last");
    let last = inline_media::Said { text: "Look at this: [Attachment 1]".into(), files: vec![fixture.now.clone()], placed: 1 };
    for (command, told) in ADAPTERS {
        let sent = sent_as(command, &last);
        assert_eq!(sent, json!([words("Look at this: "), image(1)]), "{command:?}");
        let messages = thread_after_load(command, &told(&sent, "u1"));
        assert_eq!(messages.len(), 1, "{command:?}: {messages:?}");
        assert_eq!(messages[0].0, "Look at this:", "{command:?}: the words, and no label for a picture that may as well have come after them");
        assert!(messages[0].1.len() == 1 && same_bytes(&messages[0].1[0], &fixture.now), "{command:?}: the picture is still a file of the message: {:?}", messages[0].1);
    }
    fixture.done();
}

#[test]
fn a_picture_that_comes_last_before_the_passages_stood_in_the_words_and_goes_back_there() {
    let fixture = fixture("replay-pictures-last-passages");
    let said = inline_media::Said { text: "Look at this: [Attachment 1]".into(), files: vec![fixture.now.clone(), fixture.step2.clone()], placed: 1 };
    for (command, told) in ADAPTERS {
        let sent = sent_as(command, &said);
        assert_eq!(sent, json!([words("Look at this: "), image(1), words(&cited::block_of(&fixture.cited[..1]))]), "{command:?}: the block stands right after the pictures that stand in the words");
        let messages = thread_after_load(command, &told(&sent, "u1"));
        assert_eq!(messages.len(), 1, "{command:?}: {messages:?}");
        assert_eq!(messages[0].0, "Look at this: [Attachment 1]", "{command:?}");
        assert!(messages[0].1.len() == 2 && same_bytes(&messages[0].1[0], &fixture.now) && messages[0].1[1] == fixture.step2, "{command:?}: {:?}", messages[0].1);
    }
    fixture.done();
}

#[test]
fn a_picture_and_a_file_that_came_along_after_the_words_are_not_put_in_them_for_the_text_of_the_file_is_no_word() {
    let fixture = fixture("replay-pictures-along");
    let notes = fixture.dir.join("notes.txt");
    std::fs::write(&notes, "the notes").unwrap();
    // No label names the picture, so it goes after the words with the file.
    let said = inline_media::Said { text: "Look".into(), files: vec![fixture.now.clone(), notes.to_string_lossy().into_owned()], placed: 0 };
    for (command, told) in ADAPTERS {
        let sent = sent_as(command, &said);
        assert_eq!(sent.as_array().map(Vec::len), Some(3), "{command:?}: the words, the picture and the link of the file: {sent}");
        let messages = thread_after_load(command, &told(&sent, "u1"));
        assert_eq!(messages.len(), 1, "{command:?}: {messages:?}");
        assert!(messages[0].0.starts_with("Look") && !messages[0].0.contains("[Attachment"), "{command:?}: the text of the link is no word that the picture stood before: {messages:?}");
        assert!(messages[0].1.len() == 1 && same_bytes(&messages[0].1[0], &fixture.now), "{command:?}: {:?}", messages[0].1);
    }
    // The text of a file that an adapter was given whole comes after the other blocks too, as the words of the person's message do not.
    let address = "file:///work/notes.txt";
    let record = [
        chunk("u1", words("Look")),
        chunk("u1", json!({"type": "image", "data": crate::mcp::base64(&[0x89, b'P', b'N', b'G', 7]), "mimeType": "image/png"})),
        chunk("u1", words(&linked(address))),
        chunk("u1", words(&format!("\n<context ref=\"{address}\">\nthe notes\n</context>"))),
    ];
    let messages = thread_after_load(ADAPTERS[0].0, &record);
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(messages[0].0.starts_with("Look") && !messages[0].0.contains("[Attachment"), "{messages:?}");
    assert_eq!(messages[0].1.len(), 1, "{messages:?}");
    fixture.done();
}

#[test]
fn words_that_already_hold_their_labels_are_told_as_they_are_and_no_picture_is_put_twice() {
    let fixture = fixture("replay-pictures-labelled");
    let said = fixture.said();
    // The session began with an agent that takes the words whole (the labels in them, then the passages, then the pictures) and is told again by one that keeps the order.
    let sent = sent_as(LOSE_THE_ORDER[1], &said);
    assert_eq!(sent, went(&fixture, false));
    for (command, _) in ADAPTERS {
        let messages = thread_after_load(command, &claude_told(&sent, "u1"));
        assert_eq!(messages.len(), 1, "{command:?}: {messages:?}");
        let (text, files) = &messages[0];
        assert_eq!(text, &said.text, "{command:?}: the labels that were sent, and no second label for a picture");
        assert_eq!(files.len(), 4, "{command:?}: {files:?}");
        assert_eq!(files[2..].to_vec(), vec![fixture.step2.clone(), fixture.step8.clone()], "{command:?}: the chips behind the pictures that the labels name");
        assert!(same_bytes(&files[0], &fixture.now) && same_bytes(&files[1], &fixture.wanted), "{command:?}: {files:?}");
    }
    fixture.done();
}

#[test]
fn a_message_told_again_goes_back_to_the_field_is_edited_and_told_again_with_each_picture_once_in_its_paragraph() {
    let fixture = fixture("replay-pictures-round");
    let said = fixture.said();
    for (command, told) in ADAPTERS {
        let sent = sent_as(command, &said);
        let first = thread_after_load(command, &told(&sent, "u1"));
        assert_eq!(first.len(), 1, "{command:?}: {first:?}");
        let (text, files) = first[0].clone();
        assert_eq!(files.iter().collect::<std::collections::HashSet<_>>().len(), files.len(), "{command:?}: no file twice: {files:?}");

        // Taken back to the field: a chip stands in each paragraph that held a picture and none stands for a passage. Said again as the field says it, the agent is sent the very blocks it was
        // sent at first, each picture once, between the paragraphs, and the one block of passages after the words.
        let back = inline_media::back_to_draft(&text, &files);
        assert_eq!(back.places.len(), 2, "{command:?}: a chip for each picture and none for a passage");
        let again = inline_media::said(&back.text, &back.places, &files);
        assert_eq!((again.text.as_str(), &again.files), (text.as_str(), &files), "{command:?}");
        let sent_again = sent_as(command, &again);
        assert_eq!(sent_again, sent, "{command:?}");

        // The next start: the agent tells what it was sent the second time, and it is the message that it was, with the same kept files.
        assert_eq!(thread_after_load(command, &told(&sent_again, "u2")), first, "{command:?}");

        // The x of the second picture in the box that edits the message: its label and its file go, the other picture stays in its paragraph, and the passages are not touched.
        let edited = taken_off(&inline_media::Said { text: text.clone(), files: files.clone(), placed: 2 }, 1);
        let sent_edited = sent_as(command, &inline_media::Said { text: edited.0.clone(), files: edited.1.clone(), placed: 1 });
        assert_eq!(sent_edited, json!([words("Now:\n\n"), image(1), words("\n\nWanted:\n\n\n\nWhich?"), words(&fixture.block())]), "{command:?}");
        // ...and told again after the next start it has the one label, in the paragraph of the picture that stayed.
        assert_eq!(thread_after_load(command, &told(&sent_edited, "u3")), [edited], "{command:?}");
    }
    fixture.done();
}

#[test]
fn two_messages_that_were_sent_as_one_request_are_told_again_with_each_picture_in_its_paragraph() {
    let fixture = fixture("replay-pictures-joined-told");
    let (one, two) = (("Now:\n\n[Attachment 1]", vec![fixture.now.clone(), fixture.step2.clone()]), ("Wanted:\n\n[Attachment 1]", vec![fixture.wanted.clone(), fixture.step8.clone()]));
    for (command, told) in ADAPTERS {
        let mut talk = up_as(command, true);
        let (turn, ids) = at_work_with_two_waiting(&mut talk, one.clone(), two.clone());
        talk.says(chat::Input::QueueJoin { ids });
        talk.heard();
        end_the_turn(&mut talk, turn);
        let sent = prompts(&talk);
        assert_eq!(sent.len(), 2, "{command:?}: the turn, and ONE request for the combination: {:?}", talk.sent_methods());
        let messages = thread_after_load(command, &told(&sent[1], "u1"));
        assert_eq!(messages.len(), 1, "{command:?}: {messages:?}");
        let (text, files) = &messages[0];
        // The labels count the files of the request, the passage of the first message among them, as the row of the combination did.
        assert_eq!(text, "Now:\n\n[Attachment 1]Wanted:\n\n[Attachment 3]", "{command:?}");
        assert_eq!(files.len(), 4, "{command:?}: {files:?}");
        assert!(files[1] == fixture.step2 && files[3] == fixture.step8, "{command:?}: each passage after the picture of its message: {files:?}");
        assert!(same_bytes(&files[0], &fixture.now) && same_bytes(&files[2], &fixture.wanted), "{command:?}: {files:?}");
        assert!(inline_media::pieces(text, files.len()).is_some(), "{command:?}: the labels make sense for the files");
    }
    fixture.done();
}
