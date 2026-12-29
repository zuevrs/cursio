//! The text-only shape of a one-off question (`Shape::TextOnly`, b1652): a session of words only, with a short system text of Cursio's in the place of the agent's own, no tool, no tool server of the person's, no
//! suggestion of a next prompt and, unless the switch says `keep`, none of the person's settings. It is behind a switch that is off unless the environment turns it on, and OFF is every question as it was asked until
//! now. Nothing here measures what it costs: that is one real request, and no test makes one (a stand-in adapter that records what it was sent stands in the agent's place).
//!
//! The settings are a word of the switch of their own because the real adapter answered `Authentication required` to a session with `settingSources: []` for a person who signs in through the `env` of
//! `~/.claude/settings.json` (C48, `tools_tests.rs`).

use super::*;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
use crate::vendors::{VendorId, VendorSpec};

fn heard(value: Value) -> Message {
    parse(&value.to_string()).expect("a message")
}

/// What Claude Code's adapter says in `initialize` about the system prompt it takes (`agentCapabilities.sessionCapabilities`): both ways, to add and to replace.
const OVERRIDING: &str = r#"{"sessionCapabilities":{"systemPrompt":{"mode":{"override":{}}}}}"#;

fn overriding() -> Value {
    serde_json::from_str(OVERRIDING).expect("a line of JSON")
}

const BARE: Shape = Shape::TextOnly { keep_settings: false };
const KEEPING: Shape = Shape::TextOnly { keep_settings: true };

/// The params of the `session/new` that a scribe with this card and this shape says, once the agent has answered `initialize` with `capabilities`.
fn new_session_said(card: Option<&'static VendorSpec>, shape: Shape, capabilities: Value) -> Value {
    let mut scribe = Scribe::new("/tmp/folder-of-its-own", "q").with_card(card).with_shape(shape);
    let hello: Value = serde_json::from_str(&scribe.begin()).expect("a line of JSON");
    assert_eq!(hello["method"], "initialize");
    let lines = scribe.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentCapabilities": capabilities}})));
    assert_eq!(lines.len(), 1, "{lines:?}");
    let new: Value = serde_json::from_str(&lines[0]).expect("a line of JSON");
    assert_eq!(new["method"], "session/new");
    new["params"].clone()
}

/// The session of a one-off question that is asked as it always was: the folder, no tool server, and what Claude Code's card adds (no built-in tool).
fn as_it_was_for_claude() -> Value {
    json!({"cwd": "/tmp/folder-of-its-own", "mcpServers": [], "_meta": {"claudeCode": {"options": {"tools": []}}}})
}

/// The system prompt field that the text-only shape sends: Cursio's own short text in the mode that replaces the agent's.
fn replacing() -> Value {
    json!({"mode": "override", "content": [{"type": "text", "text": TEXT_ONLY_SYSTEM}]})
}

#[test]
fn the_switch_is_off_unless_a_word_that_is_understood_turns_it_on() {
    assert_eq!(Shape::from_word(None), Shape::Full);
    for word in ["", "  ", "0", "off", "false", "no", "nope", "text-only", "2", "tru", "ye"] {
        assert_eq!(Shape::from_word(Some(word)), Shape::Full, "{word:?}");
    }
    for word in ["1", "on", "true", "yes", " ON ", "True", "YES"] {
        assert_eq!(Shape::from_word(Some(word)), BARE, "{word:?}");
    }
    for word in ["keep", " Keep ", "KEEP"] {
        assert_eq!(Shape::from_word(Some(word)), KEEPING, "{word:?}");
    }
    // A scribe that was told nothing of a shape, and the shape of a question that is asked in a test, are the one that was always made.
    assert_eq!(Shape::now(), Shape::Full);
    assert_eq!(Scribe::new("/tmp", "q").shape, Shape::Full);
}

