//! What a call that began a helper is while the helper goes on after the turn that began it (`ChatLog::going_on`). An agent whose card says that its helpers answer in a turn of their own (Droid,
//! Antigravity, Grok, Hermes: `starts_own_turns`) ends a turn with the helper's call still at work, and the call ends with its own word in the turn that comes; an agent whose roster says that a
//! helper runs apart (OpenCode 2, whose `subagent` call only launches the helper) says the same in its roster. Until the word comes the call and the steps under it are at work. They end with their own
//! word, or at the end of the next turn, or with the program, whichever is first; a turn that was stopped or failed settles what it had at work as it always did.

use super::*;
use crate::acp::plan::{AgentStatus, Subagent};
use crate::testkit::small::{log_of as told, user};

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/work".into(), ready: true, session: None }
}

/// The call that hands work to a helper, as the Thread is told of it.
fn helper_call(id: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: format!("Read {id}"), kind: "subagent".into(), parent: None, agent: Some("explore".into()), args: None }
}

/// A call that the helper made: a step of the card of the call that began it.
fn step(id: &str, parent: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: format!("Step {id}"), kind: "read".into(), parent: Some(parent.into()), agent: None, args: None }
}

fn command(id: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: format!("Run {id}"), kind: "execute".into(), parent: None, agent: None, args: None }
}

fn ended(id: &str, ok: bool) -> Event {
    Event::ToolEnded { id: id.into(), title: String::new(), ok, details: Vec::new(), stopped: false }
}

fn done(how: How) -> Event {
    Event::Done { how, words: "ended".into(), secs: 1 }
}

/// The turn of the agent `who` that began the helper's call `t1` and a step under it, and ended as `how`, with both at work.
fn turn_with_helper(who: &str, how: How) -> ChatLog {
    told(vec![hello(who), user("ask the helper and wait for it"), Event::Started, helper_call("t1"), step("s1", "t1"), done(how)])
}

fn state(log: &ChatLog, id: &str) -> ToolState {
    log.items.iter().find_map(|item| match item { Item::Tool(tool) if tool.id == id => Some(tool.state), _ => None }).expect("the row")
}

/// The turn that the agent begins by itself after the helper: no message of the person's stands before it.
fn own_turn(log: &mut ChatLog, how: How) {
    log.apply(Event::Started);
    log.apply(Event::Said { text: "The helper says the first line is x.".into(), fresh: true });
    log.apply(done(how));
}

#[test]
fn a_helper_s_call_of_an_agent_that_answers_in_a_turn_of_its_own_goes_on_after_the_turn_that_began_it() {
    for who in ["Droid", "Antigravity", "Grok Build", "Hermes Agent"] {
        let mut log = turn_with_helper(who, How::Fine);
        assert_eq!(state(&log, "t1"), ToolState::Running, "[{who}] the call is at work: its turn ended, and its helper did not");
        assert_eq!(state(&log, "s1"), ToolState::Running, "[{who}] and so is the step under it");
        assert_eq!(log.going_on, ["t1".to_string()], "[{who}]");
        // The word of its own ends it, as it ended it before, and the steps are left as they are.
        log.apply(ended("t1", true));
        assert_eq!(state(&log, "t1"), ToolState::Done, "[{who}]");
    }
}

#[test]
fn a_helper_s_call_that_never_ends_is_stopped_at_the_end_of_the_next_turn_and_not_carried_again() {
    let mut log = turn_with_helper("Droid", How::Fine);
    own_turn(&mut log, How::Fine);
    assert_eq!(state(&log, "t1"), ToolState::Stopped, "the turn after it has ended and nothing said that the call did");
    assert_eq!(state(&log, "s1"), ToolState::Stopped);
    assert!(log.going_on.is_empty(), "nothing is carried past the second end: {:?}", log.going_on);
    // A turn that comes after that does not take the call up again.
    own_turn(&mut log, How::Fine);
    assert_eq!(state(&log, "t1"), ToolState::Stopped);
}

