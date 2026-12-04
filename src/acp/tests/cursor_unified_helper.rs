//! The helper of the unified `cursor-agent` (2.0.9). The frames are those of a real helper turn that was recorded on 2026-12-04 (a prompt that hands "Compute 6 times 7" to a helper), with the long
//! texts of the call's result cut and no id changed.
//!
//! The call is `spawn_subagent`: its first frame is titled with that name and has the helper's `prompt` and `description` as input, the frames after it are titled with the description, and the one
//! that ends it says in `rawOutput` who the helper was (`SubagentCompleted`, with its session, its kind and its numbers). Every frame of the call has `_meta["x.ai/tool"]` with the name and the
//! kind `task`. The program says the same twice more as notifications of its own (`_x.ai/session_notification`: `subagent_spawned` and `subagent_finished`): they make no row, since the call's
//! frames already say it, and what the Thread does with them is in `cursor_unified_background_helper`. Before this the call was an ordinary row, called `spawn_subagent` and then by the
//! description, and the helper was no row of the roster.

use super::dialect_helpers::thread_of;
use super::*;
use crate::vendors::VendorId;

const CALL: &str = "call-fdc9d4d3-5de9-44f7-832e-3651b09349d9-1\nfc_dd1f576c-5f38-4d9f-af6b-00abbf26cc59_0";
const HELPER: &str = "ce09f86d-1d35-4e3d-9bcb-dadd269dbf66";
const PROMPT: &str = "Compute 6 times 7. Reply with only the integer result, nothing else.";

/// What every frame of the call carries, as the program wrote it.
fn marked() -> Value {
    json!({"x.ai/tool": {"version": 1, "name": "spawn_subagent", "kind": "task", "namespace": "grok_build", "label": "Subagent", "read_only": false}})
}

/// A Thread of Cursor Agent, up and at work on one message.
fn at_work() -> Talk {
    let mut talk = Talk::new(thread_of(VendorId::Cursor));
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "ask a helper to compute 6 times 7".into(), files: vec![] });
    talk.heard();
    talk
}

/// The first frame of the call: titled with the tool's name, with what the helper is to do as its input.
fn begins() -> Value {
    json!({
        "sessionUpdate": "tool_call", "toolCallId": CALL, "title": "spawn_subagent",
        "rawInput": {"prompt": PROMPT, "description": "Compute 6 times 7"}, "_meta": marked(),
    })
}

/// The frame after it: the title is the description now, and the input says how the call waits.
fn goes_on() -> Value {
    json!({
        "sessionUpdate": "tool_call_update", "toolCallId": CALL, "kind": "other", "title": "Compute 6 times 7", "locations": [],
        "rawInput": {"variant": "Task", "prompt": PROMPT, "description": "Compute 6 times 7", "run_in_background": false, "task_id": null}, "_meta": marked(),
    })
}

/// The frame that ends the call, with the helper's answer in the text and who the helper was in `rawOutput`.
fn ends() -> Value {
    json!({
        "sessionUpdate": "tool_call_update", "toolCallId": CALL, "kind": "other", "status": "completed", "title": "Compute 6 times 7",
        "content": [{"type": "content", "content": {"type": "text", "text": format!("42\n\n<subagent_meta>id={HELPER}, tool_calls=0, turns=1, duration_ms=2660</subagent_meta>")}}],
        "rawInput": {"prompt": PROMPT, "description": "Compute 6 times 7", "run_in_background": false, "model": "grok-4.7-high", "task_id": null},
        "rawOutput": {
            "type": "SubagentCompleted", "output": "42", "subagent_id": HELPER, "subagent_type": "general-purpose", "tool_calls": 0, "turns": 1,
            "duration_ms": 2639, "worktree_path": null, "resume_from_hint": HELPER,
        },
        "_meta": marked(),
    })
}

/// What the window was told of the call `id` as it began: its title, its kind and its agent.
fn began(told: &[chat::Event], id: &str) -> Option<(String, String, Option<String>)> {
    told.iter().find_map(|event| match event {
        chat::Event::ToolBegan { id: said, title, kind, agent, .. } if said == id => Some((title.clone(), kind.clone(), agent.clone())),
        _ => None,
    })
}

fn assigned(told: &[chat::Event], id: &str) -> Option<String> {
    told.iter().find_map(|event| match event {
        chat::Event::Assigned { id: said, text } if said == id => Some(text.clone()),
        _ => None,
    })
}

