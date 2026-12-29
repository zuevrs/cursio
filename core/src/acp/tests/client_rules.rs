//! The rules for a CLIENT that the protocol's own changelog wrote down in its last releases (the entries marked `schema`, from v1.28 to v1.31),
//! held against what the engine sends and does. The schema that is vendored here is the one of SDK 2.6.0 (v1.31.0), which still has none of them in its
//! words, so a test that says each rule is the only thing that holds the engine to it. One test for each rule that the engine could break:
//! a prompt is never empty, going back to a session names its folder and the whole set of tool servers, no tool server names a variable twice,
//! a setting of a type nobody knows is left alone, a plan of a kind that is not read still replaces the plan, and a request that the agent
//! withdraws after it was answered gets no second answer.

use super::*;
use crate::acp::tools::McpServerSpec;
use std::path::Path;

/// A conversation with a Thread that has a session and is asked for nothing yet.
fn thread() -> Talk {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk
}

/// The blocks that each `session/prompt` of the engine carries.
fn prompt_blocks(talk: &Talk) -> Vec<Vec<Value>> {
    talk.sent.iter().filter(|value| value["method"] == "session/prompt").map(|value| value["params"]["prompt"].as_array().cloned().unwrap_or_default()).collect()
}

/// Whether a block says something: a text that is not blank, or a block of any other kind.
fn says_something(block: &Value) -> bool {
    block["type"] != "text" || block["text"].as_str().is_some_and(|words| !words.trim().is_empty())
}

#[test]
fn no_prompt_that_goes_to_the_agent_is_empty() {
    // A message with no words and no file is not taken in (`said`). One with no words whose only files are gone by the time it goes (a queue that
    // came back after a restart, an attachment that was taken away while the message waited) used to go as a block of nothing; the agent is told which
    // files the person meant, in the words that an agent whose links lose their address is given (`Attached file: PATH`), and can say that they are gone.
    let gone = ["/work/project/.attached/gone.png".to_string(), "/work/project/.attached/also-gone.txt".to_string()];
    let cases: [(&str, Vec<String>); 4] = [("", Vec::new()), (" \n ", Vec::new()), ("", gone.to_vec()), ("  ", gone[..1].to_vec())];
    for (words, files) in cases {
        let mut talk = thread();
        talk.says(chat::Input::Say { text: words.into(), files: files.clone() });
        let prompts = prompt_blocks(&talk);
        for blocks in &prompts {
            assert!(blocks.iter().any(says_something), "{words:?} with {files:?}: the agent was sent an empty prompt: {blocks:?}");
        }
        assert_eq!(prompts.len(), usize::from(!files.is_empty()), "{words:?} with {files:?}: a message of files that are gone is told, and one of nothing is not");
    }
    // An empty first prompt (`--prompt ''`) begins no turn.
    let mut talk = Talk::new(Options { prompt: Some(String::new()), ..chatty() });
    talk.up();
    assert!(prompt_blocks(&talk).is_empty(), "{:?}", talk.sent_methods());
    // The words that are said go as they are, and so does a message that has them and a file that is gone.
    let mut talk = thread();
    talk.says(chat::Input::Say { text: "go on".into(), files: Vec::new() });
    assert_eq!(prompt_blocks(&talk), [vec![json!({"type": "text", "text": "go on"})]]);
}

