//! A message of a picture and no words (b440; T3 Code #26769, where such a message was sent as an empty one): what the agent is sent, what
//! the window is told of it, and what is said when the agent cannot be given the picture. Those pass as they were. What was a fault is the
//! message told AGAIN when the session is gone back to: its picture was told as the address of a file among the words of the person, and
//! now it is a file of the message, as it was when it was sent. A stand-in agent, never a real one.

use super::*;

/// The first bytes of a PNG: the engine looks at the name and the size of a file, and at its first bytes (`dialect::picture_mime`), not at the rest of it.
const PNG: [u8; 4] = [0x89, b'P', b'N', b'G'];

/// A picture in a folder of this run's own, and its path as the window says it.
fn picture(folder: &str) -> String {
    let dir = crate::testkit::scratch::fresh(folder);
    let path = dir.join("shot.png");
    std::fs::write(&path, PNG).unwrap();
    path.to_string_lossy().into_owned()
}

/// An agent that is up and idle, and takes pictures or does not.
fn up_taking(image: bool) -> Talk {
    let mut talk = Talk::new(chatty());
    up_with(&mut talk, json!({"promptCapabilities": {"image": image}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    talk
}

/// The content of each prompt that went to the agent.
fn prompts(talk: &Talk) -> Vec<Value> {
    talk.sent.iter().filter(|frame| frame["method"] == "session/prompt").map(|frame| frame["params"]["prompt"].clone()).collect()
}

#[test]
fn a_picture_alone_is_the_whole_of_the_prompt_and_the_window_is_told_no_words_for_it() {
    let shot = picture("acp-picture-alone");
    let mut talk = up_taking(true);
    talk.says(chat::Input::Say { text: String::new(), files: vec![shot.clone()] });
    // The agent is given the picture: no block of words, not even an empty one (a provider refuses a block of text with nothing in it).
    assert_eq!(prompts(&talk), [json!([{"type": "image", "data": crate::mcp::base64(&PNG), "mimeType": "image/png"}])]);
    // The window is told what was said, as it was said: no words, and the file.
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::User { text, files, queued: false } if text.is_empty() && files == &vec![shot.clone()])),
        "{told:?}"
    );
    // And it is told of nothing else that the person did not say: no note and no answer of its own.
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { .. } | chat::Event::Said { .. })), "{told:?}");
    // What the rail says the agent is at is the name of the file, which is the one thing there is to say of it.
    assert_eq!(talk.told.last().and_then(|told| told.task.as_deref()), Some("shot.png"));
}

#[test]
fn a_picture_alone_for_an_agent_that_takes_no_pictures_is_not_sent_and_the_note_says_why() {
    let shot = picture("acp-picture-refused");
    let mut talk = up_taking(false);
    talk.says(chat::Input::Say { text: String::new(), files: vec![shot] });
    // Nothing goes: an empty message is no message, and the agent is not asked for a turn on it.
    assert!(prompts(&talk).is_empty(), "{:?}", talk.sent);
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text == "shot.png was not sent: Fake Agent 1.2 takes no pictures")),
        "{told:?}"
    );
    assert!(!told.iter().any(|event| matches!(event, chat::Event::User { .. } | chat::Event::Started)), "no row and no turn: {told:?}");
}

#[test]
fn a_picture_alone_that_waits_behind_a_turn_goes_as_the_picture_when_the_turn_ends() {
    let shot = picture("acp-picture-waits");
    let mut talk = up_taking(true);
    talk.says(chat::Input::Say { text: "first".into(), files: Vec::new() });
    let turn = talk.sent.iter().rev().find(|frame| frame["method"] == "session/prompt").unwrap()["id"].clone();
    talk.heard();
    talk.says(chat::Input::Say { text: String::new(), files: vec![shot.clone()] });
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::User { text, files, queued: true } if text.is_empty() && files == &vec![shot.clone()])),
        "it waits, as what it is: {told:?}"
    );
    assert_eq!(prompts(&talk).len(), 1, "it does not go while the turn is at work");
    talk.hears(json!({"jsonrpc": "2.0", "id": turn, "result": {"stopReason": "end_turn"}}));
    let sent = prompts(&talk);
    assert_eq!(sent.len(), 2, "{:?}", talk.sent);
    assert_eq!(sent[1], json!([{"type": "image", "data": crate::mcp::base64(&PNG), "mimeType": "image/png"}]));
}

