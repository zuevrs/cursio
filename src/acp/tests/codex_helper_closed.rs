//! A helper of Codex that answered and was closed. A real adapter 2.13.0 (2026-12-09, `real_asks/codex-2.13.0-helper.json`) told the call `spawnAgent` ONCE and never again, said nothing of the helper's own
//! work, and told `wait` and `closeAgent` as plain calls that began on the helper's thread and ended `completed`, each with `agentsStates` saying that the helper had `completed` and what it answered. The turn then
//! ended with the helper's card still at work, and the Thread stopped it: a helper that had done its work and was let go read as stopped. The close that says `completed` now ends the card as done, from the
//! card of the agent (`VendorAcpQuirks::helper_over_by`); a turn that never closes the helper, a close that says anything else and an agent whose card says nothing of the sort end it as stopped, as they did.
//! The frames are the recorded ones (the states are changed where a test says so: no frame of a close of a helper that had not completed was recorded) and no agent runs.

use super::dialect_helpers::{say, thread_of};
use super::*;
use crate::vendors::VendorId;

const REAL: &str = include_str!("real_asks/codex-2.13.0-helper.json");

/// The ids of the calls and of the helper's thread, as the adapter said them.
const SPAWN: &str = "call_112879fe719b46079dcaf582";
const WAIT: &str = "call_26f62ef7fc634814b095d645";
const CLOSE: &str = "call_4e6e733de92b4762bc5dc1a3";
const HELPER: &str = "01a25b4c-29f5-7260-a4ab-49a2086e6280";

/// Where the frames of the recording stand: the spawn, the wait (it begins and it ends), the close (it begins and it ends); the end of the turn is the last.
const SPAWNED: usize = 0;
const WAIT_BEGINS: usize = 1;
const WAIT_ENDS: usize = 2;
const CLOSE_BEGINS: usize = 3;
const CLOSE_ENDS: usize = 4;

/// The `update` of the frame at `at` of the recording.
fn update_of(at: usize) -> Value {
    let recording: Value = serde_json::from_str(REAL).expect("a recording");
    recording["frames"][at]["frame"]["params"]["update"].clone()
}

/// The same update told of the call `id`: another helper's spawn, or another close.
fn of_call(mut update: Value, id: &str) -> Value {
    update["toolCallId"] = json!(id);
    update
}

/// The end of a close, with the states `states` in place of the ones that the adapter said.
fn closed_saying(states: Value) -> Value {
    let mut update = update_of(CLOSE_ENDS);
    update["rawInput"]["agentsStates"] = states;
    update
}

/// A Thread of Codex, or of the agent whose card is `vendor`, at work on a message, and the window's log of what it was told.
fn at_work(vendor: VendorId) -> (Talk, chat::ChatLog) {
    let mut talk = Talk::new(thread_of(vendor));
    talk.up();
    let mut log = chat::ChatLog::default();
    news(&mut talk, &mut log);
    say(&mut talk, "start one helper, wait for it and close it");
    news(&mut talk, &mut log);
    (talk, log)
}

/// What the window was told since, kept in its log and returned.
fn news(talk: &mut Talk, log: &mut chat::ChatLog) -> Vec<chat::Event> {
    let told = talk.heard();
    for event in &told {
        log.apply(event.clone());
    }
    told
}

