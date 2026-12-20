//! A session that an agent tells again from its own record (after the agent was started again): the passages that this computer sent as chips (`cited::sent`) come back as chips, with the words of the
//! message standing alone, and nothing that only looks like a block of them does. The block comes back as the agent was given it, as a chunk of its own after the words as the agents tell it (some
//! name the message on each chunk, some on none), glued to the words, or in pieces; a block that is told twice gives each chip once. A block that this computer did not write down, one that a person or an
//! agent typed, one whose chip is gone or says something else now, and every message that has none, is told as it always was. Stand-in agents, never a real one.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::cited::{self, Cited, Whose};
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
#[cfg(unix)]
use std::sync::atomic::{AtomicU32, Ordering};

/// The folder of Cursio's own files for a message, made as `keep_file` makes it: the user's alone.
#[cfg(unix)]
fn folder() -> PathBuf {
    let dir = chat::context_dir();
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir).unwrap();
    let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    dir
}

/// The file under a chip, with a name that no other test of this process takes: `place` is where the passage stood, which only the window reads. The words carry the number of the chip too, because the
/// folder is the process's and a record is by the words of a block: two tests that quote the same words would be two sets of files for one block, which is none of them (`cited::sent`).
#[cfg(unix)]
fn chip(text: &str, comment: &str, place: &str) -> String {
    static MADE: AtomicU32 = AtomicU32::new(0);
    let made = MADE.fetch_add(1, Ordering::Relaxed);
    let path = folder().join(format!("citation-r{:08x}{made:04x}.json", std::process::id()));
    std::fs::write(&path, Cited { whose: Whose::Reply, text: format!("{text} [{made}]"), comment: comment.to_string() }.file_text(json!({"v": 1, "name": place}))).unwrap();
    path.to_string_lossy().into_owned()
}

/// The block that the chips at `paths` make, written down as the engine writes it when it sends them.
#[cfg(unix)]
fn sent(paths: &[String]) -> String {
    let cited: Vec<Cited> = paths.iter().map(|path| cited::read_file(path).expect("a chip")).collect();
    let block = cited::block_of(&cited);
    cited::sent::remember(&paths.iter().map(String::as_str).collect::<Vec<_>>(), &block, &chat::context_dir());
    block
}

/// A `user_message_chunk` of `text`, with the name of its message where the agent gives one.
#[cfg(unix)]
fn chunk(message: Option<&str>, text: &str) -> Value {
    let mut update = json!({"sessionUpdate": "user_message_chunk", "content": {"type": "text", "text": text}});
    if let Some(message) = message {
        update["messageId"] = json!(message);
    }
    update
}

/// What a transcript draws of these updates, with the last words of the user made whole as the end of a load makes them.
#[cfg(unix)]
fn drawn(updates: &[Value]) -> Vec<Draw> {
    let mut transcript = Transcript::default();
    let mut draws: Vec<Draw> = updates.iter().flat_map(|update| transcript.update(update)).collect();
    draws.extend(transcript.whole_asked());
    draws
}

/// The messages of the person among `draws`, in order: their words and their files.
#[cfg(unix)]
fn asked(draws: &[Draw]) -> Vec<(String, Vec<String>)> {
    draws.iter().filter_map(|draw| if let Draw::Asked(words, files) = draw { Some((words.clone(), files.clone())) } else { None }).collect()
}

#[cfg(unix)]
fn two_chips() -> (String, String, String) {
    let first = chip("Move the tables first.", "why first?", "Plan the move");
    let second = chip("Step 3: drop the old views.", "", "Plan the move");
    let block = sent(&[first.clone(), second.clone()]);
    (first, second, block)
}