#[test]
fn the_call_of_a_turn_that_follows_is_carried_in_its_turn_and_the_call_of_the_one_before_is_not() {
    let mut log = turn_with_helper("Droid", How::Fine);
    log.apply(Event::Started);
    log.apply(helper_call("t2"));
    log.apply(done(How::Fine));
    assert_eq!(state(&log, "t1"), ToolState::Stopped, "the older call is settled at the end of the turn after its own");
    assert_eq!(state(&log, "t2"), ToolState::Running, "the call of this turn goes on in its turn");
    assert_eq!(log.going_on, ["t2".to_string()]);
}

#[test]
fn a_turn_that_was_stopped_or_failed_ends_the_helper_s_call_as_it_always_did() {
    for how in [How::Stopped, How::Failed] {
        let log = turn_with_helper("Droid", how);
        assert_eq!(state(&log, "t1"), ToolState::Stopped, "{how:?}");
        assert_eq!(state(&log, "s1"), ToolState::Stopped, "{how:?}");
        assert!(log.going_on.is_empty(), "{how:?}");
    }
}

#[test]
fn a_stop_or_a_failure_in_the_turn_after_ends_what_went_on() {
    for how in [How::Stopped, How::Failed] {
        let mut log = turn_with_helper("Droid", How::Fine);
        own_turn(&mut log, how);
        assert_eq!(state(&log, "t1"), ToolState::Stopped, "{how:?}");
        assert!(log.going_on.is_empty(), "{how:?}");
    }
}

#[test]
fn the_end_of_the_program_ends_what_went_on() {
    let mut log = turn_with_helper("Droid", How::Fine);
    log.apply(Event::Over);
    assert_eq!(state(&log, "t1"), ToolState::Stopped);
    assert_eq!(state(&log, "s1"), ToolState::Stopped);
    assert!(log.going_on.is_empty());
}

#[test]
fn a_session_that_is_read_back_has_nothing_that_goes_on() {
    let mut log = turn_with_helper("Droid", How::Fine);
    log.apply(Event::Resumed { loaded: true, told: 3 });
    assert_eq!(state(&log, "t1"), ToolState::Stopped, "what a replay told as begun is of a run that is gone");
    assert!(log.going_on.is_empty());
}

#[test]
fn an_agent_that_does_not_answer_in_a_turn_of_its_own_stops_the_call_at_the_end_of_its_turn_as_before() {
    for who in ["Claude Code", "Codex", "Gemini CLI", "Cursor Agent", "", "an agent that no card knows"] {
        let log = turn_with_helper(who, How::Fine);
        assert_eq!(state(&log, "t1"), ToolState::Stopped, "[{who}] the call began a child and its turn ended: it is not at work");
        assert_eq!(state(&log, "s1"), ToolState::Stopped, "[{who}]");
        assert!(log.going_on.is_empty(), "[{who}]");
    }
}

#[test]
fn of_two_helpers_the_one_that_ends_is_what_it_says_and_the_other_goes_on_to_the_end_of_the_next_turn() {
    let mut log = told(vec![hello("Droid"), user("start two"), Event::Started, helper_call("a"), helper_call("b"), done(How::Fine)]);
    assert_eq!((state(&log, "a"), state(&log, "b")), (ToolState::Running, ToolState::Running));
    log.apply(ended("a", true));
    assert_eq!((state(&log, "a"), state(&log, "b")), (ToolState::Done, ToolState::Running));
    own_turn(&mut log, How::Fine);
    assert_eq!((state(&log, "a"), state(&log, "b")), (ToolState::Done, ToolState::Stopped), "what ended keeps its word; the other is settled");
}

// A good end used to leave such a command at work for its own word; the end of a turn stops it now, as the end of a cut turn does, and a word of its own that comes later is still taken.
#[test]
fn a_command_that_no_helper_began_is_not_carried_and_is_stopped_with_its_turn() {
    let log = told(vec![hello("Droid"), user("run it"), Event::Started, command("c1"), done(How::Fine)]);
    assert!(log.going_on.is_empty());
    assert_eq!(state(&log, "c1"), ToolState::Stopped, "a command at work when a good turn ends is not carried: the end of the turn stops it");
}

