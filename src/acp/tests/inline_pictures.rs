//! Pictures that stand in the words of a message (`inline_media.rs`): what each kind of agent is sent for words that have a label where a picture stands. An agent whose adapter keeps the order of the
//! blocks it is given (Claude Code's, Codex's) is sent the words and the pictures in the order that they stand in; any other is sent the words whole, the labels in them, and the pictures after
//! in the order that the labels count. A picture goes once, to the label that names it, and a picture that cannot go says so where it stood and is not counted. The agents are stand-ins: nothing starts.

use super::*;

const PNG: [u8; 4] = [0x89, b'P', b'N', b'G'];

/// A picture in `dir`: its first bytes are a PNG's, and `tail` makes two pictures of one name two different files.
pub(super) fn picture(dir: &std::path::Path, name: &str, tail: u8) -> String {
    std::fs::create_dir_all(dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, [PNG[0], PNG[1], PNG[2], PNG[3], tail]).unwrap();
    path.to_string_lossy().into_owned()
}

/// What the agent is sent of a picture made by `picture` with this `tail`.
pub(super) fn image(tail: u8) -> Value {
    json!({"type": "image", "data": crate::mcp::base64(&[PNG[0], PNG[1], PNG[2], PNG[3], tail]), "mimeType": "image/png"})
}

pub(super) fn words(text: &str) -> Value {
    json!({"type": "text", "text": text})
}

