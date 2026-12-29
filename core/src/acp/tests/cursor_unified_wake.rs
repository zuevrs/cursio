//! A helper of the unified `cursor-agent` that goes on by itself, and the turn that the program begins when it is over. The notices of the helper are the shapes of the run of 2026-12-04
//! (`cursor_unified_background_helper`); what follows the end of a helper that wakes the agent is what the same program's real wire showed (Grok Build 1.0.89,
//! `vendors/traces/grok/grok_loop_fire.jsonl`): `subagent_finished` with `will_wake` true after the answer to the prompt, then the model's thoughts and words with NO `session/prompt` open, each frame under a
//! prompt named `subagent-completed-` and the helper's id, then `response_completed` and `turn_completed` for that prompt. A background helper of Cursor Agent's own build was not recorded, so what is made up here
//! is only what the two programs share, and a real run of it is owed. No agent runs.

use super::cursor_unified_background_helper::{HELPER, at_work, feed, finished, spawned};
use super::dialect_helpers::ends_turn;
use super::*;
use crate::acp::plan::AgentStatus;
use crate::vendors::cursor::kind::{ProgramKind, forced};
use crate::wire::AgentState;

/// The name that the program gives the turn that the end of a helper begins.
fn wake_prompt() -> String {
    format!("subagent-completed-{HELPER}")
}

/// A frame of the turn that no prompt of ours opened, as the program tells it: the update on the session, and in `_meta` of the frame the prompt that it belongs to and the running total of tokens.
fn frame(update: Value) -> Value {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {
        "sessionId": "s1", "update": update,
        "_meta": {"totalTokens": 13465, "promptId": wake_prompt(), "updateType": "AgentMessageChunk"},
    }})
}

fn thought(text: &str) -> Value {
    frame(json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": text}}))
}

fn words(text: &str) -> Value {
    frame(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}}))
}

/// The notice that ends a turn, on the Thread's session, as the real wire has it.
fn turn_completed(session: &str, reason: &str) -> Value {
    json!({"jsonrpc": "2.0", "method": "_x.ai/session_notification", "params": {"sessionId": session, "update": {
        "sessionUpdate": "turn_completed", "prompt_id": wake_prompt(), "stop_reason": reason,
        "usage": {"inputTokens": 13586, "outputTokens": 113, "totalTokens": 13699},
    }}})
}

/// The end of the helper `id`, with whether the program says that it wakes the agent.
fn ends(id: &str, will_wake: bool) -> Value {
    let mut end = finished(id, "completed", 3, 61_000, "There are 7 files.");
    end["params"]["update"]["will_wake"] = json!(will_wake);
    end
}

/// A Thread whose agent handed work to the helpers `ids` and said so, and whose turn is over while they run. A test makes the program known before it calls this.
fn after_the_turn(ids: &[&str]) -> (Talk, chat::ChatLog) {
    let (mut talk, mut window) = at_work();
    for id in ids {
        talk.hears(spawned(id, "Count the files"));
    }
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "A helper counts them."}}));
    ends_turn(&mut talk, "end_turn");
    feed(&mut talk, &mut window);
    (talk, window)
}

const OTHER: &str = "0a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d";

fn marks(window: &chat::ChatLog) -> Vec<AgentStatus> {
    window.subagents.iter().map(|sub| sub.status).collect()
}

/// What the Manager was told last of the agent's state, and the count of background tasks said with it.
fn manager(talk: &Talk) -> Option<(AgentState, Option<u32>)> {
    talk.told.iter().rev().find_map(|told| told.state.map(|state| (state, told.background)))
}

fn started(told: &[chat::Event]) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::Started))
}

fn done_fine(told: &[chat::Event]) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Fine, .. }))
}

fn dones(told: &[chat::Event]) -> usize {
    told.iter().filter(|event| matches!(event, chat::Event::Done { .. })).count()
}

fn said(told: &[chat::Event]) -> String {
    told.iter().filter_map(|event| if let chat::Event::Said { text, .. } = event { Some(text.as_str()) } else { None }).collect()
}

fn prompts(talk: &Talk) -> usize {
    talk.sent.iter().filter(|line| line["method"] == "session/prompt").count()
}

