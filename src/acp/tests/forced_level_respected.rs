//! A Claude Code whose own settings force a level of effort is left to them (`fix294_claude_forced_level_respected`; A635, A656, A675).
//!
//! Claude Code itself ranks `CLAUDE_CODE_EFFORT_LEVEL` above every pick (its docs: the variable, the level picked in a session, `--effort`, the settings), and nobody else reaches into the
//! person's file to beat a level that the person forced there on purpose (`.par/ref/claude_effort/others.md`). `build196` had a door for it, the flag layer's `env` in the `_meta` of the
//! requests that open a session; it is out. What is left is what the Thread SAYS: the chip says the level that is in force, the menu says in one line where it is set and has no slider, and
//! nothing is told to the adapter to beat the file. The stand-in is the adapter that the door was made for (`claude-agent-acp` 0.99.0, the first to read those settings), so that a request that
//! carried them would be seen.
//!
//! Nothing here starts an agent: the adapter is a stand-in that says what the recorded one says of itself (`wires/claude-0.99.0-handshake.jsonl`), the person's home is a folder of the test
//! and the environment is pinned empty.

use super::*;
use crate::chat_options::{self, ForcedLevel};
use crate::procinfo::{HomePin, pin_home_in_test};
use crate::vendors::forced_effort::{EnvPin, pin_environment_in_test};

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
            std::fs::write(home.join(".claude/settings.json"), format!(r#"{{"model":"x","env":{{"CLAUDE_CODE_EFFORT_LEVEL":"{level}"}}}}"#)).unwrap();
        }
        Person { cwd, _home: pin_home_in_test(home), _environment: pin_environment_in_test(&[]) }
    }
}

/// What the recorded Claude adapter says it can do.
fn claude_can() -> Value {
    json!({"loadSession": true, "sessionCapabilities": {"additionalDirectories": {}, "close": {}, "fork": {}, "list": {}, "resume": {}}})
}

/// What the adapter that the door was made for says of itself.
fn adapter() -> Value {
    json!({"name": "@agentclientprotocol/claude-agent-acp", "title": "Claude Agent", "version": "0.99.0"})
}

/// A Thread of Claude Code in `cwd`, with what its adapter sent first.
fn begun(cwd: &Path, capabilities: Value, options: Options) -> Talk {
    let mut talk = Talk::new(Options { command: vec!["/opt/fake/claude".into(), "--acp".into()], cwd: cwd.to_path_buf(), ..options });
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": adapter(), "agentCapabilities": capabilities, "authMethods": []}}));
    talk
}

/// What the adapter says of the session it made: the model, and the effort at the adapter's own `default`, whatever the environment its program runs in says.
fn session_made() -> Value {
    json!({"sessionId": "s1", "configOptions": [
        {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "sonnet",
         "options": [{"value": "sonnet", "name": "Sonnet"}, {"value": "opus", "name": "Opus"}]},
        {"id": "effort", "name": "Effort", "category": "thought_level", "type": "select", "currentValue": "default",
         "options": [{"value": "default", "name": "Default"}, {"value": "low", "name": "Low"}, {"value": "medium", "name": "Medium"},
                     {"value": "high", "name": "High"}, {"value": "xhigh", "name": "Xhigh"}, {"value": "max", "name": "Max"}]},
    ]})
}

/// A Thread of Claude Code that is up, with a session.
fn up(person: &Person) -> Talk {
    let mut talk = begun(&person.cwd, claude_can(), chatty());
    talk.hears(json!({"jsonrpc": "2.0", "id": last_id(&talk), "result": session_made()}));
    talk
}

/// The footer that the window draws for the Thread, from what the engine told it: `chat_options::footer_in` of the log's agent, options and folder, as `calm_rows` asks it.
fn footer_of(talk: &Talk) -> chat_options::Footer {
    let mut log = chat::ChatLog::default();
    for event in &talk.chat {
        log.apply(event.clone());
    }
    assert!(log.ready, "the Thread is up: {:?}", talk.chat);
    chat_options::footer_in(&log.who, &log.settings, log.folder_text_here(true).as_deref(), log.level_door)
}

fn no_meta(talk: &Talk, method: &str) {
    let request = talk.sent.iter().find(|line| line["method"] == method).unwrap_or_else(|| panic!("no {method} was sent; sent: {:?}", talk.sent_methods()));
    assert!(request["params"].get("_meta").is_none(), "{method} carries settings for the agent: {request}");
}

#[test]
fn a_level_that_the_persons_settings_force_is_said_as_it_stands_and_nothing_is_told_to_the_adapter_to_beat_it() {
    let person = Person::at("respected-forced", Some("max"));

    // No request that opens a session or goes back to one carries settings of the flag layer, for the adapter that the door was made for as for any other.
    no_meta(&begun(&person.cwd, claude_can(), chatty()), "session/new");
    no_meta(&begun(&person.cwd, claude_can(), Options { resume: Some("old".into()), ..chatty() }), "session/load");
    no_meta(&begun(&person.cwd, json!({"sessionCapabilities": {"resume": {}}}), Options { resume: Some("old".into()), ..chatty() }), "session/resume");
    let mut fork = begun(&person.cwd, claude_can(), Options { fork: Some("source".into()), ..chatty() });
    no_meta(&fork, "session/fork");
    fork.hears(json!({"jsonrpc": "2.0", "id": last_id(&fork), "result": {"sessionId": "made"}}));
    no_meta(&fork, "session/load");

    // The Thread says what is so: the level in force on the chip (the adapter's own option says `default`), one line of where it is set with no variable's name in it, and no levels
    // to move, so no slider.
    let talk = up(&person);
    no_meta(&talk, "session/new");
    let model = footer_of(&talk).model.expect("a chip of the model");
    assert_eq!(model.level.as_deref(), Some("Max"), "the chip says the level that is in force");
    assert_eq!(model.forced, Some(ForcedLevel { name: "Max".into(), words: "Set in your Claude settings".into(), id: "effort".into() }), "{model:?}");
    assert!(model.levels.is_empty() && model.levels_id.is_none(), "no slider for a level that nothing can move: {model:?}");

    // The same person without the file keeps the slider's levels, a chip with no level (the adapter's own `default` is none) and no line.
    let free = Person::at("respected-free", None);
    let talk = up(&free);
    no_meta(&talk, "session/new");
    let model = footer_of(&talk).model.expect("a chip of the model");
    assert!(model.forced.is_none() && model.level.is_none(), "{model:?}");
    assert_eq!((model.levels_id.as_deref(), model.levels.len()), (Some("effort"), 6), "the levels are offered as they always were: {model:?}");
}
