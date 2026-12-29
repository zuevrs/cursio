//! The recorded go-backs that the cards of Droid, Antigravity, Gemini CLI, Grok, Hermes Agent and Devin name in their `wake` line (`traces/NAME/NAME_resume.jsonl`).
//!
//! Each file is what a real agent sent in two runs of its own program (2026-12-09 for the first four, 2026-12-11 for the last two), in the order a Thread meets it: its answer to `initialize` from the run that began a
//! session and was told a word to keep, then, from a second process that went back to that session by `session/load`, the old answer told again, the answer to the load, the words of the next answer and the end of that
//! turn. The next answer spells the word that only the first turn had been given, so the session came back with what was said in it. (The files of Hermes Agent and Devin keep the rows that the load replayed and the
//! thoughts too; Hermes Agent also kept the word with its own memory tool, so its go-back is shown by those rows and the next answer together.) These are files: no agent runs here.

use super::VendorId;
use super::wake::Wake;
use serde_json::Value;

/// The card and the file of its recorded go-back.
const GO_BACKS: [(VendorId, &str); 6] = [
    (VendorId::Droid, "droid/droid_resume.jsonl"),
    (VendorId::Antigravity, "antigravity/antigravity_resume.jsonl"),
    (VendorId::Gemini, "gemini/gemini_resume.jsonl"),
    (VendorId::Grok, "grok/grok_resume.jsonl"),
    (VendorId::Hermes, "hermes/hermes_resume.jsonl"),
    (VendorId::Devin, "devin/devin_resume.jsonl"),
];

/// What the first run was told to keep and the second run was asked for.
const WORD: &str = "PELICAN-4721";

fn lines_of(file: &str) -> Vec<Value> {
    let path = crate::testkit::tree::root().join("core/src/vendors/traces").join(file);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("{}: {why}", path.display()));
    text.lines().filter(|line| !line.trim().is_empty()).map(|line| serde_json::from_str(line).unwrap_or_else(|why| panic!("{file}: {why}: {line}"))).collect()
}

/// The text of a piece of an answer that the agent sent, none for any other line.
fn chunk_of(line: &Value) -> Option<&str> {
    let update = &line["params"]["update"];
    (update["sessionUpdate"] == "agent_message_chunk").then(|| update["content"]["text"].as_str()).flatten()
}

#[test]
fn each_card_that_comes_back_by_session_load_names_a_recorded_go_back_that_shows_it() {
    for (id, file) in GO_BACKS {
        let name = id.spec().display_name;
        assert!(matches!(id.spec().wake, Wake::Load), "{name}: the card says `Load`, which this file is the evidence of");
        let lines = lines_of(file);
        // The handshake says that the agent loads a session.
        assert_eq!(lines[0]["id"], 1, "{name}: the first line is the answer to `initialize`");
        assert_eq!(lines[0]["result"]["agentCapabilities"]["loadSession"], true, "{name}: its handshake says `loadSession`");
        // The load was answered and nothing in the go-back was refused; the old answer was told again before the load's own answer.
        let load = lines.iter().position(|line| line["id"] == 2 && line.get("result").is_some()).unwrap_or_else(|| panic!("{name}: the answer to `session/load` is not in the file"));
        assert!(lines.iter().all(|line| line.get("error").is_none()), "{name}: nothing in the go-back was refused");
        let told_again: String = lines[1..load].iter().filter_map(chunk_of).collect();
        assert_eq!(told_again, "OK", "{name}: the first answer came back with the session");
        // The next answer holds the word that only the first turn had been given, and the turn ended as a turn does.
        let answer: String = lines[load + 1..].iter().filter_map(chunk_of).collect();
        assert!(answer.contains(WORD), "{name}: the next answer says {answer:?}");
        let end = lines.last().expect("the end of the turn");
        assert_eq!((end["id"].clone(), end["result"]["stopReason"].clone()), (Value::from(3), Value::from("end_turn")), "{name}: the file ends with the turn");
    }
}
