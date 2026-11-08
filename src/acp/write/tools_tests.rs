//! The hidden one-off session is offered no built-in tool, and its sign-in is left alone (`fix137` i10, first with `settingSources: []`, taken back
//! after the REAL check C48 of 2026-10-29 and made `tools: []`).
//!
//! The real adapter (`claude-agent-acp` 0.99.0), one press for each shape of `session/new`: `settingSources: []` was answered `Authentication
//! required` for a person who signs in through the `env` block of `~/.claude/settings.json` and saved about 3,000 of 24,600 input tokens; `tools: []`
//! kept the sign-in and brought the input to 3,655 tokens (the tools' definitions were the rest). A client may send `_meta.claudeCode.options` in
//! `session/new`; that is a fact of Claude's card (`one_off_session_meta`, a method with a default of nothing), asked only by the one-off session:
//! the Thread's own session keeps its tools, and its `session/new` says nothing of it (`src/acp/tests/steer_claude.rs`).

use super::*;
use crate::testkit::scratch::Scratch;
use crate::vendors::{VendorId, VendorSpec, acp_vendor};

fn heard(value: Value) -> Message {
    parse(&value.to_string()).expect("a message")
}

/// The `session/new` that a scribe with this card says, once the agent has answered `initialize`.
fn new_session_said(card: Option<&'static VendorSpec>) -> Value {
    let mut scribe = Scribe::new("/tmp/folder-of-its-own", "q").with_card(card);
    let hello: Value = serde_json::from_str(&scribe.begin()).expect("a line of JSON");
    assert_eq!(hello["method"], "initialize");
    let lines = scribe.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentCapabilities": {}}})));
    assert_eq!(lines.len(), 1, "{lines:?}");
    let new: Value = serde_json::from_str(&lines[0]).expect("a line of JSON");
    assert_eq!(new["method"], "session/new");
    new
}

#[test]
fn the_one_off_session_of_claude_code_is_offered_no_built_in_tool_and_nothing_is_said_of_its_settings() {
    let new = new_session_said(Some(VendorId::Claude.spec()));
    assert_eq!(
        new["params"],
        json!({"cwd": "/tmp/folder-of-its-own", "mcpServers": [], "_meta": {"claudeCode": {"options": {"tools": []}}}}),
        "a folder of its own, none of Cursio's tools, and no built-in tool of the agent's"
    );
    // The key is THERE and holds an empty list: absent, it would be the whole preset, and null is not a list.
    let tools = &new["params"]["_meta"]["claudeCode"]["options"]["tools"];
    assert!(tools.as_array().is_some_and(Vec::is_empty), "{tools}");
    // And the settings are NOT touched: `settingSources: []` took away the sign-in that lives in the `env` of `~/.claude/settings.json` (C48).
    assert!(!new.to_string().contains("settingSources"), "{new}");
}

#[test]
fn no_other_card_and_no_card_at_all_changes_what_the_one_off_session_asks() {
    let plain = json!({"cwd": "/tmp/folder-of-its-own", "mcpServers": []});
    assert_eq!(new_session_said(None)["params"], plain, "an agent that no card knows");
    for id in VendorId::ALL {
        if id == VendorId::Claude {
            continue;
        }
        assert_eq!(new_session_said(Some(id.spec()))["params"], plain, "{}", id.spec().key);
    }
}

#[test]
fn only_the_card_of_claude_code_has_the_method_and_the_default_of_every_other_is_nothing() {
    for id in VendorId::ALL {
        let spec = id.spec();
        assert_eq!(spec.acp_quirks.one_off_session_meta().is_some(), id == VendorId::Claude, "{}", spec.key);
    }
}