// ---- what a session tells again of a message that was a picture

/// A picture of one pixel (a PNG), as an agent tells it: in base64.
const PIXEL: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

/// A piece of what the person sent that is a picture, as the agent tells it again when its session is gone back to.
fn picture_chunk(id: &str, mime: &str, data: &str) -> Value {
    json!({"sessionUpdate": "user_message_chunk", "messageId": id, "content": {"type": "image", "data": data, "mimeType": mime}})
}

/// The one message of the person's that a session tells again, in these pieces, as the window is told it: its words and its files.
fn told_again(pieces: Vec<Value>) -> (String, Vec<String>) {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    for piece in pieces {
        in_session(&mut talk, "sess-9", piece);
    }
    in_session(&mut talk, "sess-9", said("It is a pixel."));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    let told = talk.heard();
    told.iter()
        .find_map(|event| match event {
            chat::Event::User { text, files, .. } => Some((text.clone(), files.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("his message in {told:?}"))
}

#[test]
fn a_picture_that_was_sent_alone_is_told_again_as_the_picture_and_not_as_words() {
    let (text, files) = told_again(vec![picture_chunk("m1", "image/png", PIXEL)]);
    assert_eq!(text, "", "no word is made for a message that had none");
    assert_eq!(files.len(), 1, "the picture is the one file of it: {files:?}");
    assert_eq!(std::fs::read(&files[0]).expect("the picture is kept in a file"), crate::term_images::decode_base64(PIXEL.as_bytes()).unwrap());
}

#[test]
fn a_picture_that_went_with_words_is_told_again_with_them_and_the_words_stay_as_they_were_said() {
    let (text, files) = told_again(vec![user_said("m1", "what is this"), picture_chunk("m1", "image/png", PIXEL)]);
    assert_eq!(text, "what is this", "no address of a file in his words");
    assert_eq!(files.len(), 1, "{files:?}");
    assert!(files[0].ends_with(".png"), "{files:?}");
}

#[test]
fn a_picture_that_cannot_be_kept_is_still_told_in_a_word_as_it_always_was() {
    // A drawing can ask for more files: it is not kept, and is not a file of the message.
    let (text, files) = told_again(vec![picture_chunk("m1", "image/svg+xml", PIXEL)]);
    assert_eq!((text.as_str(), files.len()), ("[image]", 0));
}

#[test]
fn the_screen_of_the_pane_says_a_picture_of_the_session_in_a_word_and_not_by_the_address_of_its_file() {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    in_session(&mut talk, "sess-9", user_said("m1", "what is this"));
    in_session(&mut talk, "sess-9", picture_chunk("m1", "image/png", PIXEL));
    in_session(&mut talk, "sess-9", picture_chunk("m2", "image/png", PIXEL));
    in_session(&mut talk, "sess-9", said("It is a pixel."));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    let screen = talk.screen.clone();
    assert!(screen.contains("what is this [image]"), "{screen:?}");
    assert_eq!(screen.matches("[image]").count(), 2, "one for the picture that went with words and one for the message of a picture alone: {screen:?}");
    assert!(!screen.contains("file://") && !screen.contains("cursio-images"), "no address of a file is drawn: {screen:?}");
}

// ---- build154, B2: how many pictures, and how many bytes of them, one message holds

/// `count` files that are named as pictures and begin as a PNG does, each of `size` bytes (the rest of it is nothing: the engine looks at the name, at the sign of the kind and at the size, and a
/// file of nothing but its length is no picture to it), in a folder of this run's own, in the order they are attached.
fn shots(folder: &str, count: usize, size: u64) -> Vec<String> {
    use std::io::Write as _;
    let dir = crate::testkit::scratch::fresh(folder);
    (0..count)
        .map(|at| {
            let path = dir.join(format!("shot-{at}.png"));
            let mut file = std::fs::File::create(&path).unwrap();
            file.write_all(b"\x89PNG\r\n\x1a\n").unwrap();
            file.set_len(size).unwrap();
            path.to_string_lossy().into_owned()
        })
        .collect()
}

/// The kind of each block of a prompt, in order.
fn kinds(prompt: &Value) -> Vec<String> {
    prompt.as_array().expect("blocks").iter().map(|block| block["type"].as_str().unwrap_or("?").to_string()).collect()
}

/// What `dialect::MOST_PICTURES` and `dialect::MOST_PICTURE_BYTES` say, written out here so that a change of either breaks this test and is read.
const MOST_PICTURES: usize = 8;
const MOST_PICTURE_BYTES: u64 = 8 << 20;

#[test]
fn the_pictures_of_a_message_past_the_most_that_it_holds_go_as_links_and_none_is_left_out() {
    let files = shots("acp-pictures-count", MOST_PICTURES + 3, 10);
    let mut talk = up_taking(true);
    talk.says(chat::Input::Say { text: "all of them".into(), files });
    let told = talk.heard();
    let sent = prompts(&talk);
    let kinds = kinds(&sent[0]);
    // The words, then the pictures that fit, in the order they were attached, then the rest as what a file that goes by its address is.
    assert_eq!(kinds.len(), 1 + MOST_PICTURES + 3, "every file is in the prompt: {kinds:?}");
    assert_eq!(kinds[0], "text", "{kinds:?}");
    assert!(kinds[1..=MOST_PICTURES].iter().all(|kind| kind == "image"), "{kinds:?}");
    assert!(kinds[MOST_PICTURES + 1..].iter().all(|kind| kind != "image"), "the ones past the most are not inside the message: {kinds:?}");
    // Each of those is the file's own address (its name is in what the agent is told), so the agent can read it with its tools.
    for (at, block) in sent[0].as_array().unwrap()[MOST_PICTURES + 1..].iter().enumerate() {
        assert!(block.to_string().contains(&format!("shot-{}.png", MOST_PICTURES + at)), "{block}");
    }
    // Nothing was left out, so the window says nothing of it.
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. })), "{told:?}");
}

