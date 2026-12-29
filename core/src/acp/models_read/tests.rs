//! The read of an agent's models over a connection of its own: what `Reader` says and refuses, as data, and the same through programs that stand in for an agent (scripts that read
//! a line and say a line: no real agent, no network, no terminal).

use super::*;
use crate::testkit::scratch::Scratch;

fn heard(value: Value) -> Message {
    parse(&value.to_string()).expect("a message")
}

fn said(lines: Vec<String>) -> Vec<Value> {
    lines.iter().map(|line| serde_json::from_str(line).expect("a line of JSON")).collect()
}

/// What `session/new` says where the agent has two models.
fn two_models() -> Value {
    json!({"sessionId": "s1", "configOptions": [{"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "sonnet",
        "options": [{"value": "sonnet", "name": "Sonnet"}, {"value": "haiku", "name": "Haiku"}]}]})
}

fn listed(models: &[(&str, &str)]) -> Vec<(String, String)> {
    models.iter().map(|(value, title)| (value.to_string(), title.to_string())).collect()
}

fn initialized(capabilities: Value) -> Message {
    heard(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentCapabilities": capabilities}}))
}

/// A reader that said `initialize`, was told the agent's capabilities and said `session/new`, and is waiting for the answer to it.
fn making(capabilities: Value) -> Reader {
    let mut reader = Reader::new("/tmp/folder-of-its-own", "Codex");
    assert_eq!(said(vec![reader.begin()])[0]["method"], "initialize");
    let new = said(reader.hear(initialized(capabilities)));
    assert_eq!(new[0]["method"], "session/new");
    reader
}

fn both() -> Value {
    json!({"sessionCapabilities": {"close": {}, "delete": {}}})
}

// ---- as data ---------------------------------------------------------------------------------

#[test]
fn the_read_asks_for_nothing_of_the_person_and_a_session_with_no_tools_in_a_folder_of_its_own() {
    let mut reader = Reader::new("/tmp/folder-of-its-own", "Codex");
    let hello = said(vec![reader.begin()]);
    assert_eq!(hello[0]["method"], "initialize");
    assert_eq!(hello[0]["params"]["clientCapabilities"], json!({"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false}), "nothing is there to be asked of this");
    let new = said(reader.hear(initialized(both())));
    assert_eq!(new.len(), 1);
    assert_eq!(new[0]["method"], "session/new");
    assert_eq!(new[0]["params"], json!({"cwd": "/tmp/folder-of-its-own", "mcpServers": []}), "a folder of its own, and none of Cursio's tools");
}

#[test]
fn the_session_is_let_go_of_by_deleting_it_first_and_closing_it_after_and_no_prompt_is_ever_sent() {
    let mut reader = making(both());
    let first = said(reader.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "result": two_models()}))));
    assert_eq!(first.len(), 1);
    assert_eq!((first[0]["method"].as_str(), &first[0]["params"]), (Some("session/delete"), &json!({"sessionId": "s1"})), "deleted while it is alive");
    assert!(reader.letting_go() && !reader.over());
    let second = said(reader.hear(heard(json!({"jsonrpc": "2.0", "id": first[0]["id"], "result": {}}))));
    assert_eq!((second[0]["method"].as_str(), &second[0]["params"]), (Some("session/close"), &json!({"sessionId": "s1"})), "then closed");
    assert!(reader.hear(heard(json!({"jsonrpc": "2.0", "id": second[0]["id"], "error": {"code": -32601, "message": "no such session"}}))).is_empty());
    assert!(reader.over(), "an agent's refusal to close is no reason to hold the read");
    assert_eq!(reader.finish(), Ok(listed(&[("sonnet", "Sonnet"), ("haiku", "Haiku")])));
}

