//! The helpers that Hermes Agent and Antigravity start and that go on after the call that started them (`VendorAcpQuirks::helper_frame` and `holds_helpers_by_turn` of their cards; the real wires are
//! `traces/hermes/hermes_helper.jsonl` and `traces/antigravity/antigravity_helper.jsonl`, and the real checks of 2026-12-09 with a helper that ran `sleep 40`). Both answer the call at once, the row of the call ended 13 to 25
//! seconds into a helper that worked for 40, and no frame after it names the helper or says that it ended: its report is the words of the agent's own turn. The call is the helper at work, so its card stays open and the
//! roster has it running apart from the turn, and the parent is done for now and not done while it works. Nothing says the helper's end, so the turns close it, as stopped and never as done. Nothing is made up beyond the
//! launch: no state, no steps, no end.

use super::dialect_helpers::ends_turn;
use super::helper_card_support::{at_work, endings, roster};
use super::helper_words_cursor::ends_the_turn;
use super::*;
use crate::acp::plan::AgentStatus;
use crate::vendors::VendorId;
use crate::wire::AgentState;

const HERMES_CALL: &str = "call_6f804fd8cc4e40a697c2c132";
const HERMES_CHILD: &str = "sa-0-e92a8996";
const DELEGATION: &str = "deleg_e553d249";
const GOAL: &str = "Read the file README.md located in /work/project and return its exact first line verbatim.";
const OTHER: &str = "List the file names of the folder /work/project (files only, names only, no contents).";

const AGY_CALL: &str = "18cba7a8-7277-4d70-b6b9-1877e47d2a61";
const AGY_PROMPT: &str = "Read the file README.md located in the folder /work/project Return only its first line, exactly as it appears (verbatim).";

/// The first frame of a delegation of Hermes Agent, as the real wire says it (the goals as a numbered list).
fn hermes_call(goals: &[&str]) -> Value {
    let list: Vec<String> = goals.iter().enumerate().map(|(at, goal)| format!("{}. {goal}", at + 1)).collect();
    json!({
        "sessionUpdate": "tool_call", "toolCallId": HERMES_CALL, "kind": "execute",
        "title": format!("delegate_task: {} tasks: {}...", goals.len(), goals[0].chars().take(35).collect::<String>()),
        "content": [{"type": "content", "content": {"type": "text", "text": format!("Delegating {} tasks\n\n{}", goals.len(), list.join("\n"))}}],
    })
}

/// The update that completes it, with the words that the real wire carries (frame 86): `dispatched`, in the `mode` given, with the ids of the helpers.
fn hermes_answer(mode: &str, ids: &[&str], goals: &[&str]) -> Value {
    let words = json!({"status": "dispatched", "mode": mode, "count": goals.len(), "delegation_id": DELEGATION, "goals": goals, "subagent_ids": ids, "note": "Subagent is running in the background."}).to_string();
    json!({"sessionUpdate": "tool_call_update", "toolCallId": HERMES_CALL, "status": "completed", "content": [{"type": "content", "content": {"type": "text", "text": words}}]})
}

fn agy_input() -> Value {
    json!({"Prompt": AGY_PROMPT, "Role": "README Reader", "TypeName": "research", "Workspace": "inherit"})
}

/// The frame that begins the call of Antigravity that hands work to a helper, and the one that completes it five milliseconds later with the same input and no output.
fn agy_began(input: Value) -> Value {
    json!({"sessionUpdate": "tool_call", "toolCallId": AGY_CALL, "name": "invoke_subagent", "title": "Run invoke_subagent", "kind": "other", "status": "in_progress", "rawInput": input})
}

fn agy_ended(status: &str, input: Value) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": AGY_CALL, "name": "invoke_subagent", "title": "Run invoke_subagent", "kind": "other", "status": status, "rawInput": input})
}

/// A launch: what a Thread of one of the two agents does for a helper, what the helper is called in the roster, the call that began it, and everything that the window was told of the two frames.
struct Launch {
    vendor: VendorId,
    helper: &'static str,
    call: &'static str,
    frames: fn(&mut Talk) -> Vec<chat::Event>,
}

fn hermes_launch(talk: &mut Talk) -> Vec<chat::Event> {
    talk.update(hermes_call(&[GOAL]));
    let mut told = talk.heard();
    talk.update(hermes_answer("background", &[HERMES_CHILD], &[GOAL]));
    told.extend(talk.heard());
    told
}

