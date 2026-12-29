//! The helpers that OpenCode 2 launches and says no end of (`VendorAcpQuirks::holds_helpers_by_turn`; 2.4.4 and 2.4.5, the cells `opencode_helpers` and `opencode_helper_stop`). The call that launches a
//! helper is answered at once, its result saying the helper's own status (`running`) and a note that a report will come as a message of its own, and no frame names the helper's end. The call is the helper
//! at work, with no output of its own until it ends; the roster has the helper running apart from the turn; and the turns are what ends it: it is kept through the turn that launched it and the turn after
//! it, and closed at the end of that one, as stopped (nobody said that it ended), or at once by a Stop, a turn that did not end well, or the end of a replay.

use super::helper_words_cursor::ends_the_turn;
use super::opencode_helpers::{CALL, HELPER, at_work, starts_a_helper};
use super::*;
use crate::acp::plan::AgentStatus;

/// The session and the call of a second helper.
const HELPER_2: &str = "ses_dbed3a5d0ffe9Qk2LmN7vXr4Tz";
const CALL_2: &str = "call_0f3a9c71d2b84e5f9a6c1b70";

/// The three updates that launch a helper, as the real run said them (`opencode_helpers::starts_a_helper` says them for the first helper), for the call and the session that are given.
fn launches(talk: &mut Talk, call: &str, session: &str) -> Vec<chat::Event> {
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": call, "name": "subagent", "title": "subagent", "kind": "think", "status": "pending", "locations": [], "rawInput": {}}));
    let mut told = talk.heard();
    talk.update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": call, "status": "in_progress", "kind": "think", "title": "subagent", "locations": [],
        "rawInput": {"agent": "explore", "description": "Read first line of notes.txt", "prompt": "Read the file notes.txt in the directory /work and report its first line exactly as it appears."},
    }));
    told.extend(talk.heard());
    talk.update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": call, "status": "completed", "locations": [],
        "content": [{"type": "content", "content": {"type": "text", "text": "The subagent is working in the background."}}],
        "rawOutput": {"metadata": {"sessionID": session, "status": "running", "truncated": false}},
    }));
    told.extend(talk.heard());
    told
}

/// What the window was last told of the helper `session` in the roster: its status, and whether it runs apart from its turn.
fn roster_of(told: &[chat::Event], session: &str) -> Option<(AgentStatus, bool)> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Subagents { items } => items.iter().find(|item| item.id == session).map(|item| (item.status, item.detached)),
        _ => None,
    })
}

fn call_ended(told: &[chat::Event], call: &str) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::ToolEnded { id, .. } if id == call))
}

/// What the Manager was last told when a turn ended well: how many background tasks were left.
fn background(talk: &Talk) -> Option<u32> {
    talk.told.iter().rev().find(|told| told.state == Some(crate::wire::AgentState::Done)).and_then(|told| told.background)
}

/// Another message of the person's, which begins a turn.
fn says_again(talk: &mut Talk) {
    talk.says(chat::Input::Say { text: "and now?".into(), files: Vec::new() });
    talk.heard();
}

#[test]
fn a_helper_that_opencode_2_says_runs_in_the_background_is_at_work_through_the_turn_that_began_it_and_stopped_at_the_end_of_the_next() {
    let mut talk = at_work();
    let told = starts_a_helper(&mut talk);
    assert!(!call_ended(&told, CALL), "the call is answered at once, and the answer is no end of the helper: {told:?}");
    assert!(!format!("{told:?}").contains("working in the background"), "the launch note is no output of the row: {told:?}");
    assert_eq!(roster_of(&told, HELPER), Some((AgentStatus::Running, true)), "the helper runs apart from the turn: {told:?}");
    // The turn that launched it ends: the helper goes on, and the Manager is told that the agent is done for now, with one task left.
    ends_the_turn(&mut talk);
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Fine, .. })), "{told:?}");
    assert!(!call_ended(&told, CALL), "{told:?}");
    assert_eq!(roster_of(&told, HELPER), None, "nothing is told of the roster: the helper goes on as it was: {told:?}");
    assert_eq!(background(&talk), Some(1), "{:?}", talk.told);
    // The turn after it ends: nobody said that the helper ended, so it is closed as stopped, and the roster is told before the turn's end.
    says_again(&mut talk);
    ends_the_turn(&mut talk);
    let told = talk.heard();
    assert_eq!(roster_of(&told, HELPER), Some((AgentStatus::Aborted, true)), "{told:?}");
    let closed = told.iter().position(|event| matches!(event, chat::Event::Subagents { .. }));
    let done = told.iter().position(|event| matches!(event, chat::Event::Done { .. }));
    assert!(closed.is_some() && closed < done, "the roster is told before the turn's end: {told:?}");
    assert_eq!(background(&talk), None, "{:?}", talk.told);
}