#[test]
fn the_text_only_session_of_claude_code_has_no_tool_no_tool_server_no_settings_and_the_short_system_text() {
    let params = new_session_said(Some(VendorId::Claude.spec()), BARE, overriding());
    assert_eq!(
        params,
        json!({
            "cwd": "/tmp/folder-of-its-own",
            "mcpServers": [],
            "systemPrompt": replacing(),
            "_meta": {"claudeCode": {"options": {"tools": [], "strictMcpConfig": true, "promptSuggestions": false, "settingSources": []}}},
        })
    );
    // The key of the tools is THERE and holds an empty list: absent, it would be the whole preset, and null is not a list.
    let tools = &params["_meta"]["claudeCode"]["options"]["tools"];
    assert!(tools.as_array().is_some_and(Vec::is_empty), "{tools}");
    // The system text is one block of text, in the mode that replaces the agent's own and never the one that adds to it.
    assert_eq!(params["systemPrompt"]["mode"], "override");
    assert_eq!(params["systemPrompt"]["content"].as_array().map(Vec::len), Some(1));
}

#[test]
fn the_word_that_keeps_the_settings_leaves_only_them_in_and_changes_nothing_else() {
    let kept = new_session_said(Some(VendorId::Claude.spec()), KEEPING, overriding());
    let mut bare = new_session_said(Some(VendorId::Claude.spec()), BARE, overriding());
    assert!(!kept.to_string().contains("settingSources"), "the sign-in of a person who keeps it in those settings stays: {kept}");
    bare["_meta"]["claudeCode"]["options"].as_object_mut().expect("options").remove("settingSources");
    assert_eq!(kept, bare, "the two ways differ in the settings alone");
}

#[test]
fn an_agent_that_does_not_plainly_say_it_takes_a_replacement_is_asked_as_it_always_was_whatever_the_shape() {
    let says = [
        json!({}),
        // Codex's adapter takes a prompt to add to its own and no more.
        json!({"sessionCapabilities": {"systemPrompt": {}}}),
        json!({"sessionCapabilities": {"systemPrompt": null}}),
        json!({"sessionCapabilities": {"systemPrompt": {"mode": {}}}}),
        json!({"sessionCapabilities": {"systemPrompt": {"mode": {"override": null}}}}),
        json!({"sessionCapabilities": {"systemPrompt": {"mode": {"override": true}}}}),
        json!({"sessionCapabilities": {"systemPrompt": {"mode": {"append": {}}}}}),
        json!({"sessionCapabilities": {"delete": {}}}),
        json!("systemPrompt"),
    ];
    for capabilities in says {
        for shape in [BARE, KEEPING] {
            let params = new_session_said(Some(VendorId::Claude.spec()), shape, capabilities.clone());
            assert_eq!(params, as_it_was_for_claude(), "{shape:?} with {capabilities}");
            assert_eq!(params, new_session_said(Some(VendorId::Claude.spec()), Shape::Full, capabilities.clone()));
        }
    }
}

#[test]
fn switched_off_a_question_is_asked_exactly_as_it_was_even_of_an_agent_that_takes_a_replacement() {
    assert_eq!(new_session_said(Some(VendorId::Claude.spec()), Shape::Full, overriding()), as_it_was_for_claude());
    let plain = json!({"cwd": "/tmp/folder-of-its-own", "mcpServers": []});
    assert_eq!(new_session_said(None, Shape::Full, overriding()), plain, "an agent that no card knows");
    for id in VendorId::ALL {
        if id != VendorId::Claude {
            assert_eq!(new_session_said(Some(id.spec()), Shape::Full, overriding()), plain, "{}", id.spec().key);
        }
    }
    // A scribe that is never given a shape asks the same as one that is given `Full`.
    let mut scribe = Scribe::new("/tmp/folder-of-its-own", "q").with_card(Some(VendorId::Claude.spec()));
    let _ = scribe.begin();
    let lines = scribe.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentCapabilities": overriding()}})));
    let new: Value = serde_json::from_str(&lines[0]).expect("a line of JSON");
    assert_eq!(new["params"], as_it_was_for_claude());
}