#[test]
#[cfg(unix)]
fn a_block_that_went_from_here_is_its_chips_again_when_it_comes_back_as_a_chunk_of_its_own() {
    let (first, second, block) = two_chips();
    let draws = drawn(&[chunk(Some("m1"), "please look at these"), chunk(Some("m1"), &block), said("Looked.")]);
    assert_eq!(asked(&draws), [("please look at these".to_string(), vec![first.clone(), second.clone()])], "{draws:?}");
    assert!(!format!("{draws:?}").contains("thread_citations"), "no block of words is left in what is drawn: {draws:?}");
    // The chips of a message that has no words are all that it is.
    let alone = drawn(&[chunk(Some("m2"), &block), said("Looked.")]);
    assert_eq!(asked(&alone), [(String::new(), vec![first, second])], "{alone:?}");
}

#[test]
#[cfg(unix)]
fn an_agent_that_names_no_message_has_the_block_with_the_words_before_it_and_not_as_a_message_of_its_own() {
    let (first, second, block) = two_chips();
    // The way Grok, Devin and Antigravity tell a session (recorded): one chunk for each block of the prompt, and none of them names its message.
    let draws = drawn(&[chunk(None, "first message"), chunk(None, &block), chunk(None, "second message"), said("Looked.")]);
    assert_eq!(asked(&draws), [("first message".to_string(), vec![first, second]), ("second message".to_string(), Vec::new())], "{draws:?}");
}

#[test]
#[cfg(unix)]
fn a_block_glued_to_the_words_or_told_in_pieces_is_its_chips_again() {
    let (first, second, block) = two_chips();
    let both = vec![first.clone(), second.clone()];
    let glued = drawn(&[chunk(Some("m1"), &format!("please look at these{block}")), said("Looked.")]);
    assert_eq!(asked(&glued), [("please look at these".to_string(), both.clone())], "{glued:?}");
    let lined = drawn(&[chunk(None, &format!("please look at these\n\n{block}\n")), said("Looked.")]);
    assert_eq!(asked(&lined), [("please look at these".to_string(), both.clone())], "{lined:?}");
    // No chunk holds all of it: the pieces of one message join, and the block is whole only when they are all there.
    let (a, b) = (block.len() / 3, 2 * block.len() / 3);
    let pieces = drawn(&[chunk(Some("m1"), "please look at these"), chunk(Some("m1"), &block[..a]), chunk(Some("m1"), &block[a..b]), chunk(Some("m1"), &block[b..]), said("Looked.")]);
    assert_eq!(asked(&pieces), [("please look at these".to_string(), both)], "{pieces:?}");
}

#[test]
#[cfg(unix)]
fn a_block_that_is_told_again_gives_each_chip_once_and_each_message_only_its_own() {
    let (first, second, block) = two_chips();
    let third = chip("The rollback is manual.", "can this be automatic?", "Plan the move");
    let later = sent(std::slice::from_ref(&third));
    // A replay that begins again in the middle of the message: the same chunk twice, and the whole message twice.
    let draws = drawn(&[
        chunk(Some("m1"), "look"),
        chunk(Some("m1"), &block),
        chunk(Some("m1"), &block),
        chunk(Some("m2"), "and this"),
        chunk(Some("m2"), &later),
        said("Looked."),
        chunk(Some("m1"), "look"),
        chunk(Some("m1"), &block),
        said("Looked."),
    ]);
    let chips = vec![first, second];
    assert_eq!(
        asked(&draws),
        [("look".to_string(), chips.clone()), ("and this".to_string(), vec![third]), ("look".to_string(), chips)],
        "each message has the chips of its own block, and none twice: {draws:?}"
    );
}

