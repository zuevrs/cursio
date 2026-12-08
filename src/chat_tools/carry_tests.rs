//! What the window reads of the calls that go on after the turn that began them (`ChatLog::going_on`, `Tree::carry`): the tree shows them, and the steps under them, as at work though a footer
//! stands after them, and every other call as `Tree::of` does (a call that is at work in a turn that is over is stopped). The log's own side of it is `chat::carried_calls_tests`.

use super::*;
use crate::chat::{ChatLog, Event, How};
use crate::testkit::small::{log_of as told, user};

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/work".into(), ready: true, session: None }
}

fn call(id: &str, kind: &str, parent: Option<&str>, agent: Option<&str>) -> Event {
    Event::ToolBegan { id: id.into(), title: format!("Call {id}"), kind: kind.into(), parent: parent.map(str::to_string), agent: agent.map(str::to_string), args: None }
}

fn done(how: How) -> Event {
    Event::Done { how, words: "ended".into(), secs: 1 }
}

/// The turn of `who` that handed work to a helper (`t1`) that made a step (`s1`), and ended well with both at work.
fn turn_with_helper(who: &str) -> ChatLog {
    told(vec![hello(who), user("ask the helper and wait for it"), Event::Started, call("t1", "subagent", None, Some("explore")), call("s1", "read", Some("t1"), None), done(How::Fine)])
}

/// Where the row of the call stands: the last of that id.
fn at(log: &ChatLog, id: &str) -> usize {
    log.items.iter().rposition(|item| matches!(item, Item::Tool(tool) if tool.id == id)).expect("the row")
}

fn own_turn(log: &mut ChatLog) {
    log.apply(Event::Started);
    log.apply(done(How::Fine));
}

#[test]
fn the_window_shows_a_call_that_goes_on_as_at_work_in_a_turn_that_is_over() {
    let log = turn_with_helper("Droid");
    let (held, under) = (at(&log, "t1"), at(&log, "s1"));
    let tree = log.tree();
    assert_eq!((tree.state(&log.items, held), tree.state(&log.items, under)), (ToolState::Running, ToolState::Running));
    assert!(!tree.is_over(held), "a call that goes on is not of a turn that is over");
    assert_eq!(tree.running(&log.items), 1, "the helper is at work: the rail counts it");
    // What the tree alone says of the same rows is what it always said: a footer stands after them.
    let plain = Tree::of(&log.items);
    assert_eq!((plain.state(&log.items, held), plain.state(&log.items, under)), (ToolState::Stopped, ToolState::Stopped));
    assert_eq!(plain.running(&log.items), 0);
}

#[test]
fn the_window_stops_showing_it_at_work_when_the_log_settles_it() {
    let mut log = turn_with_helper("Droid");
    own_turn(&mut log);
    let tree = log.tree();
    assert_eq!((tree.state(&log.items, at(&log, "t1")), tree.state(&log.items, at(&log, "s1"))), (ToolState::Stopped, ToolState::Stopped));
    assert_eq!(tree.running(&log.items), 0);
}

#[test]
fn a_call_that_ended_by_its_own_word_is_shown_as_it_said() {
    let mut log = turn_with_helper("Droid");
    log.apply(Event::ToolEnded { id: "t1".into(), title: String::new(), ok: true, details: Vec::new(), stopped: false });
    let tree = log.tree();
    assert_eq!(tree.state(&log.items, at(&log, "t1")), ToolState::Done);
}

#[test]
fn an_agent_that_does_not_go_on_is_shown_as_stopped_as_before() {
    let log = turn_with_helper("Claude Code");
    let tree = log.tree();
    assert_eq!(tree.state(&log.items, at(&log, "t1")), ToolState::Stopped);
    assert_eq!(tree.running(&log.items), 0);
}

#[test]
fn a_call_numbered_again_in_a_later_turn_carries_the_latest_and_the_older_one_stays_stopped() {
    // An agent may number its calls again in the next turn: the name that is carried is the call of the turn that ended last. The next turn is one that the person began: the
    // log keeps a row for each call of a turn that his message begins, where a turn that the agent goes on with by itself says the same call again (the transcript gives a call that
    // begins again under an id a key of its own before it reaches the log).
    let mut log = told(vec![hello("Droid"), user("first"), Event::Started, call("t1", "execute", None, None), done(How::Fine)]);
    log.apply(user("second"));
    log.apply(Event::Started);
    log.apply(call("t1", "subagent", None, Some("explore")));
    log.apply(done(How::Fine));
    let (first, second) = (log.items.iter().position(|item| matches!(item, Item::Tool(tool) if tool.id == "t1")).expect("the older"), at(&log, "t1"));
    assert_ne!(first, second, "two rows");
    let tree = log.tree();
    assert_eq!(tree.state(&log.items, second), ToolState::Running, "the helper's call of the turn that ended last goes on");
    assert_eq!(tree.state(&log.items, first), ToolState::Stopped, "the command of the older turn is what it was");
}

#[test]
fn nothing_carried_leaves_the_tree_as_it_was() {
    let log = told(vec![hello("Droid"), user("run it"), Event::Started, call("c1", "execute", None, None), done(How::Fine)]);
    let (plain, carried) = (Tree::of(&log.items), log.tree());
    for at in 0..log.items.len() {
        assert_eq!(plain.state(&log.items, at), carried.state(&log.items, at), "{at}");
        assert_eq!(plain.is_over(at), carried.is_over(at), "{at}");
    }
}