#[test]
fn an_agent_that_takes_a_replacement_and_has_no_more_in_its_card_is_sent_the_system_text_and_nothing_else_is_changed() {
    let only_the_text = json!({"cwd": "/tmp/folder-of-its-own", "mcpServers": [], "systemPrompt": replacing()});
    assert_eq!(new_session_said(None, BARE, overriding()), only_the_text, "an agent that no card knows");
    for id in VendorId::ALL {
        if id != VendorId::Claude {
            for shape in [BARE, KEEPING] {
                assert_eq!(new_session_said(Some(id.spec()), shape, overriding()), only_the_text, "{} {shape:?}", id.spec().key);
            }
        }
    }
}

#[test]
fn only_the_card_of_claude_code_has_a_text_only_meta_and_it_keeps_the_empty_tools_of_the_one_off_session() {
    for id in VendorId::ALL {
        let spec = id.spec();
        for keep_settings in [false, true] {
            assert_eq!(spec.acp_quirks.one_off_text_only_meta(keep_settings).is_some(), id == VendorId::Claude, "{}", spec.key);
        }
    }
    let claude = VendorId::Claude.spec();
    let tools_of = |meta: Option<Value>| meta.expect("Claude's card has it")["claudeCode"]["options"]["tools"].clone();
    let asked_today = tools_of(claude.acp_quirks.one_off_session_meta());
    assert_eq!(tools_of(claude.acp_quirks.one_off_text_only_meta(false)), asked_today);
    assert_eq!(tools_of(claude.acp_quirks.one_off_text_only_meta(true)), asked_today);
    assert_eq!(asked_today, json!([]));
}

#[test]
fn the_system_text_is_one_short_paragraph_that_names_the_job_and_gives_no_order_about_tools_to_use() {
    // About 70 tokens, where the agent's own is thousands: a bound that a longer text would break, so that it stays short.
    assert!(TEXT_ONLY_SYSTEM.chars().count() <= 450, "{} characters", TEXT_ONLY_SYSTEM.chars().count());
    assert!(!TEXT_ONLY_SYSTEM.contains('\n'));
    assert!(TEXT_ONLY_SYSTEM.contains("commit message") && TEXT_ONLY_SYSTEM.contains("pull request"));
    assert!(TEXT_ONLY_SYSTEM.contains("no tools"));
}

#[test]
fn what_the_agent_says_it_takes_is_read_from_the_part_of_the_answer_that_says_what_it_can_do() {
    assert!(replaces_system_prompt(&overriding()));
    assert!(!replaces_system_prompt(&json!({})));
    assert!(!replaces_system_prompt(&json!(null)));
    assert!(!replaces_system_prompt(&json!({"sessionCapabilities": {"systemPrompt": {"mode": {"override": 1}}}})));
    // The field that is sent is the one that the Thread's own never is: it replaces and does not add.
    assert_eq!(override_prompt("words"), json!({"mode": "override", "content": [{"type": "text", "text": "words"}]}));
    assert_eq!(crate::acp::system_paragraph::system_prompt("words")["mode"], "append");
}

// ---- through a program ------------------------------------------------------------------------

