//! A conversation that is told again from its beginning (a session that was gone back to) has tens of thousands of items and no `Footer` in
//! them, and each tool that it tells of is found among the items again. What `ChatLog::tool_mut` looks through for one tool must not grow with
//! how much was told before it: a session of 100,000 rows stood the window still for three seconds when it did (night_big_inputs).
//!
//! The tests count items looked at (`Scans::looked`), never time.

use super::*;

fn user(text: &str, queued: bool) -> Event {
    Event::User { text: text.into(), queued, files: Vec::new() }
}

fn said(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: true }
}

fn began(id: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: format!("Run {id}"), kind: "execute".into(), parent: None, agent: None, args: None }
}

fn ended(id: &str) -> Event {
    Event::ToolEnded { id: id.into(), title: String::new(), ok: true, details: Vec::new(), stopped: false }
}

/// One turn of a replay, as an agent tells a session's history: what the person said, what it said, a tool begun and ended (the agent numbers
/// its tools from 1 in each turn, so the same id comes back in every turn), and what it said after.
fn turn(n: usize) -> [Event; 5] {
    [user(&format!("question {n}"), false), said(&format!("looking into {n}")), began("call-1"), ended("call-1"), said(&format!("done with {n}"))]
}

#[test]
fn a_replay_of_many_turns_is_not_read_from_its_top_for_every_tool() {
    let mut log = ChatLog::default();
    let mut events = 0u64;
    for n in 0..1_500 {
        for event in turn(n) {
            log.apply(event);
            events += 1;
        }
    }
    let tools = log.items.iter().filter(|item| matches!(item, Item::Tool(tool) if tool.state == ToolState::Done)).count();
    assert_eq!((log.items.len(), tools), (1_500 * 4, 1_500), "the replay is all there, each tool ended once");
    let looked = log.scans.looked.get();
    assert!(
        looked < 60 * events,
        "{looked} items were looked at for {events} events: the replay was read from its top again for each tool"
    );
}
