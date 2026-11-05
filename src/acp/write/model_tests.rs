//! The model that a one-off question may be answered by (`[small_job_model]`): `Scribe` switches the new session to it before the question where the
//! agent lists it, in the two ways a Thread asks the same, and in every other case the question goes on with the agent's own model and says so.

use super::*;
use crate::testkit::scratch::Scratch;

fn heard(value: Value) -> Message {
    parse(&value.to_string()).expect("a message")
}

fn said_to_agent(lines: Vec<String>) -> Vec<Value> {
    lines.iter().map(|line| serde_json::from_str(line).expect("a line of JSON")).collect()
}

/// A scribe that wants `model`, taken through `initialize` and up to the answer of `session/new`, which is `made`: what it says next.
fn after_session(model: Option<&str>, made: Value) -> (Scribe, Vec<Value>) {
    let mut scribe = Scribe::new("/tmp/folder-of-its-own", "write a subject").with_model(model);
    let hello = said_to_agent(vec![scribe.begin()]);
    assert_eq!(hello[0]["method"], "initialize");
    let session = said_to_agent(scribe.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentCapabilities": {}}}))));
    assert_eq!(session[0]["method"], "session/new");
    let next = said_to_agent(scribe.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "result": made}))));
    (scribe, next)
}

fn by_options() -> Value {
    json!({"sessionId": "s1", "configOptions": [
        {"id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": "default", "options": [{"value": "default", "name": "Default"}]},
        {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "sonnet", "options": [
            {"value": "sonnet", "name": "Sonnet"}, {"value": "haiku", "name": "Haiku"}]},
    ]})
}

fn by_models() -> Value {
    json!({"sessionId": "s1", "models": {"currentModelId": "big", "availableModels": [
        {"modelId": "big", "name": "Big"}, {"modelId": "small", "name": "Small"}]}})
}

#[test]
fn no_model_asked_for_is_how_it_always_was() {
    let (scribe, next) = after_session(None, by_options());
    assert_eq!(next[0]["method"], "session/prompt", "no switch is asked for");
    assert_eq!(scribe.model_used(), ModelUsed::Own);
    let (scribe, next) = after_session(Some("  "), by_options());
    assert_eq!(next[0]["method"], "session/prompt", "an empty word is no model");
    assert_eq!(scribe.model_used(), ModelUsed::Own);
}

#[test]
fn a_model_in_the_options_of_the_session_is_set_the_way_a_thread_sets_it_and_then_the_question_goes() {
    let (mut scribe, next) = after_session(Some("haiku"), by_options());
    assert_eq!(next.len(), 1);
    assert_eq!(next[0]["method"], "session/set_config_option");
    assert_eq!(next[0]["params"], json!({"sessionId": "s1", "configId": "model", "value": "haiku"}));
    // The question waits for the agent's word to the switch.
    assert!(!scribe.over());
    let id = next[0]["id"].as_u64().unwrap();
    let prompt = said_to_agent(scribe.hear(heard(json!({"jsonrpc": "2.0", "id": id, "result": {}}))));
    assert_eq!(prompt[0]["method"], "session/prompt");
    assert_eq!(prompt[0]["params"], json!({"sessionId": "s1", "prompt": [{"type": "text", "text": "write a subject"}]}));
    assert_eq!(scribe.model_used(), ModelUsed::Asked);
}

#[test]
fn an_older_agent_that_lists_models_is_asked_with_set_model() {
    let (mut scribe, next) = after_session(Some("small"), by_models());
    assert_eq!(next[0]["method"], "session/set_model");
    assert_eq!(next[0]["params"], json!({"sessionId": "s1", "modelId": "small"}));
    let id = next[0]["id"].as_u64().unwrap();
    let prompt = said_to_agent(scribe.hear(heard(json!({"jsonrpc": "2.0", "id": id, "result": null}))));
    assert_eq!(prompt[0]["method"], "session/prompt");
    assert_eq!(scribe.model_used(), ModelUsed::Asked);
}

