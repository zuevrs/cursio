//! The call of Devin that hands work to a helper, as a real turn told it (3000.14.30821; a stand-in stream of its frames, with each long text cut as the record cut it and no id changed except where noted: no real
//! agent is run). Six frames, in order:
//!
//! 1. the call, `tool_call` with a title (`Ran explore subagent Read README first line`), NO kind, its tool named only in `_meta["cognition.ai/inferenceToolName"]` (`run_subagent`) and its input `{profile, task, title}`;
//! 2. an update of the same id, `in_progress`;
//! 3. an update of ANOTHER id, the helper's own (eight hexadecimal digits), with no title, whose `_meta` says that the helper began (`cognition.ai/subagent_started`: its `agentId`, the `task` that the call sent, ...);
//! 4. the helper's own call (`Read file`, kind `read`), whose `_meta` says whose it is (`cognition.ai/subagent_context.parentAgentId`);
//! 5. an update of the helper's id, `completed`, whose `_meta` says how it went (`cognition.ai/subagent_completed`: `success`, `summary`);
//! 6. an update of the call's id, `completed`, whose content is the helper's last words.
//!
//! Before this the call was an ordinary row of the kind `other`, the update of the helper's id made a row titled `tool call`, and the helper's own call stood at the top of the Thread.

use super::helper_card_support::*;
use super::*;
use crate::vendors::VendorId;

const CALL: &str = "call_484c3e2d1b0a49c8b7a6f5e4";
const HELPER: &str = "39614bb8";
const STEP: &str = "call_474d6e8a1c2b4f30a5d9e7c4";
const FILE: &str = "/private/tmp/orb_agents_work/devin_acp/README.md";
const TASK: &str = "Read the file /private/tmp/orb_agents_work/devin_acp/README.md and report back the first line of it exactly as written, and nothing else.";
const SUMMARY: &str = "The file exists at /private/tmp/orb_agents_work/devin_acp/README.md. Its first line is `# Orb test`.";
const WORDS: &str = "The first line of README.md is: # Orb test";

/// Frame 1.
fn call() -> Value {
    json!({
        "sessionUpdate": "tool_call", "toolCallId": CALL, "title": "Ran explore subagent Read README first line",
        "_meta": {"cognition.ai/inferenceToolName": "run_subagent"},
        "rawInput": {"profile": "subagent_explore", "task": TASK, "title": "Read README first line"},
    })
}

/// Frame 2.
fn goes_on() -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": CALL, "status": "in_progress", "_meta": {"cognition.ai/inferenceToolName": "run_subagent"}})
}

/// Frame 3.
fn helper_began() -> Value {
    json!({
        "sessionUpdate": "tool_call_update", "toolCallId": HELPER, "status": "in_progress",
        "_meta": {"cognition.ai/subagent_started": {
            "agentId": HELPER, "title": "Read README first line", "task": TASK, "profile": "Explore", "depth": 1, "isBackground": false, "model": "SWE-1.6 Fast",
        }},
    })
}

/// Frame 4.
fn step() -> Value {
    json!({
        "sessionUpdate": "tool_call", "toolCallId": STEP, "title": "Read file", "kind": "read", "locations": [{"path": FILE}],
        "_meta": {"cognition.ai/inferenceToolName": "read", "cognition.ai/subagent_context": {"parentAgentId": HELPER}},
    })
}

/// The end of the helper's own call, as the program tells the end of a call: an update with no `_meta` of its own.
fn step_ended() -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": STEP, "status": "completed", "content": [{"type": "content", "content": {"type": "text", "text": "1 lines"}}]})
}

/// Frame 5, for a helper that `success` says went well or not.
fn helper_over(success: bool, summary: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call_update", "toolCallId": HELPER, "status": "completed",
        "_meta": {"cognition.ai/subagent_completed": {"agentId": HELPER, "success": success, "summary": summary}},
    })
}

/// Frame 6.
fn call_ended() -> Value {
    json!({
        "sessionUpdate": "tool_call_update", "toolCallId": CALL, "status": "completed",
        "content": [{"type": "content", "content": {"type": "text", "text": WORDS}}],
    })
}