/// A program to run as the agent: a script that is named as an adapter is, staged by a rename (the program that runs it only reads the file), that answers `initialize` with `capabilities`, logs the line of
/// `session/new` it was sent to `log`, and answers the question (`testkit::agent_program`).
#[cfg(unix)]
fn stand_in(dir: &Path, name: &str, log: &Path, capabilities: &str) -> Vec<String> {
    let init = format!(r#"{{"jsonrpc":"2.0","id":1,"result":{{"protocolVersion":1,"agentCapabilities":{capabilities}}}}}"#);
    let body = format!(
        r#"
read -r init
printf '%s\n' '{init}'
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
    crate::testkit::agent_program::staged(dir, name, &body)
}

/// The params of the `session/new` that the program was sent when the question was asked in `shape`, without the folder (which is a new one for each question).
#[cfg(unix)]
fn sent_to(command: &[String], log: &Path, shape: Shape) -> Value {
    let wrote = write_within_shaped(command, "q", Duration::from_secs(20), &AtomicBool::new(false), None, None, shape);
    assert_eq!(wrote.answer, Ok("Add the thing".to_string()));
    let line = std::fs::read_to_string(log).expect("the program was sent a session/new");
    let new: Value = serde_json::from_str(line.trim()).expect("a line of JSON");
    assert_eq!(new["method"], "session/new");
    let mut params = new["params"].clone();
    assert!(params["cwd"].is_string(), "{params}");
    params.as_object_mut().expect("params").remove("cwd");
    params
}

#[cfg(unix)]
#[test]
fn a_stand_in_adapter_of_claude_code_is_sent_the_text_only_session_when_it_says_it_takes_a_replacement() {
    let scratch = Scratch::new("write-text-only-claude");
    let dir = scratch.create();
    let log = dir.join("told.log");
    let command = stand_in(dir, "claude-agent-acp", &log, OVERRIDING);
    assert_eq!(
        sent_to(&command, &log, BARE),
        json!({
            "mcpServers": [],
            "systemPrompt": replacing(),
            "_meta": {"claudeCode": {"options": {"tools": [], "strictMcpConfig": true, "promptSuggestions": false, "settingSources": []}}},
        })
    );
    let kept = sent_to(&command, &log, KEEPING);
    assert!(!kept.to_string().contains("settingSources"), "{kept}");
    assert_eq!(kept["systemPrompt"], replacing());
    assert_eq!(kept["mcpServers"], json!([]));
}

#[cfg(unix)]
#[test]
fn a_stand_in_adapter_is_sent_what_it_was_always_sent_when_the_switch_is_off_or_it_does_not_take_a_replacement() {
    let scratch = Scratch::new("write-text-only-off");
    let dir = scratch.create();
    let log = dir.join("told.log");
    let taking = stand_in(dir, "claude-agent-acp", &log, OVERRIDING);
    let as_was = json!({"mcpServers": [], "_meta": {"claudeCode": {"options": {"tools": []}}}});
    assert_eq!(sent_to(&taking, &log, Shape::Full), as_was, "switched off");
    // The way that the window asks (`write_within_in`, which reads the switch: off in a test) sends the same.
    let wrote = write_within_in(&taking, "q", Duration::from_secs(20), &AtomicBool::new(false), None);
    assert_eq!(wrote, Ok("Add the thing".to_string()));
    let line = std::fs::read_to_string(&log).expect("sent");
    let new: Value = serde_json::from_str(line.trim()).expect("a line of JSON");
    assert!(new["params"].get("systemPrompt").is_none(), "{new}");
    assert_eq!(new["params"]["_meta"], as_was["_meta"]);
    // On, and an agent that says nothing of a replacement: asked as it was.
    let scratch = Scratch::new("write-text-only-silent");
    let dir = scratch.create();
    let log = dir.join("told.log");
    let silent = stand_in(dir, "claude-agent-acp", &log, "{}");
    assert_eq!(sent_to(&silent, &log, BARE), as_was);
    assert_eq!(sent_to(&silent, &log, KEEPING), as_was);
}

#[cfg(unix)]
#[test]
fn a_stand_in_that_no_card_knows_is_sent_the_system_text_alone_in_the_text_only_shape_and_nothing_when_off() {
    let scratch = Scratch::new("write-text-only-none");
    let dir = scratch.create();
    let log = dir.join("told.log");
    let command = stand_in(dir, "some-other-agent", &log, OVERRIDING);
    assert_eq!(sent_to(&command, &log, BARE), json!({"mcpServers": [], "systemPrompt": replacing()}));
    assert_eq!(sent_to(&command, &log, Shape::Full), json!({"mcpServers": []}));
}
