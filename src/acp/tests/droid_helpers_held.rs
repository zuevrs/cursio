//! The helper that Droid's `Task` call starts and that goes on after the turn (`VendorAcpQuirks::helper_frame` and `holds_helpers_by_turn` of its card; the real wire is `traces/droid/droid_helper.jsonl`): the call begins as
//! `pending`, names the helper's own session in a frame that says no state, is answered `in_progress` with `Running in background`, and ends later, as the same call, with the helper's report. The call is the helper at work and
//! the roster has it running apart from the turn, the parent is done for now and not done while it works, and the end of the call is the helper's end. What nobody ended is closed by the turns.

use super::*;
use crate::acp::plan::AgentStatus;
use crate::wire::AgentState;

const CALL: &str = "call_d99e2d956e49e6d3_0";
const CALL_2: &str = "call_4b1f77c0a2e55d19_0";

/// A Thread of Droid, up and at work on one message.
fn at_work() -> Talk {
    let mut talk = Talk::new(Options { command: ["droid", "exec", "--output-format", "acp-daemon"].map(String::from).to_vec(), name: Some("droid".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "start a helper that reads the README".into(), files: vec![] });
    talk.heard();
    talk
}

/// The one text block of a frame's content, as Droid's frames carry the words of an answer.
fn block(words: &str) -> Value {
    json!([{"type": "content", "content": {"type": "text", "text": words}}])
}

/// The frame that begins a `Task` call (frame 276 of the real run) with what it was given; the long words of the real one are cut.
fn began(call: &str, kind: &str) -> Value {
    json!({"sessionUpdate": "tool_call", "toolCallId": call, "title": format!("{kind}: Read README.md first line"), "kind": "other", "name": "Task", "status": "pending",
        "rawInput": {"subagent_type": kind, "description": "Read README.md first line", "prompt": "Read the file README.md and report back its first line, verbatim.", "complexity": "light"}})
}

/// The call that starts a helper as the real run said it (frames 276, 278 and 279): it begins, names the helper's own session in a frame that says no state, and is answered that it runs in the background. What the window
/// was told of the three.
fn launches(talk: &mut Talk, call: &str, kind: &str) -> Vec<chat::Event> {
    talk.update(began(call, kind));
    let mut told = talk.heard();
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": call, "name": "Task", "_meta": {"subagent_session_info": {"session_id": "3da324de-2c7a-41e3-ba2c-cb4a6ff61c34", "message_start_index": 0}}}));
    told.extend(talk.heard());
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": call, "name": "Task", "status": "in_progress", "rawOutput": {"text": "Running in background"}, "content": block("Running in background")}));
    told.extend(talk.heard());
    told
}

/// The end of the call, which carries the helper's report (frame 306, after the turn had ended), and what the window was told of it.
fn ends(talk: &mut Talk, call: &str, status: &str, words: &str) -> Vec<chat::Event> {
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": call, "name": "Task", "status": status, "rawOutput": {"text": words}, "content": block(words)}));
    talk.heard()
}

/// What the window was last told of the helper `id` in the roster: its status, and whether it runs apart from its turn.
fn roster_of(told: &[chat::Event], id: &str) -> Option<(AgentStatus, bool)> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Subagents { items } => items.iter().find(|item| item.id == id).map(|item| (item.status, item.detached)),
        _ => None,
    })
}

fn call_ended(told: &[chat::Event], call: &str) -> Option<bool> {
    told.iter().find_map(|event| match event {
        chat::Event::ToolEnded { id, ok, .. } if id == call => Some(*ok),
        _ => None,
    })
}

/// What the Manager was last told when a turn ended well: how many background tasks were left.
fn background(talk: &Talk) -> Option<u32> {
    talk.told.iter().rev().find(|told| told.state == Some(AgentState::Done)).and_then(|told| told.background)
}

/// What the Manager was told of the helpers, in order: the id of each and whether it was over.
fn notes(talk: &Talk) -> Vec<(String, bool)> {
    talk.told.iter().filter_map(|told| told.subagent.as_ref()).map(|note| (note.id.clone(), note.done)).collect()
}

/// How many times the Manager was told that the agent is done.
fn done_told(talk: &Talk) -> usize {
    talk.told.iter().filter(|told| told.state == Some(AgentState::Done)).count()
}

/// The agent answers the last prompt that was sent: its turn ends well.
fn ends_the_turn(talk: &mut Talk) {
    let prompt = talk.sent.iter().rev().find(|sent| sent["method"] == "session/prompt").map(|sent| sent["id"].clone()).expect("the prompt that began the turn");
    talk.hears(json!({"jsonrpc": "2.0", "id": prompt, "result": {"stopReason": "end_turn"}}));
}

/// Another message of the person's, which begins a turn.
fn says_again(talk: &mut Talk) {
    talk.says(chat::Input::Say { text: "and now?".into(), files: Vec::new() });
    talk.heard();
}

#[test]
fn a_helper_that_droid_says_runs_in_the_background_is_at_work_and_its_parent_is_done_for_now() {
    let mut talk = at_work();
    let told = launches(&mut talk, CALL, "explorer");
    assert_eq!(call_ended(&told, CALL), None, "the call is at work, and its answer is no end of the helper: {told:?}");
    assert_eq!(roster_of(&told, CALL), Some((AgentStatus::Running, true)), "the helper runs apart from the turn: {told:?}");
    assert_eq!(notes(&talk), [(CALL.to_string(), false)], "the Manager is told that a helper began: {:?}", talk.told);
    // The turn that began it ends: the helper goes on, and the Manager is told that the agent is done for now, with one task left.
    ends_the_turn(&mut talk);
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Fine, .. })), "{told:?}");
    assert_eq!(call_ended(&told, CALL), None, "{told:?}");
    assert_eq!(background(&talk), Some(1), "{:?}", talk.told);
}

