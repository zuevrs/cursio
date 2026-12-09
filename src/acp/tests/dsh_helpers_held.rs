//! The helpers that dsh's ACP profile launches and says no more of than three answers (`VendorAcpQuirks::helper_frame` and `holds_helpers_by_turn` of its card; the real wire is `traces/dsh/dsh_first.jsonl`): the call `subagent`
//! is answered at once with `started subagent NAME` while the helper runs on, `list_agents` says which agents run and which are inactive, and a `wait_agent` that did not time out says that one finished. The call that launched a
//! helper is the helper at work, the roster has it running apart from the turn, and the Thread's parent is done for now and not done while it works. What ends it is a list that says it is inactive, a wait that ended
//! while it was the only one at work, or the turns: it is kept through the turn that launched it and the turn after it, and a list that says it runs keeps it for one more.

use super::dialect_helpers::ends_turn;
use super::helper_words_cursor::ends_the_turn;
use super::*;
use crate::acp::plan::AgentStatus;

const LAUNCH: &str = "call_00_O0TwTkLgbF07ztF82GlQ1197";
const LAUNCH_2: &str = "call_00_7vLylbSTt73xND526gdt7580";
const WAIT: &str = "call_00_ET_4N4y2yuW5DQO0DoLSJj82877";
const LIST: &str = "call_00_8tLVwd9npiBld2yV625B3053";

/// A Thread of dsh on its ACP profile, up and at work on one message.
fn at_work() -> Talk {
    at_work_on("acp")
}

/// A Thread of dsh on the profile given (`acp`, or `sdk` for the route that the program bridges), up and at work on one message.
fn at_work_on(profile: &str) -> Talk {
    let mut talk = Talk::new(Options { command: ["dsh", "--profile", profile].map(String::from).to_vec(), name: Some("dsh".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "start a helper that researches the parser".into(), files: vec![] });
    talk.heard();
    talk
}

/// The content of a frame of an answer that says the one text given, as dsh's does (frame 15).
fn answer(words: &str) -> Value {
    json!([{"type": "content", "content": {"type": "text", "text": words}}])
}

/// A call of dsh as the real run said it (frames 14 and 15, 33 to 40) and its answer, with the words replaced, and what the window was told of the two.
fn calls(talk: &mut Talk, call: &str, tool: &str, input: Value, words: &str) -> Vec<chat::Event> {
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": call, "title": tool, "kind": "other", "status": "in_progress", "rawInput": input}));
    let mut told = talk.heard();
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": call, "status": "completed", "content": answer(words)}));
    told.extend(talk.heard());
    told
}

/// The call that launches the helper `name`, answered at once with its name.
fn launches(talk: &mut Talk, call: &str, name: &str) -> Vec<chat::Event> {
    let input = json!({"description": format!("Research {name}"), "name": name, "prompt": format!("Read the code of {name} and say what it does.")});
    calls(talk, call, "subagent", input, &format!("started subagent {name}"))
}

/// What the window was last told of the helper `name` in the roster: its status, and whether it runs apart from its turn.
fn roster_of(told: &[chat::Event], name: &str) -> Option<(AgentStatus, bool)> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Subagents { items } => items.iter().find(|item| item.id == name).map(|item| (item.status, item.detached)),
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
fn a_helper_that_dsh_says_it_started_is_at_work_while_it_runs_and_its_parent_is_done_for_now() {
    let mut talk = at_work();
    let told = launches(&mut talk, LAUNCH, "researcher");
    assert!(!call_ended(&told, LAUNCH), "the answer of the call is no end of the helper: {told:?}");
    assert_eq!(roster_of(&told, "researcher"), Some((AgentStatus::Running, true)), "the helper runs apart from the turn: {told:?}");
    // The turn that launched it ends: the helper goes on, and the Manager is told that the agent is done for now, with one task left.
    ends_the_turn(&mut talk);
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Fine, .. })), "{told:?}");
    assert!(!call_ended(&told, LAUNCH), "{told:?}");
    assert_eq!(background(&talk), Some(1), "{:?}", talk.told);
}