#[test]
fn going_back_to_a_session_names_the_folder_of_the_thread_and_the_whole_set_of_tool_servers() {
    // ACP says that `cwd` of a `session/resume` is the session's own folder and that its `mcpServers` are the complete set that the client gives, not
    // what is added to the session's old ones: so a Thread that goes back to a session names its own folder (the session's, since a Thread is begun in
    // the folder of the session it goes back to) and the same servers that a new session of the Thread is told, `session/load` as well.
    let db = McpServerSpec { name: "db".into(), command: "/opt/db/server".into(), args: vec!["--quiet".into()], env: vec![("DB_HOST".into(), "localhost".into())] };
    let servers = vec![cursio_server(&["mcp", "--panes"]), db];
    let whole = Value::Array(servers.iter().map(McpServerSpec::to_json).collect());
    // The Thread's own folder is a whole path where the test runs: `/work/project` has no drive, so on Windows it is none and the test is given `C:\work\project`.
    let own = if cfg!(windows) { r"C:\work\project" } else { "/work/project" };
    let mut fresh = Talk::new(Options { mcp_servers: servers.clone(), ..chatty() });
    fresh.up();
    assert_eq!(fresh.sent[1]["method"], "session/new");
    assert_eq!(fresh.sent[1]["params"]["mcpServers"], whole, "a new session is told both");
    for (capabilities, method) in [(json!({"loadSession": true}), "session/load"), (json!({"sessionCapabilities": {"resume": {}}}), "session/resume")] {
        let mut talk = Talk::new(Options { resume: Some("sess-9".into()), cwd: std::path::PathBuf::from(own), mcp_servers: servers.clone(), ..chatty() });
        up_with(&mut talk, capabilities);
        let sent = talk.sent_methods();
        let request = talk.sent.iter().find(|value| value["method"] == method).unwrap_or_else(|| panic!("{method} was not sent: {sent:?}"));
        assert_eq!(request["params"]["sessionId"], "sess-9");
        let folder = request["params"]["cwd"].as_str().unwrap_or_default();
        assert!(Path::new(folder).is_absolute(), "{method}: a folder is given by its whole path, and this one is `{folder}`");
        assert_eq!(folder, own, "{method}: the Thread's own folder");
        assert_eq!(request["params"]["mcpServers"], whole, "{method}: the complete set, the one that a new session is told");
    }
}

#[test]
fn a_tool_server_names_no_environment_variable_twice() {
    // ACP rejects a stdio server whose `env` names a variable twice, and an agent that is sent one refuses the whole request that began the session.
    // An environment has one value for a name, the later one, so the later is the one that goes.
    let doubled = McpServerSpec {
        name: "db".into(),
        command: "/opt/db/server".into(),
        args: Vec::new(),
        env: vec![("DB_HOST".into(), "old".into()), ("DB_PORT".into(), "5432".into()), ("DB_HOST".into(), "new".into())],
    };
    let wire = doubled.to_json();
    let pairs: Vec<(&str, &str)> = wire["env"].as_array().expect("a list").iter().map(|var| (var["name"].as_str().unwrap_or_default(), var["value"].as_str().unwrap_or_default())).collect();
    assert_eq!(pairs, [("DB_HOST", "new"), ("DB_PORT", "5432")]);
    // The request that begins a session carries the same list.
    let mut talk = Talk::new(Options { mcp_servers: vec![doubled], ..chatty() });
    talk.up();
    let names: Vec<&str> = talk.sent[1]["params"]["mcpServers"][0]["env"].as_array().expect("a list").iter().filter_map(|var| var["name"].as_str()).collect();
    assert_eq!(names, ["DB_HOST", "DB_PORT"], "{:?}", talk.sent[1]);
    // The server that Cursio makes of itself has every variable of its table once, however many of them the shell has.
    let own = crate::acp::tools::server(crate::config::ChatTools::Panes, Path::new("/opt/cursio/cursio"), |name| Some(format!("value of {name}"))).expect("a server");
    let own_names: Vec<&str> = own.env.iter().map(|(name, _)| name.as_str()).collect();
    let mut once = own_names.clone();
    once.sort_unstable();
    once.dedup();
    assert_eq!(once.len(), own_names.len(), "{own_names:?}");
}

#[test]
fn a_setting_of_a_type_that_nobody_knows_is_left_alone_and_the_others_stay() {
    // ACP: a client ignores a configuration option whose type it does not know. The rest of the options are drawn, and the session is open.
    let mut talk = Talk::new(chatty());
    talk.up_saying(json!({"configOptions": [
        {"id": "model", "name": "Model", "type": "select", "currentValue": "a", "options": [{"value": "a", "name": "A"}, {"value": "b", "name": "B"}]},
        {"id": "temperature", "name": "Temperature", "type": "slider", "currentValue": 0.5, "min": 0, "max": 1},
        {"id": "fast", "name": "Fast mode", "type": "boolean", "currentValue": true},
        {"id": "layout", "name": "Layout", "type": "tree", "currentValue": "x", "options": [{"value": "x", "name": "X"}]},
    ]}));
    let told = talk.heard();
    let ids: Vec<String> = settings_told(&told).into_iter().map(|setting| setting.id).collect();
    assert_eq!(ids, ["model", "fast"], "{told:?}");
    assert!(talk.exit.is_none() && !told.iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. })), "{told:?}");
}

