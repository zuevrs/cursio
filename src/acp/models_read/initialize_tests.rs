//! The models read from the answer to `initialize` (`Reader::from_initialize`, `read_models_from_initialize_within`; Grok CLI): the agent lists them before any session exists, so none
//! is made and none is let go of. The answer that is read here is the one that Grok Build 1.0.89 REALLY gave (`acp/tests/grok_real_wire.rs` has it as it was printed); the rest is
//! made-up answers for the ways a read fails, and a program that stands in for the agent (a script that reads a line and says a line: no real agent, no network).

use super::*;
use crate::acp::tests::grok_real_wire::{HELLO, SESSION};
#[cfg(unix)]
use crate::testkit::scratch::Scratch;

fn heard(value: Value) -> Message {
    parse(&value.to_string()).expect("a message")
}

fn said(lines: Vec<String>) -> Vec<Value> {
    lines.iter().map(|line| serde_json::from_str(line).expect("a line of JSON")).collect()
}

/// What a read of the models answers: the value and the title of each.
fn listed(models: &[(&str, &str)]) -> Vec<(String, String)> {
    models.iter().map(|(value, title)| (value.to_string(), title.to_string())).collect()
}

/// The real answer of Grok Build 1.0.89 to `initialize`, as the message that the agent sent for the request with id 1.
fn the_real_answer() -> Message {
    let result: Value = serde_json::from_str(HELLO).expect("what the agent printed is JSON");
    heard(json!({"jsonrpc": "2.0", "id": 1, "result": result}))
}

/// A reader that said `initialize` and waits for its answer.
fn asking() -> Reader {
    let mut reader = Reader::from_initialize("/tmp/folder-of-its-own", "Grok CLI");
    assert_eq!(said(vec![reader.begin()])[0]["method"], "initialize");
    reader
}

#[test]
fn the_real_initialize_of_grok_1_0_89_gives_the_models_that_its_session_new_gives_and_no_session_is_made() {
    let mut reader = asking();
    assert!(reader.hear(the_real_answer()).is_empty(), "nothing more is said: the models are in the answer, so no session is made and none is let go of");
    assert!(reader.over() && !reader.letting_go());
    let read = reader.finish().expect("the answer lists models");
    let made: Value = serde_json::from_str(SESSION).expect("what the agent printed is JSON");
    assert_eq!(read, model_rows("Grok CLI", &made), "the list that is read with no session is the list that a Thread of the agent shows");
    assert_eq!(read.len(), 8);
    assert_eq!(read[0], ("deepseek".to_string(), "deepseek".to_string()));
}

#[test]
fn a_model_with_no_id_is_no_model() {
    let mut reader = asking();
    let result = json!({"protocolVersion": 1, "_meta": {"modelState": {"currentModelId": "a", "availableModels": [{"modelId": "a", "name": "A"}, {"name": "no id"}]}}});
    assert!(reader.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "result": result}))).is_empty());
    assert_eq!(reader.finish(), Ok(listed(&[("a", "A")])));
}

#[test]
fn an_answer_that_names_no_model_is_a_failed_read_that_says_so() {
    for (what, meta) in [
        ("no _meta", None),
        ("no model state", Some(json!({"agentVersion": "1.0.89"}))),
        ("a model state with no model", Some(json!({"modelState": {"currentModelId": "x", "availableModels": []}}))),
        ("a model state that is no list", Some(json!({"modelState": {"availableModels": "deepseek"}}))),
    ] {
        let mut reader = asking();
        let mut result = json!({"protocolVersion": 1});
        if let Some(meta) = meta {
            result["_meta"] = meta;
        }
        assert!(reader.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "result": result}))).is_empty(), "{what}");
        assert!(reader.over(), "{what}");
        assert_eq!(reader.finish(), Err("the agent's first answer lists no model".to_string()), "{what}");
    }
}

