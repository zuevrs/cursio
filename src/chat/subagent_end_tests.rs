//! What the end of a turn does to the subagents that it began (b631, `fix171`). A subagent that nobody says the end of is not at work for ever:
//! when its turn ends, or the program that would say it is gone, or the session that listed it is told again, it is stopped, and the roster over
//! the field goes once nothing in it is at work and no turn goes on. A subagent that the agent says runs as a job of its own goes on after the
//! turn, and one that the agent says the end of later is what it then says. Nothing here is ever `Completed` for what never said that it was.

use super::*;
use crate::acp::plan::{AgentStatus, Subagent};
use crate::chat_tools::Tree;

fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn sub(id: &str, status: AgentStatus) -> Subagent {
    Subagent { id: id.into(), agent: "explore".into(), description: format!("Look at {id}"), task: format!("Look at {id}"), status, ..Subagent::default() }
}

fn job(id: &str) -> Subagent {
    Subagent { detached: true, parent_call: Some("t1".into()), ..sub(id, AgentStatus::Running) }
}

/// The row of a subagent as an agent that has no roster tells it (`subagent_spawned`): a call of the kind that starts a child.
fn began(id: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: format!("Look at {id}"), kind: "subagent".into(), parent: None, agent: Some("explore".into()), args: None }
}

fn roster(items: Vec<Subagent>) -> Event {
    Event::Subagents { items }
}

fn ends(how: How) -> Event {
    Event::Done { how, words: "ended".into(), secs: 2 }
}

fn told(events: Vec<Event>) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event);
    }
    log
}

fn marks(log: &ChatLog) -> Vec<AgentStatus> {
    log.subagents.iter().map(|sub| sub.status).collect()
}

fn at_work(log: &ChatLog) -> usize {
    Tree::of(&log.items).running(&log.items)
}

fn shown(log: &ChatLog) -> bool {
    roster_shown(&log.subagents, log.working.is_some())
}

/// Two subagents at work in a turn that goes on.
fn two_at_work() -> ChatLog {
    told(vec![
        user("look at both"),
        Event::Started,
        began("a0"),
        began("a1"),
        roster(vec![sub("a0", AgentStatus::Running), sub("a1", AgentStatus::Running)]),
        Event::Working { doing: Some("Reading".into()), secs: 1 },
    ])
}

#[test]
fn the_roster_is_there_while_a_turn_goes_on_and_both_counters_say_two() {
    let log = two_at_work();
    assert_eq!(marks(&log), [AgentStatus::Running, AgentStatus::Running]);
    assert_eq!(at_work(&log), 2, "the count in the working line says two as well");
    assert!(shown(&log), "the roster over the field is up while the agent works");
}

#[test]
fn subagents_that_never_said_their_end_are_stopped_when_their_turn_ends_well() {
    let mut log = two_at_work();
    log.apply(Event::Said { text: "Both are done.".into(), fresh: true });
    log.apply(ends(How::Fine));
    assert_eq!(marks(&log), [AgentStatus::Aborted, AgentStatus::Aborted], "never `Completed`: nobody said so");
    assert_eq!(at_work(&log), 0, "and the count in the working line has none");
    assert!(!shown(&log), "nothing is at work and no turn goes on, so the roster over the field is gone");
}

#[test]
fn subagents_that_said_their_end_stay_as_they_said_it() {
    let mut log = two_at_work();
    log.apply(roster(vec![sub("a0", AgentStatus::Completed), sub("a1", AgentStatus::Failed)]));
    assert!(shown(&log), "while the turn goes on the roster says how they came out");
    log.apply(ends(How::Fine));
    assert_eq!(marks(&log), [AgentStatus::Completed, AgentStatus::Failed]);
    assert!(!shown(&log), "and when the turn is over it has nothing at work to show");
}

#[test]
fn a_turn_that_was_stopped_stops_what_it_had_at_work() {
    let mut log = two_at_work();
    log.apply(ends(How::Stopped));
    assert_eq!(marks(&log), [AgentStatus::Aborted, AgentStatus::Aborted]);
    assert_eq!(at_work(&log), 0);
    assert!(!shown(&log));
}

#[test]
fn a_subagent_that_runs_as_a_job_of_its_own_goes_on_after_the_turn_that_began_it() {
    for how in [How::Fine, How::Stopped] {
        let mut log = told(vec![user("start a job"), Event::Started, began("t1"), roster(vec![job("j0"), sub("a1", AgentStatus::Running)])]);
        log.apply(ends(how));
        assert_eq!(marks(&log), [AgentStatus::Running, AgentStatus::Aborted], "the job is left to its own word, the other is stopped ({how:?})");
        assert!(shown(&log), "a roster that has a job at work stays after the turn ({how:?})");
    }
}