/// A Thread of Devin that was given frames 1 to `upto` of the stream (the frame 4 is followed by the end of its call), and everything it told the window.
fn told_after(upto: usize) -> (Talk, Vec<chat::Event>) {
    let mut talk = at_work(VendorId::Devin);
    let frames = [call(), goes_on(), helper_began(), step(), step_ended(), helper_over(true, SUMMARY), call_ended()];
    for frame in frames.iter().take(upto + usize::from(upto >= 4)) {
        talk.update(frame.clone());
    }
    let told = talk.heard();
    (talk, told)
}

#[test]
fn the_call_is_one_card_with_the_kind_of_helper_and_what_it_was_sent_to_do() {
    let (_, told) = told_after(3);
    let found = cards(&told);
    assert_eq!(found.len(), 1, "one card for the call, and none for the helper's own id: {told:?}");
    let card = &found[0];
    assert_eq!((card.id.as_str(), card.title.as_str(), card.parent.as_ref()), (CALL, "Read README first line", None), "the card is called by what the helper is for, not `Ran explore subagent ...`: {told:?}");
    assert_eq!(card.agent.as_deref(), Some("explore"), "the plainer of the two words for the kind of helper (`subagent_explore`, `Explore`): {told:?}");
    assert_eq!(assigned(&told, CALL).as_deref(), Some(TASK), "the card holds what the helper was sent to do: {told:?}");
    assert!(!has_nameless_row(&told), "the update of the helper's own id is no row titled `tool call`: {told:?}");
    assert!(row(&told, HELPER).is_none(), "and no row at all: {told:?}");
    assert_eq!(rows(&told).len(), 1, "nothing else began: {told:?}");
    let helpers = roster(&told);
    assert_eq!(helpers.len(), 1, "the roster has the helper: {helpers:?}");
    let helper = &helpers[0];
    assert_eq!((helper.id.as_str(), helper.agent.as_str(), helper.parent_call.as_deref(), helper.status), (HELPER, "explore", Some(CALL), plan::AgentStatus::Running), "{helper:?}");
    assert_eq!(helper.glance.as_ref().and_then(|glance| glance.model.as_deref()), Some("SWE-1.6 Fast"), "with the model the program named: {helper:?}");
}

#[test]
fn the_helpers_own_call_is_a_step_under_the_card_and_stays_one_through_its_end() {
    let (_, told) = told_after(4);
    let step = row(&told, STEP).expect("the helper's call began");
    assert_eq!(step.parent.as_deref(), Some(CALL), "a step of the card and no row at the top of the Thread: {told:?}");
    assert_eq!(step.kind, "read", "{told:?}");
    assert!(step.title.contains("README.md"), "said by the file it read, as every read is: {told:?}");
    assert_eq!(rows(&told).len(), 2, "the card and its step: {told:?}");
    assert_eq!(endings(&told, STEP), [(true, "1 lines".to_string())], "its end came by an update that says nothing of whose it is, and ended the same row: {told:?}");
}

#[test]
fn the_card_ends_well_with_the_summary_of_the_helper_and_then_with_its_last_words() {
    let mut talk = at_work(VendorId::Devin);
    for frame in [call(), goes_on(), helper_began(), step(), step_ended()] {
        talk.update(frame);
    }
    talk.heard();
    talk.update(helper_over(true, SUMMARY));
    let told = talk.heard();
    assert_eq!(endings(&told, CALL), [(true, SUMMARY.to_string())], "the end of the helper ends the card, with the summary that it gave: {told:?}");
    assert!(rows(&told).is_empty(), "and is no row: {told:?}");
    let helpers = roster(&told);
    assert_eq!(helpers.first().map(|helper| helper.status), Some(plan::AgentStatus::Completed), "the roster has it done: {helpers:?}");
    talk.update(call_ended());
    let told = talk.heard();
    assert_eq!(endings(&told, CALL), [(true, WORDS.to_string())], "the end of the call is the helper's last words, which stand in place of the summary: {told:?}");
    assert!(rows(&told).is_empty(), "{told:?}");
}