#[test]
fn a_step_of_a_helper_that_began_a_helper_of_its_own_is_not_carried_by_itself() {
    // The call that is a step of another call (it names a parent) is settled with its turn: only the calls that the agent made itself and that began a helper are carried.
    let log = told(vec![hello("Droid"), user("go"), Event::Started, helper_call("t1"), Event::ToolBegan { id: "t2".into(), title: "Read t2".into(), kind: "subagent".into(), parent: Some("t1".into()), agent: Some("explore".into()), args: None }, done(How::Fine)]);
    assert_eq!(log.going_on, ["t1".to_string()]);
    assert_eq!(state(&log, "t2"), ToolState::Running, "it goes on with the call that holds it");
}

fn job(id: &str, call: &str, status: AgentStatus, detached: bool) -> Subagent {
    Subagent { id: id.into(), agent: "explore".into(), description: format!("Look at {id}"), task: format!("Look at {id}"), status, parent_call: Some(call.into()), detached, ..Subagent::default() }
}

/// The row that the Thread makes of a helper of a call: the call's id and the helper's.
fn child_row(call: &str, id: &str) -> Event {
    Event::ToolBegan { id: format!("{call}:{id}"), title: format!("Look at {id}"), kind: "subagent".into(), parent: Some(call.into()), agent: Some("explore".into()), args: None }
}

/// OpenCode 2: the call that launches a helper is held open by its card, the roster says that the helper runs, and the turn ends.
fn launched(detached: bool) -> ChatLog {
    told(vec![
        hello("OpenCode"),
        user("launch one and wait for it"),
        Event::Started,
        helper_call("t1"),
        Event::Subagents { items: vec![job("h1", "t1", AgentStatus::Running, detached)] },
        child_row("t1", "h1"),
        done(How::Fine),
    ])
}

#[test]
fn a_call_whose_helper_the_roster_says_runs_apart_goes_on_for_any_agent() {
    let log = launched(true);
    assert_eq!(state(&log, "t1"), ToolState::Running, "the call is held open and its helper runs");
    assert_eq!(state(&log, "t1:h1"), ToolState::Running, "and so is the row of the helper");
    assert_eq!(log.going_on, ["t1".to_string()]);
}

#[test]
fn a_helper_that_the_roster_does_not_say_runs_apart_is_stopped_with_its_turn() {
    let log = launched(false);
    assert_eq!(state(&log, "t1"), ToolState::Stopped, "the roster says nothing of a job: the call is settled as always");
    assert_eq!(state(&log, "t1:h1"), ToolState::Stopped);
    assert!(log.going_on.is_empty());
}

#[test]
fn the_helper_s_row_and_the_call_that_launched_it_end_with_the_roster_when_no_helper_of_the_call_is_left_at_work() {
    let mut log = launched(true);
    log.apply(Event::Subagents { items: vec![job("h1", "t1", AgentStatus::Aborted, true)] });
    assert_eq!(state(&log, "t1:h1"), ToolState::Stopped, "the roster closed the helper: its row says so");
    assert_eq!(state(&log, "t1"), ToolState::Stopped, "and the call that launched it has nothing left at work");
    assert!(log.going_on.is_empty(), "{:?}", log.going_on);
    own_turn(&mut log, How::Fine);
    assert_eq!(state(&log, "t1"), ToolState::Stopped, "the turn after it changes nothing");
}

#[test]
fn a_call_takes_the_word_of_its_helpers_when_the_roster_says_that_they_are_over() {
    for (status, call, row) in [
        (AgentStatus::Completed, ToolState::Done, ToolState::Done),
        (AgentStatus::Failed, ToolState::Failed, ToolState::Failed),
        (AgentStatus::Aborted, ToolState::Stopped, ToolState::Stopped),
    ] {
        let mut log = launched(true);
        log.apply(Event::Subagents { items: vec![job("h1", "t1", status, true)] });
        assert_eq!((state(&log, "t1"), state(&log, "t1:h1")), (call, row), "{status:?}");
        assert!(log.going_on.is_empty(), "{status:?}");
    }
}

