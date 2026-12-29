//! What a message of words, a picture and a file goes to Claude Code and to Codex as, from the capabilities that each said in its recorded start, and what a Thread does when the
//! agent refuses the turn that carried them. The wire of one picture or one file for the agents in general is `photos_sent`, `picture_*` and `dialects`; this is the one request that a
//! person's message makes to these two agents, and the one that is sent again (the same blocks, the picture read again) or never is. Stand-ins made of recorded answers.

use super::*;
use std::time::Duration as Wait;

/// The first bytes of a PNG: the engine looks at the name, the size and the first bytes of a file (`dialect::picture_mime`).
const PNG: [u8; 4] = [0x89, b'P', b'N', b'G'];

/// A picture and a text file in a folder of this run's own, and their paths as the window says them.
fn files(folder: &str) -> (String, String) {
    let dir = crate::testkit::scratch::fresh(folder);
    let (picture, notes) = (dir.join("shot.png"), dir.join("notes.txt"));
    std::fs::write(&picture, PNG).expect("a picture");
    std::fs::write(&notes, "line one\nline two\n").expect("a file");
    (picture.to_string_lossy().into_owned(), notes.to_string_lossy().into_owned())
}

fn on() -> bool {
    true
}

fn say(talk: &mut Talk, words: &str, files: &[&String]) {
    talk.says(chat::Input::Say { text: words.into(), files: files.iter().map(|file| file.to_string()).collect() });
}

/// The blocks of each prompt that went to the agent, in the order they went.
fn prompts(talk: &Talk) -> Vec<Value> {
    talk.sent.iter().filter(|line| line["method"] == "session/prompt").map(|line| line["params"]["prompt"].clone()).collect()
}

fn kinds(blocks: &Value) -> Vec<String> {
    blocks.as_array().expect("blocks").iter().map(|block| block["type"].as_str().unwrap_or_default().to_string()).collect()
}

const OVERLOADED: &str = "529 overloaded_error: Overloaded";
const TOO_LARGE: &str = "API Error: 400 {\"type\":\"error\",\"error\":{\"type\":\"invalid_request_error\",\"message\":\"messages.0.content.1.image.source.base64: image exceeds 5 MB maximum\"}}";

fn fail(talk: &mut Talk, message: &str) {
    let id = last_id(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": message}}));
}

/// Lets time pass and ticks the engine once, as the loop of the program does.
fn pass(talk: &mut Talk, seconds: u64) {
    talk.later(Wait::from_secs(seconds));
    talk.ev(Ev::Tick);
}

fn both() -> [(&'static str, fn() -> Options, &'static str); 2] {
    [("Claude Code", claude_options as fn() -> Options, CLAUDE_WIRE), ("Codex", codex_options as fn() -> Options, CODEX_WIRE)]
}

#[test]
fn words_a_picture_and_a_file_go_to_each_agent_as_one_prompt_of_a_text_an_image_and_a_link_in_that_order() {
    for (name, options, wire) in both() {
        let mut talk = begun(options(), &heard_in(wire));
        let (picture, notes) = files("claude-codex-media");
        let size = std::fs::metadata(&notes).expect("the file").len();
        say(&mut talk, "look at these", &[&picture, &notes]);
        let sent = prompts(&talk);
        assert_eq!(sent.len(), 1, "{name}: one prompt: {:?}", talk.sent_methods());
        assert_eq!(kinds(&sent[0]), ["text", "image", "resource_link"], "{name}: {:?}", sent[0]);
        assert_eq!(sent[0][0], json!({"type": "text", "text": "look at these"}), "{name}");
        assert_eq!(sent[0][1], json!({"type": "image", "data": crate::mcp::base64(&PNG), "mimeType": "image/png"}), "{name}");
        // A file of the person's goes as a link that the agent opens itself.
        let link = &sent[0][2];
        assert_eq!((&link["name"], &link["size"], &link["mimeType"]), (&json!("notes.txt"), &json!(size), &json!("text/plain")), "{name}: {link}");
        assert!(link["uri"].as_str().is_some_and(|uri| uri.starts_with("file://") && uri.ends_with("/notes.txt")), "{name}: {link}");
        assert_eq!(talk.sent.iter().find(|line| line["method"] == "session/prompt").map(|line| line["params"]["sessionId"].clone()), Some(json!("s1")), "{name}");
    }
}

#[test]
fn an_agent_that_says_it_takes_no_pictures_is_sent_the_words_and_the_file_and_the_window_says_the_picture_stayed() {
    for (name, options, wire) in both() {
        let mut heard = heard_in(wire);
        heard.init["agentCapabilities"]["promptCapabilities"]["image"] = json!(false);
        let mut talk = begun(options(), &heard);
        let (picture, notes) = files("claude-codex-no-picture");
        say(&mut talk, "look at these", &[&picture, &notes]);
        let sent = prompts(&talk);
        assert_eq!(sent.len(), 1, "{name}");
        assert_eq!(kinds(&sent[0]), ["text", "resource_link"], "{name}: the picture is left out and the file is not: {:?}", sent[0]);
        let told = talk.heard();
        assert!(
            told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text.contains("shot.png"))),
            "{name}: the Thread says in a red note which picture was not sent: {told:?}"
        );
    }
}