#[test]
fn an_agent_that_cannot_delete_or_close_is_asked_to_do_neither() {
    for (what, capabilities, methods) in [
        ("nothing", json!({}), vec![]),
        ("close only", json!({"sessionCapabilities": {"close": {}}}), vec!["session/close"]),
        ("delete only", json!({"sessionCapabilities": {"delete": {}}}), vec!["session/delete"]),
        ("null is not a word of it", json!({"sessionCapabilities": {"close": null, "delete": null}}), vec![]),
    ] {
        let mut reader = making(capabilities);
        let mut told: Vec<String> = Vec::new();
        let mut next = said(reader.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "result": two_models()}))));
        while let Some(line) = next.pop() {
            told.push(line["method"].as_str().unwrap().to_string());
            next = said(reader.hear(heard(json!({"jsonrpc": "2.0", "id": line["id"], "result": {}}))));
        }
        assert_eq!(told, methods, "{what}");
        assert!(reader.over(), "{what}");
        assert_eq!(reader.finish().map(|rows| rows.len()), Ok(2), "{what}");
    }
}

#[test]
fn no_session_id_is_nothing_to_let_go_of_and_the_models_are_still_read() {
    let mut reader = making(both());
    let mut made = two_models();
    made.as_object_mut().unwrap().remove("sessionId");
    assert!(reader.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "result": made}))).is_empty());
    assert!(reader.over());
    assert_eq!(reader.finish().map(|rows| rows.len()), Ok(2));
}

#[test]
fn the_older_models_field_is_read_as_the_select_it_is() {
    let mut reader = making(json!({}));
    let made = json!({"sessionId": "s1", "models": {"currentModelId": "a", "availableModels": [{"modelId": "a", "name": "Model A"}, {"modelId": "b"}, {"name": "no id"}]}});
    assert!(reader.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "result": made}))).is_empty());
    let rows = reader.finish().expect("the models");
    assert_eq!(rows.iter().map(|(value, _)| value.as_str()).collect::<Vec<_>>(), ["a", "b"], "a model with no id is no model");
    assert_eq!(rows[0].1, "Model A");
}

#[test]
fn the_models_are_the_rows_that_a_thread_of_the_agent_would_list() {
    // The same answer of `session/new` through the Thread's own reader of the footer: nothing of the rows is made up here, so the two lists cannot differ.
    let made = two_models();
    let footer = crate::chat_options::footer("Codex", &settings_of(made.get("configOptions")));
    let thread: Vec<(String, String)> = footer.model.expect("a model to choose").rows.into_iter().map(|row| (row.value, row.title)).collect();
    assert_eq!(model_rows("Codex", &made), thread);
}

#[test]
fn a_list_is_cut_at_the_most_and_has_each_value_once() {
    let options: Vec<Value> = (0..1_500).map(|n| json!({"value": format!("m{}", n % 1_200), "name": format!("Model {n}")})).collect();
    let made = json!({"sessionId": "s", "configOptions": [{"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "m0", "options": options}]});
    let rows = model_rows("Codex", &made);
    assert_eq!(rows.len(), MOST);
    let mut values: Vec<&String> = rows.iter().map(|(value, _)| value).collect();
    values.sort();
    values.dedup();
    assert_eq!(values.len(), MOST, "each value once");
}

#[test]
fn an_answer_with_no_model_is_a_failed_read_that_says_so() {
    let mut reader = making(json!({}));
    assert!(reader.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1", "configOptions": []}}))).is_empty());
    assert_eq!(reader.finish(), Err("the agent listed no model".to_string()));
}

#[test]
fn a_refusal_a_wish_to_be_signed_in_and_another_version_are_each_told_in_their_words() {
    let mut reader = making(json!({}));
    reader.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32000, "message": "authentication required"}})));
    assert!(reader.over());
    assert_eq!(reader.finish(), Err("the agent wants you signed in before it lists its models".to_string()));

    let mut reader = making(json!({}));
    reader.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32603, "message": "boom\nsecond line"}})));
    assert_eq!(reader.finish(), Err("it would not make a session: boom second line".to_string()), "one line, whatever the agent wrote");

    let mut reader = Reader::new("/tmp/f", "Codex");
    reader.begin();
    reader.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 9}})));
    let why = reader.finish().expect_err("another version");
    assert!(why.contains("version 9"), "{why}");

    let mut reader = Reader::new("/tmp/f", "Codex");
    reader.begin();
    reader.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "error": {"code": -32603, "message": "no"}})));
    assert_eq!(reader.finish(), Err("it would not start: no".to_string()));
}