#[test]
fn the_report_that_ends_the_call_ends_the_helper_with_its_card_and_the_manager_is_not_told_done_again() {
    let mut talk = at_work();
    launches(&mut talk, CALL, "explorer");
    ends_the_turn(&mut talk);
    talk.heard();
    assert_eq!(background(&talk), Some(1), "{:?}", talk.told);
    let done_before = done_told(&talk);
    // The helper's report comes after the turn, as the end of the same call.
    let told = ends(&mut talk, CALL, "completed", "`Cursio check folder.`");
    assert_eq!(roster_of(&told, CALL), Some((AgentStatus::Completed, true)), "{told:?}");
    assert_eq!(call_ended(&told, CALL), Some(true), "the card ends with the call's own words: {told:?}");
    let report = told.iter().find_map(|event| match event {
        chat::Event::ToolEnded { id, details, .. } if id == CALL => Some(details.clone()),
        _ => None,
    });
    assert_eq!(report, Some(vec![Detail::Output("`Cursio check folder.`".into())]), "the report is the card's end, once: {told:?}");
    assert_eq!(told.iter().filter(|event| matches!(event, chat::Event::ToolEnded { id, .. } if id == CALL)).count(), 1, "{told:?}");
    assert_eq!(notes(&talk), [(CALL.to_string(), false), (CALL.to_string(), true)], "{:?}", talk.told);
    // The agent speaks again at once about what the helper said, which is a turn of its own: no Done is told between.
    assert_eq!(done_told(&talk), done_before, "{:?}", talk.told);
}

#[test]
fn a_call_that_failed_ends_the_helper_as_failed_and_its_card_as_failed() {
    let mut talk = at_work();
    launches(&mut talk, CALL, "explorer");
    ends_the_turn(&mut talk);
    talk.heard();
    let told = ends(&mut talk, CALL, "failed", "the file could not be read");
    assert_eq!(roster_of(&told, CALL), Some((AgentStatus::Failed, true)), "{told:?}");
    assert_eq!(call_ended(&told, CALL), Some(false), "{told:?}");
}

#[test]
fn a_helper_whose_report_never_came_is_stopped_at_the_end_of_the_turn_after_the_one_that_began_it_and_never_done() {
    let mut talk = at_work();
    launches(&mut talk, CALL, "explorer");
    ends_the_turn(&mut talk);
    talk.heard();
    assert_eq!(background(&talk), Some(1), "{:?}", talk.told);
    // The turn that follows says nothing of it, and its end closes the helper: nobody said that it ended, so it is stopped and never done.
    says_again(&mut talk);
    ends_the_turn(&mut talk);
    let told = talk.heard();
    assert_eq!(roster_of(&told, CALL), Some((AgentStatus::Aborted, true)), "{told:?}");
    let closed = told.iter().position(|event| matches!(event, chat::Event::Subagents { .. }));
    let done = told.iter().position(|event| matches!(event, chat::Event::Done { .. }));
    assert!(closed.is_some() && closed < done, "the roster is told before the turn's end: {told:?}");
    assert_eq!(background(&talk), None, "{:?}", talk.told);
}

#[test]
fn a_helper_that_ended_in_time_is_not_closed_by_the_turn_after_it() {
    let mut talk = at_work();
    launches(&mut talk, CALL, "explorer");
    ends_the_turn(&mut talk);
    talk.heard();
    ends(&mut talk, CALL, "completed", "`Cursio check folder.`");
    says_again(&mut talk);
    ends_the_turn(&mut talk);
    let told = talk.heard();
    assert_eq!(roster_of(&told, CALL), None, "no row was closed, so the roster is not told again: {told:?}");
    assert_eq!(background(&talk), None, "{:?}", talk.told);
}

#[test]
fn a_task_that_ran_in_the_foreground_has_no_row_and_its_call_ends_as_every_call_does() {
    let mut talk = at_work();
    talk.update(began(CALL, "explorer"));
    talk.heard();
    let told = ends(&mut talk, CALL, "completed", "`Cursio check folder.`");
    assert_eq!(roster_of(&told, CALL), None, "no frame said that it ran apart: {told:?}");
    assert_eq!(call_ended(&told, CALL), Some(true), "{told:?}");
    assert_eq!(notes(&talk), Vec::<(String, bool)>::new(), "{:?}", talk.told);
}

#[test]
fn two_helpers_end_each_with_its_own_call_and_the_parent_is_done_for_now_with_both_left() {
    let mut talk = at_work();
    launches(&mut talk, CALL, "explorer");
    let told = launches(&mut talk, CALL_2, "worker");
    assert_eq!(roster_of(&told, CALL), Some((AgentStatus::Running, true)), "{told:?}");
    assert_eq!(roster_of(&told, CALL_2), Some((AgentStatus::Running, true)), "{told:?}");
    ends_the_turn(&mut talk);
    talk.heard();
    assert_eq!(background(&talk), Some(2), "{:?}", talk.told);
    let told = ends(&mut talk, CALL_2, "completed", "done");
    assert_eq!(roster_of(&told, CALL_2), Some((AgentStatus::Completed, true)), "{told:?}");
    assert_eq!(roster_of(&told, CALL), Some((AgentStatus::Running, true)), "the other helper goes on: {told:?}");
    assert_eq!(call_ended(&told, CALL), None, "{told:?}");
}