#[test]
fn a_helper_that_still_works_when_the_turn_ends_goes_on_in_the_window_and_the_turn_is_done_for_now() {
    let _unified = forced(ProgramKind::Unified);
    let (talk, window) = after_the_turn(&[HELPER]);
    assert_eq!(marks(&window), [AgentStatus::Running], "its own notice will say its end; the window does not show it stopped");
    assert_eq!(manager(&talk), Some((AgentState::Done, Some(1))), "done for now: the helper will wake the agent");
}

#[test]
fn the_end_of_a_helper_that_wakes_the_agent_is_followed_by_the_turn_that_the_program_begins_and_that_turn_ends_by_the_programs_word() {
    let _unified = forced(ProgramKind::Unified);
    let (mut talk, mut window) = after_the_turn(&[HELPER]);
    let asked = prompts(&talk);

    // The end says that the agent is woken: the row ends, and the Manager is not told that nothing is left, for the turn that is about to begin says its own end.
    talk.hears(ends(HELPER, true));
    let told = feed(&mut talk, &mut window);
    assert_eq!(marks(&window), [AgentStatus::Completed]);
    assert!(!started(&told) && dones(&told) == 0, "{told:?}");
    assert_eq!(manager(&talk), Some((AgentState::Done, Some(1))));

    // The program speaks with no prompt of ours open: a turn of the agent's own, at work with its Stop.
    talk.hears(thought("The helper counted the files."));
    let told = feed(&mut talk, &mut window);
    assert!(started(&told), "{told:?}");
    assert_eq!(manager(&talk), Some((AgentState::Working, None)));
    talk.hears(words("There are 7 files."));
    let mut all = feed(&mut talk, &mut window);
    assert!(!done_fine(&all), "the agent has not said that it is over");

    // The notice that ends the turn ends it at once, with no wait for a quiet.
    talk.hears(turn_completed("s1", "end_turn"));
    let told = feed(&mut talk, &mut window);
    assert!(done_fine(&told) && dones(&told) == 1, "{told:?}");
    all.extend(told);
    assert!(said(&all).contains("7 files"), "its words are the turn's: {all:?}");
    assert_eq!(manager(&talk), Some((AgentState::Done, None)), "nothing is left");
    assert_eq!(prompts(&talk), asked, "no prompt was sent for the turn that the agent began");

    // What the program says after it begins nothing: the last frames of the turn that was over are not a turn.
    talk.hears(frame(json!({"sessionUpdate": "available_commands_update", "availableCommands": []})));
    let told = feed(&mut talk, &mut window);
    assert!(!started(&told) && dones(&told) == 0, "{told:?}");
}

#[test]
fn the_turn_that_the_agent_began_ends_by_quiet_where_the_program_says_nothing_of_its_end() {
    let _unified = forced(ProgramKind::Unified);
    let (mut talk, mut window) = after_the_turn(&[HELPER]);
    talk.hears(ends(HELPER, true));
    talk.hears(words("There are 7 files."));
    let told = feed(&mut talk, &mut window);
    assert!(started(&told), "{told:?}");
    talk.later(Duration::from_secs(13));
    talk.ev(Ev::Tick);
    let told = feed(&mut talk, &mut window);
    assert!(done_fine(&told), "the quiet that ended it before the notice was read still does: {told:?}");
}

#[test]
fn a_helper_that_ends_and_wakes_nobody_tells_the_manager_that_less_is_left_and_then_that_nothing_is() {
    let _unified = forced(ProgramKind::Unified);
    let (mut talk, mut window) = after_the_turn(&[HELPER, OTHER]);
    assert_eq!(manager(&talk), Some((AgentState::Done, Some(2))));

    talk.hears(ends(OTHER, false));
    let told = feed(&mut talk, &mut window);
    assert!(!started(&told), "{told:?}");
    assert_eq!(manager(&talk), Some((AgentState::Done, Some(1))), "one is still at work, and will wake the agent");

    talk.hears(ends(HELPER, false));
    feed(&mut talk, &mut window);
    assert_eq!(marks(&window), [AgentStatus::Completed, AgentStatus::Completed]);
    assert_eq!(manager(&talk), Some((AgentState::Done, None)), "the Manager does not wait for a report that will not come");
}

