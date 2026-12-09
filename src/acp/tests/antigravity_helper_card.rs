//! The call of Antigravity that hands work to a helper, as a real turn told it (1.5.14; a stand-in stream of its two frames, the long texts of the input cut as the record cut them: no real agent is run). The call is a
//! `tool_call` with a TOP-LEVEL `name` (`invoke_subagent`), the title `Run invoke_subagent`, the kind `other` and `in_progress`, whose input has CAPITALISED keys: `Prompt` (what the helper is sent to do), `Role` (the name
//! it is given), `TypeName` (its kind: `research`) and `Workspace` (where it works: `inherit`, or `branch`). An update that completes the call follows at once with the same input and no output, and nothing later says how the
//! helper went. Before this the keys were read as the docs of the agent say them, in lower case, so the card had no prompt, no name and no kind.

use super::helper_card_support::*;
use super::*;
use crate::vendors::VendorId;

const CALL: &str = "8e0d6a53-5d1c-4f46-a0a4-3d3a4ac2d6f1";
const PROMPT: &str = "Read the file README.md in the folder /private/tmp/orb_agents_work/antigravity_acp and report its first line exactly as written.";

/// What the call was given, with `workspace` as its `Workspace`.
fn input(workspace: &str) -> Value {
    json!({"Prompt": PROMPT, "Role": "README Reader", "TypeName": "research", "Workspace": workspace})
}

/// The frame that begins the call.
fn call(input: Value) -> Value {
    json!({"sessionUpdate": "tool_call", "toolCallId": CALL, "name": "invoke_subagent", "title": "Run invoke_subagent", "kind": "other", "status": "in_progress", "rawInput": input})
}

/// The frame that completes it, five milliseconds later, with the same input and no output.
fn completes(input: Value) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": CALL, "name": "invoke_subagent", "title": "Run invoke_subagent", "kind": "other", "status": "completed", "rawInput": input})
}

#[test]
fn the_call_is_a_card_named_by_the_role_with_the_prompt_the_kind_and_where_the_helper_works() {
    let mut talk = at_work(VendorId::Antigravity);
    talk.update(call(input("inherit")));
    let told = talk.heard();
    let found = cards(&told);
    assert_eq!(found.len(), 1, "{told:?}");
    let card = &found[0];
    assert_eq!((card.id.as_str(), card.title.as_str()), (CALL, "README Reader"), "named by the `Role` and not `Run invoke_subagent`: {told:?}");
    assert_eq!(card.agent.as_deref(), Some("research"), "its kind is the `TypeName`: {told:?}");
    assert_eq!(assigned(&told, CALL).as_deref(), Some(PROMPT), "its prompt is the `Prompt`: {told:?}");
    assert!(card.args.as_deref().is_some_and(|fact| fact.contains("inherit")), "where it works is one quiet fact of the card, in the place where the card keeps the quiet words of a call: {told:?}");
    assert_eq!(rows(&told).len(), 1, "{told:?}");
}

// Mended to the new fact (the launch of a helper that goes on, `hermes_antigravity_helpers_held.rs`): the completion of the call is the helper at work and not the end of its card, and the roster has it running apart; the pin said that the card
// ended with the call and that no helper was listed, since nothing would say that it ended. The turns close it now (`holds_helpers_by_turn`).
#[test]
fn the_completion_of_the_call_is_the_helper_at_work_and_its_card_stays_open_with_no_new_row() {
    let mut talk = at_work(VendorId::Antigravity);
    talk.update(call(input("branch")));
    let began = talk.heard();
    let fact = row(&began, CALL).and_then(|card| card.args);
    assert!(fact.as_deref().is_some_and(|said| said.contains("branch")), "`branch` is read as written: {began:?}");
    talk.update(completes(input("branch")));
    let told = talk.heard();
    assert!(endings(&told, CALL).is_empty(), "the completion of the call is no end of the helper, so no end of the card: {told:?}");
    assert!(rows(&told).iter().all(|row| row.id == CALL && row.args == fact), "the update is no new row, and the fact stays where it was said: {told:?}");
    assert!(roster(&began).is_empty(), "nothing is listed before the call is answered: {began:?}");
    let helpers = roster(&told);
    assert_eq!(helpers.len(), 1, "{told:?}");
    let helper = &helpers[0];
    assert_eq!((helper.id.as_str(), helper.agent.as_str(), helper.description.as_str()), (CALL, "research", "README Reader"), "{told:?}");
    assert_eq!((helper.status, helper.detached, helper.parent_call.as_deref()), (plan::AgentStatus::Running, true, Some(CALL)), "{told:?}");
}

#[test]
fn a_call_with_other_keys_is_still_a_card_named_by_the_title_of_the_call() {
    // The keys of the docs, in lower case: no `Role` to name it, so the title of the call stands, and no `Workspace` to say.
    let mut talk = at_work(VendorId::Antigravity);
    talk.update(call(json!({"prompt": PROMPT, "description": "x", "subagent_type": "research"})));
    let told = talk.heard();
    let found = cards(&told);
    assert_eq!(found.len(), 1, "{told:?}");
    assert_eq!(found[0].title, "Run invoke_subagent", "the title of the call stands: {told:?}");
    assert_eq!(found[0].agent.as_deref(), Some("research"), "{told:?}");
    assert_eq!(found[0].args, None, "{told:?}");
    assert_eq!(assigned(&told, CALL).as_deref(), Some(PROMPT), "{told:?}");
    // A `Prompt` with no `Role`: the title of the call is the card's name.
    let mut talk = at_work(VendorId::Antigravity);
    talk.update(call(json!({"Prompt": PROMPT, "TypeName": "research"})));
    let told = talk.heard();
    assert_eq!(cards(&told).first().map(|card| card.title.as_str()), Some("Run invoke_subagent"), "{told:?}");
    assert_eq!(cards(&told).first().and_then(|card| card.agent.as_deref()), Some("research"), "{told:?}");
}

#[test]
fn what_is_not_a_clean_word_of_where_the_helper_works_is_not_said() {
    for workspace in ["", "   ", "in\nherit"] {
        let mut talk = at_work(VendorId::Antigravity);
        talk.update(call(input(workspace)));
        let told = talk.heard();
        assert_eq!(row(&told, CALL).expect("the card").args, None, "{workspace:?}: {told:?}");
    }
    let mut talk = at_work(VendorId::Antigravity);
    talk.update(call(input(&"w".repeat(500))));
    let told = talk.heard();
    let said = row(&told, CALL).and_then(|card| card.args).expect("a fact");
    assert!(said.chars().count() < 100, "a long word is cut: {said:?}");
}

#[test]
fn another_agent_is_not_read_by_the_keys_of_antigravity() {
    // The same frame in a Thread of another agent: the card is still a helper's (the call is named), but its name is the call's title, since the capitalised keys are Antigravity's own.
    let mut talk = at_work(VendorId::Claude);
    talk.update(call(input("inherit")));
    let told = talk.heard();
    let card = row(&told, CALL).expect("a row");
    assert_eq!(card.title, "Run invoke_subagent", "{told:?}");
    assert_eq!(card.args, None, "{told:?}");
}
