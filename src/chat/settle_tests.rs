//! What the end of a turn, or of the program behind it, leaves in the rows of the tools (b217). A tool that was told as begun and never as ended
//! is not at work once its turn was stopped or failed, or once the agent is gone: the agent cannot say that it ended, and a row that says
//! Running goes on saying it for good. `chat_tools::Tree::state` already shows a call of a turn that has a footer as stopped, but what does not
//! go through the tree (the step that a tab says its agent is at, what a handoff carries, the words of the cards of edits) reads the log's own
//! state, and a conversation that ends with no footer (the agent is gone in the middle of a turn) has nothing for the tree to go by.

use super::*;
use crate::acp::plan::{AgentStatus, Subagent};

fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn began(id: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: format!("Run {id}"), kind: "execute".into(), parent: None, agent: None, args: None }
}

fn began_under(id: &str, parent: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: format!("Step {id}"), kind: "subagent".into(), parent: Some(parent.into()), agent: Some("explore".into()), args: None }
}

fn ended(id: &str, ok: bool, stopped: bool) -> Event {
    Event::ToolEnded { id: id.into(), title: String::new(), ok, details: Vec::new(), stopped }
}

fn done(how: How) -> Event {
    Event::Done { how, words: "ended".into(), secs: 1 }
}

fn told(events: Vec<Event>) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event);
    }
    log
}

fn states(log: &ChatLog) -> Vec<(&str, ToolState)> {
    log.items.iter().filter_map(|item| if let Item::Tool(tool) = item { Some((tool.id.as_str(), tool.state)) } else { None }).collect()
}

/// A turn that is at work on a command that has begun and has not said it ended.
fn at_work_on(ids: &[&str]) -> Vec<Event> {
    let mut events = vec![user("go"), Event::Started, Event::Working { doing: None, secs: 0 }];
    events.extend(ids.iter().map(|id| began(id)));
    events
}

#[test]
fn a_tool_at_work_when_the_turn_is_stopped_is_stopped_and_stays_so_when_the_agent_is_gone() {
    let mut events = at_work_on(&["t"]);
    events.push(done(How::Stopped));
    let mut log = told(events);
    assert_eq!(states(&log), [("t", ToolState::Stopped)], "the turn was stopped and the tool never said that it ended");
    log.apply(Event::Over);
    assert_eq!(states(&log), [("t", ToolState::Stopped)], "and the end of the program takes nothing back");
    assert_eq!(log.describe()[1], "tool stopped: Run t [execute]", "{:?}", log.describe());
}

#[test]
fn a_turn_that_failed_leaves_no_tool_at_work_either() {
    let mut events = at_work_on(&["a", "b"]);
    events.push(ended("a", true, false));
    events.push(done(How::Failed));
    let log = told(events);
    assert_eq!(states(&log), [("a", ToolState::Done), ("b", ToolState::Stopped)], "the one that ended keeps its word; the one that did not is not at work");
}

#[test]
fn what_the_agent_said_of_a_tool_is_not_taken_back_by_the_end_of_its_turn() {
    let mut events = at_work_on(&["ok", "bad", "cut", "going"]);
    events.extend([ended("ok", true, false), ended("bad", false, false), ended("cut", false, true), done(How::Stopped)]);
    let log = told(events);
    assert_eq!(
        states(&log),
        [("ok", ToolState::Done), ("bad", ToolState::Failed), ("cut", ToolState::Stopped), ("going", ToolState::Stopped)],
        "only what is at work is settled: a failure stays a failure, and is not made a stop"
    );
}

#[test]
fn the_word_that_the_agent_says_later_is_the_one_that_stays() {
    // A command that the stop did not end, and that ends on its own a moment after the turn did, is told by the agent as ended: that word is
    // the better one, as it was before the turn's end settled anything.
    let mut events = at_work_on(&["t", "u"]);
    events.extend([done(How::Stopped), ended("t", true, false), ended("u", false, false)]);
    let log = told(events);
    assert_eq!(states(&log), [("t", ToolState::Done), ("u", ToolState::Failed)]);
}

#[test]
fn a_turn_that_ended_well_leaves_the_tool_that_the_agent_still_owns_at_work_until_the_agent_is_gone() {
    // The agent said all it had to and a command of it goes on (it was started to run apart from the turn): no row of it is settled by the end.
    let mut events = at_work_on(&["background"]);
    events.push(done(How::Fine));
    let mut log = told(events);
    assert_eq!(states(&log), [("background", ToolState::Running)], "a good end is the agent's word that the turn is over, and not that its commands are");
    // Its own word ends it, whenever it comes.
    let mut later = told(vec![user("go"), began("background"), done(How::Fine), ended("background", true, false)]);
    assert_eq!(states(&later), [("background", ToolState::Done)]);
    later.apply(Event::Over);
    assert_eq!(states(&later), [("background", ToolState::Done)]);
    // The program that was to say it is gone: nothing can end it any more.
    log.apply(Event::Over);
    assert_eq!(states(&log), [("background", ToolState::Stopped)], "a row that is at work for a program that is gone is not at work");
}

