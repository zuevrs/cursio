//! What omp's windows over the Thread ask of the agent (`build72_omp_windows_2`): the model window reads the models again when it opens and when a
//! sign-in ended; the tree window asks for the tree of the session and is told its turns, the way the Thread finds them again.

use super::*;
use crate::acp::omp_rpc::OmpRpcBridge;

fn omp_thread() -> Talk {
    let mut talk = Talk::new(Options { omp_rpc: true, ..chatty() });
    up_with(&mut talk, omp_capabilities());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": omp_session("anthropic/claude-sonnet-4-5", "auto", &["low", "high"], "default")}));
    talk.heard();
    talk
}

/// The `type` of each command that went to omp.
fn types(lines: &[String]) -> Vec<String> {
    lines.iter().filter_map(|line| serde_json::from_str::<Value>(line).ok()).filter_map(|value| value["type"].as_str().map(str::to_string)).collect()
}

fn answer(command: &str, success: bool, data: Value) -> String {
    json!({"id": "rpc_9", "type": "response", "command": command, "success": success, "data": data}).to_string()
}

#[test]
fn a_window_of_models_that_opens_has_omp_asked_for_its_models_again() {
    let mut talk = omp_thread();
    let before = talk.sent.len();
    talk.says(chat::Input::ReadModels);
    let asked = talk.sent.last().expect("the engine tells omp's bridge");
    assert_eq!(talk.sent.len(), before + 1);
    assert_eq!(asked["method"], "omp/models");
}

#[test]
fn an_agent_that_is_not_omp_has_nothing_to_read_again() {
    let mut plain = Talk::new(chatty());
    plain.up();
    plain.heard();
    let before = plain.sent.len();
    plain.says(chat::Input::ReadModels);
    assert_eq!(plain.sent.len(), before, "{:?}", plain.sent.last());
    assert!(plain.heard().is_empty(), "the window is told nothing either");
}

#[test]
fn the_bridge_reads_the_models_again_when_the_engine_asks() {
    let mut bridge = OmpRpcBridge::new();
    let (sent, told) = bridge.from_engine(&json!({"jsonrpc": "2.0", "method": "omp/models", "params": {}}).to_string());
    assert!(told.is_empty(), "{told:?}");
    assert_eq!(types(&sent), vec!["get_available_models"]);
}

#[test]
fn the_models_are_read_again_when_omp_says_a_sign_in_or_a_sign_out_ended() {
    for command in ["login", "logout"] {
        let mut bridge = OmpRpcBridge::new();
        let (sent, _) = bridge.from_rpc(&answer(command, true, json!({"providerId": "anthropic"})));
        assert_eq!(types(&sent), vec!["get_available_models"], "after {command}");
    }
}

#[test]
fn a_sign_in_that_failed_changes_no_list() {
    let mut bridge = OmpRpcBridge::new();
    let failed = json!({"id": "rpc_9", "type": "response", "command": "login", "success": false, "error": "cancelled"}).to_string();
    let (sent, told) = bridge.from_rpc(&failed);
    assert!(types(&sent).is_empty(), "{sent:?}");
    assert!(told.is_empty(), "{told:?}");
}

#[test]
fn the_list_that_comes_back_replaces_the_facts_the_window_has() {
    let mut bridge = OmpRpcBridge::new();
    let models = |ids: &[&str]| json!({"models": ids.iter().map(|id| json!({"provider": "anthropic", "id": id, "name": id})).collect::<Vec<_>>()});
    let facts_of = |told: &[Message]| -> Vec<usize> {
        told.iter()
            .filter_map(|message| match message {
                Message::Notice { params, .. } => params.get("update").filter(|update| update["sessionUpdate"] == "omp_model_facts").and_then(|update| update["models"].as_array().map(Vec::len)),
                _ => None,
            })
            .collect()
    };
    let (_, first) = bridge.from_rpc(&answer("get_available_models", true, models(&["a", "b"])));
    let (_, again) = bridge.from_rpc(&answer("get_available_models", true, models(&["a", "b", "c"])));
    assert_eq!(facts_of(&first), vec![2]);
    assert_eq!(facts_of(&again), vec![3], "the second reading is the whole list, not what was added to the first");
}

