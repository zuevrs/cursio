//! What a command is FOR lands on the `Tool` that the Thread keeps, for the row of the command to say (his A1038a): the `description` that Claude Code's `Bash` and OpenCode's `bash`
//! carry beside the `command`, as one call of an adapter says it and as the recorded sessions of the two agents say it (`src/vendors/traces/`, the lines that the agent sent, replayed
//! through the engine as the window would be told them). A call that says nothing has none, and no other agent's recorded session carries a description of a command (Codex,
//! Cursor Agent, pi, omp and Hermes have none that runs a command at all), so what they are given is a call with a title and no words. The telling itself, once and again if it
//! changes, is `command_description`.

use super::*;
use crate::chat::{ChatLog, Item};

/// A conversation of a Thread, begun, with what the window was told so far taken away.
fn thread() -> Talk {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk
}

/// The Thread that the window keeps of what it was told.
fn log_of(told: Vec<chat::Event>) -> ChatLog {
    let mut log = ChatLog::default();
    for event in told {
        log.apply(event);
    }
    log
}

/// What each command of the Thread says it is for, by call, in order.
fn purposes(log: &ChatLog) -> Vec<(String, Option<String>)> {
    log.items
        .iter()
        .filter_map(|item| match item {
            Item::Tool(tool) if tool.kind == "execute" => Some((tool.id.clone(), tool.purpose.clone())),
            _ => None,
        })
        .collect()
}

/// The lines that an agent sent in a recorded session, told to a Thread as they came: the `session/update`s, and nothing that is not one.
fn replay(lines: &str) -> ChatLog {
    let mut talk = thread();
    let mut told = Vec::new();
    for line in lines.lines().filter(|line| !line.trim().is_empty()) {
        let message: Value = serde_json::from_str(line).expect("a line of a recorded session is JSON");
        if message["method"] == "session/update" {
            talk.update(message["params"]["update"].clone());
            told.extend(talk.heard());
        }
    }
    log_of(told)
}

#[test]
fn a_call_that_carries_a_description_gives_its_tool_the_words_in_every_state_it_is_in() {
    let mut talk = thread();
    let mut told = Vec::new();
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "b1", "title": "cargo build --release", "kind": "execute", "status": "in_progress",
        "rawInput": {"command": "cargo build --release", "description": "Builds the binary the e2e run needs"}}));
    told.extend(talk.heard());
    assert_eq!(purposes(&log_of(told.clone())), [("b1".to_string(), Some("Builds the binary the e2e run needs".to_string()))], "at work");
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "b1", "status": "completed"}));
    told.extend(talk.heard());
    let log = log_of(told.clone());
    assert_eq!(purposes(&log), [("b1".to_string(), Some("Builds the binary the e2e run needs".to_string()))], "and over");
    let state = log.items.iter().find_map(|item| match item {
        Item::Tool(tool) => Some(tool.state),
        _ => None,
    });
    assert_eq!(state, Some(crate::chat::ToolState::Done), "the call is over, and keeps its words");
    // A call that comes over already, as every call of a session that is told again does.
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "b2", "title": "ls src", "kind": "execute", "status": "completed",
        "rawInput": {"command": "ls src", "description": "List the sources"}}));
    told.extend(talk.heard());
    assert_eq!(purposes(&log_of(told))[1], ("b2".to_string(), Some("List the sources".to_string())), "a call that was over when it was first told");
}

#[test]
fn a_call_that_says_nothing_has_none_and_only_a_command_has_any() {
    let mut talk = thread();
    let mut told = Vec::new();
    for (id, kind, input) in [
        ("b1", "execute", json!({"command": "ls -la src"})),
        ("b2", "execute", json!({"command": "ls", "description": "   "})),
        ("b3", "execute", json!({"command": "ls", "description": 7})),
        ("r1", "read", json!({"path": "src/main.rs", "description": "Reads the entry point"})),
        ("o1", "other", json!({"command": "ls", "description": "Lists the sources"})),
    ] {
        talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": id, "title": "ls -la src", "kind": kind, "status": "completed", "rawInput": input}));
        told.extend(talk.heard());
    }
    let log = log_of(told);
    assert!(
        log.items.iter().all(|item| !matches!(item, Item::Tool(tool) if tool.purpose.is_some())),
        "no call says what it is for: {:?}",
        log.items.iter().filter_map(|item| match item { Item::Tool(tool) => Some((&tool.id, &tool.purpose)), _ => None }).collect::<Vec<_>>()
    );
}

#[test]
fn the_recorded_session_of_claude_code_says_what_its_first_command_is_for_and_its_others_say_nothing() {
    // `Bash` carries a `description` beside its `command`: `List src` for the `ls`, and none for the build and the tests that come after it.
    let log = replay(include_str!("../../vendors/traces/claude/claude_rows.jsonl"));
    let says = purposes(&log);
    assert_eq!(says.first(), Some(&("r1".to_string(), Some("List src".to_string()))), "{says:?}");
    assert!(says.len() >= 3, "the recording has three commands: {says:?}");
    assert!(says[1..].iter().all(|(_, words)| words.is_none()), "the others say nothing, and are not given their command line: {says:?}");
}

#[test]
fn the_recorded_session_of_opencode_says_what_each_of_its_commands_is_for() {
    // `bash` carries a `description` beside its `command` (`oc-false`: `Fails with exit 1`), and the command is the title of the call, not its words.
    let log = replay(include_str!("../../vendors/traces/opencode/opencode_bash.jsonl"));
    assert_eq!(
        purposes(&log),
        [("oc-b1".to_string(), Some("Fails with exit 1".to_string())), ("oc-b2".to_string(), Some("Succeeds with exit 0".to_string()))]
    );
    let titles: Vec<_> = log.items.iter().filter_map(|item| match item { Item::Tool(tool) if tool.kind == "execute" => Some(tool.title.as_str()), _ => None }).collect();
    assert_eq!(titles, ["oc-false", "oc-true"], "the command is the title of the call, and the purpose is never made of it");
}
