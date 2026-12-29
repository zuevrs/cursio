//! A conversation that is told again from its beginning (a session that was gone back to) has tens of thousands of items and no `Footer` in
//! them, and each tool that it tells of is found among the items again. What `ChatLog::tool_mut` looks through for one tool must not grow with
//! how much was told before it: a session of 100,000 rows stood the window still for three seconds when it did (night_big_inputs).
//!
//! The tests count items looked at (`Scans::looked`), never time. What is found is the same as ever: `plain_tool_at` is the search over every item
//! that `tool_at` stands for, and the tests hold the two together on long and on odd conversations.

use super::*;
use crate::acp::plan::{AgentStatus, Subagent};
use crate::testkit::small::{said_event as said};

fn user(text: &str, queued: bool) -> Event {
    Event::User { text: text.into(), queued, files: Vec::new() }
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

fn done() -> Event {
    Event::Done { how: How::Fine, words: String::new(), secs: 1 }
}

/// What `tool_at` looked for before it kept what it had looked through: the turn that goes on, then (for a tool that is at work and began before
/// a message that was steered into it) what comes after the last footer, each time over all the items.
fn plain_tool_at(items: &[Item], id: &str) -> Option<usize> {
    let turn = items.iter().rposition(|item| matches!(item, Item::User { queued: false, .. })).map_or(0, |at| at + 1);
    let after_footer = items.iter().rposition(|item| matches!(item, Item::Footer { .. })).map_or(0, |at| at + 1);
    items[turn..]
        .iter()
        .rposition(|item| matches!(item, Item::Tool(tool) if tool.id == id))
        .map(|pos| turn + pos)
        .or_else(|| {
            (after_footer < turn).then(|| {
                items[after_footer..turn]
                    .iter()
                    .rposition(|item| matches!(item, Item::Tool(tool) if tool.id == id && tool.state == ToolState::Running))
                    .map(|pos| after_footer + pos)
            })?
        })
}

fn tools(log: &ChatLog) -> Vec<(&str, ToolState)> {
    log.items.iter().filter_map(|item| if let Item::Tool(tool) = item { Some((tool.id.as_str(), tool.state)) } else { None }).collect()
}

/// A stream of numbers that is the same on every run, so that a failure can be run again.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

#[test]
fn a_tool_is_found_where_a_look_through_every_item_finds_it() {
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
    let mut log = ChatLog::default();
    let ids = ["a", "b", "c"];
    let mut before_the_turn = 0;
    for step in 0..6_000 {
        let id = ids[dice.below(3) as usize];
        let event = match dice.below(35) {
            0..=3 => user(&format!("question {step}"), false),
            4..=5 => user(&format!("waits {step}"), true),
            6..=7 => Event::Started,
            8..=11 => said(&format!("words {step}")),
            12..=19 => began(id),
            20..=27 => ended(id),
            28..=29 => Event::Output { id: id.into(), lines: Vec::new() },
            30..=32 => done(),
            33 => {
                let half = log.items.len() as u64 / 2;
                Event::Truncated { keep: (half + dice.below(half + 1)) as usize }
            }
            _ => Event::Note { text: format!("note {step}"), bad: false },
        };
        log.apply(event);
        for id in ids {
            let plain = plain_tool_at(&log.items, id);
            assert_eq!(log.tool_at(id), plain, "step {step}: the tool {id} is not where a look through every item finds it");
            before_the_turn += usize::from(plain.is_some_and(|at| at < log.turn_start()));
        }
    }
    assert!(before_the_turn > 100, "the stream finds a tool at work before the turn only {before_the_turn} times: it does not try that way");
}

#[test]
fn a_tool_at_work_before_a_steered_message_is_the_one_that_ends_but_not_one_before_a_footer() {
    let mut steered = ChatLog::default();
    for event in [user("go", false), began("t"), user("and also this", false), ended("t")] {
        steered.apply(event);
    }
    assert_eq!(tools(&steered), [("t", ToolState::Done)], "the tool that was at work when the message came is the one that ended");

    let mut over = ChatLog::default();
    for event in [user("go", false), began("t"), done(), user("next", false), ended("t")] {
        over.apply(event);
    }
    // The tool of the turn that ended was stopped by its end (a good end stops what nobody ended); the word of the next turn is the word of another tool.
    assert_eq!(tools(&over), [("t", ToolState::Stopped), ("t", ToolState::Done)], "a tool of a turn that ended is not the one of the next");
}

#[test]
fn a_tool_that_was_set_to_work_again_is_found_after_the_items_before_it_were_looked_through() {
    let mut log = ChatLog::default();
    for event in [user("go", false), began("p:s"), ended("p:s"), said("x"), user("then", false), said("y")] {
        log.apply(event);
    }
    // Nothing is at work before the turn: the items before it are looked through, and kept as calm.
    assert_eq!(log.tool_at("nothing"), None);
    // Going back to an earlier message takes the turn back before what was kept as calm, with the tool in it.
    log.apply(Event::Truncated { keep: 3 });
    let child = Subagent { id: "s".into(), parent_call: Some("p".into()), status: AgentStatus::Running, ..Subagent::default() };
    log.apply(Event::Subagents { items: vec![child] });
    assert_eq!(tools(&log), [("p:s", ToolState::Running)], "the subagent runs again");
    for event in [user("steer", false), ended("p:s")] {
        log.apply(event);
    }
    assert_eq!(tools(&log), [("p:s", ToolState::Done)], "the tool that was set to work again is the one that ended, and none is made for it");
}