// ---- the tree of the session (omp's `/tree` and `/branch`) ----

/// The updates of the kind `omp_tree` that the bridge made.
fn tree_told(told: &[Message]) -> Vec<Value> {
    told.iter()
        .filter_map(|message| match message {
            Message::Notice { params, .. } if params["update"]["sessionUpdate"] == "omp_tree" => Some(params["update"].clone()),
            _ => None,
        })
        .collect()
}

/// The name that the bridge gave the command of this kind among the lines it sent.
fn id_of(sent: &[String], kind: &str) -> String {
    sent.iter()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|value| value["type"] == kind)
        .and_then(|value| value["id"].as_str().map(str::to_string))
        .unwrap_or_else(|| panic!("no {kind} in {sent:?}"))
}

/// The answer to `get_tree` for a session of `turns` turns, each of a person's entry and an agent's, one inside the other: written as text, for
/// the nesting is far deeper than the parser takes.
fn deep_tree_line(id: &str, turns: usize) -> String {
    let mut open = String::new();
    let mut close = String::new();
    for n in 0..turns {
        let parent = if n == 0 { "null".to_string() } else { format!("\"a{}\"", n - 1) };
        open.push_str(&format!(
            r#"{{"entry":{{"type":"message","id":"u{n}","parentId":{parent},"message":{{"role":"user","content":"turn {n}","timestamp":{n}}}}},"children":["#
        ));
        open.push_str(&format!(r#"{{"entry":{{"type":"message","id":"a{n}","parentId":"u{n}","message":{{"role":"assistant","content":[]}}}},"children":["#));
        close.push_str("]}]}");
    }
    format!(
        r#"{{"id":"{id}","type":"response","command":"get_tree","success":true,"data":{{"tree":[{open}{close}],"leafId":"a{}"}}}}"#,
        turns.saturating_sub(1)
    )
}

/// A bridge that has been asked for the tree, and what it sent.
fn asked_for_the_tree() -> (OmpRpcBridge, Vec<String>) {
    let mut bridge = OmpRpcBridge::new();
    let (sent, told) = bridge.from_engine(&json!({"jsonrpc": "2.0", "method": "omp/tree", "params": {}}).to_string());
    assert!(told.is_empty(), "{told:?}");
    (bridge, sent)
}

#[test]
fn a_window_of_the_tree_that_opens_has_omp_asked_for_the_tree() {
    let mut talk = omp_thread();
    let before = talk.sent.len();
    talk.says(chat::Input::ReadTree);
    assert_eq!(talk.sent.len(), before + 1);
    assert_eq!(talk.sent.last().expect("the engine tells omp's bridge")["method"], "omp/tree");
}

#[test]
fn an_agent_that_is_not_omp_has_no_tree_to_read() {
    let mut plain = Talk::new(chatty());
    plain.up();
    plain.heard();
    let before = plain.sent.len();
    plain.says(chat::Input::ReadTree);
    assert_eq!(plain.sent.len(), before, "{:?}", plain.sent.last());
    assert!(plain.heard().is_empty(), "the window is told nothing either");
}

#[test]
fn the_bridge_asks_for_the_way_and_then_for_the_whole_tree() {
    let (_, sent) = asked_for_the_tree();
    assert_eq!(types(&sent), vec!["get_branch_messages", "get_tree"]);
}

#[test]
fn a_rewind_that_is_under_way_keeps_its_own_answer_and_the_tree_is_asked_alone() {
    let mut bridge = OmpRpcBridge::new();
    let mut first = Vec::new();
    bridge.truncate_to_user_turn(1, &mut first);
    assert_eq!(types(&first), vec!["get_branch_messages"]);
    let (sent, _) = bridge.from_engine(&json!({"jsonrpc": "2.0", "method": "omp/tree", "params": {}}).to_string());
    assert_eq!(types(&sent), vec!["get_tree"], "the rewind's answer is not taken for the window's");
    // The rewind's answer goes on to the branch, as it always did.
    let (after, told) = bridge.from_rpc(&answer("get_branch_messages", true, json!({"messages": [{"entryId": "e0", "text": "a"}, {"entryId": "e1", "text": "b"}]})));
    assert_eq!(types(&after), vec!["branch"]);
    assert!(tree_told(&told).is_empty(), "{told:?}");
}

#[test]
fn the_way_comes_first_as_turns_and_makes_no_rewind() {
    let (mut bridge, _) = asked_for_the_tree();
    let messages = json!({"messages": [{"entryId": "e0", "text": "first"}, {"entryId": "e1", "text": "second"}]});
    let (sent, told) = bridge.from_rpc(&answer("get_branch_messages", true, messages));
    assert!(types(&sent).is_empty(), "no `branch` goes to omp for a window that only reads: {sent:?}");
    let updates = tree_told(&told);
    assert_eq!(updates.len(), 1, "{told:?}");
    assert_eq!(updates[0]["complete"], false, "this is only the way");
    let turns = updates[0]["turns"].as_array().expect("turns");
    assert_eq!(turns.len(), 2);
    assert_eq!((turns[1]["id"].as_str(), turns[1]["parent"].as_str(), turns[1]["on_path"].as_bool()), (Some("e1"), Some("e0"), Some(true)));
    assert_eq!(turns[1]["text"], "second");
    // A second answer of that kind is no longer the window's.
    let (_, again) = bridge.from_rpc(&answer("get_branch_messages", true, json!({"messages": []})));
    assert!(tree_told(&again).is_empty(), "{again:?}");
}

#[test]
fn a_tree_too_deep_for_the_parser_comes_as_turns_and_its_request_is_forgotten() {
    let (mut bridge, sent) = asked_for_the_tree();
    assert_eq!(bridge.pending_command_count(), 2);
    let line = deep_tree_line(&id_of(&sent, "get_tree"), 500);
    assert!(serde_json::from_str::<Value>(&line).is_err(), "the fixture must be deeper than the parser takes");
    let (to_omp, told) = bridge.from_rpc(&line);
    assert!(to_omp.is_empty(), "{to_omp:?}");
    let updates = tree_told(&told);
    assert_eq!(updates.len(), 1, "{told:?}");
    assert_eq!(updates[0]["complete"], true);
    assert_eq!(updates[0]["error"], Value::Null);
    let turns = updates[0]["turns"].as_array().expect("turns");
    assert_eq!(turns.len(), 500);
    assert_eq!(turns[499]["text"], "turn 499");
    assert!(turns.iter().all(|turn| turn["on_path"] == true), "a session that never forked is all on the way");
    assert_eq!(bridge.pending_command_count(), 1, "the request for the tree is answered");
}

#[test]
fn a_tree_that_omp_refused_is_told_with_the_way_and_why() {
    let (mut bridge, sent) = asked_for_the_tree();
    bridge.from_rpc(&answer("get_branch_messages", true, json!({"messages": [{"entryId": "e0", "text": "first"}]})));
    let refused = json!({"id": id_of(&sent, "get_tree"), "type": "response", "command": "get_tree", "success": false, "error": "session is closed"}).to_string();
    let (_, told) = bridge.from_rpc(&refused);
    let updates = tree_told(&told);
    assert_eq!(updates.len(), 1, "{told:?}");
    assert_eq!(updates[0]["error"], "session is closed");
    assert_eq!(updates[0]["complete"], true);
    assert_eq!(updates[0]["turns"].as_array().map(Vec::len), Some(1), "what was read of the way stays");
}

#[test]
fn a_tree_with_no_turn_that_was_understood_leaves_the_way_standing() {
    let (mut bridge, sent) = asked_for_the_tree();
    bridge.from_rpc(&answer("get_branch_messages", true, json!({"messages": [{"entryId": "e0", "text": "first"}]})));
    let strange = json!({"id": id_of(&sent, "get_tree"), "type": "response", "command": "get_tree", "success": true, "data": {"tree": [{"node": 1}], "leafId": null}}).to_string();
    let (_, told) = bridge.from_rpc(&strange);
    let updates = tree_told(&told);
    assert_eq!(updates.len(), 1, "{told:?}");
    assert_eq!(updates[0]["turns"].as_array().map(Vec::len), Some(1));
    assert_eq!(updates[0]["complete"], true);
}

#[test]
fn a_line_of_omp_that_is_no_answer_to_the_tree_is_read_as_it_always_was() {
    let mut bridge = OmpRpcBridge::new();
    // A message that happens to say `get_tree` in its head is still a message.
    let (_, told) = bridge.from_rpc(&json!({"type": "agent_start", "note": "get_tree"}).to_string());
    assert!(tree_told(&told).is_empty(), "{told:?}");
    let (sent, _) = bridge.from_rpc(&answer("login", true, json!({"providerId": "get_tree"})));
    assert_eq!(types(&sent), vec!["get_available_models"]);
}

#[test]
fn the_engine_tells_a_window_the_turns_in_groups_and_keeps_none_for_a_window_that_comes_later() {
    let mut talk = omp_thread();
    let turns: Vec<Value> = (0..600)
        .map(|n| json!({"id": format!("{n:0>36}"), "parent": if n == 0 { Value::Null } else { json!(format!("{:0>36}", n - 1)) }, "text": "x".repeat(240), "at": 1_700_000_000_000u64 + n, "on_path": n % 3 != 0}))
        .collect();
    talk.update(json!({"sessionUpdate": "omp_tree", "turns": turns, "complete": true}));
    let told = talk.heard();
    let groups: Vec<(usize, bool)> = told.iter().filter_map(|event| match event { chat::Event::Tree { turns, append, .. } => Some((turns.len(), *append)), _ => None }).collect();
    assert!(groups.len() > 1, "{groups:?}");
    assert!(!groups[0].1 && groups[1..].iter().all(|(_, append)| *append), "the first replaces and the rest add: {groups:?}");
    for event in &told {
        assert!(serde_json::to_string(event).unwrap().len() < crate::osc::REPORT_LIMIT, "an event that a window would drop whole");
    }
    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event);
    }
    let tree = log.tree.expect("the window has the tree");
    assert_eq!(tree.turns.len(), 600);
    assert!(tree.complete);
    assert_eq!(tree.seq as usize, groups.len(), "each group moves the count, so that a window that shows the tree reads it again");
    assert_eq!(tree.turns[1].parent.as_deref(), Some(format!("{:0>36}", 0).as_str()));
    // A window that is told again what is kept gets no tree: it asks for its own.
    talk.says(chat::Input::Resend);
    assert!(!talk.heard().iter().any(|event| matches!(event, chat::Event::Tree { .. })));
}

#[test]
fn a_tree_that_could_not_be_read_is_one_event_with_the_reason_and_no_turns() {
    let mut talk = omp_thread();
    talk.update(json!({"sessionUpdate": "omp_tree", "turns": [], "complete": true, "error": "session is closed"}));
    let told = talk.heard();
    let trees: Vec<&chat::Event> = told.iter().filter(|event| matches!(event, chat::Event::Tree { .. })).collect();
    assert_eq!(trees.len(), 1, "{told:?}");
    assert!(matches!(trees[0], chat::Event::Tree { turns, append: false, complete: true, error: Some(why) } if turns.is_empty() && why == "session is closed"));
    // A word with turns that are none is a tree of no turns, and a word that is not a list of turns is one too.
    talk.update(json!({"sessionUpdate": "omp_tree", "turns": "not a list"}));
    let again = talk.heard();
    assert!(again.iter().any(|event| matches!(event, chat::Event::Tree { turns, complete: false, error: None, .. } if turns.is_empty())), "{again:?}");
}
