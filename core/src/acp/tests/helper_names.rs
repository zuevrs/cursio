//! The call that hands work to a helper, for Antigravity and for Devin: it is a helper row (a card) as the same call of the agents before them is, and no other call of theirs is. Antigravity's frames carry the tool
//! as `name` (`vendors/traces/antigravity/antigravity_tools.jsonl`), Devin's carry it in `_meta["cognition.ai/inferenceToolName"]` (`vendors/traces/devin/devin_read.jsonl`), a place that nothing read. The frames
//! below are in the shape of those two real files with the name of the helper's tool in the place where each says it: what is in the INPUT of such a call has not been seen (a real run that delegates is owed),
//! so no key of an input is read or guessed here, and the titles are made up, for it is the name that decides.

use super::dialect_helpers::thread_of;
use super::*;
use crate::vendors::VendorId;

const KEY: &str = "cognition.ai/inferenceToolName";

/// A Thread of the agent, up and at work on one message.
fn at_work(vendor: VendorId) -> Talk {
    let mut talk = Talk::new(thread_of(vendor));
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "ask a helper to read notes.txt".into(), files: vec![] });
    talk.heard();
    talk
}

/// A call of Antigravity, as its real frames are: the tool is the `name`, the kind is `other` and the title says `Run` and the name.
fn antigravity_call(id: &str, name: &str, status: &str) -> Value {
    json!({
        "sessionUpdate": if status == "in_progress" { "tool_call" } else { "tool_call_update" }, "toolCallId": id, "name": name,
        "args": {"toolSummary": "Hand it on"}, "status": status, "kind": "other", "title": format!("Run {name}"), "rawInput": {"toolSummary": "Hand it on"},
    })
}

/// A call of Devin, as its real frames are: the tool is in `_meta`, with the time that the program put beside it, and the input is not given.
fn devin_call(id: &str, name: &str, update: &str) -> Value {
    json!({
        "sessionUpdate": update, "toolCallId": id, "title": "Run tool", "kind": "other", "status": if update == "tool_call" { "pending" } else { "in_progress" },
        "_meta": {KEY: name, "cognition.ai/timestamp": "2026-12-04T15:33:16.149932+00:00"},
    })
}

/// How the window was last told that the call `id` began: its title, its kind and its agent.
fn last_began(told: &[chat::Event], id: &str) -> Option<(String, String, Option<String>)> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::ToolBegan { id: said, title, kind, agent, .. } if said == id => Some((title.clone(), kind.clone(), agent.clone())),
        _ => None,
    })
}

fn ended(told: &[chat::Event], id: &str) -> Option<bool> {
    told.iter().find_map(|event| match event {
        chat::Event::ToolEnded { id: said, ok, .. } if said == id => Some(*ok),
        _ => None,
    })
}

/// What a call was told as: the kind that the row of it has.
fn kind_of_call(talk: &mut Talk, frame: Value, id: &str) -> String {
    talk.update(frame);
    let told = talk.heard();
    let (_, kind, agent) = last_began(&told, id).unwrap_or_else(|| panic!("the call {id} began: {told:?}"));
    assert!(agent.is_none() || kind == "subagent", "an agent is told only of a helper row: {told:?}");
    kind
}

#[test]
fn the_helper_tool_of_antigravity_is_a_helper_row_by_the_name_its_frames_carry_and_its_other_tools_are_not() {
    let mut talk = at_work(VendorId::Antigravity);
    assert_eq!(kind_of_call(&mut talk, antigravity_call("a-1", "invoke_subagent", "in_progress"), "a-1"), "subagent", "the call that hands work to a helper has the kind that says it");
    // The same frame of the real file, with the name that it really has: an ordinary row.
    assert_eq!(kind_of_call(&mut talk, antigravity_call("a-2", "mcp_cursio_pane_list", "in_progress"), "a-2"), "other");
    // The helper's call goes on and ends as any call does, and it is still a helper row when the update is told.
    talk.update(antigravity_call("a-1", "invoke_subagent", "completed"));
    let told = talk.heard();
    assert_eq!(ended(&told, "a-1"), Some(true), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::ToolBegan { id, kind, .. } if id == "a-1" && kind != "subagent")), "the row is not turned into another kind: {told:?}");
}

#[test]
fn the_helper_tool_of_devin_is_a_helper_row_by_the_name_in_its_meta_and_its_other_tools_are_not() {
    let mut talk = at_work(VendorId::Devin);
    assert_eq!(kind_of_call(&mut talk, devin_call("d-1", "run_subagent", "tool_call"), "d-1"), "subagent", "the call that hands work to a helper has the kind that says it");
    // The listing of tools that a real run of Devin's tools carries in the same place (`mcp_list_tools`), and the read of the real file kept here: ordinary rows, whatever the title says.
    assert_eq!(kind_of_call(&mut talk, devin_call("d-2", "mcp_list_tools", "tool_call"), "d-2"), "other", "a listing of tools makes no card");
    assert_ne!(kind_of_call(&mut talk, devin_call("d-3", "read", "tool_call"), "d-3"), "subagent", "the title and the kind of this frame are made up, and its name is a read's: no helper");
    // The frames after the first carry the name too, and the row stays a helper row to its end.
    talk.update(devin_call("d-1", "run_subagent", "tool_call_update"));
    talk.update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "d-1", "status": "completed", "content": [{"type": "content", "content": {"type": "text", "text": "done"}}],
        "_meta": {KEY: "run_subagent"},
    }));
    let told = talk.heard();
    assert_eq!(ended(&told, "d-1"), Some(true), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::ToolBegan { id, kind, .. } if id == "d-1" && kind != "subagent")), "the row is not turned into another kind: {told:?}");
}

