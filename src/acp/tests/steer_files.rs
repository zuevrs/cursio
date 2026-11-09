//! A message with a file that is sent with "Send now" (b441, the family of T3 Code #25837: a message that waits is neither lost nor sent twice).
//! Codex's `turn/steer` carries the words of a message and nothing else, so a file that went with them was dropped without a word while the
//! Thread showed the message as sent with it. A stand-in agent, never a real one.

use super::*;

/// A text file in a folder of this run's own, and its path as the window says it.
#[cfg(unix)]
fn a_note(folder: &str) -> String {
    let dir = crate::testkit::scratch::fresh(folder);
    let path = dir.join("notes.txt");
    std::fs::write(&path, "the plan\n").unwrap();
    path.to_string_lossy().into_owned()
}

/// A Thread with Codex at work on `first`, and this message waiting behind it with its file.
#[cfg(unix)]
fn at_work_with_a_file(folder: &str, words: &str) -> (Talk, String) {
    let file = a_note(folder);
    let mut talk = Talk::new(Options { command: vec!["npx".into(), "-y".into(), "@agentclientprotocol/codex-acp".into()], prompt: Some("first".into()), ..chatty() });
    talk.up();
    talk.says(chat::Input::Say { text: words.into(), files: vec![file.clone()] });
    talk.heard();
    (talk, file)
}

/// The frames, of the methods that can carry a message, that name this file.
#[cfg(unix)]
fn frames_with(talk: &Talk, file: &str) -> Vec<String> {
    talk.sent
        .iter()
        .filter(|line| matches!(line["method"].as_str(), Some("turn/steer" | "session/prompt" | "_session/steering")) && line.to_string().contains(file))
        .map(|line| line["method"].as_str().unwrap_or_default().to_string())
        .collect()
}

#[cfg(unix)]
#[test]
fn a_message_with_a_file_that_is_sent_now_to_codex_reaches_the_agent_with_its_file() {
    let (mut talk, file) = at_work_with_a_file("steer-files-codex", "read these notes");
    talk.says(chat::Input::SendNow { at: 0, text: "read these notes".into() });
    // Whichever way the message goes, the agent has the file with it, and the message goes once. Taken into the turn: the agent answers the
    // request and the turn ends by itself. Sent after a stop: the agent stops, and the message is the turn that comes next.
    match talk.sent.iter().find(|line| line["method"] == "turn/steer").cloned() {
        Some(steer) => {
            talk.hears(json!({"jsonrpc": "2.0", "id": steer["id"], "result": {"turnId": "turn-1"}}));
            talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
        }
        None => talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}})),
    }
    let steered = talk.sent.iter().filter(|line| line["method"] == "turn/steer").count();
    let prompted = prompts_sent(&talk).iter().filter(|words| words.contains("read these notes")).count();
    assert_eq!(steered + prompted, 1, "the message goes once: {:?}", talk.sent_methods());
    assert_eq!(frames_with(&talk, &file).len(), 1, "the file goes with it, in the one frame: {:?}", talk.sent_methods());
}

#[test]
fn a_message_with_no_file_is_still_steered_into_the_turn_of_codex() {
    let mut talk = Talk::new(Options { command: vec!["npx".into(), "-y".into(), "@agentclientprotocol/codex-acp".into()], prompt: Some("first".into()), ..chatty() });
    talk.up();
    talk.says(chat::Input::Say { text: "read these notes".into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 0, text: "read these notes".into() });
    let steers: Vec<&Value> = talk.sent.iter().filter(|line| line["method"] == "turn/steer").collect();
    assert_eq!(steers.len(), 1, "{:?}", talk.sent_methods());
    assert_eq!(steers[0]["params"]["input"][0]["text"], "read these notes");
    assert_eq!(talk.sent_methods().iter().filter(|method| *method == "session/cancel").count(), 0, "the turn is not stopped for it");
}