#[test]
fn a_session_that_has_the_model_already_is_not_asked_to_switch() {
    let (scribe, next) = after_session(Some("sonnet"), by_options());
    assert_eq!(next[0]["method"], "session/prompt");
    assert_eq!(scribe.model_used(), ModelUsed::Asked);
    let (scribe, next) = after_session(Some("big"), by_models());
    assert_eq!(next[0]["method"], "session/prompt");
    assert_eq!(scribe.model_used(), ModelUsed::Asked);
}

#[test]
fn a_model_the_agent_does_not_list_is_no_failure_and_the_agents_own_model_answers() {
    let (scribe, next) = after_session(Some("gone"), by_options());
    assert_eq!(next[0]["method"], "session/prompt", "the question is asked at once");
    assert_eq!(scribe.model_used(), ModelUsed::NotListed);
    let (scribe, next) = after_session(Some("gone"), by_models());
    assert_eq!(next[0]["method"], "session/prompt");
    assert_eq!(scribe.model_used(), ModelUsed::NotListed);
    // An agent that lists no model at all has nothing to switch.
    let (scribe, next) = after_session(Some("haiku"), json!({"sessionId": "s1"}));
    assert_eq!(next[0]["method"], "session/prompt");
    assert_eq!(scribe.model_used(), ModelUsed::NotListed);
}

#[test]
fn a_model_in_a_group_of_the_options_counts_as_listed() {
    let made = json!({"sessionId": "s1", "configOptions": [{"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "a", "options": [
        {"name": "Fast ones", "options": [{"value": "b", "name": "B"}]}, {"value": "a", "name": "A"}]}]});
    let (_, next) = after_session(Some("b"), made);
    assert_eq!(next[0]["method"], "session/set_config_option");
    assert_eq!(next[0]["params"]["value"], "b");
}

