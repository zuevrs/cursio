//! A picture attached in a Thread of dsh. dsh's own start (`wires/dsh-0.0.1-handshake.jsonl`, the real answer to `initialize` over its ACP profile) says that `promptCapabilities.image` is
//! false, so the Thread sends no image block to it: there is none that dsh would read. The person is never left to wonder: the field says it at once in one plain line (`refusal_words` of
//! the window), and where a picture still comes in a message, the Thread says in one line that it was not sent and names the agent.

use super::*;

/// The answer to `initialize` as dsh really sent it, the number being the one the window gave the request.
fn real_initialize() -> Value {
    for line in include_str!("wires/dsh-0.0.1-handshake.jsonl").lines() {
        let Ok(record) = serde_json::from_str::<Value>(line) else { continue };
        let Some(mut sent) = record["line"].as_str().and_then(|inner| serde_json::from_str::<Value>(inner).ok()) else { continue };
        if record["d"] == "<" && sent["result"]["agentCapabilities"].is_object() {
            sent["id"] = json!(1);
            return sent;
        }
    }
    panic!("the recorded start of dsh holds no answer to initialize");
}

#[test]
fn a_picture_attached_in_a_thread_of_dsh_is_not_sent_and_the_person_is_told_in_one_line() {
    let reply = real_initialize();
    assert_eq!(reply["result"]["agentCapabilities"]["promptCapabilities"]["image"], false, "dsh says in its own start that it takes no pictures: {reply}");
    let dir = std::env::temp_dir().join(format!("cursio-dsh-picture-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let picture = dir.join("shot.png");
    std::fs::write(&picture, [0x89, b'P', b'N', b'G']).unwrap();
    let mut talk = Talk::new(Options { command: vec!["dsh".into(), "acp".into()], ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(reply);
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    let began = talk.heard();
    talk.says(chat::Input::Say { text: "what is in this picture".into(), files: vec![picture.to_string_lossy().into_owned()] });
    let told = talk.heard();
    let prompt = talk.sent.iter().rev().find(|frame| frame["method"] == "session/prompt").map_or(Value::Null, |frame| frame["params"]["prompt"].clone());
    let _ = std::fs::remove_dir_all(&dir);
    assert!(began.iter().any(|event| matches!(event, chat::Event::Takes { image: false })), "the window is told that dsh takes no pictures: {began:?}");
    let blocks = prompt.as_array().unwrap_or_else(|| panic!("a prompt is a list of blocks: {prompt}"));
    assert_eq!(blocks[0], json!({"type": "text", "text": "what is in this picture"}), "the words go first: {prompt}");
    assert!(blocks.iter().all(|block| !matches!(block["type"].as_str(), Some("image" | "resource_link" | "resource"))), "no block stands for the picture: {prompt}");
    let notes: Vec<&str> = told.iter().filter_map(|event| if let chat::Event::Note { text, bad: true } = event { Some(text.as_str()) } else { None }).collect();
    assert_eq!(notes.len(), 1, "the picture that was left out is told in one line, not in none and not in two: {told:?}");
    assert!(notes[0].starts_with("shot.png was not sent: ") && notes[0].ends_with(" takes no pictures"), "{}", notes[0]);
}