#[test]
#[cfg(unix)]
fn text_that_only_looks_like_a_block_is_told_as_it_always_was() {
    let first = chip("A passage that was never sent.", "my own comment", "Plan the move");
    let never = cited::block_of(&[cited::read_file(&first).unwrap()]);
    // The chip is there and says these words, but this computer did not send them: a block that a person typed, or pasted from a message, is words.
    let draws = drawn(&[chunk(Some("m1"), "see:"), chunk(Some("m1"), &never), said("Looked.")]);
    assert_eq!(asked(&draws), [(format!("see:{never}"), Vec::new())], "{draws:?}");
    // One that was sent, with a letter changed, is another text.
    let (_, _, block) = two_chips();
    let changed = block.replacen("Move the tables first.", "Move the tables last.", 1);
    let draws = drawn(&[chunk(Some("m1"), &changed), said("Looked.")]);
    assert_eq!(asked(&draws), [(changed.clone(), Vec::new())], "{draws:?}");
    // A block that the agent says in its own words is no message of the person and is not touched.
    let draws = drawn(&[said(&block)]);
    assert!(matches!(draws.as_slice(), [Draw::Said { text, .. }] if text == &block), "{draws:?}");
    // A person's message that only talks about the tags, and a message that has no block at all.
    for words in ["what is a <thread_citations> block?", "it ends with </thread_citations>", "just words", ""] {
        let draws = drawn(&[chunk(Some("m1"), words), said("Looked.")]);
        assert_eq!(asked(&draws), if words.is_empty() { Vec::new() } else { vec![(words.to_string(), Vec::new())] }, "{words:?}");
    }
}

#[test]
#[cfg(unix)]
fn a_chip_that_is_gone_or_says_something_else_leaves_its_block_as_words() {
    let (first, second, block) = two_chips();
    std::fs::write(&second, Cited { whose: Whose::Reply, text: "Step 3: drop the old views.".into(), comment: "another comment".into() }.file_text(json!({}))).unwrap();
    let draws = drawn(&[chunk(Some("m1"), "look"), chunk(Some("m1"), &block), said("Looked.")]);
    assert_eq!(asked(&draws), [(format!("look{block}"), Vec::new())], "a chip that says something else is not what was sent");
    std::fs::remove_file(&first).unwrap();
    let draws = drawn(&[chunk(Some("m1"), "look"), chunk(Some("m1"), &block), said("Looked.")]);
    assert_eq!(asked(&draws), [(format!("look{block}"), Vec::new())], "a chip that is gone leaves the words that were sent");
}

#[test]
#[cfg(unix)]
fn the_agent_started_again_tells_the_session_and_the_message_stands_with_its_chips_in_the_thread() {
    let (first, second, block) = two_chips();
    // A new program for the same session, asked to load it: the agent tells what was said in it, a block of words after the person's own.
    let mut talk = Talk::new(Options { resume: Some("s1".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    in_session(&mut talk, "s1", user_said("m1", "please look at these"));
    in_session(&mut talk, "s1", user_said("m1", &block));
    in_session(&mut talk, "s1", said("Looked."));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    let told = talk.heard();
    let mut log = chat::ChatLog::default();
    for event in told.clone() {
        log.apply(event);
    }
    assert_eq!(users_of(&log), [("please look at these".to_string(), vec![first, second])], "{told:?}");
}

#[test]
#[cfg(unix)]
fn the_first_rows_that_a_record_gives_before_the_agent_is_up_show_the_same_message_as_the_replay_that_follows() {
    let (first, second, block) = two_chips();
    let row = |user: bool, text: String| chat::PreviewRow { user, text, at: None };
    let mut log = chat::ChatLog::default();
    log.apply(chat::Event::Preview { rows: vec![row(true, format!("please look at these\n\n{block}")), row(false, "Looked.".into()), row(true, "and then".into())] });
    assert!(log.previewing());
    assert_eq!(users_of(&log), [("please look at these".to_string(), vec![first, second]), ("and then".to_string(), Vec::new())], "the words of the person and their chips, no block of words");
    // A row that only talks about the tags is words, in a preview as in the replay.
    let mut other = chat::ChatLog::default();
    other.apply(chat::Event::Preview { rows: vec![row(true, "what is a <thread_citations> block?".into())] });
    assert_eq!(users_of(&other), [("what is a <thread_citations> block?".to_string(), Vec::new())]);
}

/// The messages of the person in the Thread, in order: their words and their files.
#[cfg(unix)]
fn users_of(log: &chat::ChatLog) -> Vec<(String, Vec<String>)> {
    log.items
        .iter()
        .filter_map(|item| match item {
            chat::Item::User { text, files, .. } => Some((text.clone(), files.clone())),
            _ => None,
        })
        .collect()
}
