//! The chat file that a Gemini CLI would have kept of a recording's session, for the second start of the recording.
//!
//! A real Gemini CLI tells a call that its session is loaded again by the name of its tool (`ReadFile`, `Shell`) and no more, and its own chat file of the session holds the rest (`vendors::gemini_replayed`). A
//! recording is the lines of the wire and has no such file, so a second start of Gemini CLI could never say what the first said. The file is made here from the two starts, in the shape that a real 0.73.0 was SEEN to
//! write (`vendors/gemini_replayed_tests.rs`): for each call that both starts have, the tool by its kind, what the model gave it as the first start says it (the place of a read, the title of a shell, the file of a
//! write) and the words that a shell printed as the program gave them to its model, with the display name that the second start titles the call with. It is put in a home of its own for the length of one case, and
//! the card finds it where it finds the program's own: by the folder of the Thread (`/tmp/work`) and the id of the session.

use super::*;
use serde_json::{Value, json};

/// What the first start said of one call, all its frames together.
#[derive(Default)]
struct Live {
    kind: String,
    title: String,
    place: Option<String>,
    written: Option<String>,
    printed: Option<String>,
}

/// A home made for one case: the home that the card is told to use (`GEMINI_CLI_HOME`), which is gone when the test ends.
pub(super) struct ChatHome {
    pub(super) person: String,
}

/// The calls of the first start, in the order they began, by id.
fn live_calls(first: &[Step]) -> Vec<(String, Live)> {
    let mut calls: Vec<(String, Live)> = Vec::new();
    for step in first {
        let Step::Agent(line) = step else { continue };
        let update = &line["params"]["update"];
        let (Some("tool_call" | "tool_call_update"), Some(id)) = (update["sessionUpdate"].as_str(), update["toolCallId"].as_str()) else { continue };
        let at = match calls.iter().position(|(known, _)| known == id) {
            Some(at) => at,
            None => {
                calls.push((id.to_string(), Live::default()));
                calls.len() - 1
            }
        };
        let call = &mut calls[at].1;
        if let Some(kind) = update["kind"].as_str() {
            call.kind = kind.to_string();
        }
        if let Some(title) = update["title"].as_str().filter(|title| !title.is_empty()) {
            call.title = title.to_string();
        }
        if let Some(place) = update["locations"][0]["path"].as_str() {
            call.place = Some(place.to_string());
        }
        for block in update["content"].as_array().into_iter().flatten() {
            match block["type"].as_str() {
                Some("diff") => call.written = block["path"].as_str().map(str::to_string),
                Some("content") => call.printed = block["content"]["text"].as_str().map(str::to_string),
                _ => {}
            }
        }
    }
    calls
}

/// What the second start titles each call with, by id.
fn display_names(second: &[Step]) -> HashMap<String, String> {
    let mut names = HashMap::new();
    for step in second {
        let Step::Agent(line) = step else { continue };
        let update = &line["params"]["update"];
        if let (Some("tool_call"), Some(id), Some(title)) = (update["sessionUpdate"].as_str(), update["toolCallId"].as_str(), update["title"].as_str()) {
            names.insert(id.to_string(), title.to_string());
        }
    }
    names
}

/// The calls as the program lists them in the record of its answer once they ended well.
fn listed(first: &[Step], second: &[Step]) -> Vec<Value> {
    let names = display_names(second);
    let mut entries = Vec::new();
    for (id, call) in live_calls(first) {
        let Some(display) = names.get(&id) else { continue };
        let (name, args, output) = match call.kind.as_str() {
            "read" => ("read_file", json!({"file_path": call.place.clone().unwrap_or_default()}), "the file's words".to_string()),
            "execute" => {
                let printed = call.printed.clone().filter(|words| !words.starts_with("[current working directory"));
                ("run_shell_command", json!({"command": call.title}), format!("<untrusted_context>\nOutput: {}\nProcess Group PGID: 4242\n</untrusted_context>", printed.unwrap_or_default()))
            }
            "edit" => ("write_file", json!({"file_path": call.written.clone().or(call.place.clone()).unwrap_or_default()}), "Successfully wrote the file.".to_string()),
            _ => continue,
        };
        entries.push(json!({
            "id": id, "name": name, "args": args, "displayName": display, "status": "success",
            "result": [{"functionResponse": {"id": id, "name": name, "response": {"output": output}}}], "resultDisplay": ""
        }));
    }
    entries
}

/// The home of Gemini CLI that holds the chat file of the recording's session, where the recording has calls that a card can say again. `None` for a recording with none.
pub(super) fn chat_home(first: &[Step], second: &[Step], session: &str) -> Option<ChatHome> {
    let entries = listed(first, second);
    if entries.is_empty() {
        return None;
    }
    let person = crate::testkit::scratch::fresh("gemini-chat-of-a-recording");
    let gemini = person.join(".gemini");
    let chats = gemini.join("tmp/work/chats");
    std::fs::create_dir_all(&chats).ok()?;
    std::fs::write(gemini.join("projects.json"), json!({"projects": {"/tmp/work": "work"}}).to_string()).ok()?;
    std::fs::write(gemini.join("tmp/work/.project_root"), "/tmp/work").ok()?;
    let ending: String = session.chars().take(8).collect();
    let header = json!({"sessionId": session, "projectHash": "0".repeat(64), "startTime": "2026-12-12T00:00:00.000Z", "lastUpdated": "2026-12-12T00:00:00.000Z", "kind": "main"});
    let answer = json!({"id": "g1", "timestamp": "2026-12-12T00:00:01.000Z", "type": "gemini", "content": "", "toolCalls": entries});
    std::fs::write(chats.join(format!("session-2026-12-12T00-00-{ending}.jsonl")), format!("{header}\n{answer}\n")).ok()?;
    Some(ChatHome { person: person.to_string_lossy().into_owned() })
}