#[test]
fn only_the_whole_name_of_the_tool_makes_a_helper_row_and_case_does_not_matter() {
    let child = super::super::child::name_of;
    let named = |name: &str| json!({"sessionUpdate": "tool_call", "toolCallId": "x", "name": name});
    for name in ["invoke_subagent", "run_subagent", "RUN_SUBAGENT", "Invoke_Subagent"] {
        assert_eq!(child(&named(name)).as_deref(), Some(name));
        assert!(super::super::child::agent_of(Some(name), "", None).is_some(), "{name} starts a helper");
    }
    for name in ["invoke_subagents", "run_subagent_status", "mcp_run_subagent", "subagent_list", "invoke", "run", "mcp_list_tools", "read"] {
        assert!(super::super::child::agent_of(Some(name), "", None).is_none(), "{name} starts none");
    }
}

#[test]
fn the_name_in_the_meta_of_devin_is_read_last_of_all_and_only_where_it_is_a_word() {
    let child = super::super::child::name_of;
    let in_meta = |value: Value| json!({"sessionUpdate": "tool_call", "toolCallId": "x", "_meta": {KEY: value}});
    assert_eq!(child(&in_meta(json!("run_subagent"))).as_deref(), Some("run_subagent"));
    assert_eq!(child(&in_meta(json!("  run_subagent \n"))).as_deref(), Some("run_subagent"), "a name is told without the blanks around it");
    // What is not a word names nothing: a blank, a number, a list, an object, nothing.
    for value in [json!(""), json!("   "), json!(7), json!(true), json!(["run_subagent"]), json!({"name": "run_subagent"}), Value::Null] {
        assert_eq!(child(&in_meta(value.clone())), None, "{value}");
    }
    assert_eq!(child(&json!({"sessionUpdate": "tool_call", "toolCallId": "x", "_meta": "run_subagent"})), None, "a `_meta` that is no object names nothing");
    assert_eq!(child(&json!({"sessionUpdate": "tool_call", "toolCallId": "x", "_meta": [{KEY: "run_subagent"}]})), None);
    // Every place that was read before it is read as it was: the name of the call, `_meta` of the five dialects, and the `_toolName` of Cursor Agent's input.
    let with = |extra: Value| {
        let mut update = json!({"sessionUpdate": "tool_call", "toolCallId": "x", "_meta": {KEY: "run_subagent"}});
        for (key, value) in extra.as_object().expect("an object") {
            update[key] = value.clone();
        }
        update
    };
    assert_eq!(child(&with(json!({"name": "Read"}))).as_deref(), Some("Read"));
    assert_eq!(child(&with(json!({"toolName": "Edit"}))).as_deref(), Some("Edit"));
    assert_eq!(child(&with(json!({"rawInput": {"_toolName": "task"}}))).as_deref(), Some("task"));
    let mut dialect = with(json!({}));
    dialect["_meta"]["claudeCode"] = json!({"toolName": "Bash"});
    assert_eq!(child(&dialect).as_deref(), Some("Bash"));
}

#[test]
fn the_real_frames_of_the_two_agents_are_not_made_helper_rows_by_the_new_names() {
    // The real files that the cards keep: every call in them is a read, a listing or a call of Cursio's own tool, and none starts a helper, whichever place its name is read from.
    let files = [
        include_str!("../../vendors/traces/devin/devin_read.jsonl"),
        include_str!("../../vendors/traces/antigravity/antigravity_read.jsonl"),
        include_str!("../../vendors/traces/antigravity/antigravity_tools.jsonl"),
    ];
    let mut named = Vec::new();
    for file in files {
        for line in file.lines().filter(|line| !line.trim().is_empty()) {
            let frame: Value = serde_json::from_str(line).expect("a line of a record is JSON");
            let Some(update) = frame.pointer("/params/update").or_else(|| frame.pointer("/params/toolCall")) else { continue };
            if update.get("toolCallId").is_none() {
                continue;
            }
            let title = text(update, "title").unwrap_or_default();
            let name = super::super::child::name_of(update);
            assert!(super::super::child::agent_of(name.as_deref(), title, update.get("rawInput")).is_none(), "no helper in a real frame: {line}");
            named.extend(name);
        }
    }
    // The names that were read from them: Devin's in `_meta`, Antigravity's as `name`.
    named.sort();
    named.dedup();
    assert_eq!(named, ["mcp_cursio_pane_list", "read", "read_file"], "the names of the real frames");
}
