//! The end of the call that began a helper, told in a turn after the one that began it. An agent that keeps its helpers at work through the turns (dsh over ACP, OpenCode, Droid, Hermes) says the end of a helper
//! when a wait or a list of its helpers hears it, and the card of the call that began the helper is ended then, in whichever turn is at work. That end finds no row of its own turn: it is the end of the card
//! that the earlier turn drew, and drawing a card for it showed the one helper twice.

use super::*;
use crate::acp::plan::{AgentStatus, Subagent};
use crate::testkit::small::{log_of as told};
use crate::testkit::small::user;

/// The helper that a call began and that the roster names with that call: it runs apart from its turn.
fn helper(status: AgentStatus) -> Subagent {
    Subagent {
        id: "hi-helper".into(),
        agent: "hi-helper".into(),
        description: "Say hi only".into(),
        task: "Say hi only".into(),
        status,
        detached: true,
        parent_call: Some("t1".into()),
        ..Subagent::default()
    }
}

fn began(id: &str, kind: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: "Say hi only".into(), kind: kind.into(), parent: None, agent: None, args: None }
}

fn call_ended(id: &str) -> Event {
    Event::ToolEnded { id: id.into(), title: "Say hi only".into(), ok: true, details: Vec::new(), stopped: false }
}

/// A turn that began a helper and ended while the helper ran on, and the next turn begun.
fn the_next_turn_after_a_launch() -> ChatLog {
    told(vec![
        user("start a helper"),
        Event::Started,
        began("t1", "subagent"),
        Event::Subagents { items: vec![helper(AgentStatus::Running)] },
        Event::Done { how: How::Fine, words: "started".into(), secs: 2 },
        user("and now?"),
        Event::Started,
    ])
}

fn states_of(log: &ChatLog, id: &str) -> Vec<ToolState> {
    log.items.iter().filter_map(|item| if let Item::Tool(tool) = item && tool.id == id { Some(tool.state) } else { None }).collect()
}

#[test]
fn the_end_of_a_helpers_call_after_the_roster_closed_it_is_no_second_card() {
    let mut log = the_next_turn_after_a_launch();
    log.apply(Event::Subagents { items: vec![helper(AgentStatus::Completed)] });
    log.apply(call_ended("t1"));
    assert_eq!(states_of(&log, "t1"), [ToolState::Done], "one card for the one helper: {:?}", log.items);
}

#[test]
fn the_end_of_a_helpers_call_while_the_roster_still_has_it_at_work_ends_the_card_that_was_drawn() {
    let mut log = the_next_turn_after_a_launch();
    log.apply(call_ended("t1"));
    assert_eq!(states_of(&log, "t1"), [ToolState::Done], "the card of the earlier turn is the one that ends: {:?}", log.items);
}

#[test]
fn a_helpers_call_that_the_agent_numbers_again_in_the_next_turn_is_another_card() {
    let mut log = the_next_turn_after_a_launch();
    log.apply(Event::Subagents { items: vec![helper(AgentStatus::Completed)] });
    log.apply(began("t1", "subagent"));
    log.apply(call_ended("t1"));
    assert_eq!(states_of(&log, "t1").len(), 2, "a call that began in this turn is its own card: {:?}", log.items);
    assert_eq!(states_of(&log, "t1")[1], ToolState::Done);
}

#[test]
fn the_end_of_a_call_that_is_no_helpers_still_draws_its_own_card_when_nothing_began_it() {
    let mut log = told(vec![user("one"), Event::Started, began("t1", "execute"), call_ended("t1"), Event::Done { how: How::Fine, words: "ok".into(), secs: 1 }, user("two"), Event::Started]);
    log.apply(call_ended("t1"));
    assert_eq!(states_of(&log, "t1").len(), 2, "no helper is named: the end of another turn is told as it always was: {:?}", log.items);
}