#[test]
fn what_the_agent_asks_of_the_host_is_told_no_and_what_it_says_in_passing_is_not_heard() {
    let mut reader = making(both());
    let told = said(reader.hear(heard(json!({"jsonrpc": "2.0", "id": 77, "method": "fs/read_text_file", "params": {"sessionId": "s1", "path": "/etc/hosts"}}))));
    assert_eq!(told.len(), 1);
    assert_eq!(told[0]["id"], 77);
    assert_eq!(told[0]["error"]["code"], NO_SUCH_METHOD);
    assert!(reader.hear(heard(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "hello"}}}}))).is_empty());
    // An answer to an id that was not asked is no step.
    assert!(reader.hear(heard(json!({"jsonrpc": "2.0", "id": 99, "result": {}}))).is_empty());
    assert!(!reader.over());
}

#[test]
fn an_agent_that_ends_before_it_lists_says_what_it_said_last_and_one_that_ends_after_has_still_listed() {
    let mut reader = making(json!({}));
    reader.gone(Some(1), &["warming up".to_string(), "boom: no key\n".to_string(), "  ".to_string()]);
    assert_eq!(reader.finish(), Err("the agent ended (exit code 1) before it listed its models: boom: no key".to_string()));
    let mut reader = making(json!({}));
    reader.gone(None, &[]);
    assert_eq!(reader.finish(), Err("the agent ended before it listed its models".to_string()));
    // The models were read and the session was being let go of: the end of the agent is the end of that, and no failure.
    let mut reader = making(both());
    reader.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "result": two_models()})));
    assert!(reader.letting_go());
    reader.gone(Some(0), &[]);
    assert!(reader.over());
    assert_eq!(reader.finish().map(|rows| rows.len()), Ok(2));
}

/// The status that Windows ends a program with (0xC0000135, a library that it needs was not found: -1073741515) is said as every other place of the agent's end says it
/// (`acp::exit_words`), and not as a negative number; elsewhere a code is its number.
#[test]
fn an_agent_that_the_system_ended_before_it_lists_says_its_status_in_words_and_not_as_a_negative_number() {
    let mut reader = making(json!({}));
    reader.gone(Some(-1073741515), &[]);
    let why = reader.finish().expect_err("the agent ended");
    let code = if cfg!(windows) { "0xC0000135, a library it needs was not found" } else { "-1073741515" };
    assert_eq!(why, format!("the agent ended (exit code {code}) before it listed its models"));
}

/// b2735: what the agent said last is read from the left as it stands: none of the characters that turn a line round (`wire::is_turning`) is in the reason that is told.
#[test]
fn what_the_agent_said_last_has_none_of_the_characters_that_turn_the_text_round() {
    for ch in ('\u{2000}'..='\u{2fff}').filter(|ch| crate::wire::is_turning(*ch)) {
        let mut reader = making(json!({}));
        reader.gone(Some(1), &[format!("boom{ch}: no key")]);
        assert_eq!(reader.finish(), Err("the agent ended (exit code 1) before it listed its models: boom: no key".to_string()), "{ch:?}");
    }
}

#[test]
fn no_answer_in_the_time_there_is_is_a_failed_read_before_the_models_and_no_failure_after_them() {
    let mut reader = making(json!({}));
    reader.timed_out(Duration::from_secs(30));
    assert_eq!(reader.finish(), Err("the agent did not answer in 30s".to_string()));
    let mut reader = making(both());
    reader.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "result": two_models()})));
    reader.timed_out(Duration::from_secs(30));
    assert!(reader.over());
    assert_eq!(reader.finish().map(|rows| rows.len()), Ok(2));
}

#[test]
fn an_agent_that_is_slow_to_answer_the_end_of_the_session_is_asked_the_next_thing_or_let_go() {
    let mut reader = making(both());
    reader.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "result": two_models()})));
    let next = said(reader.waited_out());
    assert_eq!(next[0]["method"], "session/close", "no answer to the delete: close is said all the same");
    assert!(reader.waited_out().is_empty());
    assert!(reader.over());
    assert!(making(json!({})).waited_out().is_empty(), "before the models are in there is no such wait");
}

// ---- through a program ------------------------------------------------------------------------