#[test]
fn another_version_a_refusal_and_an_end_before_the_answer_are_told_as_they_are_for_a_read_with_a_session() {
    let mut reader = asking();
    reader.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 9, "_meta": {"modelState": {"availableModels": [{"modelId": "a"}]}}}})));
    let why = reader.finish().expect_err("another version");
    assert!(why.contains("version 9"), "the models of an agent that speaks another protocol are not believed: {why}");

    let mut reader = asking();
    reader.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "error": {"code": -32603, "message": "no"}})));
    assert_eq!(reader.finish(), Err("it would not start: no".to_string()));

    let mut reader = asking();
    reader.gone(Some(1), &["not signed in".to_string()]);
    assert_eq!(reader.finish(), Err("the agent ended (exit code 1) before it listed its models: not signed in".to_string()));

    let mut reader = asking();
    reader.timed_out(Duration::from_secs(30));
    assert_eq!(reader.finish(), Err("the agent did not answer in 30s".to_string()));
}

/// What a request of the agent's own is told, and that the read goes on after it, as it does for a read with a session.
#[test]
fn what_the_agent_asks_of_the_host_before_it_answers_is_told_no() {
    let mut reader = asking();
    let told = said(reader.hear(heard(json!({"jsonrpc": "2.0", "id": 77, "method": "fs/read_text_file", "params": {"path": "/etc/hosts"}}))));
    assert_eq!((told[0]["id"].as_u64(), told[0]["error"]["code"].as_i64()), (Some(77), Some(NO_SUCH_METHOD)));
    assert!(!reader.over(), "the answer to initialize is still waited for");
}

// ---- through a program ------------------------------------------------------------------------

#[cfg(unix)]
fn methods_told(log: &Path) -> Vec<String> {
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|line| line["method"].as_str().map(str::to_string))
        .collect()
}

#[cfg(unix)]
#[test]
fn a_program_that_lists_its_models_in_initialize_is_read_and_is_asked_for_nothing_else() {
    let scratch = Scratch::new("models-read-initialize");
    let dir = scratch.create();
    let (log, answer) = (dir.join("told.log"), dir.join("answer.json"));
    let result: Value = serde_json::from_str(HELLO).expect("what the agent printed is JSON");
    std::fs::write(&answer, format!("{}\n", json!({"jsonrpc": "2.0", "id": 1, "result": result}))).expect("the answer is written");
    // It hears `initialize` and answers it with what Grok really said, and writes down whatever else it hears: a session asked for, or let go of, would be in the log.
    let body = format!("read -r init\nprintf '%s\\n' \"$init\" >> '{log}'\ncat '{answer}'\nwhile read -r more; do printf '%s\\n' \"$more\" >> '{log}'; done\n", log = log.display(), answer = answer.display());
    let command = crate::testkit::agent_program::staged(dir, "agent.sh", &body);
    let then = Instant::now();
    let read = read_models_from_initialize_within(&command, dir, "Grok CLI", Duration::from_secs(20));
    assert_eq!(read.as_ref().map(|rows| rows.len()), Ok(8), "{read:?}");
    assert!(then.elapsed() < crate::testkit::slack_for(Duration::from_secs(15)), "the models do not wait for a session that is never made: {:?}", then.elapsed());
    assert_eq!(methods_told(&log), ["initialize"], "no session was asked for, so none was deleted or closed");
}

#[cfg(unix)]
#[test]
fn a_program_that_ends_before_it_answers_initialize_says_what_it_said_on_its_error_output() {
    let scratch = Scratch::new("models-read-initialize-ends");
    let dir = scratch.create();
    let command = crate::testkit::agent_program::staged(dir, "agent.sh", "read -r init\necho 'not signed in' >&2\nexit 1\n");
    let why = read_models_from_initialize_within(&command, dir, "Grok CLI", Duration::from_secs(20)).expect_err("it ended");
    assert!(why.contains("before it listed its models") && why.contains("not signed in"), "{why}");
}