#[test]
fn a_call_with_two_helpers_goes_on_until_the_last_of_them_is_over_and_a_failed_one_makes_it_a_failed_call() {
    let mut log = told(vec![
        hello("OpenCode"),
        user("launch two"),
        Event::Started,
        helper_call("t1"),
        Event::Subagents { items: vec![job("h1", "t1", AgentStatus::Running, true), job("h2", "t1", AgentStatus::Running, true)] },
        child_row("t1", "h1"),
        child_row("t1", "h2"),
        done(How::Fine),
    ]);
    log.apply(Event::Subagents { items: vec![job("h1", "t1", AgentStatus::Completed, true), job("h2", "t1", AgentStatus::Running, true)] });
    assert_eq!(state(&log, "t1"), ToolState::Running, "one helper of it still runs");
    assert_eq!(log.going_on, ["t1".to_string()]);
    log.apply(Event::Subagents { items: vec![job("h1", "t1", AgentStatus::Completed, true), job("h2", "t1", AgentStatus::Failed, true)] });
    assert_eq!(state(&log, "t1"), ToolState::Failed, "one of its helpers failed");
    assert_eq!((state(&log, "t1:h1"), state(&log, "t1:h2")), (ToolState::Done, ToolState::Failed));
    assert!(log.going_on.is_empty());
}

#[test]
fn a_roster_that_names_no_helper_of_a_call_leaves_the_call_as_it_was() {
    let mut log = turn_with_helper("Droid", How::Fine);
    log.apply(Event::Subagents { items: vec![job("h9", "another", AgentStatus::Completed, false)] });
    assert_eq!(state(&log, "t1"), ToolState::Running, "nothing says what became of the helper of this call");
    assert_eq!(log.going_on, ["t1".to_string()]);
    log.apply(Event::Subagents { items: Vec::new() });
    assert_eq!(state(&log, "t1"), ToolState::Running, "and an empty roster says nothing either");
}

#[test]
fn a_call_that_the_turn_after_it_settled_is_not_changed_by_a_roster_that_comes_later() {
    let mut log = launched(true);
    own_turn(&mut log, How::Fine);
    assert_eq!(state(&log, "t1"), ToolState::Stopped);
    log.apply(Event::Subagents { items: vec![job("h1", "t1", AgentStatus::Completed, true)] });
    assert_eq!(state(&log, "t1"), ToolState::Stopped, "it was settled with its turn and is not carried: the roster does not make it done");
}

#[test]
fn the_word_of_the_call_itself_comes_after_the_roster_and_is_the_one_that_stands() {
    let mut log = turn_with_helper("Droid", How::Fine);
    log.apply(Event::Subagents { items: vec![job("h1", "t1", AgentStatus::Completed, false)] });
    assert_eq!(state(&log, "t1"), ToolState::Done, "the roster says that its helper is over");
    assert_eq!(state(&log, "s1"), ToolState::Stopped, "and the step that nobody ended is not at work in a call that is over");
    log.apply(ended("t1", false));
    assert_eq!(state(&log, "t1"), ToolState::Failed, "what the agent says of its own call later is what the row says");
}

#[test]
fn a_helper_that_the_roster_still_says_runs_keeps_its_own_row_through_the_next_turn_and_its_call_does_not() {
    let mut log = launched(true);
    own_turn(&mut log, How::Fine);
    assert_eq!(state(&log, "t1:h1"), ToolState::Running, "the roster is what ends a helper that runs apart: its row is the roster's to say");
    assert_eq!(state(&log, "t1"), ToolState::Stopped, "the call is what the next turn bounds");
}

#[test]
fn a_turn_that_was_stopped_with_the_helper_launched_in_it_stops_the_call() {
    let log = {
        let mut log = told(vec![hello("OpenCode"), user("launch"), Event::Started, helper_call("t1"), Event::Subagents { items: vec![job("h1", "t1", AgentStatus::Running, true)] }, child_row("t1", "h1")]);
        log.apply(done(How::Stopped));
        log
    };
    assert_eq!(state(&log, "t1"), ToolState::Stopped, "a Stop settles the calls at work, whichever agent: the helper's own row is the roster's to say");
    assert!(log.going_on.is_empty());
}