fn ended(told: &[chat::Event], id: &str) -> Option<bool> {
    told.iter().find_map(|event| match event {
        chat::Event::ToolEnded { id: said, ok, .. } if said == id => Some(*ok),
        _ => None,
    })
}

/// The helpers that the roster was told, in the last list that it was told.
fn roster(told: &[chat::Event]) -> Vec<plan::Subagent> {
    told.iter().rev().find_map(|event| if let chat::Event::Subagents { items } = event { Some(items.clone()) } else { None }).unwrap_or_default()
}

#[test]
fn the_spawn_call_of_the_unified_program_is_a_helper_row_with_what_it_was_sent_to_do() {
    let mut talk = at_work();
    talk.update(begins());
    let told = talk.heard();
    assert_eq!(
        began(&told, CALL),
        Some(("Compute 6 times 7".to_string(), "subagent".to_string(), None)),
        "a row of the kind that says it, called by what the helper is for and not by the name of the tool: {told:?}"
    );
    assert_eq!(assigned(&told, CALL).as_deref(), Some(PROMPT), "the card that rests on its row holds what it was sent to do: {told:?}");
    // The frame after it carries no tool name and a title of its own, and the row stays what it was.
    talk.update(goes_on());
    let told = talk.heard();
    assert!(ended(&told, CALL).is_none(), "it goes on: {told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::ToolBegan { kind, .. } if kind != "subagent")), "the row is not turned into another kind: {told:?}");
}

#[test]
fn the_end_of_the_call_lists_the_helper_in_the_roster_with_its_kind_and_its_numbers() {
    let mut talk = at_work();
    talk.update(begins());
    talk.update(goes_on());
    talk.heard();
    talk.update(ends());
    let told = talk.heard();
    assert_eq!(ended(&told, CALL), Some(true), "{told:?}");
    let helpers = roster(&told);
    assert_eq!(helpers.len(), 1, "{helpers:?}");
    let helper = &helpers[0];
    assert_eq!((helper.id.as_str(), helper.agent.as_str(), helper.description.as_str()), (HELPER, "general-purpose", "Compute 6 times 7"));
    assert_eq!(helper.status, plan::AgentStatus::Completed);
    assert_eq!(helper.parent_call.as_deref(), Some(CALL));
    let glance = helper.glance.as_ref().expect("its numbers");
    assert_eq!((glance.tool_count, glance.millis), (0, 2639));
}

#[test]
fn a_call_of_another_kind_of_the_unified_program_is_no_helper_and_a_result_that_names_no_helper_lists_none() {
    // Hostile: only the kind `task` makes a helper of a call, whatever the tool is called.
    let mut talk = at_work();
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "search-1", "title": "search_tool", "rawInput": {"query": "Task"},
        "_meta": {"x.ai/tool": {"version": 1, "name": "search_tool", "kind": "search_tool", "namespace": "grok_build", "label": "Search Tools", "read_only": false}},
    }));
    let told = talk.heard();
    let (_, kind, agent) = began(&told, "search-1").expect("the call began");
    assert_ne!(kind, "subagent", "{told:?}");
    assert_eq!(agent, None, "{told:?}");
    // A call of the kind `task` that has no name says nothing that makes it a helper.
    let nameless = json!({"sessionUpdate": "tool_call_update", "toolCallId": "t-2", "_meta": {"x.ai/tool": {"kind": "task", "name": " "}}});
    assert_eq!(super::super::child::name_of(&nameless), None);
    // The end of a call that names no helper, or names a helper with no session, is no row of the roster.
    for raw in [
        json!({"type": "SearchTool", "result_count": 1}),
        json!({"type": "SubagentCompleted", "output": "42"}),
        json!({"type": "SubagentCompleted", "subagent_id": "  ", "subagent_type": "general-purpose"}),
        json!({"type": "SubagentCompleted", "subagent_id": 7}),
        json!("SubagentCompleted"),
        Value::Null,
    ] {
        let update = json!({"sessionUpdate": "tool_call_update", "toolCallId": "t-3", "status": "completed", "rawOutput": raw});
        assert!(crate::vendors::extract_task_subagent(&update, update.get("rawOutput")).is_none(), "{raw}");
    }
}
