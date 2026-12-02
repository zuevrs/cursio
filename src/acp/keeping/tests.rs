//! The conversation of one chore, as a state machine with no agent: what is sent after `initialize`, and what a person is told of each answer.

use super::*;

fn heard(value: Value) -> Message {
    parse(&value.to_string()).expect("a message")
}

fn said_to_agent(lines: Vec<String>) -> Vec<Value> {
    lines.iter().map(|line| serde_json::from_str(line).expect("a line of JSON")).collect()
}

/// The answer to `initialize` of an agent whose `sessionCapabilities` are these.
fn initialized(id: u64, capabilities: Value) -> Message {
    heard(json!({"jsonrpc": "2.0", "id": id, "result": {"protocolVersion": 1, "agentCapabilities": {"sessionCapabilities": capabilities}}}))
}

fn begun(chore: Chore) -> Keeper {
    let mut keeper = Keeper::new("sess-1", chore);
    let first: Value = serde_json::from_str(&keeper.begin()).expect("JSON");
    assert_eq!(first["method"], "initialize");
    assert_eq!(first["params"]["clientInfo"]["name"], "cursio", "Cursio says who it is, and never another client's name");
    keeper
}

#[test]
fn a_delete_is_asked_only_once_the_agent_says_it_has_one() {
    let mut keeper = begun(Chore::Delete);
    let asked = said_to_agent(keeper.hear(initialized(1, json!({"list": {}, "delete": {}, "close": {}}))));
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0]["method"], "session/delete");
    assert_eq!(asked[0]["params"], json!({"sessionId": "sess-1"}));
    assert!(!keeper.over(), "the agent's word to the delete is waited for");
    assert!(keeper.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "result": {}}))).is_empty());
    assert!(keeper.over());
    assert_eq!(keeper.finish(), Kept::Done);
}

#[test]
fn an_agent_that_does_not_list_a_delete_is_asked_nothing() {
    for capabilities in [json!({"list": {}, "resume": {}}), json!({}), json!({"delete": null}), json!({"delete": false})] {
        let mut keeper = begun(Chore::Delete);
        assert!(keeper.hear(initialized(1, capabilities.clone())).is_empty(), "{capabilities}");
        assert!(keeper.over());
        assert_eq!(keeper.finish(), Kept::NotOffered, "{capabilities}");
    }
    // An agent that says nothing of its sessions at all (Gemini CLI's `initialize` has no `sessionCapabilities`).
    let mut keeper = begun(Chore::Delete);
    assert!(keeper.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentCapabilities": {"loadSession": true}}}))).is_empty());
    assert_eq!(keeper.finish(), Kept::NotOffered);
}

#[test]
fn a_title_goes_by_set_title_and_only_to_an_agent_that_lists_a_title() {
    let mut keeper = begun(Chore::Title("Fix the retry test".to_string()));
    let asked = said_to_agent(keeper.hear(initialized(1, json!({"title": {}, "delete": {}}))));
    assert_eq!(asked[0]["method"], "session/set_title");
    assert_eq!(asked[0]["params"], json!({"sessionId": "sess-1", "title": "Fix the retry test"}));
    keeper.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "result": {}})));
    assert_eq!(keeper.finish(), Kept::Done);

    // pi lists a delete and a list and no title: a rename is not asked of it, and a delete is not mistaken for it.
    let mut keeper = begun(Chore::Title("x".to_string()));
    assert!(keeper.hear(initialized(1, json!({"list": {}, "delete": {}}))).is_empty());
    assert_eq!(keeper.finish(), Kept::NotOffered);
}

#[test]
fn a_session_that_is_not_there_is_as_deleted_as_it_can_be() {
    for failure in [
        json!({"code": -32002, "message": "Resource not found"}),
        json!({"code": -32603, "message": "Session sess-1 not found"}),
        json!({"code": -32603, "message": "no such session"}),
    ] {
        let mut keeper = begun(Chore::Delete);
        keeper.hear(initialized(1, json!({"delete": {}})));
        keeper.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "error": failure.clone()})));
        assert_eq!(keeper.finish(), Kept::Done, "{failure}");
    }
    // A title for a session that is not there is no title: the agent's word is the answer.
    let mut keeper = begun(Chore::Title("x".to_string()));
    keeper.hear(initialized(1, json!({"title": {}})));
    keeper.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32002, "message": "Resource not found"}})));
    assert_eq!(keeper.finish(), Kept::Failed("Resource not found".to_string()));
}

