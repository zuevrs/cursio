//! A call that began a helper, when its turn is stopped (`ChatLog::goes_on_by_roster`). An agent whose Stop does not end its helpers (`VendorAcpQuirks::stop_leaves_helpers`: dsh over ACP) keeps the helper's row at work
//! in the roster through the Stop, and the call that began it goes on with it, ending with the roster's word or at the end of the next turn. The Stop of any other agent, a Stop with nothing at work in the roster, and a
//! turn that failed settle the call as they always did (`carried_calls_tests`, `settle_tests`).

use super::*;
use crate::acp::plan::{AgentStatus, Subagent};

/// A chat log that has been told the events, in order.
fn told(events: Vec<Event>) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event);
    }
    log
}

fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/work".into(), ready: true, session: None }
}

/// The call that hands work to a helper, and a step that the helper made under it.
fn helper_call(id: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: format!("Read {id}"), kind: "subagent".into(), parent: None, agent: Some("explore".into()), args: None }
}

fn step(id: &str, parent: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: format!("Step {id}"), kind: "read".into(), parent: Some(parent.into()), agent: None, args: None }
}

fn done(how: How) -> Event {
    Event::Done { how, words: "ended".into(), secs: 1 }
}

fn job(id: &str, call: &str, status: AgentStatus, detached: bool) -> Subagent {
    Subagent { id: id.into(), agent: "explore".into(), description: format!("Look at {id}"), task: format!("Look at {id}"), status, parent_call: Some(call.into()), detached, ..Subagent::default() }
}

fn state(log: &ChatLog, id: &str) -> ToolState {
    log.items.iter().find_map(|item| match item { Item::Tool(tool) if tool.id == id => Some(tool.state), _ => None }).expect("the row")
}

/// The turn of the agent `who` that began the helper `h1` with the call `t1` and a step under it, whose roster row is as given, and that ended as `how`.
fn ended_with(who: &str, row: Subagent, how: How) -> ChatLog {
    told(vec![hello(who), user("start a helper and wait for it"), Event::Started, helper_call("t1"), step("s1", "t1"), Event::Subagents { items: vec![row] }, done(how)])
}

fn stopped_with(row: Subagent, how: How) -> ChatLog {
    ended_with("dsh", row, how)
}

#[test]
fn a_stop_leaves_the_call_at_work_while_the_roster_says_that_its_helper_runs_apart() {
    let log = stopped_with(job("h1", "t1", AgentStatus::Running, true), How::Stopped);
    assert_eq!(state(&log, "t1"), ToolState::Running, "its helper goes on, and so does the call that began it");
    assert_eq!(state(&log, "s1"), ToolState::Running, "and the step under it");
    assert_eq!(log.going_on, ["t1".to_string()]);
}

#[test]
fn the_call_that_went_on_through_a_stop_ends_with_the_roster_and_is_stopped_never_done_when_the_helper_was_closed() {
    let mut log = stopped_with(job("h1", "t1", AgentStatus::Running, true), How::Stopped);
    log.apply(Event::Subagents { items: vec![job("h1", "t1", AgentStatus::Aborted, true)] });
    assert_eq!(state(&log, "t1"), ToolState::Stopped);
    assert_eq!(state(&log, "s1"), ToolState::Stopped);
    assert!(log.going_on.is_empty(), "{:?}", log.going_on);
}

#[test]
fn the_call_that_went_on_through_a_stop_is_settled_at_the_end_of_the_next_turn_whatever_the_roster_says() {
    let mut log = stopped_with(job("h1", "t1", AgentStatus::Running, true), How::Stopped);
    log.apply(Event::Started);
    log.apply(Event::Said { text: "PING".into(), fresh: true });
    log.apply(done(How::Fine));
    assert_eq!(state(&log, "t1"), ToolState::Stopped, "the turn after the one that began it is the bound of the wait for its word");
    assert!(log.going_on.is_empty(), "{:?}", log.going_on);
}

#[test]
fn a_stop_settles_the_call_as_it_always_did_when_the_roster_does_not_say_that_the_helper_runs_apart_or_is_over() {
    for row in [job("h1", "t1", AgentStatus::Running, false), job("h1", "t1", AgentStatus::Aborted, true), job("h1", "t1", AgentStatus::Completed, true)] {
        let log = stopped_with(row.clone(), How::Stopped);
        assert_eq!(state(&log, "t1"), ToolState::Stopped, "{row:?}");
        assert_eq!(state(&log, "s1"), ToolState::Stopped, "{row:?}");
        assert!(log.going_on.is_empty(), "{row:?}");
    }
}

#[test]
fn the_stop_of_an_agent_that_ends_its_helpers_with_it_settles_the_call_whatever_the_roster_says() {
    for who in ["OpenCode", "Droid", "omp", "Claude Code", "Codex"] {
        let log = ended_with(who, job("h1", "t1", AgentStatus::Running, true), How::Stopped);
        assert_eq!(state(&log, "t1"), ToolState::Stopped, "{who}");
        assert_eq!(state(&log, "s1"), ToolState::Stopped, "{who}");
        assert!(log.going_on.is_empty(), "{who}");
    }
}

#[test]
fn a_turn_that_failed_leaves_nothing_at_work_whatever_the_roster_says() {
    let log = stopped_with(job("h1", "t1", AgentStatus::Running, true), How::Failed);
    assert_eq!(state(&log, "t1"), ToolState::Stopped);
    assert!(log.going_on.is_empty());
}

/// The same turn as `ended_with`, for a Thread whose program told what it is (`Event::Declared`): the agent is the one that its command named, over the road that it is reached on.
fn ended_over(route: crate::vendors::session_actions::Route, how: How) -> ChatLog {
    use crate::vendors::session_actions::Said;
    let said = Said { spoke: true, ..Said::starting(1, "dsh", route) };
    told(vec![
        hello("dsh"),
        Event::Declared { said },
        user("start a helper and wait for it"),
        Event::Started,
        helper_call("t1"),
        step("s1", "t1"),
        Event::Subagents { items: vec![job("h1", "t1", AgentStatus::Running, true)] },
        done(how),
    ])
}

#[test]
fn the_stop_of_dsh_leaves_its_helper_at_work_over_its_protocol_and_not_over_its_sdk_where_it_ends_the_process() {
    use crate::vendors::session_actions::Route;
    let over_acp = ended_over(Route::Acp, How::Stopped);
    assert_eq!(state(&over_acp, "t1"), ToolState::Running, "over ACP the helper goes on, and so does the call that began it");
    assert!(over_acp.stop_leaves_helpers());
    let over_sdk = ended_over(Route::Bridge, How::Stopped);
    assert_eq!(state(&over_sdk, "t1"), ToolState::Stopped, "over the SDK the Stop ended every helper with the process: the roster's row is not believed");
    assert_eq!(state(&over_sdk, "s1"), ToolState::Stopped);
    assert!(over_sdk.going_on.is_empty() && !over_sdk.stop_leaves_helpers());
}