#[test]
fn a_list_of_the_agents_that_says_the_helper_is_inactive_ends_it_with_its_card_and_the_parent_waits_for_nothing() {
    let mut talk = at_work();
    launches(&mut talk, LAUNCH, "researcher");
    ends_the_turn(&mut talk);
    talk.heard();
    assert_eq!(background(&talk), Some(1), "{:?}", talk.told);
    says_again(&mut talk);
    let told = calls(&mut talk, LIST, "list_agents", json!({}), "lead [running] — root agent\nresearcher [inactive] — Research researcher");
    assert_eq!(roster_of(&told, "researcher"), Some((AgentStatus::Completed, true)), "{told:?}");
    assert!(call_ended(&told, LAUNCH), "the card of the call that launched it ends with it: {told:?}");
    assert!(call_ended(&told, LIST), "{told:?}");
    ends_the_turn(&mut talk);
    talk.heard();
    assert_eq!(background(&talk), None, "{:?}", talk.told);
}

#[test]
fn a_wait_that_ended_ends_the_one_helper_at_work_and_none_of_two_and_one_that_ran_out_ends_nothing() {
    let wait = json!({"timeout_ms": 120000});
    // One helper at work: the wait that ended is its end.
    let mut talk = at_work();
    launches(&mut talk, LAUNCH, "researcher");
    let told = calls(&mut talk, WAIT, "wait_agent", wait.clone(), "{\"timedOut\":true}");
    assert_eq!(roster_of(&told, "researcher"), None, "a wait that ran out says that the helper is still at work: {told:?}");
    assert!(!call_ended(&told, LAUNCH), "{told:?}");
    let told = calls(&mut talk, "call_00_wait_again", "wait_agent", wait.clone(), "{\"timedOut\":false}");
    assert_eq!(roster_of(&told, "researcher"), Some((AgentStatus::Completed, true)), "{told:?}");
    assert!(call_ended(&told, LAUNCH), "{told:?}");
    // Two at work: the wait does not say which finished, so none is closed, and a list that names one closes that one.
    let mut talk = at_work();
    launches(&mut talk, LAUNCH, "researcher");
    launches(&mut talk, LAUNCH_2, "writer");
    let told = calls(&mut talk, WAIT, "wait_agent", wait, "{\"timedOut\":false}");
    assert_eq!(roster_of(&told, "researcher"), None, "{told:?}");
    assert_eq!(roster_of(&told, "writer"), None, "{told:?}");
    let told = calls(&mut talk, LIST, "list_agents", json!({}), "lead [running] — root agent\nresearcher [inactive] — Research researcher\nwriter [running] — Research writer");
    assert_eq!(roster_of(&told, "researcher"), Some((AgentStatus::Completed, true)), "{told:?}");
    assert_eq!(roster_of(&told, "writer"), Some((AgentStatus::Running, true)), "the list says that the writer runs: {told:?}");
}

#[test]
fn a_helper_that_no_answer_ended_is_stopped_at_the_end_of_the_turn_after_the_one_that_launched_it_and_a_list_that_says_it_runs_keeps_it_one_turn_longer() {
    let mut talk = at_work();
    launches(&mut talk, LAUNCH, "researcher");
    ends_the_turn(&mut talk);
    talk.heard();
    says_again(&mut talk);
    // A list in the second turn says that it still runs: this turn's end does not stop it.
    calls(&mut talk, LIST, "list_agents", json!({}), "lead [running] — root agent\nresearcher [running] — Research researcher");
    ends_the_turn(&mut talk);
    let told = talk.heard();
    assert_eq!(roster_of(&told, "researcher"), None, "{told:?}");
    assert_eq!(background(&talk), Some(1), "{:?}", talk.told);
    // A third turn says nothing of it, and its end stops the helper: nobody said that it ended, so it is stopped and never done.
    says_again(&mut talk);
    ends_the_turn(&mut talk);
    let told = talk.heard();
    assert_eq!(roster_of(&told, "researcher"), Some((AgentStatus::Aborted, true)), "{told:?}");
    let closed = told.iter().position(|event| matches!(event, chat::Event::Subagents { .. }));
    let done = told.iter().position(|event| matches!(event, chat::Event::Done { .. }));
    assert!(closed.is_some() && closed < done, "the roster is told before the turn's end: {told:?}");
    assert_eq!(background(&talk), None, "{:?}", talk.told);
}