fn agy_launch(talk: &mut Talk) -> Vec<chat::Event> {
    talk.update(agy_began(agy_input()));
    let mut told = talk.heard();
    talk.update(agy_ended("completed", agy_input()));
    told.extend(talk.heard());
    told
}

fn both() -> [Launch; 2] {
    [
        Launch { vendor: VendorId::Hermes, helper: HERMES_CHILD, call: HERMES_CALL, frames: hermes_launch },
        Launch { vendor: VendorId::Antigravity, helper: AGY_CALL, call: AGY_CALL, frames: agy_launch },
    ]
}

/// What the window was last told of the helper `id` in the roster: its status, and whether it runs apart from its turn.
fn roster_of(told: &[chat::Event], id: &str) -> Option<(AgentStatus, bool)> {
    roster(told).iter().find(|item| item.id == id).map(|item| (item.status, item.detached))
}

/// What the Manager was last told when a turn ended well: how many background tasks were left.
fn background(talk: &Talk) -> Option<u32> {
    talk.told.iter().rev().find(|told| told.state == Some(AgentState::Done)).and_then(|told| told.background)
}

/// What the Manager was told of the helpers, in order: the id of each and whether it was over.
fn notes(talk: &Talk) -> Vec<(String, bool)> {
    talk.told.iter().filter_map(|told| told.subagent.as_ref()).map(|note| (note.id.clone(), note.done)).collect()
}

/// Another message of the person's, which begins a turn.
fn says_again(talk: &mut Talk) {
    talk.says(chat::Input::Say { text: "and now?".into(), files: Vec::new() });
    talk.heard();
}

#[test]
fn a_helper_that_the_agent_launched_is_at_work_with_its_card_open_and_its_parent_is_done_for_now() {
    for launch in both() {
        let name = format!("{:?}", launch.vendor);
        let mut talk = at_work(launch.vendor);
        let told = (launch.frames)(&mut talk);
        assert!(endings(&told, launch.call).is_empty(), "[{name}] the answer of the call is no end of the helper: {told:?}");
        assert_eq!(roster_of(&told, launch.helper), Some((AgentStatus::Running, true)), "[{name}] the helper runs apart from the turn: {told:?}");
        assert_eq!(notes(&talk), [(launch.helper.to_string(), false)], "[{name}] the Manager is told that a helper began: {:?}", talk.told);
        // The turn that launched it ends: the helper goes on, its card with it, and the Manager is told that the agent is done for now, with one task left.
        ends_the_turn(&mut talk);
        let told = talk.heard();
        assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Fine, .. })), "[{name}] {told:?}");
        assert!(endings(&told, launch.call).is_empty(), "[{name}] {told:?}");
        assert_eq!(background(&talk), Some(1), "[{name}] {:?}", talk.told);
    }
}

#[test]
fn the_launch_says_what_the_wire_says_of_the_helper_and_no_more() {
    // Hermes Agent names no kind of helper: the roster says the id of its first child and the goal as what it is for, and the card of the call keeps the goal as its words. Antigravity names the kind and the role.
    let mut talk = at_work(VendorId::Hermes);
    let told = hermes_launch(&mut talk);
    let helper = roster(&told).into_iter().find(|item| item.id == HERMES_CHILD).expect("the helper of Hermes");
    assert_eq!((helper.agent.as_str(), helper.description.as_str(), helper.parent_call.as_deref()), (HERMES_CHILD, GOAL, Some(HERMES_CALL)), "{told:?}");
    assert!(helper.task.contains("README.md") && !format!("{told:?}").contains("delegation_id"), "no raw words of the wire: {told:?}");
    let mut talk = at_work(VendorId::Antigravity);
    let told = agy_launch(&mut talk);
    let helper = roster(&told).into_iter().find(|item| item.id == AGY_CALL).expect("the helper of Antigravity");
    assert_eq!((helper.agent.as_str(), helper.description.as_str(), helper.parent_call.as_deref()), ("research", "README Reader", Some(AGY_CALL)), "{told:?}");
    assert_eq!(helper.task, AGY_PROMPT, "{told:?}");
}