#[test]
fn a_subagent_that_says_its_end_after_its_turn_ended_is_what_it_says() {
    let mut log = two_at_work();
    log.apply(ends(How::Fine));
    assert_eq!(marks(&log), [AgentStatus::Aborted, AgentStatus::Aborted]);
    log.apply(roster(vec![sub("a0", AgentStatus::Completed), sub("a1", AgentStatus::Aborted)]));
    assert_eq!(marks(&log), [AgentStatus::Completed, AgentStatus::Aborted], "a late word is taken, and Completed is the agent's");
}

#[test]
fn a_subagent_that_goes_on_after_its_turn_ended_is_at_work_again_when_it_is_told_to_be() {
    let mut log = two_at_work();
    log.apply(ends(How::Fine));
    let mut again = sub("a0", AgentStatus::Running);
    again.glance = Some(crate::acp::plan::Glance { tool_count: 3, tokens: 100, millis: 900, tool: Some("grep".into()), intent: None, ..Default::default() });
    log.apply(roster(vec![again, sub("a1", AgentStatus::Running)]));
    assert_eq!(marks(&log), [AgentStatus::Running, AgentStatus::Aborted], "a0 says more than it said, so it is alive; a1 says nothing new and stays stopped");
}

#[test]
fn a_list_told_again_in_the_next_turn_does_not_start_a_stopped_subagent_again() {
    let mut log = two_at_work();
    log.apply(ends(How::Fine));
    log.apply(user("and the third"));
    log.apply(Event::Started);
    log.apply(began("a2"));
    // The agent tells the whole roster each time, the two that were never ended as it told them.
    log.apply(roster(vec![sub("a0", AgentStatus::Running), sub("a1", AgentStatus::Running), sub("a2", AgentStatus::Running)]));
    log.apply(Event::Working { doing: None, secs: 1 });
    assert_eq!(marks(&log), [AgentStatus::Aborted, AgentStatus::Aborted, AgentStatus::Running], "only the one of this turn is at work");
    assert_eq!(at_work(&log), 1);
    assert!(shown(&log));
    log.apply(ends(How::Fine));
    assert_eq!(marks(&log), [AgentStatus::Aborted; 3]);
    assert!(!shown(&log));
}

#[test]
fn the_program_going_stops_every_subagent_even_a_job_of_its_own() {
    let mut log = told(vec![user("start a job"), Event::Started, began("t1"), roster(vec![job("j0"), sub("a1", AgentStatus::Running)])]);
    log.apply(ends(How::Fine));
    assert_eq!(marks(&log)[0], AgentStatus::Running, "the job went on after the turn");
    log.apply(Event::Over);
    assert_eq!(marks(&log), [AgentStatus::Aborted, AgentStatus::Aborted], "there is nobody left to run it");
    assert!(!shown(&log));
}

#[test]
fn a_session_told_again_has_none_of_its_subagents_at_work() {
    // What an agent replays of a session says its subagents as they were when they began: nothing of them runs in this program.
    let mut log = told(vec![user("old"), began("a0"), roster(vec![sub("a0", AgentStatus::Running)]), Event::Said { text: "hm".into(), fresh: true }]);
    log.apply(Event::Resumed { loaded: true, told: 3 });
    assert_eq!(marks(&log), [AgentStatus::Aborted]);
    assert!(!shown(&log), "no roster is up over a session that was only read");
    // The agent says the list again as it was, the same, and it is no more alive than it was.
    log.apply(roster(vec![sub("a0", AgentStatus::Running)]));
    assert_eq!(marks(&log), [AgentStatus::Aborted]);
}

#[test]
fn a_roster_that_nothing_is_at_work_in_is_shown_while_a_turn_goes_on() {
    assert!(!roster_shown(&[], true), "no subagents, no roster");
    assert!(roster_shown(&[sub("a0", AgentStatus::Completed)], true), "a turn goes on: it says how they came out");
    assert!(!roster_shown(&[sub("a0", AgentStatus::Completed), sub("a1", AgentStatus::Aborted)], false), "the turn is over and nothing runs");
    assert!(roster_shown(&[sub("a0", AgentStatus::Completed), sub("a1", AgentStatus::Pending)], false), "one that waits to begin is at work");
}