/// An agent that is run as `command` (a stand-in: nothing is started), up and idle, and takes pictures or does not.
pub(super) fn up_as(command: &[&str], takes_pictures: bool) -> Talk {
    let mut talk = Talk::new(Options { command: command.iter().map(|word| word.to_string()).collect(), ..chatty() });
    up_with(&mut talk, json!({"promptCapabilities": {"image": takes_pictures}}));
    let asked = talk.sent.iter().find(|frame| frame["method"] == "session/new").expect("a session is asked for")["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "result": {"sessionId": "s1"}}));
    talk.heard();
    talk
}

/// The content of each prompt that went to the agent.
pub(super) fn prompts(talk: &Talk) -> Vec<Value> {
    talk.sent.iter().filter(|frame| frame["method"] == "session/prompt").map(|frame| frame["params"]["prompt"].clone()).collect()
}

/// The agents whose adapters were read for the order of the blocks, and the ones that were not (omp's joins the words and takes the pictures apart).
pub(super) const KEEP_THE_ORDER: [&[&str]; 2] = [&["claude-agent-acp"], &["codex-acp"]];
pub(super) const LOSE_THE_ORDER: [&[&str]; 2] = [&["omp", "acp"], &["/opt/fake/agent", "--acp"]];

const SAID: &str = "Left:\n\n[Attachment 1]\n\nRight:\n\n[Attachment 2]\n\nWhich is better?";

#[test]
fn an_agent_that_keeps_the_order_is_sent_the_pictures_between_the_paragraphs_they_stand_between() {
    let dir = crate::testkit::scratch::fresh("inline-pictures-order");
    // Two pictures of one name: each label goes to its own.
    let (left, right) = (picture(&dir.join("a"), "shot.png", 1), picture(&dir.join("b"), "shot.png", 2));
    for command in KEEP_THE_ORDER {
        let mut talk = up_as(command, true);
        talk.says(chat::Input::Say { text: SAID.into(), files: vec![left.clone(), right.clone()] });
        assert_eq!(
            prompts(&talk),
            [json!([words("Left:\n\n"), image(1), words("\n\nRight:\n\n"), image(2), words("\n\nWhich is better?")])],
            "{command:?}: each picture once, at its label"
        );
    }
}

#[test]
fn an_agent_that_loses_the_order_is_sent_the_words_whole_with_their_labels_and_the_pictures_after_in_the_order_of_the_labels() {
    let dir = crate::testkit::scratch::fresh("inline-pictures-lost-order");
    let (left, right) = (picture(&dir.join("a"), "shot.png", 1), picture(&dir.join("b"), "shot.png", 2));
    for command in LOSE_THE_ORDER {
        let mut talk = up_as(command, true);
        talk.says(chat::Input::Say { text: SAID.into(), files: vec![left.clone(), right.clone()] });
        assert_eq!(prompts(&talk), [json!([words(SAID), image(1), image(2)])], "{command:?}: the labels stay where they are and name the pictures that follow");
    }
}

#[test]
fn a_file_that_the_words_do_not_place_goes_after_the_others_to_every_agent() {
    let dir = crate::testkit::scratch::fresh("inline-pictures-unplaced");
    let (placed, apart) = (picture(&dir, "placed.png", 1), picture(&dir, "apart.png", 2));
    for command in KEEP_THE_ORDER {
        let mut talk = up_as(command, true);
        talk.says(chat::Input::Say { text: "See [Attachment 1] here.".into(), files: vec![placed.clone(), apart.clone()] });
        assert_eq!(prompts(&talk), [json!([words("See "), image(1), words(" here."), image(2)])], "{command:?}");
    }
    for command in LOSE_THE_ORDER {
        let mut talk = up_as(command, true);
        talk.says(chat::Input::Say { text: "See [Attachment 1] here.".into(), files: vec![placed.clone(), apart.clone()] });
        assert_eq!(prompts(&talk), [json!([words("See [Attachment 1] here."), image(1), image(2)])], "{command:?}");
    }
}

#[test]
fn words_that_only_look_like_labels_are_sent_as_the_words_they_are() {
    let dir = crate::testkit::scratch::fresh("inline-pictures-lookalike");
    let one = picture(&dir, "one.png", 1);
    // A label for a file that the message has not, one said twice, and one that goes back: the words are not guessed at, and the file goes after them as a file always did.
    for said in ["See [Attachment 2].", "[Attachment 1] and [Attachment 1]", "[Attachment 01]"] {
        for command in KEEP_THE_ORDER.iter().chain(LOSE_THE_ORDER.iter()) {
            let mut talk = up_as(command, true);
            talk.says(chat::Input::Say { text: said.into(), files: vec![one.clone()] });
            assert_eq!(prompts(&talk), [json!([words(said), image(1)])], "{command:?}: {said}");
        }
    }
}

#[test]
fn a_picture_that_the_agent_takes_none_of_is_said_not_to_have_gone_where_it_stood() {
    let dir = crate::testkit::scratch::fresh("inline-pictures-refused");
    let (left, right) = (picture(&dir, "left.png", 1), picture(&dir, "right.png", 2));
    for command in KEEP_THE_ORDER.iter().chain(LOSE_THE_ORDER.iter()) {
        let mut talk = up_as(command, false);
        talk.says(chat::Input::Say { text: SAID.into(), files: vec![left.clone(), right.clone()] });
        let sent = prompts(&talk);
        assert_eq!(
            sent,
            [json!([words("Left:\n\n[Attachment was not sent]\n\nRight:\n\n[Attachment was not sent]\n\nWhich is better?")])],
            "{command:?}: no label claims a picture that did not go, and no picture is sent"
        );
        let told = talk.heard();
        let notes = told.iter().filter(|event| matches!(event, chat::Event::Note { bad: true, .. })).count();
        assert_eq!(notes, 2, "{command:?}: each picture that was left out is told as it always was: {told:?}");
    }
}

#[test]
fn a_picture_that_is_too_large_leaves_the_labels_of_the_ones_that_go_counting_what_went() {
    let dir = crate::testkit::scratch::fresh("inline-pictures-large");
    std::fs::create_dir_all(&dir).unwrap();
    let big = dir.join("big.png");
    std::fs::File::create(&big).unwrap().set_len(crate::chat::MOST_FILE + 1).unwrap();
    let small = picture(&dir, "small.png", 7);
    for command in KEEP_THE_ORDER {
        let mut talk = up_as(command, true);
        talk.says(chat::Input::Say { text: "First [Attachment 1] then [Attachment 2] done".into(), files: vec![big.to_string_lossy().into_owned(), small.clone()] });
        assert_eq!(prompts(&talk), [json!([words("First [Attachment was not sent] then "), image(7), words(" done")])], "{command:?}");
    }
    for command in LOSE_THE_ORDER {
        let mut talk = up_as(command, true);
        talk.says(chat::Input::Say { text: "First [Attachment 1] then [Attachment 2] done".into(), files: vec![big.to_string_lossy().into_owned(), small.clone()] });
        assert_eq!(prompts(&talk), [json!([words("First [Attachment was not sent] then [Attachment 1] done"), image(7)])], "{command:?}: the one that went is the first of what went");
    }
}

#[test]
fn a_message_that_waits_for_the_turn_goes_with_its_pictures_in_their_places_when_the_turn_ends() {
    let dir = crate::testkit::scratch::fresh("inline-pictures-queue");
    let (left, right) = (picture(&dir.join("a"), "shot.png", 1), picture(&dir.join("b"), "shot.png", 2));
    let mut talk = up_as(KEEP_THE_ORDER[0], true);
    talk.says(chat::Input::Say { text: "first".into(), files: Vec::new() });
    let turn = talk.sent.iter().rev().find(|frame| frame["method"] == "session/prompt").unwrap()["id"].clone();
    talk.heard();
    talk.says(chat::Input::Say { text: SAID.into(), files: vec![left.clone(), right.clone()] });
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::User { text, files, queued: true } if text == SAID && files == &vec![left.clone(), right.clone()])),
        "the row that waits has the words and the files as they were said: {told:?}"
    );
    assert_eq!(prompts(&talk).len(), 1, "it does not go while the turn is at work");
    talk.hears(json!({"jsonrpc": "2.0", "id": turn, "result": {"stopReason": "end_turn"}}));
    let sent = prompts(&talk);
    assert_eq!(sent.len(), 2, "{:?}", talk.sent);
    assert_eq!(sent[1], json!([words("Left:\n\n"), image(1), words("\n\nRight:\n\n"), image(2), words("\n\nWhich is better?")]));
}

#[test]
fn the_window_is_told_the_message_with_its_labels_and_the_files_that_they_count() {
    let dir = crate::testkit::scratch::fresh("inline-pictures-told");
    let (left, right) = (picture(&dir.join("a"), "shot.png", 1), picture(&dir.join("b"), "shot.png", 2));
    let mut talk = up_as(LOSE_THE_ORDER[0], true);
    talk.says(chat::Input::Say { text: SAID.into(), files: vec![left.clone(), right.clone()] });
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::User { text, files, queued: false } if text == SAID && files == &vec![left.clone(), right.clone()])),
        "{told:?}"
    );
}
