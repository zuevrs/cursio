//! The AIR extensions of the two bridges that Cursio starts (`claude-agent-acp`, `codex-acp`; `acp::air`, `build317_air_extensions_first`).
//!
//! A bridge that is told in `initialize` that the client takes its extensions says more: the goal of the session, what the person writes next, a typed record of a
//! failure, the value it recommends for a setting, the numbers of a compaction. Each is read by its exact key, an agent with no such bridge is told nothing and its request
//! is what it was, and a value that is not well made reads as none. A stand-in agent is a list of messages, never a real one.

use super::*;

const CLAUDE: &str = "claude-agent-acp";
const CODEX: &str = "codex-acp";

/// What Claude Code's bridge says of itself in `initialize`: its goal takes `set` and `clear`.
fn claude_air() -> Value {
    json!({"version": 1, "capabilities": ["sessionFailure", "recommendedValue", "contextCompaction"], "goal": {"version": 1, "controlMethod": "_session/goal", "actions": ["set", "clear"]}})
}

/// What Codex's says: its goal takes all four.
fn codex_air() -> Value {
    json!({"version": 1, "capabilities": ["sessionFailure", "recommendedValue"], "goal": {"version": 1, "controlMethod": "_session/goal", "actions": ["set", "pause", "resume", "clear"]}})
}

fn started(program: &str) -> Talk {
    let mut talk = Talk::new(Options { command: vec![program.into()], ..chatty() });
    talk.ev(Ev::Start);
    talk
}

/// A Thread of `program` that is up, with the answers of the bridge: `air` is what its `initialize` says of its extensions and `session` is what `session/new` answers.
fn bridge_with(program: &str, air: Value, session: Value, prompt: Option<&str>) -> Talk {
    let mut talk = Talk::new(Options { command: vec![program.into()], prompt: prompt.map(str::to_string), ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": program, "version": "1"},
        "agentCapabilities": {},
        "authMethods": [],
        "_meta": {"jetbrains": {"air": air}},
    }}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": session}));
    talk
}

/// `bridge_with` for a Thread that is asked nothing: what it told while it came up is let go of.
fn bridge(program: &str, air: Value) -> Talk {
    let mut talk = bridge_with(program, air, json!({"sessionId": "s1"}), None);
    talk.heard();
    talk
}

/// What a window made of what it was told, as it keeps it.
fn log_of(events: Vec<chat::Event>) -> chat::ChatLog {
    let mut log = chat::ChatLog::default();
    for event in events {
        log.apply(event);
    }
    log
}

fn info(meta: Value) -> Value {
    json!({"sessionUpdate": "session_info_update", "_meta": meta})
}

fn goal_update(goal: Value) -> Value {
    info(json!({"jetbrains": {"air": {"goal": goal}}}))
}

fn suggestion_update(list: Value) -> Value {
    info(json!({"promptSuggestions": {"suggestions": list}}))
}

fn failure_meta(id: &str, revision: u64, severity: &str, title: &str) -> Value {
    json!({"jetbrains": {"air": {"sessionFailure": {
        "id": id, "revision": revision, "category": "limit", "severity": severity, "title": title, "details": "resets at 5pm", "actions": ["retry", "login", "teleport", "retry"],
    }}}})
}

fn goal_told(told: &[chat::Event]) -> Option<Option<chat::Goal>> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Goal { goal } => Some(goal.clone()),
        _ => None,
    })
}

fn suggestion_told(told: &[chat::Event]) -> Option<Option<String>> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Suggestion { text } => Some(text.clone()),
        _ => None,
    })
}

fn notes(told: &[chat::Event]) -> Vec<(String, bool)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad } => Some((text.clone(), *bad)),
            _ => None,
        })
        .collect()
}

// ---- item 1: what is said in `initialize`

#[test]
fn the_two_bridges_are_told_which_extensions_the_thread_takes() {
    for program in [CLAUDE, CODEX] {
        let talk = started(program);
        assert_eq!(talk.sent[0]["method"], "initialize");
        assert_eq!(
            talk.sent[0]["params"]["clientCapabilities"]["_meta"]["jetbrains"],
            json!({"air": {"version": 1, "capabilities": ["sessionFailure", "recommendedValue"]}}),
            "{program}: only what something in the Thread reads"
        );
        // What was said before stays as it was beside it.
        assert_eq!(talk.sent[0]["params"]["clientCapabilities"]["_meta"]["parameterizedModelPicker"], json!(true));
    }
}

#[test]
fn an_agent_with_no_such_bridge_is_told_nothing_of_them_and_its_request_is_what_it_was() {
    let cards: Vec<&'static crate::vendors::VendorSpec> = crate::vendors::all().iter().map(|id| id.spec()).collect();
    let (with, without): (Vec<&'static crate::vendors::VendorSpec>, Vec<&'static crate::vendors::VendorSpec>) =
        cards.into_iter().partition(|card| !card.air.is_empty());
    assert_eq!(with.len(), 2, "two agents have a bridge with these extensions");
    assert_eq!(without.len(), 7, "the other seven are told nothing");
    for card in without {
        let talk = started(card.binaries[0]);
        let line = talk.sent[0].to_string();
        assert!(!line.contains("jetbrains") && !line.contains("\"air\""), "{}: {line}", card.display_name);
        let meta = talk.sent[0]["params"]["clientCapabilities"]["_meta"].as_object().expect("the meta that was always said");
        for key in meta.keys() {
            assert!(["parameterizedModelPicker", "subagents", "terminal-auth"].contains(&key.as_str()), "{}: a key that was not said before: {key}", card.display_name);
        }
    }
}

#[test]
fn what_the_agent_says_of_its_goal_is_kept_for_the_session_and_only_what_cursio_speaks() {
    let talk = bridge(CLAUDE, claude_air());
    assert_eq!(talk.engine.air.capabilities, ["sessionFailure", "recommendedValue", "contextCompaction"]);
    assert!(talk.engine.air.takes_goal("set") && talk.engine.air.takes_goal("clear"), "{:?}", talk.engine.air);
    assert!(!talk.engine.air.takes_goal("pause") && !talk.engine.air.takes_goal("resume"), "Claude Code lists no pause: no button for it");
    let talk = bridge(CODEX, codex_air());
    assert!(["set", "pause", "resume", "clear"].iter().all(|action| talk.engine.air.takes_goal(action)), "{:?}", talk.engine.air);
    // Nothing said, a goal that is no object, a method that is not Cursio's, an action that Cursio does not send, a list that is none: no action is taken.
    let none = [
        ("null", Value::Null),
        ("no goal", json!({"capabilities": []})),
        ("a goal that is no object", json!({"goal": 3})),
        ("another method", json!({"goal": {"controlMethod": "other/goal", "actions": ["set", "clear"]}})),
        ("an action Cursio does not send", json!({"goal": {"controlMethod": "_session/goal", "actions": ["teleport", 7, null]}})),
        ("a list that is none", json!({"goal": {"controlMethod": "_session/goal", "actions": "clear"}})),
        ("capabilities that are no list", json!({"capabilities": "x"})),
    ];
    for (how, air) in none {
        let talk = bridge(CODEX, air);
        assert!(["set", "pause", "resume", "clear"].iter().all(|action| !talk.engine.air.takes_goal(action)), "{how}: {:?}", talk.engine.air);
    }
}