#[test]
fn what_an_agent_refuses_with_is_said_in_one_line_and_signing_in_is_said_as_that() {
    let mut keeper = begun(Chore::Delete);
    keeper.hear(initialized(1, json!({"delete": {}})));
    keeper.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32603, "message": "disk\nis   full\u{1b}[31m"}})));
    let Kept::Failed(why) = keeper.finish() else { panic!("a failure") };
    assert!(!why.contains('\n') && !why.contains('\u{1b}'), "{why:?}");
    assert!(why.starts_with("disk is full"), "{why:?}");

    let mut keeper = begun(Chore::Delete);
    keeper.hear(initialized(1, json!({"delete": {}})));
    keeper.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32000, "message": "Authentication required"}})));
    let Kept::Failed(why) = keeper.finish() else { panic!("a failure") };
    assert!(why.starts_with("it wants you signed in"), "{why}");
}

#[test]
fn an_agent_that_will_not_start_or_ends_first_or_is_silent_says_why_and_nothing_stays_waiting() {
    let mut keeper = begun(Chore::Delete);
    keeper.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "error": {"code": -32603, "message": "no home"}})));
    assert_eq!(keeper.finish(), Kept::Failed("it would not start: no home".to_string()));

    let mut keeper = begun(Chore::Delete);
    keeper.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 7}})));
    let Kept::Failed(why) = keeper.finish() else { panic!("a failure") };
    assert!(why.contains("version 7"), "{why}");

    let mut keeper = begun(Chore::Delete);
    keeper.gone(Some(1), &["error: no config".to_string(), String::new()]);
    assert!(keeper.over());
    let Kept::Failed(why) = keeper.finish() else { panic!("a failure") };
    assert!(why.contains("ended") && why.ends_with("error: no config"), "{why}");

    let mut keeper = begun(Chore::Delete);
    keeper.timed_out(Duration::from_secs(20));
    let Kept::Failed(why) = keeper.finish() else { panic!("a failure") };
    assert!(why.starts_with("the agent did not answer in"), "{why}");

    // An end after the answer changes nothing.
    let mut keeper = begun(Chore::Delete);
    keeper.hear(initialized(1, json!({"delete": {}})));
    keeper.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "result": {}})));
    keeper.gone(Some(0), &[]);
    keeper.timed_out(Duration::from_secs(1));
    assert_eq!(keeper.finish(), Kept::Done);
}

#[test]
fn a_request_of_the_agent_is_refused_and_a_permission_is_told_no() {
    let mut keeper = begun(Chore::Delete);
    let refused = said_to_agent(keeper.hear(heard(json!({"jsonrpc": "2.0", "id": 9, "method": "fs/read_text_file", "params": {"path": "/etc/hosts"}}))));
    assert_eq!(refused[0]["error"]["code"], NO_SUCH_METHOD);
    let told = said_to_agent(keeper.hear(heard(json!({
        "jsonrpc": "2.0", "id": 10, "method": "session/request_permission",
        "params": {"sessionId": "sess-1", "toolCall": {"toolCallId": "t"}, "options": [{"optionId": "allow", "kind": "allow_always", "name": "Always"}, {"optionId": "no", "kind": "reject_once", "name": "No"}]},
    }))));
    assert_eq!(told[0]["result"]["outcome"], json!({"outcome": "selected", "optionId": "no"}));
    assert!(!keeper.over(), "a request of the agent's does not end the chore");
}

#[test]
fn an_answer_that_is_not_to_the_request_that_was_made_is_not_taken_for_it() {
    let mut keeper = begun(Chore::Delete);
    keeper.hear(initialized(1, json!({"delete": {}})));
    // The delete was id 2; a stray answer to another id is nothing.
    assert!(keeper.hear(heard(json!({"jsonrpc": "2.0", "id": 77, "result": {}}))).is_empty());
    assert!(!keeper.over());
    keeper.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "result": {}})));
    assert_eq!(keeper.finish(), Kept::Done);
}

#[test]
fn what_the_agent_is_asked_never_carries_a_prompt_a_session_or_a_load() {
    for chore in [Chore::Delete, Chore::Title("a name".to_string())] {
        let mut keeper = Keeper::new("s", chore);
        let mut said = vec![keeper.begin()];
        said.extend(keeper.hear(initialized(1, json!({"delete": {}, "title": {}}))));
        for line in said_to_agent(said) {
            let method = line["method"].as_str().unwrap_or_default().to_string();
            assert!(matches!(method.as_str(), "initialize" | "session/delete" | "session/set_title"), "{method}");
        }
    }
}