#[test]
fn one_delegation_of_two_goals_is_one_helper_as_it_is_one_card_and_one_report() {
    let mut talk = at_work(VendorId::Hermes);
    talk.update(hermes_call(&[GOAL, OTHER]));
    talk.heard();
    talk.update(hermes_answer("background", &["sa-0-a0570edc", "sa-1-c7899e9c"], &[GOAL, OTHER]));
    let told = talk.heard();
    let helpers = roster(&told);
    assert_eq!(helpers.len(), 1, "{told:?}");
    assert_eq!(helpers[0].id, "sa-0-a0570edc", "the id of the first child names it: {told:?}");
    assert!(helpers[0].description.starts_with(GOAL) && helpers[0].description.contains("+1 more"), "the title says how many goals there are: {told:?}");
    assert!(helpers[0].task.contains(GOAL) && helpers[0].task.contains(OTHER), "both goals are what it was sent to do: {told:?}");
}

#[test]
fn a_dispatch_that_names_no_child_names_the_helper_by_its_delegation() {
    let mut talk = at_work(VendorId::Hermes);
    talk.update(hermes_call(&[GOAL]));
    talk.heard();
    talk.update(hermes_answer("background", &[], &[GOAL]));
    let told = talk.heard();
    assert_eq!(roster_of(&told, DELEGATION), Some((AgentStatus::Running, true)), "{told:?}");
}

#[test]
fn a_helper_that_nothing_ended_is_stopped_at_the_end_of_the_turn_after_the_one_that_launched_it_and_its_card_with_it() {
    for launch in both() {
        let name = format!("{:?}", launch.vendor);
        let mut talk = at_work(launch.vendor);
        let mut told = (launch.frames)(&mut talk);
        ends_the_turn(&mut talk);
        told.extend(talk.heard());
        // The turn after it: its end closes the helper, as stopped and never as done, before the Thread is told that the turn is over.
        says_again(&mut talk);
        ends_the_turn(&mut talk);
        let after = talk.heard();
        assert_eq!(roster_of(&after, launch.helper), Some((AgentStatus::Aborted, true)), "[{name}] {after:?}");
        let closed = after.iter().position(|event| matches!(event, chat::Event::Subagents { .. }));
        let done = after.iter().position(|event| matches!(event, chat::Event::Done { .. }));
        assert!(closed.is_some() && closed < done, "[{name}] the roster is told before the turn's end: {after:?}");
        assert_eq!(background(&talk), None, "[{name}] {:?}", talk.told);
        // The Thread keeps the call at work as long as the helper is, and ends it with the helper.
        let mut log = chat::ChatLog::default();
        log.apply(chat::Event::Hello { who: name.clone(), cwd: "/work".into(), ready: true, session: None });
        for event in told {
            log.apply(event);
        }
        assert_eq!(log.going_on, [launch.call.to_string()], "[{name}]");
        for event in after {
            log.apply(event);
        }
        assert!(log.going_on.is_empty(), "[{name}] {:?}", log.going_on);
    }
}

// Mended to the new fact: Hermes Agent was seen to leave its helper at work after a Stop (a real run of 2026-12-11, its card says `stop_leaves_helpers`), so this is the Stop of an agent that was not seen to, Antigravity's alone;
// the two tests after it are Hermes Agent's.
#[test]
fn a_stop_closes_the_helper_at_once_as_stopped_for_an_agent_that_was_not_seen_to_leave_its_helpers() {
    for launch in both().into_iter().filter(|launch| launch.vendor != VendorId::Hermes) {
        let name = format!("{:?}", launch.vendor);
        let mut talk = at_work(launch.vendor);
        let mut told = (launch.frames)(&mut talk);
        talk.says(chat::Input::Cancel);
        told.extend(talk.heard());
        ends_turn(&mut talk, "cancelled");
        told.extend(talk.heard());
        assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Stopped, .. })), "[{name}] {told:?}");
        assert_eq!(roster_of(&told, launch.helper), Some((AgentStatus::Aborted, true)), "[{name}] {told:?}");
        assert_eq!(background(&talk), None, "[{name}] {:?}", talk.told);
    }
}

/// The words of the notes that the Thread was told and that are no failure.
fn plain_notes(told: &[chat::Event]) -> Vec<String> {
    told.iter().filter_map(|event| if let chat::Event::Note { text, bad: false } = event { Some(text.clone()) } else { None }).collect()
}

/// Whether the window was told, in any list of the roster, that the helper `id` was over.
fn told_over(told: &[chat::Event], id: &str) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::Subagents { items } if items.iter().any(|item| item.id == id && item.status.is_over())))
}