#[test]
fn a_stop_ends_the_turn_and_not_the_helper_of_dsh_or_the_call_that_began_it_and_the_note_under_it_says_so() {
    let mut talk = at_work();
    let mut told = launches(&mut talk, LAUNCH, "researcher");
    talk.says(chat::Input::Cancel);
    told.extend(talk.heard());
    ends_turn(&mut talk, "cancelled");
    told.extend(talk.heard());
    let notes: Vec<&str> = told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: false } => Some(text.as_str()), _ => None }).collect();
    assert_eq!(notes, ["The helper goes on. Ask dsh to end it."], "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Stopped, .. })), "{told:?}");
    let stopped = told.iter().any(|event| matches!(event, chat::Event::Subagents { items } if items.iter().any(|item| item.status == AgentStatus::Aborted)));
    assert!(!stopped, "the Stop did not end the helper, so its row is not told as stopped: {told:?}");
    assert!(!call_ended(&told, LAUNCH), "nor the call that began it, which is the helper at work: {told:?}");
    assert_eq!(background(&talk), Some(1), "the agent is done for now and its helper goes on: {:?}", talk.told);
    // The Thread keeps the call at work through the Stop, with its helper.
    let mut log = chat::ChatLog::default();
    log.apply(chat::Event::Hello { who: "dsh".into(), cwd: "/work".into(), ready: true, session: None });
    for event in told {
        log.apply(event);
    }
    assert_eq!(log.going_on, [LAUNCH.to_string()]);
    // The turn that the next message begins ends with the helper's end still unsaid: it is closed there, as stopped and never as done, and the call with it.
    says_again(&mut talk);
    ends_the_turn(&mut talk);
    let told = talk.heard();
    assert_eq!(roster_of(&told, "researcher"), Some((AgentStatus::Aborted, true)), "{told:?}");
    assert_eq!(background(&talk), None, "{:?}", talk.told);
    for event in told {
        log.apply(event);
    }
    assert!(log.going_on.is_empty(), "{:?}", log.going_on);
}

#[test]
fn a_second_stop_while_the_helper_of_dsh_goes_on_closes_nothing_and_says_the_same_under_it() {
    let mut talk = at_work();
    launches(&mut talk, LAUNCH, "researcher");
    talk.says(chat::Input::Cancel);
    talk.heard();
    ends_turn(&mut talk, "cancelled");
    talk.heard();
    says_again(&mut talk);
    talk.says(chat::Input::Cancel);
    let mut told = talk.heard();
    ends_turn(&mut talk, "cancelled");
    told.extend(talk.heard());
    let notes: Vec<&str> = told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: false } => Some(text.as_str()), _ => None }).collect();
    assert_eq!(notes, ["The helper goes on. Ask dsh to end it."], "{told:?}");
    assert_eq!(roster_of(&told, "researcher"), None, "the second Stop says nothing of the row either: {told:?}");
    assert_eq!(background(&talk), Some(1), "{:?}", talk.told);
    // The end of a turn that went well closes it, as before.
    says_again(&mut talk);
    ends_the_turn(&mut talk);
    let told = talk.heard();
    assert_eq!(roster_of(&told, "researcher"), Some((AgentStatus::Aborted, true)), "{told:?}");
    assert_eq!(background(&talk), None, "{:?}", talk.told);
}

#[test]
fn a_stop_with_no_turn_at_work_leaves_the_helper_of_dsh_at_work_too() {
    let mut talk = at_work();
    launches(&mut talk, LAUNCH, "researcher");
    ends_the_turn(&mut talk);
    talk.heard();
    talk.says(chat::Input::Cancel);
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Subagents { .. })), "nothing says that the Stop ended the helper: {told:?}");
    assert_eq!(background(&talk), Some(1), "{:?}", talk.told);
}

#[test]
fn on_the_sdk_route_the_answers_make_no_second_row_for_a_helper_that_the_bridge_tells_itself() {
    let mut talk = at_work_on("sdk");
    let told = launches(&mut talk, LAUNCH, "researcher");
    assert_eq!(roster_of(&told, "researcher"), None, "the roster is the bridge's: {told:?}");
    assert!(call_ended(&told, LAUNCH), "the call ends as every call does: {told:?}");
    let told = calls(&mut talk, LIST, "list_agents", json!({}), "lead [running] — root agent\nresearcher [inactive] — Research researcher");
    assert_eq!(roster_of(&told, "researcher"), None, "{told:?}");
}
