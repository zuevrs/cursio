//! The hidden one-off session asks the agent as a Thread does and adds nothing to `session/new` (`fix137` i10, taken back in r127 after the
//! REAL check C48 of 2026-10-29).
//!
//! i10 sent Claude Code's adapter `_meta.claudeCode.options.settingSources: []` so that a question of a few words would load none of the person's
//! settings. The real adapter (`claude-agent-acp` 0.99.0) then answered the prompt `Authentication required` (-32000) for a person who signs in
//! through the `env` block of `~/.claude/settings.json` (a token and a base URL: how a proxy, and Cursio's own router, are reached), and the saving
//! with the sign-in kept was about 3,000 of 24,600 input tokens: the rest is Claude Code's own prompt and tools. A stand-in could not say so,
//! because it takes any request; this test only keeps the request as it was.

use super::*;
use crate::testkit::scratch::Scratch;

/// A program to run as the agent: an `sh` script named as an adapter is, staged by a rename (the program that runs it is `sh`, so the file is
/// only read), that logs the line of `session/new` it was sent to `log`, and answers.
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
fn a_program_that_is_claude_codes_adapter_is_sent_no_meta_and_no_settings_list_in_the_session_of_the_question() {
    let scratch = Scratch::new("write-signin");
    let dir = scratch.create();
    let log = dir.join("told.log");
    let command = stand_in(dir, "claude-agent-acp", &log);
    let new = sent_as_new_session(&command, &log);
    assert!(new["params"].get("_meta").is_none(), "a person's sign-in may live in the settings the adapter reads: {new}");
    assert!(!new.to_string().contains("settingSources"), "{new}");
    assert_eq!(new["params"]["mcpServers"], json!([]));
    assert!(new["params"]["cwd"].is_string());
}

#[test]
fn a_program_that_is_no_card_of_ours_is_sent_the_same_session() {
    let scratch = Scratch::new("write-signin-none");
    let dir = scratch.create();
    let log = dir.join("told.log");
    let command = stand_in(dir, "some-other-agent", &log);
    let new = sent_as_new_session(&command, &log);
    assert!(new["params"].get("_meta").is_none(), "{new}");
    assert_eq!(new["params"]["mcpServers"], json!([]));
}
