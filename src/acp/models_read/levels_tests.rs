//! What a read of an agent's models hears of its levels in the answer of `session/new` (the owner's A1196: the tab of another agent in the first menu has the foot that a Thread of it would have): the setting
//! of its levels, as the Thread's own reader makes it, kept beside the models; and nothing made up where the answer has none or where no session was made.

use super::*;

fn message(value: Value) -> Message {
    parse(&value.to_string()).expect("a message")
}

/// `session/new` of an agent that has two models and the levels of its effort, as the answers of Claude Code and Codex have them.
fn with_levels() -> Value {
    json!({"sessionId": "s1", "configOptions": [
        {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "sonnet",
            "options": [{"value": "sonnet", "name": "Sonnet"}, {"value": "haiku", "name": "Haiku"}]},
        {"id": "effort", "name": "Effort", "category": "thought_level", "type": "select", "currentValue": "high",
            "options": [{"value": "low", "name": "Low"}, {"value": "medium", "name": "Medium"}, {"value": "high", "name": "High"}]}]})
}

/// The same agent with no levels at all.
fn without_levels() -> Value {
    json!({"sessionId": "s1", "configOptions": [{"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "sonnet",
        "options": [{"value": "sonnet", "name": "Sonnet"}, {"value": "haiku", "name": "Haiku"}]}]})
}

/// A reader that said `initialize` and `session/new` and was answered the first.
fn made(answer: Value) -> Reader {
    let mut reader = Reader::new("/tmp/folder-of-its-own", "Codex");
    reader.begin();
    reader.hear(message(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentCapabilities": {}}})));
    reader.hear(message(json!({"jsonrpc": "2.0", "id": 2, "result": answer})));
    reader
}

#[test]
fn the_levels_of_the_answer_of_session_new_are_heard_with_the_models() {
    let heard = made(with_levels()).finish_heard().expect("the models");
    assert_eq!(heard.models.len(), 2);
    let levels = heard.levels.expect("the answer was heard").expect("it has levels");
    assert_eq!((levels.id.as_str(), levels.current.as_str(), levels.choices.len()), ("effort", "high", 3));
    // The setting is the one that a Thread of the agent would be told: nothing of it is made up here.
    let thread = settings_of(with_levels().get("configOptions"));
    assert_eq!(Some(&levels), thread.iter().find(|setting| setting.category == "thought_level"));
}

#[test]
fn an_answer_with_no_levels_says_so_and_a_read_that_made_no_session_says_nothing() {
    let heard = made(without_levels()).finish_heard().expect("the models");
    assert_eq!(heard.levels, Some(None), "heard, and there are none");
    // A read that stops at `initialize` (Grok CLI) made no session: it heard nothing of the levels, and what is kept of them is left as it is.
    let mut reader = Reader::from_initialize("/tmp/folder-of-its-own", "Grok CLI");
    reader.begin();
    reader.hear(message(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "_meta": {"modelState": {"currentModelId": "a", "availableModels": [{"modelId": "a", "name": "A"}]}}}})));
    let heard = reader.finish_heard().expect("the models of `initialize`");
    assert_eq!(heard.levels, None);
}

#[test]
fn a_read_that_gave_no_models_gives_no_levels_either() {
    let reader = made(json!({"sessionId": "s1", "configOptions": []}));
    assert!(reader.finish_heard().is_err());
}

#[cfg(unix)]
#[test]
fn a_program_that_answers_with_levels_gives_them_through_the_whole_read() {
    use crate::testkit::scratch::Scratch;
    let scratch = Scratch::new("models-read-levels");
    let dir = scratch.create();
    let initialized = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentCapabilities":{}}}"#;
    let answer = json!({"jsonrpc": "2.0", "id": 2, "result": with_levels()}).to_string();
    let body = format!("read -r init\nprintf '%s\\n' '{initialized}'\nread -r new\nprintf '%s\\n' '{answer}'\nread -r rest\n");
    let command = crate::testkit::agent_program::staged(dir, "agent.sh", &body);
    let heard = read_models_heard_within(&command, dir, "Codex", Duration::from_secs(20)).expect("the read");
    assert_eq!(heard.models.iter().map(|(value, _)| value.as_str()).collect::<Vec<_>>(), ["sonnet", "haiku"]);
    assert_eq!(heard.levels.and_then(|levels| levels).map(|levels| levels.current), Some("high".to_string()));
    // The read that gives the models only is the same read: the levels are no part of what it gives back.
    let command = crate::testkit::agent_program::staged(dir, "agent2.sh", &body);
    assert_eq!(read_models_within(&command, dir, "Codex", Duration::from_secs(20)).map(|models| models.len()), Ok(2));
}