#[test]
fn the_pictures_of_a_message_go_inside_only_while_their_bytes_together_are_within_the_most() {
    // Four pictures of 4 MiB: each is under what one picture may be, together they are 16 MiB. Two make 8 MiB, which is the most, and the third would make 12.
    let files = shots("acp-pictures-bytes", 4, 4 << 20);
    const { assert!(4 << 20 < crate::acp::wire::MOST_IMAGE && 2 * (4 << 20) <= MOST_PICTURE_BYTES && 3 * (4 << 20) > MOST_PICTURE_BYTES) };
    let mut talk = up_taking(true);
    talk.says(chat::Input::Say { text: String::new(), files });
    talk.heard();
    let kinds = kinds(&prompts(&talk)[0]);
    assert_eq!(kinds.len(), 4, "{kinds:?}");
    assert_eq!(kinds.iter().filter(|kind| *kind == "image").count(), 2, "{kinds:?}");
    assert!(kinds[..2].iter().all(|kind| kind == "image"), "the first two, in the order they were attached: {kinds:?}");
}

#[test]
fn a_message_of_as_many_pictures_as_it_holds_and_the_files_that_are_no_pictures_go_as_they_did() {
    let dir = crate::testkit::scratch::fresh("acp-pictures-exact");
    let mut files = shots("acp-pictures-exact-shots", MOST_PICTURES, 10);
    for name in ["notes.md", "more.md"] {
        std::fs::write(dir.join(name), "a few words").unwrap();
        files.push(dir.join(name).to_string_lossy().into_owned());
    }
    let mut talk = up_taking(true);
    talk.says(chat::Input::Say { text: "look".into(), files });
    talk.heard();
    let kinds = kinds(&prompts(&talk)[0]);
    assert_eq!(kinds.iter().filter(|kind| *kind == "image").count(), MOST_PICTURES, "{kinds:?}");
    assert_eq!(kinds.len(), 1 + MOST_PICTURES + 2, "the words, the pictures and the two files, which no count of pictures touches: {kinds:?}");
    assert!(kinds[1 + MOST_PICTURES..].iter().all(|kind| kind != "image"), "{kinds:?}");
}