/// The lists of steps that a window was told, as the words of each step, in the order they were told.
fn steps_told(told: &[chat::Event]) -> Vec<Vec<String>> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Plan { steps } => Some(steps.iter().map(|step| step.what.clone()).collect()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_plan_of_a_kind_that_is_not_read_still_replaces_the_list_of_steps_that_was_drawn_for_it() {
    // ACP: a plan update of a type that a client does not know still REPLACES the plan that has its id. The Thread cannot draw it, but the steps that it
    // drew for the plan before are no longer the plan, so they go, as they do when the plan is removed. Another plan's id, and a helper's checklist
    // (`plan:` and an id), are not this list and leave it as it is.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    let entries = json!([{"content": "Read the parser", "priority": "high", "status": "pending"}, {"content": "Run the tests", "priority": "low", "status": "pending"}]);
    talk.update(json!({"sessionUpdate": "plan_update", "plan": {"type": "items", "planId": "todo", "entries": entries}}));
    assert_eq!(steps_told(&talk.heard()), [["Read the parser", "Run the tests"]]);
    for other in ["other", "plan:toolu_1"] {
        talk.update(json!({"sessionUpdate": "plan_update", "plan": {"type": "hologram", "planId": other, "content": "words"}}));
        let told = talk.heard();
        assert!(steps_told(&told).is_empty(), "{other}: a plan of another id is not the one on the screen: {told:?}");
    }
    talk.update(json!({"sessionUpdate": "plan_update", "plan": {"type": "hologram", "planId": "todo", "content": "words"}}));
    let told = talk.heard();
    assert_eq!(steps_told(&told), [Vec::<String>::new()], "the plan was replaced by one that is not read: {told:?}");
    // The list that is gone is not taken away twice, and a list of the same id that comes after is drawn.
    talk.update(json!({"sessionUpdate": "plan_update", "plan": {"type": "hologram", "planId": "todo", "content": "more words"}}));
    assert!(steps_told(&talk.heard()).is_empty());
    talk.update(json!({"sessionUpdate": "plan_update", "plan": {"type": "items", "planId": "todo", "entries": [{"content": "Again", "priority": "low", "status": "pending"}]}}));
    assert_eq!(steps_told(&talk.heard()), [["Again"]]);
}

#[test]
fn a_request_that_the_agent_withdraws_after_it_was_answered_gets_no_second_answer() {
    // ACP: a client ignores a `$/cancel_request` that names a request that is unknown or that it has answered already (`wire_gaps.rs` holds the unknown
    // ones). The answer went when the person chose; the withdrawal that comes later changes nothing, and nothing is sent to an agent that has gone on.
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.heard();
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "k9", "title": "Run cargo fmt", "kind": "execute", "status": "pending", "rawInput": {"command": "cargo fmt"},
    }));
    talk.hears(permission_request(77, "k9", &ALLOW_OR_NOT));
    let ask = ask_of(&talk.heard()).0;
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    let answered = talk.sent.last().cloned().expect("the answer");
    assert_eq!((&answered["id"], answered["result"]["outcome"]["outcome"].as_str()), (&json!(77), Some("selected")), "{answered}");
    let sent = talk.sent.len();
    talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "method": "$/cancel_request", "params": {"requestId": 77}}));
    let told = talk.heard();
    assert_eq!(talk.sent.len(), sent, "nothing goes to the agent: {:?}", &talk.sent[sent..]);
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { .. } | chat::Event::Answered { .. } | chat::Event::Done { .. })), "{told:?}");
}
