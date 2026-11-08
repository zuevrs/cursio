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

// ---- a pick of the effort (e2) ---------------------------------------------------------------------------------------------------------------

/// What the adapter says of the session it made: the model, and the effort at the adapter's own `default`, whatever the environment it runs in says.
fn options_at(effort: &str) -> Value {
    json!({"configOptions": [
        {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "sonnet",
         "options": [{"value": "sonnet", "name": "Sonnet"}, {"value": "opus", "name": "Opus"}]},
        {"id": "effort", "name": "Effort", "category": "thought_level", "type": "select", "currentValue": effort,
         "options": [{"value": "default", "name": "Default"}, {"value": "low", "name": "Low"}, {"value": "medium", "name": "Medium"},
                     {"value": "high", "name": "High"}, {"value": "xhigh", "name": "Xhigh"}, {"value": "max", "name": "Max"}]},
    ]})
}

/// A Thread of Claude Code that the person's file forces to `max`, up and at rest. `can` is what its adapter says it can do.
fn at_rest(person: &Person, can: Value) -> Talk {
    let mut talk = begun("/opt/fake/claude", &person.cwd, adapter("0.99.0"), can, chatty());
    let mut result = options_at("default");
    result["sessionId"] = json!("s1");
    talk.hears(json!({"jsonrpc": "2.0", "id": last_id(&talk), "result": result}));
    talk
}

fn pick(talk: &mut Talk, value: &str) {
    talk.says(chat::Input::Set { id: "effort".into(), value: value.into() });
}

fn say(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: Vec::new() });
}

/// The agent answers the request that was sent last, as it answers a session that it made again.
fn answers(talk: &mut Talk) {
    let id = last_id(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": options_at("default")}));
}

/// The turn that is at work ends well.
fn ends_turn(talk: &mut Talk) {
    let id = talk.sent.iter().rev().find(|line| line["method"] == "session/prompt").and_then(|line| line["id"].as_u64()).expect("a prompt was sent");
    talk.update(said("done"));
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
}

/// The effort that the chip holds, by the last settings that the window was told.
fn held(talk: &Talk) -> String {
    settings_told(&talk.chat).iter().find(|setting| setting.id == "effort").map(|setting| setting.current.clone()).expect("an effort among the settings")
}

/// The levels that the requests of `method` told, in the order they went (`-` for one that told none).
fn levels_told(talk: &Talk, method: &str) -> Vec<String> {
    let level = |line: &Value| line["params"]["_meta"]["claudeCode"]["options"]["settings"]["env"][KEY].as_str().unwrap_or("-").to_string();
    talk.sent.iter().filter(|line| line["method"] == method).map(level).collect()
}

#[test]
fn a_pick_of_the_effort_is_told_to_the_session_through_the_door_between_two_turns_and_falls_back_when_it_is_refused() {
    let person = Person::at("pick-door", Some("max"));
    let mut talk = at_rest(&person, claude_can());
    // The chip holds the level that was told at the start: the adapter's own option says `default`, whatever the environment that it runs in says.
    assert_eq!(held(&talk), "max", "{:?}", talk.chat);
    let asked = talk.sent.len();

    // A pick at rest is ONE request, `session/resume` of the session that the Thread has, with the level in the settings of the flag layer: no `session/set_config_option`.
    pick(&mut talk, "low");
    assert_eq!(talk.sent_methods()[asked..], ["session/resume"], "{:?}", talk.sent);
    let resume = talk.sent.last().unwrap().clone();
    assert_eq!((resume["params"]["sessionId"].as_str(), &resume["params"]["_meta"]), (Some("s1"), &meta("low")), "{resume}");
    assert_eq!(held(&talk), "low", "the chip shows the pick at once");
    answers(&mut talk);
    assert_eq!(held(&talk), "low", "what the adapter says of its option is not the level that it runs at");

    // The agent's own choice is no level: a pick of `Default` is told as `unset`.
    pick(&mut talk, "default");
    assert_eq!(levels_told(&talk, "session/resume"), ["low", "unset"]);
    answers(&mut talk);
    assert_eq!(held(&talk), "default");

    // A pick during a turn waits for the turn's end: the chip shows it, nothing is asked, and the turn goes on. Two picks are two requests, in the order they were made, the second
    // behind the answer to the first.
    say(&mut talk, "hello");
    let in_turn = talk.sent.len();
    pick(&mut talk, "medium");
    pick(&mut talk, "high");
    assert_eq!(talk.sent.len(), in_turn, "no request while the turn runs: {:?}", talk.sent_methods());
    assert_eq!(held(&talk), "high");
    ends_turn(&mut talk);
    assert_eq!(levels_told(&talk, "session/resume"), ["low", "unset", "medium"], "the first goes when the turn is over");
    assert_eq!(held(&talk), "high", "the chip does not go back to the pick that is on its way while another waits");
    // What is said while a pick is on its way waits for its answer.
    say(&mut talk, "again");
    assert_eq!(prompts_sent(&talk), ["hello"], "the message waits: {:?}", talk.sent_methods());
    answers(&mut talk);
    assert_eq!(levels_told(&talk, "session/resume"), ["low", "unset", "medium", "high"], "the second goes behind the answer to the first");
    assert_eq!(prompts_sent(&talk), ["hello"], "and the message waits for that one too");
    answers(&mut talk);
    assert_eq!(prompts_sent(&talk), ["hello", "again"], "the message goes when no pick is on its way");
    ends_turn(&mut talk);

    // A pick that the agent refuses falls back to what the chip held, with the line that says why, and the level that the program runs at is the one it had.
    pick(&mut talk, "xhigh");
    let refused = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": refused, "error": {"code": -32603, "message": "the program did not start again"}}));
    assert_eq!(held(&talk), "high");
    assert!(
        talk.chat.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text.contains("effort did not change to xhigh"))),
        "{:?}",
        talk.chat
    );
    pick(&mut talk, "low");
    assert_eq!(levels_told(&talk, "session/resume").last().map(String::as_str), Some("low"), "the next pick is asked as any other");
    assert_eq!(talk.sent_methods().iter().filter(|method| *method == "session/set_config_option").count(), 0, "no pick went the way that the file beats");
}