#[cfg(unix)]
#[test]
fn the_card_of_the_agent_is_found_from_the_program_that_runs_it_as_the_question_finds_it() {
    let words = |line: &[&str]| line.iter().map(|word| word.to_string()).collect::<Vec<_>>();
    let key = |line: &[&str]| acp_vendor(&words(line), "", false).map(|card| card.key);
    assert_eq!(key(&["npx", "-y", "@agentclientprotocol/claude-agent-acp"]), Some("claude"));
    assert_eq!(key(&["/usr/local/bin/claude-agent-acp"]), Some("claude"));
    assert_eq!(key(&["sh", "/tmp/somewhere/claude-agent-acp"]), Some("claude"));
    assert_eq!(key(&["sh", "-c", "echo hello"]), None);
    // Every card is found by its own program, and only Claude Code's asks for less (no built-in tool).
    for id in VendorId::ALL {
        let spec = id.spec();
        let found = acp_vendor(&words(&[spec.binaries[0]]), "", false).unwrap_or_else(|| panic!("no card for {}", spec.binaries[0]));
        assert_eq!(found.key, spec.key);
    }
}

// ---- through a program ------------------------------------------------------------------------

/// A program to run as the agent: an `sh` script that is named as an adapter is, staged by a rename (the program that runs it is `sh`, so the
/// file is only read), that logs the line of `session/new` it was sent to `log`, and answers.
fn stand_in(dir: &Path, name: &str, log: &Path) -> Vec<String> {
    let body = format!(
        r#"
read -r init
printf '%s\n' '{{"jsonrpc":"2.0","id":1,"result":{{"protocolVersion":1,"agentCapabilities":{{}}}}}}'
read -r new
printf '%s\n' "$new" > '{log}'
printf '%s\n' '{{"jsonrpc":"2.0","id":2,"result":{{"sessionId":"s1"}}}}'
read -r prompt
printf '%s\n' '{{"jsonrpc":"2.0","method":"session/update","params":{{"sessionId":"s1","update":{{"sessionUpdate":"agent_message_chunk","content":{{"type":"text","text":"Add the thing"}}}}}}}}'
printf '%s\n' '{{"jsonrpc":"2.0","id":3,"result":{{"stopReason":"end_turn"}}}}'
read -r rest
"#,
        log = log.display()
    );
    let path = dir.join(name);
    let staged = dir.join(format!("{name}.part"));
    std::fs::write(&staged, body).unwrap();
    std::fs::rename(&staged, &path).unwrap();
    vec!["sh".to_string(), path.to_string_lossy().into_owned()]
}

/// What the program was sent as `session/new`, parsed.
fn sent_as_new_session(command: &[String], log: &Path) -> Value {
    let answer = write_within_in(command, "q", Duration::from_secs(20), &AtomicBool::new(false), None);
    assert_eq!(answer, Ok("Add the thing".to_string()));
    let line = std::fs::read_to_string(log).expect("the program was sent a session/new");
    let new: Value = serde_json::from_str(line.trim()).expect("a line of JSON");
    assert_eq!(new["method"], "session/new");
    new
}

#[test]
fn a_program_that_is_claude_codes_adapter_is_sent_the_empty_tools_list_in_the_session_of_the_question() {
    let scratch = Scratch::new("write-setting-sources");
    let dir = scratch.create();
    let log = dir.join("told.log");
    let command = stand_in(dir, "claude-agent-acp", &log);
    let new = sent_as_new_session(&command, &log);
    assert_eq!(new["params"]["_meta"], json!({"claudeCode": {"options": {"tools": []}}}));
    assert!(!new.to_string().contains("settingSources"), "{new}");
}

#[test]
fn a_program_that_is_no_card_of_ours_is_sent_a_session_that_is_the_same_as_ever() {
    let scratch = Scratch::new("write-setting-sources-none");
    let dir = scratch.create();
    let log = dir.join("told.log");
    let command = stand_in(dir, "some-other-agent", &log);
    let new = sent_as_new_session(&command, &log);
    assert!(new["params"].get("_meta").is_none(), "{new}");
    assert_eq!(new["params"]["mcpServers"], json!([]));
    assert!(new["params"]["cwd"].is_string());
}
