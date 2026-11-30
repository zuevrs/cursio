//! How the head of a run of helpers says how they stand (`Standing`): three that are done, one that failed and two at work are `2 working, 3 done, 1 failed`, and never `Starting 6
//! agents`; the words of the line stand where they are true (all at work, all done). And when the kind of helper is worth saying after a title (`shows_kind`): where the cards of a
//! turn are not all of one. Pure: the counts and the cards are told by hand, no window.

use crate::chat::{Item, Tool, ToolState};
use crate::chat_ui::subagent_card::{Phase, Standing, shows_kind};

fn standing(working: u32, done: u32, failed: u32, stopped: u32) -> Standing {
    Standing { working, done, failed, stopped }
}

#[test]
fn the_head_counts_how_each_stands_where_they_differ() {
    assert_eq!(standing(2, 3, 1, 0).words().as_deref(), Some("2 working, 3 done, 1 failed"));
    assert_eq!(standing(1, 0, 0, 2).words().as_deref(), Some("1 working, 2 stopped"));
    assert_eq!(standing(0, 4, 2, 0).words().as_deref(), Some("4 done, 2 failed"));
    assert_eq!(standing(1, 1, 1, 1).words().as_deref(), Some("1 working, 1 done, 1 failed, 1 stopped"));
}

#[test]
fn the_words_of_the_line_stand_where_they_are_true_of_all_and_a_count_of_all_failed_is_said() {
    assert_eq!(standing(0, 0, 0, 0).words(), None, "none at all says nothing");
    assert_eq!(standing(6, 0, 0, 0).words(), None, "all at work: `Starting 6 agents` is true");
    assert_eq!(standing(0, 6, 0, 0).words(), None, "all done: `Started 6 agents` is true");
    assert_eq!(standing(0, 0, 6, 0).words().as_deref(), Some("6 agents failed"));
    assert_eq!(standing(0, 0, 1, 0).words().as_deref(), Some("1 agent failed"));
    assert_eq!(standing(0, 0, 0, 2).words().as_deref(), Some("2 agents stopped"));
}

#[test]
fn a_wait_is_at_work_and_what_was_never_told_to_end_is_not() {
    let mut count = Standing::default();
    for phase in [Phase::Working, Phase::Waiting, Phase::Done, Phase::Failed, Phase::Stopped, Phase::Unreadable] {
        count.note(phase);
    }
    assert_eq!(count, standing(2, 1, 1, 2));
    assert_eq!(count.total(), 6);
}

fn card(kind: Option<&str>) -> Item {
    Item::Tool(Tool {
        id: "c".into(),
        title: "Read the parser".into(),
        kind: "subagent".into(),
        state: ToolState::Done,
        details: Vec::new(),
        whole: Vec::new(),
        parent: None,
        agent: kind.map(str::to_string),
        args: None,
        purpose: None,
    })
}

fn turn(kinds: &[Option<&str>]) -> Vec<Item> {
    let mut items = vec![Item::User { text: "go".into(), queued: false, files: Vec::new() }];
    items.extend(kinds.iter().map(|kind| card(*kind)));
    items
}

#[test]
fn the_kind_of_helper_is_said_where_it_tells_the_cards_apart_and_where_there_is_one_card() {
    let alike = turn(&[Some("general-purpose"), Some("general-purpose"), Some("General-Purpose ")]);
    assert!((1..4).all(|ix| !shows_kind(&alike, ix, alike_kind(&alike, ix))), "six alike say nothing by it");
    let mixed = turn(&[Some("general-purpose"), Some("Explore"), Some("general-purpose")]);
    assert!((1..4).all(|ix| shows_kind(&mixed, ix, alike_kind(&mixed, ix))), "where one differs, every card says its kind");
    let one = turn(&[Some("general-purpose")]);
    assert!(shows_kind(&one, 1, Some("general-purpose")), "the only card says what it is");
    // Two turns are two sets of cards: what the first turn's cards are does not tell the second's apart.
    let mut two = turn(&[Some("general-purpose"), Some("general-purpose")]);
    two.extend(turn(&[Some("Explore"), Some("Explore")]));
    assert!(!shows_kind(&two, 1, Some("general-purpose")) && !shows_kind(&two, 4, Some("Explore")));
}

fn alike_kind(items: &[Item], ix: usize) -> Option<&str> {
    match &items[ix] {
        Item::Tool(tool) => tool.agent.as_deref(),
        _ => None,
    }
}