#[test]
fn an_agent_that_is_gone_in_the_middle_of_a_turn_leaves_no_tool_at_work_and_no_wheel_that_turns() {
    let mut events = at_work_on(&["a", "b"]);
    events.extend([ended("a", true, false), Event::Note { text: "the agent ended (exit code 3)".into(), bad: true }, Event::Over]);
    let log = told(events);
    assert!(log.working.is_none() && log.over);
    assert_eq!(states(&log), [("a", ToolState::Done), ("b", ToolState::Stopped)], "no footer came for the turn, and the tool never will be ended");
    // What the tab says its agent is at is not a command that cannot run.
    assert_eq!(log.doing().now, None, "{:?}", log.doing());
}

#[test]
fn a_stopped_turn_is_not_what_its_agent_is_still_at() {
    let mut events = at_work_on(&["t"]);
    events.push(done(How::Stopped));
    let log = told(events);
    assert!(log.working.is_none());
    assert_eq!(log.doing().now, None, "the step that a tab says is where it was last, and the stop ended it: {:?}", log.doing());
}

#[test]
fn the_end_of_a_turn_settles_that_turn_and_not_the_one_that_goes_on_after_it() {
    // The agent goes on after its turn was stopped (omp's goal between turns): what it begins then is work, and the end of an earlier turn
    // did not settle what had not begun yet.
    let log = told(vec![user("one"), began("a"), done(How::Stopped), began("late")]);
    assert_eq!(states(&log), [("a", ToolState::Stopped), ("late", ToolState::Running)]);
    // The next turn is another turn: its tools are its own, and a tool of an earlier turn that ended well and was left is not touched by this stop.
    let log = told(vec![user("one"), began("a"), done(How::Fine), user("two"), began("b"), done(How::Stopped)]);
    assert_eq!(states(&log), [("a", ToolState::Running), ("b", ToolState::Stopped)]);
}

#[test]
fn a_tool_that_was_at_work_when_a_message_was_steered_in_is_part_of_the_turn_that_ends() {
    let log = told(vec![user("go"), began("t"), user("and this too"), done(How::Stopped)]);
    assert_eq!(states(&log), [("t", ToolState::Stopped)]);
}

fn job(id: &str, parent: &str, status: AgentStatus, detached: bool) -> Subagent {
    Subagent { id: id.into(), parent_call: Some(parent.into()), agent: "explore".into(), status, detached, ..Subagent::default() }
}

#[test]
fn a_job_that_runs_apart_from_the_call_that_began_it_and_that_the_agent_says_is_at_work_is_left_at_work() {
    // omp's roster says that one of the two subagents of the call `task-1` is a job of its own in the background, and goes on; the other one is
    // the call's and the stop cut it.
    let mut log = told(vec![
        user("go"),
        Event::ToolBegan { id: "task-1".into(), title: "Task".into(), kind: "subagent".into(), parent: None, agent: Some("explore".into()), args: None },
        began_under("task-1:far", "task-1"),
        began_under("task-1:near", "task-1"),
        Event::Subagents { items: vec![job("far", "task-1", AgentStatus::Running, true), job("near", "task-1", AgentStatus::Running, false)] },
    ]);
    assert_eq!(states(&log), [("task-1", ToolState::Running), ("task-1:far", ToolState::Running), ("task-1:near", ToolState::Running)]);
    log.apply(done(How::Stopped));
    assert_eq!(
        states(&log),
        [("task-1", ToolState::Stopped), ("task-1:far", ToolState::Running), ("task-1:near", ToolState::Stopped)],
        "the agent still owns the job that it says goes on; the rest of the turn is cut"
    );
    // The job's own word is the one that counts, when it comes.
    log.apply(Event::Subagents { items: vec![job("far", "task-1", AgentStatus::Completed, true), job("near", "task-1", AgentStatus::Aborted, false)] });
    assert_eq!(states(&log)[1], ("task-1:far", ToolState::Done));
    // And a job that it said had ended is not kept at work by what it was.
    let log = told(vec![
        user("go"),
        began_under("task-1:far", "task-1"),
        Event::Subagents { items: vec![job("far", "task-1", AgentStatus::Completed, true)] },
        done(How::Stopped),
    ]);
    assert_eq!(states(&log), [("task-1:far", ToolState::Done)]);
}

#[test]
fn a_job_that_the_agent_says_goes_on_is_not_left_when_the_agent_is_gone() {
    let log = told(vec![
        user("go"),
        began_under("task-1:far", "task-1"),
        Event::Subagents { items: vec![job("far", "task-1", AgentStatus::Running, true)] },
        done(How::Stopped),
        Event::Over,
    ]);
    assert_eq!(states(&log), [("task-1:far", ToolState::Stopped)], "nothing is owned by a program that is gone");
}

#[test]
fn what_is_settled_is_read_the_same_by_a_window_that_comes_later_and_is_told_it_all_again() {
    // A late window is told the same events again, from the beginning (`Reset`, then each in its order): it comes to the same rows.
    let mut events = at_work_on(&["t"]);
    events.push(done(How::Failed));
    let first = told(events.clone());
    let mut again = vec![Event::Reset];
    again.extend(events);
    assert_eq!(states(&told(again)), states(&first));
}