#[test]
fn a_stop_of_the_parent_leaves_the_helper_at_work_and_its_end_wakes_the_agent_as_it_would_have() {
    let _unified = forced(ProgramKind::Unified);
    let (mut talk, mut window) = at_work();
    talk.hears(spawned(HELPER, "Count the files"));
    talk.says(chat::Input::Cancel);
    ends_turn(&mut talk, "cancelled");
    let told = feed(&mut talk, &mut window);
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Stopped, .. })), "{told:?}");
    assert_eq!(marks(&window), [AgentStatus::Running], "the Stop was the turn's, and the helper was not asked to stop");
    assert_eq!(manager(&talk), Some((AgentState::Done, Some(1))));

    talk.hears(ends(HELPER, true));
    talk.hears(thought("The helper counted the files."));
    let told = feed(&mut talk, &mut window);
    assert_eq!(marks(&window), [AgentStatus::Completed]);
    assert!(started(&told), "{told:?}");
}

#[test]
fn a_stop_of_the_turn_that_the_agent_began_ends_by_the_programs_word_as_cancelled() {
    let _unified = forced(ProgramKind::Unified);
    let (mut talk, mut window) = after_the_turn(&[HELPER]);
    talk.hears(ends(HELPER, true));
    talk.hears(thought("The helper counted the files."));
    feed(&mut talk, &mut window);
    talk.says(chat::Input::Cancel);
    let cancels = talk.sent.iter().filter(|line| line["method"] == "session/cancel").count();
    assert_eq!(cancels, 1, "the program is asked to stop the turn: {:?}", talk.sent);
    talk.hears(turn_completed("s1", "cancelled"));
    let told = feed(&mut talk, &mut window);
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Stopped, .. })), "{told:?}");
    assert_eq!(manager(&talk), Some((AgentState::Done, None)));
}

#[test]
fn the_notice_of_an_end_does_nothing_for_a_turn_of_ours_for_another_session_or_with_no_turn_open() {
    let _unified = forced(ProgramKind::Unified);
    // The real wire says the end of the turn of a prompt of ours BEFORE the answer to the prompt: the answer ends that turn, and it is ended once.
    let (mut talk, mut window) = at_work();
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Counting."}}));
    talk.hears(turn_completed("s1", "end_turn"));
    let told = feed(&mut talk, &mut window);
    assert_eq!(dones(&told), 0, "{told:?}");
    ends_turn(&mut talk, "end_turn");
    let told = feed(&mut talk, &mut window);
    assert_eq!(dones(&told), 1, "{told:?}");
    // With no turn open it says nothing to end.
    talk.hears(turn_completed("s1", "end_turn"));
    let told = feed(&mut talk, &mut window);
    assert_eq!(dones(&told), 0, "{told:?}");

    // A helper's own turn is told the same way on the helper's session: it does not end the turn of the agent.
    let (mut talk, mut window) = after_the_turn(&[HELPER]);
    talk.hears(ends(HELPER, true));
    talk.hears(thought("The helper counted the files."));
    feed(&mut talk, &mut window);
    talk.hears(turn_completed(HELPER, "end_turn"));
    let told = feed(&mut talk, &mut window);
    assert_eq!(dones(&told), 0, "{told:?}");
    talk.hears(turn_completed("s1", "end_turn"));
    let told = feed(&mut talk, &mut window);
    assert_eq!(dones(&told), 1, "{told:?}");
}

#[test]
fn a_program_that_is_not_the_unified_one_follows_no_turn_that_nothing_opened() {
    for kind in [ProgramKind::Legacy, ProgramKind::Unknown] {
        let _program = forced(kind);
        let (mut talk, mut window) = after_the_turn(&[HELPER]);
        talk.hears(ends(HELPER, true));
        talk.hears(thought("The helper counted the files."));
        talk.hears(turn_completed("s1", "end_turn"));
        let told = feed(&mut talk, &mut window);
        assert!(!started(&told) && dones(&told) == 0, "{kind:?}: {told:?}");
    }
}