#[test]
fn a_helper_that_did_not_succeed_ends_the_card_failed_and_the_calls_own_end_does_not_mend_it() {
    let mut talk = at_work(VendorId::Devin);
    for frame in [call(), goes_on(), helper_began(), step(), step_ended()] {
        talk.update(frame);
    }
    talk.heard();
    talk.update(helper_over(false, "It could not open the file."));
    let told = talk.heard();
    assert_eq!(endings(&told, CALL), [(false, "It could not open the file.".to_string())], "{told:?}");
    assert_eq!(roster(&told).first().map(|helper| helper.status), Some(plan::AgentStatus::Failed), "{told:?}");
    talk.update(call_ended());
    let told = talk.heard();
    assert_eq!(endings(&told, CALL), [(false, WORDS.to_string())], "the call completes as any call does, and the helper's failure stands: {told:?}");
}

#[test]
fn the_end_of_a_helper_that_began_nowhere_ends_nothing_and_makes_no_row() {
    // Hostile: frame 5 with no frame 3 before it, and frame 3 for a task that no call sent.
    let mut talk = at_work(VendorId::Devin);
    talk.update(call());
    talk.heard();
    talk.update(helper_over(true, SUMMARY));
    let told = talk.heard();
    assert!(endings(&told, CALL).is_empty() && rows(&told).is_empty(), "a helper that was never seen to begin has no card to end: {told:?}");
    let mut stranger = helper_began();
    stranger["_meta"]["cognition.ai/subagent_started"]["task"] = json!("a task that no call of this turn sent");
    talk.update(stranger);
    let told = talk.heard();
    assert!(rows(&told).is_empty() && roster(&told).is_empty(), "a helper whose task no call sent is bound to no card: {told:?}");
}

#[test]
fn two_calls_that_sent_the_same_task_bind_the_helper_to_neither() {
    let mut talk = at_work(VendorId::Devin);
    talk.update(call());
    let mut twin = call();
    twin["toolCallId"] = json!("call_484c3e2d1b0a49c8b7a6f5e5");
    talk.update(twin);
    talk.heard();
    talk.update(helper_began());
    let told = talk.heard();
    assert!(roster(&told).is_empty(), "there is no telling which of the two the helper is: {told:?}");
}

#[test]
fn a_call_that_is_not_the_helper_tool_makes_no_card_whatever_its_input_holds() {
    let mut talk = at_work(VendorId::Devin);
    // `mcp_list_tools` is a tool of Devin's own; the input here is made to look like the helper's, and the name says what it is.
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "call_mcp_list", "title": "Ran mcp_list_tools",
        "_meta": {"cognition.ai/inferenceToolName": "mcp_list_tools"},
        "rawInput": {"profile": "subagent_explore", "task": TASK, "title": "Read README first line"},
    }));
    // A call with a `profile` and a `task` and no name at all.
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "call_browser", "title": "Ran browser", "kind": "other",
        "rawInput": {"profile": "default", "task": "open the page"},
    }));
    let told = talk.heard();
    assert!(cards(&told).is_empty(), "no card: {told:?}");
    let list = row(&told, "call_mcp_list").expect("it is a row");
    assert_eq!(list.title, "Ran mcp_list_tools", "and it keeps the words it had: {told:?}");
    assert_eq!(list.agent, None, "{told:?}");
    assert!(roster(&told).is_empty(), "{told:?}");
}

#[test]
fn the_other_agents_are_not_read_as_devin_is() {
    // The same frames in a Thread of another agent: its card says nothing of them, so the update of the id that no call began is a row as it was, and the helper's call has no parent.
    let mut talk = at_work(VendorId::Claude);
    for frame in [call(), goes_on(), helper_began(), step()] {
        talk.update(frame);
    }
    let told = talk.heard();
    assert!(roster(&told).is_empty(), "{told:?}");
    assert_eq!(row(&told, STEP).and_then(|step| step.parent), None, "{told:?}");
}
