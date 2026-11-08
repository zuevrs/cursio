//! The level of effort that a Claude Code whose own settings force one is told through the door its adapter opens (`build196_claude_pick_beats_forced`, e1 and e2; A635, A656).
//!
//! A person's `CLAUDE_CODE_EFFORT_LEVEL` beats the adapter's `session/set_config_option effort`, the `--effort` flag and the process's own environment, so a pick in the Thread did
//! nothing and the footer said so in a sentence that named the variable (`.par/ref/claude_effort/`). What beats the person's file is the flag layer's `env`: claude-agent-acp 0.99.0 reads
//! `_meta.claudeCode.options.settings` of `session/new`, `session/load`, `session/resume` and `session/fork` as the flag layer's settings, and rebuilds its program (the history kept) when
//! they differ from the ones the session was made with. So the level goes in that `_meta` at every start, and a pick goes there too, by a `session/resume` between two turns (e2).
//!
//! Nothing here starts an agent: the adapter is a stand-in that says what the recorded one says of itself (`wires/claude-0.99.0-handshake.jsonl`), the person's home is a folder of the test
//! and the environment is pinned empty.

use super::*;
use crate::procinfo::{HomePin, pin_home_in_test};
use crate::vendors::forced_effort::{EnvPin, pin_environment_in_test};

const KEY: &str = "CLAUDE_CODE_EFFORT_LEVEL";

/// What the agent's request says for a level: the settings of the flag layer, which outrank the person's file.
fn meta(level: &str) -> Value {
    json!({"claudeCode": {"options": {"settings": {"env": {KEY: level}}}}})
}

/// A person at a home of the test: its settings file (when `forces` says a level) and a folder to work in. The environment is pinned to none.
struct Person {
    cwd: PathBuf,
    _home: HomePin,
    _environment: EnvPin,
}

impl Person {
    fn at(name: &str, forces: Option<&str>) -> Person {
        let base = crate::testkit::scratch::fresh(name);
        let (home, cwd) = (base.join("home"), base.join("project"));
        std::fs::create_dir_all(home.join(".claude")).unwrap();
        std::fs::create_dir_all(&cwd).unwrap();
        if let Some(level) = forces {
            std::fs::write(home.join(".claude/settings.json"), format!(r#"{{"model":"x","env":{{"{KEY}":"{level}"}}}}"#)).unwrap();
        }
        Person { cwd, _home: pin_home_in_test(home), _environment: pin_environment_in_test(&[]) }
    }
}

/// What the recorded Claude adapter says it can do.
fn claude_can() -> Value {
    json!({"loadSession": true, "sessionCapabilities": {"additionalDirectories": {}, "close": {}, "fork": {}, "list": {}, "resume": {}}})
}

/// What an adapter of Claude Code says of itself.
fn adapter(version: &str) -> Value {
    json!({"name": "@agentclientprotocol/claude-agent-acp", "title": "Claude Agent", "version": version})
}

/// A Thread of the agent run by `program`, in `cwd`, whose adapter said `info` and `capabilities`: with what it sent first.
fn begun(program: &str, cwd: &Path, info: Value, capabilities: Value, options: Options) -> Talk {
    let mut talk = Talk::new(Options { command: vec![program.into(), "--acp".into()], cwd: cwd.to_path_buf(), ..options });
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": info, "agentCapabilities": capabilities, "authMethods": []}}));
    talk
}

fn request_of<'a>(talk: &'a Talk, method: &str) -> &'a Value {
    talk.sent.iter().find(|line| line["method"] == method).unwrap_or_else(|| panic!("no {method} was sent; sent: {:?}", talk.sent_methods()))
}

#[test]
fn a_forced_level_is_told_in_the_meta_of_every_request_that_opens_a_session_and_only_where_the_adapter_has_the_door() {
    let person = Person::at("door-start", Some("max"));
    let claude = "/opt/fake/claude";

    // A new session.
    let talk = begun(claude, &person.cwd, adapter("0.99.0"), claude_can(), chatty());
    assert_eq!(request_of(&talk, "session/new")["params"]["_meta"], meta("max"), "session/new: {:?}", talk.sent);
    // The same words for a newer adapter (the door stays open).
    let talk = begun(claude, &person.cwd, adapter("0.100.2"), claude_can(), chatty());
    assert_eq!(request_of(&talk, "session/new")["params"]["_meta"], meta("max"), "an adapter after 0.99.0");

    // Going back to a session: `session/load` where the agent can, `session/resume` where it can only go on.
    let talk = begun(claude, &person.cwd, adapter("0.99.0"), claude_can(), Options { resume: Some("old".into()), ..chatty() });
    assert_eq!(request_of(&talk, "session/load")["params"]["_meta"], meta("max"), "session/load");
    let resume_only = json!({"sessionCapabilities": {"resume": {}}});
    let talk = begun(claude, &person.cwd, adapter("0.99.0"), resume_only, Options { resume: Some("old".into()), ..chatty() });
    assert_eq!(request_of(&talk, "session/resume")["params"]["_meta"], meta("max"), "session/resume");

    // A fork, and the session that is made of it and gone back to.
    let mut talk = begun(claude, &person.cwd, adapter("0.99.0"), claude_can(), Options { fork: Some("source".into()), ..chatty() });
    assert_eq!(request_of(&talk, "session/fork")["params"]["_meta"], meta("max"), "session/fork");
    talk.hears(json!({"jsonrpc": "2.0", "id": last_id(&talk), "result": {"sessionId": "made"}}));
    let load = request_of(&talk, "session/load");
    assert_eq!((load["params"]["sessionId"].as_str(), &load["params"]["_meta"]), (Some("made"), &meta("max")), "the fork is gone back to: {load}");

    // No door: an adapter before 0.99.0 reads no such `_meta`, another agent has no such setting, and a folder that is not here is not looked at.
    let old = begun(claude, &person.cwd, adapter("0.84.0"), claude_can(), chatty());
    assert!(request_of(&old, "session/new")["params"].get("_meta").is_none(), "an adapter of 0.84.0: {:?}", old.sent);
    let codex = begun("/opt/fake/codex", &person.cwd, json!({"name": "codex-acp", "title": "Codex", "version": "0.121.0"}), claude_can(), chatty());
    assert!(request_of(&codex, "session/new")["params"].get("_meta").is_none(), "Codex: {:?}", codex.sent);
    let away = begun(claude, Path::new("/work/project"), adapter("0.99.0"), claude_can(), chatty());
    assert!(request_of(&away, "session/new")["params"].get("_meta").is_none(), "a folder that is not on this computer: {:?}", away.sent);
    // And an adapter that did not say who it is (a stand-in, a name that is not the one the card knows).
    let other = begun(claude, &person.cwd, json!({"name": "fake", "title": "Fake Agent", "version": "9.9.9"}), claude_can(), chatty());
    assert!(request_of(&other, "session/new")["params"].get("_meta").is_none(), "another adapter: {:?}", other.sent);

    // A person whose settings force nothing is told nothing, as it always was.
    let free = Person::at("door-free", None);
    let talk = begun(claude, &free.cwd, adapter("0.99.0"), claude_can(), chatty());
    assert!(request_of(&talk, "session/new")["params"].get("_meta").is_none(), "no level is forced: {:?}", talk.sent);
}