fn tool<'a>(log: &'a chat::ChatLog, id: &str) -> &'a chat::Tool {
    log.items
        .iter()
        .find_map(|item| match item {
            chat::Item::Tool(tool) if tool.id == id => Some(tool),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the log has no call {id}: {:?}", log.items))
}

/// The helper is spawned and waited for, as the recording has it, and nothing more has come.
fn after_the_wait(vendor: VendorId) -> (Talk, chat::ChatLog) {
    let (mut talk, mut log) = at_work(vendor);
    for at in [SPAWNED, WAIT_BEGINS, WAIT_ENDS] {
        talk.update(update_of(at));
    }
    news(&mut talk, &mut log);
    (talk, log)
}

/// The agent says that its turn is over, and the log is told.
fn turn_ends(talk: &mut Talk, log: &mut chat::ChatLog) -> Vec<chat::Event> {
    prompt_ends(talk);
    news(talk, log)
}

fn ended_ok(told: &[chat::Event], id: &str) -> usize {
    told.iter().filter(|event| matches!(event, chat::Event::ToolEnded { id: ended, ok: true, stopped: false, .. } if ended == id)).count()
}

#[test]
fn a_helper_that_was_closed_after_it_answered_is_done_and_not_stopped_when_its_turn_ends() {
    let (mut talk, mut log) = after_the_wait(VendorId::Codex);
    // The recording's own order. The call that began the helper is a card at work, and a wait that ends is no end of the helper: the model may send one that answered something more to do.
    let card = tool(&log, SPAWN);
    assert_eq!((card.kind.as_str(), card.state), ("subagent", chat::ToolState::Running), "the spawn is a card of a helper, at work");
    assert_eq!(tool(&log, WAIT).state, chat::ToolState::Done);
    talk.update(update_of(CLOSE_BEGINS));
    news(&mut talk, &mut log);
    assert_eq!(tool(&log, SPAWN).state, chat::ToolState::Running, "a close that has not ended says nothing yet");
    // The close ends and says that the helper had completed: the card of the helper ends with it, once, as ended well.
    talk.update(update_of(CLOSE_ENDS));
    let told = news(&mut talk, &mut log);
    assert_eq!(tool(&log, CLOSE).state, chat::ToolState::Done);
    assert_eq!(tool(&log, SPAWN).state, chat::ToolState::Done, "the close that says `completed` ends the helper's card: {told:?}");
    assert_eq!(ended_ok(&told, SPAWN), 1, "told once, as ended well and not stopped: {told:?}");
    // The turn ends, and the Thread stops what is at work: this is not.
    let told = turn_ends(&mut talk, &mut log);
    assert_eq!(tool(&log, SPAWN).state, chat::ToolState::Done, "{told:?}");
    assert_eq!(ended_ok(&told, SPAWN), 0, "and the end of the turn does not tell it again: {told:?}");
}

#[test]
fn a_turn_that_never_closes_the_helper_stops_its_card_as_it_did() {
    let (mut talk, mut log) = after_the_wait(VendorId::Codex);
    // The model answers on what the wait said and does not close the helper: nothing says that the call that began it is over, and the end of the turn stops it.
    assert_eq!(tool(&log, SPAWN).state, chat::ToolState::Running);
    turn_ends(&mut talk, &mut log);
    assert_eq!(tool(&log, SPAWN).state, chat::ToolState::Stopped, "never `Done` for what nobody said was over");
    assert_eq!(tool(&log, WAIT).state, chat::ToolState::Done, "the wait ended in its own telling and stays as it ended");
}

#[test]
fn a_close_that_does_not_say_the_helper_completed_leaves_its_card_to_the_end_of_the_turn() {
    // What the adapter says of a close of a helper that was not done is not on record: these are stand-ins for the states that are not `completed`, and for no state at all.
    let states = [
        json!({HELPER: {"status": "running"}}),
        json!({HELPER: {"status": "errored", "message": "the helper failed"}}),
        json!({HELPER: {"message": "a state with no status"}}),
        json!({}),
        Value::Null,
    ];
    for said in states {
        let (mut talk, mut log) = after_the_wait(VendorId::Codex);
        talk.update(update_of(CLOSE_BEGINS));
        talk.update(closed_saying(said.clone()));
        news(&mut talk, &mut log);
        assert_eq!(tool(&log, CLOSE).state, chat::ToolState::Done, "the close itself ended ok ({said})");
        assert_eq!(tool(&log, SPAWN).state, chat::ToolState::Running, "but it does not say that the helper completed ({said})");
        turn_ends(&mut talk, &mut log);
        assert_eq!(tool(&log, SPAWN).state, chat::ToolState::Stopped, "so the end of the turn stops the card as it did ({said})");
    }
}

#[test]
fn a_close_that_failed_ends_no_helper() {
    let (mut talk, mut log) = after_the_wait(VendorId::Codex);
    talk.update(update_of(CLOSE_BEGINS));
    let mut failed = update_of(CLOSE_ENDS);
    failed["status"] = json!("failed");
    talk.update(failed);
    news(&mut talk, &mut log);
    assert_eq!(tool(&log, CLOSE).state, chat::ToolState::Failed);
    assert_eq!(tool(&log, SPAWN).state, chat::ToolState::Running, "a close that failed let nothing go");
}

#[test]
fn each_close_ends_the_card_of_the_oldest_helper_that_is_still_at_work() {
    let (mut talk, mut log) = at_work(VendorId::Codex);
    // Two helpers are spawned, one after the other: the adapter says no thread for either (`receiverThreadIds` is empty), so the order in which they began is what a close goes by.
    talk.update(of_call(update_of(SPAWNED), "spawn-first"));
    talk.update(of_call(update_of(SPAWNED), "spawn-second"));
    news(&mut talk, &mut log);
    assert_eq!((tool(&log, "spawn-first").state, tool(&log, "spawn-second").state), (chat::ToolState::Running, chat::ToolState::Running));
    talk.update(of_call(update_of(CLOSE_BEGINS), "close-one"));
    talk.update(of_call(update_of(CLOSE_ENDS), "close-one"));
    let told = news(&mut talk, &mut log);
    assert_eq!((tool(&log, "spawn-first").state, tool(&log, "spawn-second").state), (chat::ToolState::Done, chat::ToolState::Running), "{told:?}");
    assert_eq!((ended_ok(&told, "spawn-first"), ended_ok(&told, "spawn-second")), (1, 0), "{told:?}");
    talk.update(of_call(update_of(CLOSE_BEGINS), "close-two"));
    talk.update(of_call(update_of(CLOSE_ENDS), "close-two"));
    let told = news(&mut talk, &mut log);
    assert_eq!((tool(&log, "spawn-first").state, tool(&log, "spawn-second").state), (chat::ToolState::Done, chat::ToolState::Done), "{told:?}");
    assert_eq!((ended_ok(&told, "spawn-first"), ended_ok(&told, "spawn-second")), (0, 1), "{told:?}");
    // A third close has no card to end, and makes none.
    talk.update(of_call(update_of(CLOSE_BEGINS), "close-three"));
    talk.update(of_call(update_of(CLOSE_ENDS), "close-three"));
    let told = news(&mut talk, &mut log);
    assert_eq!((ended_ok(&told, "spawn-first"), ended_ok(&told, "spawn-second")), (0, 0), "{told:?}");
    assert_eq!(log.items.iter().filter(|item| matches!(item, chat::Item::Tool(tool) if tool.starts_child())).count(), 2, "no card was made by a close");
}

#[test]
fn a_close_in_a_turn_that_began_no_helper_ends_nothing_and_says_nothing_more() {
    let (mut talk, mut log) = at_work(VendorId::Codex);
    talk.update(update_of(CLOSE_BEGINS));
    talk.update(update_of(CLOSE_ENDS));
    let told = news(&mut talk, &mut log);
    assert_eq!(tool(&log, CLOSE).state, chat::ToolState::Done);
    assert_eq!(told.iter().filter(|event| matches!(event, chat::Event::ToolEnded { .. })).count(), 1, "only the close's own end: {told:?}");
}

#[test]
fn the_same_frames_end_no_card_for_an_agent_whose_card_says_nothing_of_a_close() {
    // The call is told by its title and its `agentsStates`, and it is the card of Codex that says what they mean: a Thread of another agent that was sent the same frames leaves the card at work.
    for vendor in [VendorId::Hermes, VendorId::Gemini, VendorId::OpenCode] {
        let (mut talk, mut log) = after_the_wait(vendor);
        talk.update(update_of(CLOSE_BEGINS));
        talk.update(update_of(CLOSE_ENDS));
        news(&mut talk, &mut log);
        assert_eq!(tool(&log, SPAWN).state, chat::ToolState::Running, "{vendor:?}");
    }
}

#[test]
fn the_card_of_codex_reads_a_close_by_its_title_and_the_state_of_each_helper_it_names() {
    let card = VendorId::Codex.spec().acp_quirks;
    let says = |title: &str, states: Value| card.helper_over_by(title, Some(&json!({"receiverThreadIds": [HELPER], "agentsStates": states})));
    let done = json!({"status": "completed", "message": "There are 3 files."});
    assert!(says("closeAgent", json!({HELPER: done})), "a close that says the helper completed");
    assert!(says(" closeAgent ", json!({HELPER: done})), "the words around a title are no part of it");
    assert!(says("closeAgent", json!({HELPER: done, "second": {"status": "completed"}})), "every helper that it names completed");
    assert!(!says("closeAgent", json!({HELPER: done, "second": {"status": "running"}})), "one that did not is no end");
    assert!(!says("closeAgent", json!({HELPER: {"status": "shutdown"}})), "any other word of the state is no end");
    assert!(!says("closeAgent", json!({})), "no state says nothing");
    assert!(!says("wait", json!({HELPER: done})), "a wait is no end: the helper may be given more to do");
    assert!(!says("spawnAgent", json!({HELPER: done})));
    assert!(!says("closeAgents", json!({HELPER: done})), "the title is the whole word");
    assert!(!card.helper_over_by("closeAgent", None), "a call that told no input says nothing");
    assert!(!card.helper_over_by("closeAgent", Some(&json!({"agentsStates": "completed"}))), "states that are not a table say nothing");
    for vendor in VendorId::ALL.iter().filter(|vendor| **vendor != VendorId::Codex) {
        assert!(!vendor.spec().acp_quirks.helper_over_by("closeAgent", Some(&json!({"agentsStates": {HELPER: done}}))), "{vendor:?} says nothing of it");
    }
}
