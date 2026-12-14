//! Which calls were stopped because nobody told how they ended, and not because a person stopped them (`ChatLog::outcome_unknown`): the row of such a call says that its outcome is not known and
//! not `Stopped`, which says that a person did it. A call is such a call when its turn failed, when the program ended, when a replay that told it as begun stopped short, and when a turn ended
//! well with the call still at work; it is not when a person stopped the turn, and it stops being one if the agent tells the end after all. The table is the data: what the Thread was told and
//! how the call stands at the end of it.

use super::*;
use crate::testkit::small::{log_of as told, user};

fn begin() -> Vec<Event> {
    vec![Event::Hello { who: "Claude Code".into(), cwd: "/work".into(), ready: true, session: None }, user("build it"), Event::Started]
}

fn command(id: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: format!("Run {id}"), kind: "execute".into(), parent: None, agent: None, args: None }
}

fn ended(id: &str, ok: bool, stopped: bool) -> Event {
    Event::ToolEnded { id: id.into(), title: String::new(), ok, details: Vec::new(), stopped }
}

fn done(how: How) -> Event {
    Event::Done { how, words: "ended".into(), secs: 1 }
}

/// The name of the case, what is told after the opening of a turn with a call `c1` at work, and how `c1` stands at the end: its state and whether how it ended is unknown.
fn cases() -> Vec<(&'static str, Vec<Event>, ToolState, bool)> {
    vec![
        ("the call is at work", vec![], ToolState::Running, false),
        ("the turn ended well and nobody said how the call ended", vec![done(How::Fine)], ToolState::Stopped, true),
        ("the turn failed", vec![done(How::Failed)], ToolState::Stopped, true),
        ("a person stopped the turn", vec![done(How::Stopped)], ToolState::Stopped, false),
        ("the program ended", vec![Event::Over], ToolState::Stopped, true),
        ("a replay that told the call as begun stopped short", vec![Event::Resumed { loaded: true, told: 3 }], ToolState::Stopped, true),
        ("the call ended well", vec![ended("c1", true, false), done(How::Fine)], ToolState::Done, false),
        ("the call failed", vec![ended("c1", false, false), done(How::Fine)], ToolState::Failed, false),
        ("the call said that it was stopped", vec![ended("c1", false, true), done(How::Fine)], ToolState::Stopped, false),
        ("the end was told after all, before the turn had ended", vec![Event::Resumed { loaded: true, told: 3 }, ended("c1", true, false)], ToolState::Done, false),
    ]
}

fn state(log: &ChatLog, id: &str) -> ToolState {
    log.items.iter().find_map(|item| match item { Item::Tool(tool) if tool.id == id => Some(tool.state), _ => None }).expect("the row")
}

#[test]
fn a_call_is_stopped_with_its_outcome_unknown_when_nobody_told_its_end_and_not_when_a_person_stopped_it() {
    for (name, after, expected, unknown) in cases() {
        let mut events = begin();
        events.push(command("c1"));
        events.extend(after);
        let log = told(events);
        assert_eq!((state(&log, "c1"), log.outcome_unknown("c1")), (expected, unknown), "{name}");
    }
}

#[test]
fn a_call_that_began_with_the_number_of_one_that_was_lost_is_not_taken_for_it() {
    // An agent may number its calls again with each turn. The call of the turn that a person stopped was stopped by a person, whatever became of a call that had its number before it.
    // Mended to the right fact: a turn is what a message of the person begins (`turn_start`), so the second turn has its message; without it the second `c1` was the first call told again.
    let mut events = begin();
    events.extend([command("c1"), done(How::Failed), user("go on"), Event::Started, command("c1"), done(How::Stopped)]);
    let log = told(events);
    assert!(!log.outcome_unknown("c1"));
}

#[test]
fn only_the_call_that_was_settled_is_unknown_and_not_the_calls_that_ended_before_it_or_the_ones_that_come_after() {
    let mut events = begin();
    events.extend([command("c0"), ended("c0", true, false), command("c1"), done(How::Failed), Event::Started, command("c2"), ended("c2", true, false), done(How::Fine)]);
    let log = told(events);
    assert_eq!(["c0", "c1", "c2"].map(|id| log.outcome_unknown(id)), [false, true, false]);
    assert!(!log.outcome_unknown("no such call"));
}