#[test]
fn an_agent_that_refuses_the_switch_still_answers_the_question_and_its_reason_is_kept_on_one_line() {
    let (mut scribe, next) = after_session(Some("haiku"), by_options());
    let id = next[0]["id"].as_u64().unwrap();
    let prompt = said_to_agent(scribe.hear(heard(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32602, "message": "model\nis not   available"}}))));
    assert_eq!(prompt[0]["method"], "session/prompt", "a refused switch does not end the question");
    match scribe.model_used() {
        ModelUsed::Refused(why) => assert!(why.contains("model is not available"), "{why}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn what_the_agent_says_while_the_switch_is_waited_for_is_not_part_of_the_answer() {
    let (mut scribe, next) = after_session(Some("haiku"), by_options());
    let id = next[0]["id"].as_u64().unwrap();
    // A piece of the agent's own talk before the question is none of the words asked for.
    let stray = heard(json!({"jsonrpc": "2.0", "method": "session/update", "params": {
        "sessionId": "s1", "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "hello"}}}}));
    assert!(scribe.hear(stray).is_empty());
    let prompt = said_to_agent(scribe.hear(heard(json!({"jsonrpc": "2.0", "id": id, "result": {}}))));
    let ask = prompt[0]["id"].as_u64().unwrap();
    assert!(scribe.hear(heard(json!({"jsonrpc": "2.0", "method": "session/update", "params": {
        "sessionId": "s1", "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Add the thing"}}}}))).is_empty());
    assert!(scribe.hear(heard(json!({"jsonrpc": "2.0", "id": ask, "result": {"stopReason": "end_turn"}}))).is_empty());
    assert_eq!(scribe.finish(), Ok("Add the thing".to_string()));
}

// ---- through a program ------------------------------------------------------------------------

fn agent(dir: &Path, name: &str, body: &str) -> Vec<String> {
    let path = dir.join(name);
    let staged = dir.join(format!("{name}.part"));
    std::fs::write(&staged, body).unwrap();
    std::fs::rename(&staged, &path).unwrap();
    vec!["sh".to_string(), path.to_string_lossy().into_owned()]
}

/// The `session/new` result of the stand-in that lists two models, with `sonnet` the one that the session has.
const SESSION_WITH_MODELS: &str = r#"{"sessionId":"s1","configOptions":[{"id":"model","name":"Model","category":"model","type":"select","currentValue":"sonnet","options":[{"value":"sonnet","name":"Sonnet"},{"value":"haiku","name":"Haiku"}]}]}"#;

const SAYS_AN_ANSWER: &str = r#"printf '%s\n' '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"Add the thing"}}}}'"#;

/// A stand-in that lists `session`, is asked to switch (`switch`: it says yes to it) or not, answers the question, and writes down each request
/// that reached it after `session/new`, one line each, in `log`.
fn stand_in(session: &str, switch: bool, log: &Path) -> String {
    let log = log.display();
    let mut body = format!("read -r init\nprintf '%s\\n' '{{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{{\"protocolVersion\":1}}}}'\nread -r new\nprintf '%s\\n' '{{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{session}}}'\n");
    let mut id = 3;
    if switch {
        body.push_str(&format!("read -r switch\nprintf '%s\\n' \"$switch\" >> '{log}'\nprintf '%s\\n' '{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{{}}}}'\n"));
        id += 1;
    }
    body.push_str(&format!("read -r prompt\nprintf '%s\\n' \"$prompt\" >> '{log}'\n{SAYS_AN_ANSWER}\nprintf '%s\\n' '{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{{\"stopReason\":\"end_turn\"}}}}'\n"));
    body
}

fn methods_asked(log: &Path) -> Vec<String> {
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|line| line["method"].as_str().map(str::to_string))
        .collect()
}

#[test]
fn a_program_that_stands_in_for_an_agent_is_switched_and_then_asked() {
    let scratch = Scratch::new("write-model-listed");
    let dir = scratch.create();
    let log = dir.join("asked.log");
    let command = agent(dir, "agent.sh", &stand_in(SESSION_WITH_MODELS, true, &log));
    let wrote = write_within_in_as(&command, "q", Duration::from_secs(20), &AtomicBool::new(false), None, Some("haiku"));
    assert_eq!(wrote.answer, Ok("Add the thing".to_string()), "{wrote:?}");
    assert_eq!(wrote.model, ModelUsed::Asked);
    assert_eq!(methods_asked(&log), ["session/set_config_option", "session/prompt"]);
}

#[test]
fn a_program_that_lists_no_such_model_is_asked_with_no_switch_and_the_answer_comes_all_the_same() {
    let scratch = Scratch::new("write-model-unlisted");
    let dir = scratch.create();
    let log = dir.join("asked.log");
    let command = agent(dir, "agent.sh", &stand_in(SESSION_WITH_MODELS, false, &log));
    let wrote = write_within_in_as(&command, "q", Duration::from_secs(20), &AtomicBool::new(false), None, Some("opus"));
    assert_eq!(wrote.answer, Ok("Add the thing".to_string()), "{wrote:?}");
    assert_eq!(wrote.model, ModelUsed::NotListed);
    assert_eq!(methods_asked(&log), ["session/prompt"]);
}

#[test]
fn with_no_model_asked_for_nothing_is_said_of_one() {
    let scratch = Scratch::new("write-model-none");
    let dir = scratch.create();
    let log = dir.join("asked.log");
    let command = agent(dir, "agent.sh", &stand_in(SESSION_WITH_MODELS, false, &log));
    let wrote = write_within_in_as(&command, "q", Duration::from_secs(20), &AtomicBool::new(false), None, None);
    assert_eq!(wrote.answer, Ok("Add the thing".to_string()), "{wrote:?}");
    assert_eq!(wrote.model, ModelUsed::Own);
    assert_eq!(methods_asked(&log), ["session/prompt"]);
}