/// A program to run as the agent: the lines of a script, which `sh` runs on a Unix and PowerShell on Windows, which has none (`testkit::agent_program`).
fn agent(dir: &Path, name: &str, body: &str) -> Vec<String> {
    crate::testkit::agent_program::staged(dir, name, body)
}

fn methods_told(log: &Path) -> Vec<String> {
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|line| line["method"].as_str().map(str::to_string))
        .collect()
}

const INITIALIZED: &str = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentCapabilities":{"sessionCapabilities":{"close":{},"delete":{}}}}}"#;
const MADE: &str = r#"{"jsonrpc":"2.0","id":2,"result":{"sessionId":"s1","configOptions":[{"id":"model","name":"Model","category":"model","type":"select","currentValue":"sonnet","options":[{"value":"sonnet","name":"Sonnet"},{"value":"haiku","name":"Haiku"}]}]}}"#;

/// What every stand-in begins with: it hears `initialize`, says what it can do, hears `session/new` and says its models; each line it hears is written to `log`.
fn begins(log: &Path) -> String {
    format!("read -r init\nprintf '%s\\n' \"$init\" >> '{log}'\nprintf '%s\\n' '{INITIALIZED}'\nread -r new\nprintf '%s\\n' \"$new\" >> '{log}'\nprintf '%s\\n' '{MADE}'\n", log = log.display())
}

#[test]
fn a_program_that_answers_is_read_and_its_session_is_deleted_and_closed_before_it_is_ended() {
    let scratch = Scratch::new("models-read-answers");
    let dir = scratch.create();
    let log = dir.join("told.log");
    let body = format!(
        "{begins}read -r first\nprintf '%s\\n' \"$first\" >> '{log}'\nprintf '%s\\n' '{{\"jsonrpc\":\"2.0\",\"id\":3,\"result\":{{}}}}'\nread -r second\nprintf '%s\\n' \"$second\" >> '{log}'\nprintf '%s\\n' '{{\"jsonrpc\":\"2.0\",\"id\":4,\"result\":{{}}}}'\nread -r rest\n",
        begins = begins(&log),
        log = log.display()
    );
    let command = agent(dir, "agent.sh", &body);
    let read = read_models_within(&command, dir, "Codex", Duration::from_secs(20));
    assert_eq!(read, Ok(listed(&[("sonnet", "Sonnet"), ("haiku", "Haiku")])));
    assert_eq!(methods_told(&log), ["initialize", "session/new", "session/delete", "session/close"], "no prompt, no switch of the model: only the list was asked for");
    let told = std::fs::read_to_string(&log).unwrap();
    let new: Value = told.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok()).find(|line| line["method"] == "session/new").expect("session/new");
    assert_eq!(new["params"]["mcpServers"], json!([]), "none of Cursio's tools is offered");
    assert_eq!(new["params"]["cwd"], dir.to_string_lossy().as_ref(), "in the folder that the caller gave");
}

#[cfg(unix)]
#[test]
fn a_program_that_never_answers_the_end_of_the_session_still_gives_its_models_and_is_ended() {
    let scratch = Scratch::new("models-read-silent-end");
    let dir = scratch.create();
    let (log, pids) = (dir.join("told.log"), dir.join("pid"));
    let body = format!("echo $$ > '{pids}'\n{begins}read -r first\nprintf '%s\\n' \"$first\" >> '{log}'\nread -r second\nprintf '%s\\n' \"$second\" >> '{log}'\nsleep 60\n", begins = begins(&log), log = log.display(), pids = pids.display());
    let command = agent(dir, "agent.sh", &body);
    let then = Instant::now();
    let read = read_with(&command, dir, "Codex", Duration::from_secs(20), Duration::from_millis(150));
    assert_eq!(read.map(|rows| rows.len()), Ok(2));
    assert!(then.elapsed() < crate::testkit::slack_for(Duration::from_secs(15)), "the models do not wait for the end of the session: {:?}", then.elapsed());
    assert_eq!(methods_told(&log), ["initialize", "session/new", "session/delete", "session/close"], "both were said though neither was answered");
    let pid: i32 = std::fs::read_to_string(&pids).unwrap().trim().parse().unwrap();
    assert!(process_gone(pid), "the program is ended");
}