#[test]
fn a_turn_with_a_picture_and_a_file_that_the_service_failed_is_sent_again_as_it_was_and_the_message_is_shown_once() {
    for (name, options, wire) in both() {
        let mut talk = begun(options(), &heard_in(wire));
        talk.engine.tries_again_by(on, None);
        let (picture, notes) = files("claude-codex-retry");
        say(&mut talk, "look at these", &[&picture, &notes]);
        let told = talk.heard();
        let rows = |told: &[chat::Event]| told.iter().filter(|event| matches!(event, chat::Event::User { .. })).count();
        assert_eq!(rows(&told), 1, "{name}: the message is shown once as it is sent");
        fail(&mut talk, OVERLOADED);
        talk.heard();
        // The wait is up (a little more than eight seconds, moved by the session), and the same blocks go again as a request of their own.
        pass(&mut talk, 12);
        let sent = prompts(&talk);
        assert_eq!(sent.len(), 2, "{name}: it goes again: {:?}", talk.sent_methods());
        assert_eq!(sent[0], sent[1], "{name}: the same words, the same picture, the same link");
        assert_eq!(kinds(&sent[1]), ["text", "image", "resource_link"], "{name}");
        assert_ne!(talk.sent.iter().filter(|line| line["method"] == "session/prompt").map(|line| line["id"].clone()).collect::<Vec<_>>()[0], last_id(&talk), "{name}: as another request");
        assert_eq!(rows(&talk.heard()), 0, "{name}: and not as another message");
    }
}

#[test]
fn a_turn_that_the_agent_refused_for_its_picture_is_never_sent_again_by_itself_and_a_message_without_it_goes_as_it_is() {
    for (name, options, wire) in both() {
        let mut talk = begun(options(), &heard_in(wire));
        talk.engine.tries_again_by(on, None);
        let (picture, notes) = files("claude-codex-refused");
        say(&mut talk, "look at these", &[&picture, &notes]);
        fail(&mut talk, TOO_LARGE);
        let told = talk.heard();
        assert!(!talk.engine.waits_to_retry(), "{name}: a bad request is not the service's failure: {told:?}");
        for _ in 0..6 {
            pass(&mut talk, 30);
        }
        assert_eq!(prompts(&talk).len(), 1, "{name}: nothing goes again by itself: {:?}", talk.sent_methods());
        // The person tries again without the picture: the words and the file go as a message of their own, once.
        talk.heard();
        say(&mut talk, "without the picture", &[&notes]);
        let sent = prompts(&talk);
        assert_eq!(sent.len(), 2, "{name}");
        assert_eq!(kinds(&sent[1]), ["text", "resource_link"], "{name}: {:?}", sent[1]);
        assert_eq!(sent[1][0]["text"], "without the picture", "{name}");
    }
}