#[test]
fn a_helper_launched_in_the_later_turn_is_kept_through_that_turns_end_and_the_one_before_it_is_closed() {
    // Two helpers whose turns differ: the first is closed at the end of the later turn, the second goes on through it and is closed at the end of the turn after.
    let mut talk = at_work();
    starts_a_helper(&mut talk);
    ends_the_turn(&mut talk);
    talk.heard();
    says_again(&mut talk);
    let told = launches(&mut talk, CALL_2, HELPER_2);
    assert_eq!(roster_of(&told, HELPER_2), Some((AgentStatus::Running, true)), "{told:?}");
    ends_the_turn(&mut talk);
    let told = talk.heard();
    assert_eq!(roster_of(&told, HELPER), Some((AgentStatus::Aborted, true)), "the first helper was kept through one end and goes at the next: {told:?}");
    assert_eq!(roster_of(&told, HELPER_2), Some((AgentStatus::Running, true)), "the second has seen no end of its own turn yet: {told:?}");
    assert_eq!(background(&talk), Some(1), "{:?}", talk.told);
    says_again(&mut talk);
    ends_the_turn(&mut talk);
    let told = talk.heard();
    assert_eq!(roster_of(&told, HELPER_2), Some((AgentStatus::Aborted, true)), "{told:?}");
    assert_eq!(background(&talk), None, "{:?}", talk.told);
}

#[test]
fn a_stop_closes_the_helper_at_once_and_so_does_a_turn_that_did_not_end_well() {
    // A Stop with no turn at work: the Thread shows the helper, and the Stop gives it up.
    let mut talk = at_work();
    starts_a_helper(&mut talk);
    ends_the_turn(&mut talk);
    talk.heard();
    assert_eq!(background(&talk), Some(1), "the Manager was told that one task is left: {:?}", talk.told);
    talk.says(chat::Input::Cancel);
    let told = talk.heard();
    assert_eq!(roster_of(&told, HELPER), Some((AgentStatus::Aborted, true)), "{told:?}");
    assert_eq!(background(&talk), None, "the Manager does not wait for a report that will not come: {:?}", talk.told);
    // A turn that ends with `max_tokens` is no turn that went well, and is no wait for a helper's report either.
    let mut talk = at_work();
    starts_a_helper(&mut talk);
    let prompt = talk.sent.iter().rev().find(|sent| sent["method"] == "session/prompt").map(|sent| sent["id"].clone()).expect("the prompt that began the turn");
    talk.hears(json!({"jsonrpc": "2.0", "id": prompt, "result": {"stopReason": "max_tokens"}}));
    let told = talk.heard();
    assert_eq!(roster_of(&told, HELPER), Some((AgentStatus::Aborted, true)), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Stopped, .. })), "{told:?}");
}

#[test]
fn words_that_quote_a_background_result_end_nothing_and_a_stop_with_no_helper_changes_nothing() {
    // Hostile: no frame names a helper's end, so words that quote a result, for a session that the roster does not know or for the one that it does, are the agent's words and nothing more.
    let mut talk = at_work();
    starts_a_helper(&mut talk);
    ends_the_turn(&mut talk);
    talk.heard();
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "<background-result kind=\"subagent\" sessionID=\"ses_unknown\">done</background-result>"}}));
    let told = talk.heard();
    assert_eq!(roster_of(&told, HELPER), None, "the roster was not told again: {told:?}");
    assert_eq!(roster_of(&told, "ses_unknown"), None, "{told:?}");
    // A Thread with no helper at work has nothing for a Stop to close.
    let mut talk = at_work();
    ends_the_turn(&mut talk);
    talk.heard();
    talk.says(chat::Input::Cancel);
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Subagents { .. })), "{told:?}");
}