#[cfg(unix)]
fn process_gone(pid: i32) -> bool {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    while Instant::now() < until {
        // SAFETY: signal 0 only asks whether the process is there.
        if unsafe { libc::kill(pid, 0) } != 0 {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

#[cfg(unix)]
#[test]
fn a_program_that_never_answers_session_new_is_ended_at_the_limit_and_says_so() {
    let scratch = Scratch::new("models-read-silent");
    let dir = scratch.create();
    let pids = dir.join("pid");
    let body = format!("echo $$ > '{}'\nread -r init\nprintf '%s\\n' '{INITIALIZED}'\nread -r new\nsleep 60\n", pids.display());
    let command = agent(dir, "agent.sh", &body);
    let then = Instant::now();
    let read = read_models_within(&command, dir, "Codex", Duration::from_secs(2));
    let why = read.expect_err("it did not answer");
    assert!(why.contains("did not answer"), "{why}");
    assert!(then.elapsed() < crate::testkit::slack_for(Duration::from_secs(20)), "{:?}", then.elapsed());
    let pid: i32 = std::fs::read_to_string(&pids).unwrap().trim().parse().unwrap();
    assert!(process_gone(pid), "the program is ended with the read");
}

#[test]
fn a_program_that_ends_before_it_says_its_models_gives_what_it_said_on_its_error_output() {
    let scratch = Scratch::new("models-read-ends");
    let dir = scratch.create();
    let command = agent(dir, "agent.sh", "read -r init\necho 'not signed in' >&2\nexit 1\n");
    let why = read_models_within(&command, dir, "Codex", Duration::from_secs(20)).expect_err("it ended");
    assert!(why.contains("before it listed its models") && why.contains("not signed in"), "{why}");
}

#[test]
fn a_program_that_ends_as_soon_as_it_has_said_its_models_has_listed_them() {
    let scratch = Scratch::new("models-read-ends-after");
    let dir = scratch.create();
    let log = dir.join("told.log");
    let command = agent(dir, "agent.sh", &format!("{}exit 0\n", begins(&log)));
    let read = read_models_within(&command, dir, "Codex", Duration::from_secs(20));
    assert_eq!(read.map(|rows| rows.len()), Ok(2));
}

#[test]
fn what_a_program_asks_of_the_host_before_it_says_its_models_is_told_no() {
    let scratch = Scratch::new("models-read-asks");
    let dir = scratch.create();
    let log = dir.join("told.log");
    let ask = r#"{"jsonrpc":"2.0","id":77,"method":"fs/read_text_file","params":{"sessionId":"s1","path":"/etc/hosts"}}"#;
    let body = format!(
        "read -r init\nprintf '%s\\n' '{INITIALIZED}'\nread -r new\nprintf '%s\\n' '{ask}'\nread -r told\nprintf '%s\\n' \"$told\" >> '{log}'\nprintf '%s\\n' '{MADE}'\nread -r first\nprintf '%s\\n' '{{\"jsonrpc\":\"2.0\",\"id\":3,\"result\":{{}}}}'\nread -r second\nprintf '%s\\n' '{{\"jsonrpc\":\"2.0\",\"id\":4,\"result\":{{}}}}'\nread -r rest\n",
        log = log.display()
    );
    let command = agent(dir, "agent.sh", &body);
    let read = read_models_within(&command, dir, "Codex", Duration::from_secs(20));
    assert_eq!(read.map(|rows| rows.len()), Ok(2));
    let told: Value = serde_json::from_str(std::fs::read_to_string(&log).unwrap().lines().next().expect("what the host said")).unwrap();
    assert_eq!((told["id"].as_u64(), told["error"]["code"].as_i64()), (Some(77), Some(NO_SUCH_METHOD)), "{told}");
}

#[test]
fn a_program_that_is_not_there_is_a_failed_read_that_says_so() {
    let scratch = Scratch::new("models-read-missing");
    let dir = scratch.create();
    let why = read_models_within(&[dir.join("no-such-agent").to_string_lossy().into_owned()], dir, "Codex", Duration::from_secs(5)).expect_err("it is not there");
    assert!(why.starts_with("cannot run"), "{why}");
    assert_eq!(read_models_within(&[], dir, "Codex", Duration::from_secs(5)), Err("missing agent command".to_string()));
}