#[test]
fn an_agent_that_can_only_load_a_session_is_told_by_session_load_and_what_it_tells_again_is_not_told_again() {
    let person = Person::at("pick-load", Some("max"));
    let mut talk = at_rest(&person, json!({"loadSession": true, "sessionCapabilities": {}}));
    pick(&mut talk, "low");
    let load = talk.sent.last().unwrap().clone();
    assert_eq!((load["method"].as_str(), load["params"]["sessionId"].as_str(), &load["params"]["_meta"]), (Some("session/load"), Some("s1"), &meta("low")), "{load}");
    // The agent tells the whole session again before it answers: none of it is a row of the Thread a second time.
    in_session(&mut talk, "s1", user_said("u1", "an old question"));
    in_session(&mut talk, "s1", said("an old answer"));
    answers(&mut talk);
    let rows = format!("{:?}", talk.chat);
    assert!(!rows.contains("an old question") && !rows.contains("an old answer"), "{rows}");
    assert_eq!(held(&talk), "low");
}

#[test]
fn a_pick_is_the_threads_own_level_at_every_later_start_of_the_program_and_beats_the_file_there() {
    let person = Person::at("pick-start", Some("max"));
    let mut talk = Talk::new(Options { command: vec!["/opt/fake/claude".into(), "--acp".into()], cwd: person.cwd.clone(), ..chatty() });
    let hello = |talk: &mut Talk, id: u64| {
        talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"protocolVersion": 1, "agentInfo": adapter("0.99.0"), "agentCapabilities": claude_can(), "authMethods": []}}));
    };
    talk.ev(Ev::Start);
    hello(&mut talk, 1);
    let mut result = options_at("default");
    result["sessionId"] = json!("s1");
    talk.hears(json!({"jsonrpc": "2.0", "id": last_id(&talk), "result": result}));
    pick(&mut talk, "low");
    answers(&mut talk);
    // The agent is let go of and brought back: its program is begun again with the request that goes back to the session, and it is told the pick and not the file's level.
    talk.says(chat::Input::Sleep);
    assert_eq!(talk.sleeps, 1);
    say(&mut talk, "back");
    let id = last_id(&talk);
    hello(&mut talk, id);
    let load = talk.sent.last().unwrap().clone();
    assert_eq!((load["method"].as_str(), &load["params"]["_meta"]), (Some("session/load"), &meta("low")), "{load}");
}