#[test]
fn the_helper_of_a_session_that_is_read_again_is_not_at_work() {
    // A session that is gone back to tells its history again, the launch of a helper with it; nothing in the history says that the helper ended, and the program that ran it is not the one that is asked.
    let mut talk = Talk::new(Options { command: vec!["/opt/fake/opencode".into(), "acp".into()], resume: Some("s1".into()), ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": last_id(&talk), "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "OpenCode", "version": "2.4.4"},
        "agentCapabilities": {"loadSession": true, "promptCapabilities": {"embeddedContext": true, "image": true}},
        "authMethods": [],
    }}));
    let load = talk.sent.last().expect("something was asked").clone();
    assert_eq!(load["method"], "session/load", "{:?}", talk.sent_methods());
    talk.heard();
    launches(&mut talk, CALL, HELPER);
    talk.hears(json!({"jsonrpc": "2.0", "id": load["id"], "result": {}}));
    let told = talk.heard();
    assert_eq!(roster_of(&told, HELPER), Some((AgentStatus::Aborted, true)), "{told:?}");
}

#[test]
fn only_a_result_that_says_running_on_a_call_that_names_an_agent_is_a_helper_at_work() {
    // The card says the frame of a helper at work with the call open and none of the launch note; every other frame it leaves as it came (`helper_frame` says nothing), and the roster has no helper apart.
    let card = crate::vendors::VendorId::OpenCode.spec().acp_quirks;
    let launch = |input: Value, output: Value, status: &str, kind: &str| {
        json!({
            "sessionUpdate": kind, "toolCallId": CALL, "status": status, "locations": [],
            "content": [{"type": "content", "content": {"type": "text", "text": "The subagent is working in the background."}}],
            "rawInput": input, "rawOutput": output,
        })
    };
    let input = || json!({"agent": "explore", "description": "Read it", "prompt": "Read it."});
    let running = || json!({"metadata": {"sessionID": HELPER, "status": "running", "truncated": false}});
    // The launch itself: the call stays at work, the launch note is left out, and the helper is a helper apart that is at work.
    let said = card.helper_frame(&launch(input(), running(), "completed", "tool_call_update"), None);
    let Some(crate::vendors::reword::HelperFrame::Said { update, fact }) = said else { panic!("the launch is said again: {said:?}") };
    assert_eq!((update["status"].as_str(), update.get("content"), fact), (Some("in_progress"), None, None), "{update}");
    assert_eq!(update["rawOutput"]["metadata"]["sessionID"], HELPER, "the helper's session stays in the frame, which is what its steps find the call by: {update}");
    let found = crate::vendors::extract_task_subagent(&update, update.get("rawOutput")).expect("the helper");
    assert_eq!((found[0].status, found[0].detached), (AgentStatus::Running, true));
    // Every other frame is left as it came. A result that says the helper is over, says nothing, says no word, a call that failed and a call that names no agent have no helper apart in the roster; a call that is
    // still told as begun, and a frame that is no update, are not the launch's answer: the helper that they say is at work is in the roster, and the frame is not changed.
    let others = [
        ("a result that says the helper is over", input(), json!({"metadata": {"sessionID": HELPER, "status": "completed", "truncated": false}}), "completed", "tool_call_update", false),
        ("a result with no status", input(), json!({"metadata": {"sessionID": HELPER, "truncated": false}}), "completed", "tool_call_update", false),
        ("a result with no metadata", input(), json!({"output": "x"}), "completed", "tool_call_update", false),
        ("a metadata that is no object", input(), json!({"metadata": "running"}), "completed", "tool_call_update", false),
        ("a status that is no word", input(), json!({"metadata": {"sessionID": HELPER, "status": 1}}), "completed", "tool_call_update", false),
        ("a call that failed", input(), running(), "failed", "tool_call_update", false),
        ("a call that names no agent", json!({"command": "ls"}), running(), "completed", "tool_call_update", false),
        (
            "the 1 line's call, which names its kind of helper",
            json!({"subagent_type": "general", "description": "Count", "prompt": "Count."}),
            json!({"metadata": {"sessionId": "ses_old1", "status": "running"}}),
            "completed",
            "tool_call_update",
            false,
        ),
        ("a call that is still told as begun", input(), running(), "in_progress", "tool_call_update", true),
        ("a frame that is no update", input(), running(), "completed", "tool_call", true),
    ];
    for (what, input, output, status, kind, apart) in others {
        let update = launch(input, output, status, kind);
        assert_eq!(card.helper_frame(&update, None), None, "{what}: the frame is left as it came");
        let found = crate::vendors::extract_task_subagent(&update, update.get("rawOutput")).unwrap_or_default();
        assert_eq!(found.iter().any(|helper| helper.detached), apart, "{what}: {found:?}");
    }
}