#[test]
fn a_stop_ends_the_turn_and_not_the_helper_of_hermes_and_the_note_under_it_says_so() {
    let mut talk = at_work(VendorId::Hermes);
    let mut told = hermes_launch(&mut talk);
    talk.says(chat::Input::Cancel);
    told.extend(talk.heard());
    ends_turn(&mut talk, "cancelled");
    told.extend(talk.heard());
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Stopped, .. })), "{told:?}");
    let note = VendorId::Hermes.spec().acp_quirks.stop_leaves_helpers_note(1).expect("the card says what the Thread tells under such a Stop");
    assert_eq!(plain_notes(&told), [note], "one note under the Stop says that the helper goes on: {told:?}");
    assert!(!told_over(&told, HERMES_CHILD), "the Stop did not end the helper, so its row is not told as over: {told:?}");
    assert_eq!(roster_of(&told, HERMES_CHILD), Some((AgentStatus::Running, true)), "{told:?}");
    assert_eq!(background(&talk), Some(1), "the agent is done for now and its helper goes on: {:?}", talk.told);
    // The call that handed the work over goes on with its helper, as the Thread draws it.
    let mut log = chat::ChatLog::default();
    log.apply(chat::Event::Hello { who: "Hermes Agent".into(), cwd: "/work".into(), ready: true, session: None });
    for event in told {
        log.apply(event);
    }
    assert_eq!(log.going_on, [HERMES_CALL.to_string()]);
    // The turn that the next message begins ends with the helper's end still unsaid: it is closed there, as stopped and never as done.
    says_again(&mut talk);
    ends_the_turn(&mut talk);
    let after = talk.heard();
    assert_eq!(roster_of(&after, HERMES_CHILD), Some((AgentStatus::Aborted, true)), "{after:?}");
    assert_eq!(background(&talk), None, "{:?}", talk.told);
}

#[test]
fn a_stop_with_no_turn_at_work_leaves_the_helper_of_hermes_at_work_too() {
    // The real run that showed it: the turn that handed the work over ended by itself, the helper went on apart from it, and a Stop pressed then was sent to nobody.
    let mut talk = at_work(VendorId::Hermes);
    hermes_launch(&mut talk);
    ends_the_turn(&mut talk);
    talk.heard();
    talk.says(chat::Input::Cancel);
    let told = talk.heard();
    assert!(!told_over(&told, HERMES_CHILD), "nothing says that the Stop ended the helper: {told:?}");
    assert_eq!(background(&talk), Some(1), "{:?}", talk.told);
}

#[test]
fn a_delegation_that_does_not_say_background_and_a_completion_that_is_not_one_are_left_as_they_came() {
    // Hermes: the same answer in another mode, a result of another kind and an answer with no `delegation_id` and no child are no launch; the card ends with the call, as before.
    let mut talk = at_work(VendorId::Hermes);
    talk.update(hermes_call(&[GOAL]));
    talk.heard();
    talk.update(hermes_answer("inline", &[HERMES_CHILD], &[GOAL]));
    let told = talk.heard();
    assert!(roster(&told).is_empty(), "a helper that is not said to run in the background is made no row: {told:?}");
    assert_eq!(endings(&told, HERMES_CALL).len(), 1, "{told:?}");
    // Antigravity: a call that failed, and a completion whose input holds no `Prompt`, start no helper.
    let mut talk = at_work(VendorId::Antigravity);
    talk.update(agy_began(agy_input()));
    talk.heard();
    talk.update(agy_ended("failed", agy_input()));
    let told = talk.heard();
    assert!(roster(&told).is_empty(), "{told:?}");
    assert!(matches!(endings(&told, AGY_CALL).as_slice(), [(false, _)]), "a call that failed ends its card as failed: {told:?}");
    let mut talk = at_work(VendorId::Antigravity);
    talk.update(agy_began(json!({"toolSummary": "Hand it on"})));
    talk.heard();
    talk.update(agy_ended("completed", json!({"toolSummary": "Hand it on"})));
    let told = talk.heard();
    assert!(roster(&told).is_empty(), "{told:?}");
    assert_eq!(endings(&told, AGY_CALL).len(), 1, "{told:?}");
}

#[test]
fn the_frames_of_the_two_agents_start_no_helper_in_a_thread_of_another_agent() {
    let mut talk = at_work(VendorId::Claude);
    let told = hermes_launch(&mut talk);
    assert!(roster(&told).is_empty(), "{told:?}");
    let mut talk = at_work(VendorId::Claude);
    let told = agy_launch(&mut talk);
    assert!(roster(&told).is_empty(), "{told:?}");
}