#[test]
fn the_state_that_a_new_start_returns_to_has_no_stopped_subagents_to_hold_against_a_list() {
    let mut log = two_at_work();
    log.apply(ends(How::Fine));
    log.apply(Event::Reset);
    log.apply(user("a new start"));
    log.apply(Event::Started);
    log.apply(roster(vec![sub("a0", AgentStatus::Running)]));
    assert_eq!(marks(&log), [AgentStatus::Running], "a subagent of the same name in a new start is its own");
}

fn states_of_calls(log: &ChatLog) -> Vec<ToolState> {
    log.items.iter().filter_map(|item| if let Item::Tool(tool) = item { Some(tool.state) } else { None }).collect()
}

/// A step that a child made: a call that says it is a step of the call that began the child (`Tool::parent`).
fn step(id: &str, of: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: format!("Read {id}"), kind: "read".into(), parent: Some(of.into()), agent: None, args: None }
}

fn call_ended(id: &str) -> Event {
    Event::ToolEnded { id: id.into(), title: format!("Look at {id}"), ok: true, details: Vec::new(), stopped: false }
}

#[test]
fn calls_that_began_a_child_and_never_ended_are_stopped_when_their_turn_ends_well() {
    // An agent that has no roster says a child only by the call that begins it, and the call is what the working line counts.
    let mut log = told(vec![user("look"), Event::Started, began("c0"), began("c1"), Event::Working { doing: Some("Reading".into()), secs: 1 }]);
    assert_eq!(at_work(&log), 2);
    log.apply(Event::Said { text: "Both are done.".into(), fresh: true });
    log.apply(ends(How::Fine));
    assert_eq!(states_of_calls(&log), [ToolState::Stopped, ToolState::Stopped], "never `Done`: nobody said that they were");
    assert_eq!(at_work(&log), 0, "the count of the working line");
    assert_eq!(log.doing().now, None, "and the line that the rail says of what the agent does now");
}

#[test]
fn a_call_that_says_its_end_after_its_turn_ended_is_what_it_says() {
    let mut log = told(vec![user("look"), Event::Started, began("c0")]);
    log.apply(ends(How::Fine));
    log.apply(call_ended("c0"));
    assert_eq!(states_of_calls(&log), [ToolState::Done]);
}

#[test]
fn the_call_of_a_job_goes_on_after_the_turn_and_the_program_going_stops_it() {
    let mut log = told(vec![user("start a job"), Event::Started, began("t1"), call_ended("t1"), began("t1:j0"), roster(vec![job("j0")])]);
    log.apply(ends(How::Fine));
    assert_eq!(states_of_calls(&log), [ToolState::Done, ToolState::Running], "the job is left to its own word");
    log.apply(Event::Over);
    assert_eq!(states_of_calls(&log), [ToolState::Done, ToolState::Stopped], "there is nobody left to run it");
}

#[test]
fn calls_of_children_in_a_session_told_again_are_not_at_work() {
    let mut log = told(vec![user("old"), began("c0"), Event::Said { text: "hm".into(), fresh: true }]);
    log.apply(Event::Resumed { loaded: true, told: 3 });
    assert_eq!(states_of_calls(&log), [ToolState::Stopped]);
}

#[test]
fn the_steps_of_a_call_that_began_a_child_are_stopped_with_it_when_the_turn_ends_well() {
    let mut log = told(vec![user("look"), Event::Started, began("c0"), step("s0", "c0"), step("s1", "c0")]);
    assert_eq!(states_of_calls(&log), [ToolState::Running; 3]);
    log.apply(ends(How::Fine));
    assert_eq!(states_of_calls(&log), [ToolState::Stopped; 3], "a step of a child is of its turn: nothing of it is at work when the turn is over");
    log.apply(call_ended("s0"));
    assert_eq!(states_of_calls(&log), [ToolState::Stopped, ToolState::Done, ToolState::Stopped], "and a word that comes later is the one that is taken");
}

#[test]
fn a_step_of_the_call_that_began_a_job_goes_on_with_the_job_and_the_program_going_stops_it() {
    let mut log =
        told(vec![user("start a job"), Event::Started, began("t1"), call_ended("t1"), began("t1:j0"), step("s0", "t1"), roster(vec![job("j0")])]);
    log.apply(ends(How::Fine));
    assert_eq!(states_of_calls(&log), [ToolState::Done, ToolState::Running, ToolState::Running], "the job and its step are left to their own word");
    log.apply(Event::Over);
    assert_eq!(states_of_calls(&log), [ToolState::Done, ToolState::Stopped, ToolState::Stopped]);
}
