//! Which turn a plan is of (b630, `fix171`). The plan has places that each have to name "the plan of the turn that goes on": the card in the
//! conversation (`Event::Plan`), the strip and the chip over the field (`chat_tools::strip`, `ChatLog::progress`), and the list of to-dos
//! (`ChatLog::todos`). A turn goes on from the last footer, and from the end of what was told again from a session: a message that the
//! person sends into it is no new turn (the agent takes it in, and goes on with the plan that it has), and a turn that went on by itself
//! after a footer is not the turn that the footer ended.

use super::*;
use crate::acp::StepStatus::{Doing, Done, Pending};
use crate::chat_tools;

fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn waits(text: &str) -> Event {
    Event::User { text: text.into(), queued: true, files: Vec::new() }
}

fn said(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: true }
}

fn plan(steps: &[(&str, crate::acp::StepStatus)]) -> Event {
    Event::Plan { steps: steps.iter().map(|(what, status)| Step { what: (*what).into(), status: *status }).collect() }
}

fn ends(how: How) -> Event {
    Event::Done { how, words: "ended".into(), secs: 1 }
}

fn told(events: Vec<Event>) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event);
    }
    log
}

/// The cards of plans that the conversation has: the row of each and the marks of its steps.
fn cards(log: &ChatLog) -> Vec<(usize, Vec<crate::acp::StepStatus>)> {
    log.items
        .iter()
        .enumerate()
        .filter_map(|(at, item)| match item {
            Item::Plan(steps) => Some((at, steps.iter().map(|step| step.status).collect())),
            _ => None,
        })
        .collect()
}

#[test]
fn a_message_taken_into_the_turn_does_not_make_a_second_card_of_its_plan() {
    let log = told(vec![
        user("one"),
        Event::Started,
        plan(&[("a", Doing), ("b", Pending)]),
        said("looking at a"),
        // Typed while the agent works: it waits, and then the agent takes it into the turn that goes on (no footer comes between).
        waits("and b too"),
        Event::Started,
        said("noted"),
        plan(&[("a", Done), ("b", Doing)]),
    ]);
    let cards = cards(&log);
    assert_eq!(cards.len(), 1, "one plan, one card: a plan told again is the same plan, whoever spoke last: {:?}", log.items);
    assert_eq!(cards[0].1, [Done, Doing], "and it says how the plan is now, not how it was when the message came");
    let strip = chat_tools::strip(&log.items, 0, true).expect("the plan is pinned while the agent is at it");
    assert_eq!((strip.item, strip.done, strip.of), (cards[0].0, 1, 2), "the strip is of that card");
    assert_eq!(log.progress().map(|progress| progress.item), Some(cards[0].0), "and the chip over the field is of it too");
}

#[test]
fn a_plan_told_after_a_footer_is_not_the_plan_of_the_turn_that_footer_ended() {
    let log = told(vec![
        user("one"),
        Event::Started,
        plan(&[("a", Done), ("b", Done)]),
        said("all done"),
        ends(How::Fine),
        // The agent goes on by itself (a goal that is not met, a background task that ends): no message of the person has come.
        Event::Started,
        plan(&[("c", Doing)]),
    ]);
    let cards = cards(&log);
    assert_eq!(cards.len(), 2, "the first turn keeps the card that it ended with: {:?}", log.items);
    assert_eq!(cards[0].1, [Done, Done]);
    assert_eq!(cards[1].1, [Doing]);
    assert!(cards[1].0 > cards[0].0 + 2, "the new card is after the footer: {cards:?}");
    let strip = chat_tools::strip(&log.items, 0, true).expect("the plan that is at work is pinned");
    assert_eq!(strip.item, cards[1].0, "and the strip is of the one that is at work");
}

#[test]
fn a_plan_told_after_a_session_was_told_again_is_not_the_plan_of_its_last_turn() {
    let mut log = told(vec![user("old"), plan(&[("x", Done), ("y", Doing)]), said("hm")]);
    // What the agent replays has no footer: the turn in it is over, though nothing ends it.
    log.apply(Event::Resumed { loaded: true, told: 3 });
    log.apply(Event::Started);
    log.apply(plan(&[("z", Doing)]));
    let cards = cards(&log);
    assert_eq!(cards.len(), 2, "the replayed plan stays as it was told: {:?}", log.items);
    assert_eq!(cards[0].1, [Done, Doing]);
    assert_eq!(cards[1].1, [Doing]);
}

#[test]
fn a_plain_turn_after_a_turn_with_a_plan_has_no_plan_over_the_field() {
    let log = told(vec![
        user("one"),
        Event::Started,
        plan(&[("a", Done), ("b", Doing)]),
        said("a is done"),
        ends(How::Fine),
        user("two"),
        Event::Started,
        said("a plain answer"),
        Event::Working { doing: None, secs: 3 },
    ]);
    assert_eq!(chat_tools::strip(&log.items, 0, true), None, "turn 2 has no plan: nothing is pinned for it");
    assert_eq!(log.progress(), None, "and the chip has nothing to say");
    assert_eq!(cards(&log).len(), 1, "the card of the first turn stays where it is");
}

#[test]
fn a_plan_told_again_in_one_turn_is_one_card_every_time() {
    let mut log = told(vec![user("go"), Event::Started, plan(&[("a", Doing), ("b", Pending), ("c", Pending)])]);
    for (said_now, marks) in [("one", [Done, Doing, Pending]), ("two", [Done, Done, Doing]), ("three", [Done, Done, Done])] {
        log.apply(said(said_now));
        log.apply(Event::ToolBegan { id: said_now.into(), title: "Run it".into(), kind: "execute".into(), parent: None, agent: None, args: None });
        log.apply(plan(&[("a", marks[0]), ("b", marks[1]), ("c", marks[2])]));
        let cards = cards(&log);
        assert_eq!(cards.len(), 1, "told again after {said_now}: {:?}", log.items);
        assert_eq!(cards[0].1, marks);
    }
}

#[test]
fn a_plan_told_while_a_message_waits_is_of_the_turn_that_is_answered_and_the_next_turn_has_its_own() {
    let mut log = told(vec![user("one"), Event::Started, plan(&[("a", Doing)]), waits("later")]);
    log.apply(plan(&[("a", Done), ("b", Doing)]));
    let first = cards(&log);
    assert_eq!(first.len(), 1, "the plan that is told while the second message waits is the first turn's: {:?}", log.items);
    let queued_at = log.items.iter().position(|item| matches!(item, Item::User { queued: true, .. })).unwrap();
    assert!(first[0].0 < queued_at, "it stays above what waits: {:?}", log.items);
    assert_eq!(chat_tools::strip(&log.items, 0, true).map(|strip| strip.item), Some(first[0].0));
    // The turn ends, the waiting message is taken up, and the plan that comes now is its own.
    log.apply(ends(How::Fine));
    log.apply(Event::Started);
    log.apply(plan(&[("c", Doing)]));
    let both = cards(&log);
    assert_eq!(both.len(), 2, "{:?}", log.items);
    let second_user = log.items.iter().rposition(|item| matches!(item, Item::User { queued: false, .. })).unwrap();
    assert!(both[1].0 > second_user, "the second plan is under the message that it answers: {:?}", log.items);
    assert_eq!(chat_tools::strip(&log.items, 0, true).map(|strip| strip.item), Some(both[1].0));
}

fn a_list() -> Vec<crate::acp::plan::Phase> {
    use crate::acp::plan::{Phase, Todo, TodoStatus};
    vec![Phase { name: "Parser".into(), tasks: vec![Todo { content: "One".into(), status: TodoStatus::Pending, notes: Vec::new(), blocker: None, details: None }] }]
}

#[test]
fn a_list_that_a_session_told_again_is_of_the_last_turn_it_replayed() {
    // The replay has no footers, so its turns are what the messages of the person say; the list comes before the end of the replay is told.
    let mut log = told(vec![user("one"), said("a"), user("two"), said("b"), Event::Todos { phases: a_list() }]);
    log.apply(Event::Resumed { loaded: true, told: 4 });
    assert_eq!(log.run_start(), 4, "what comes after the replay is a turn of its own");
    assert_eq!(log.todos_from, 2, "the list is with the last turn of the replay and not with the turn that goes on");
    assert_ne!(log.todos_from, log.run_start());
    // A list told in a turn after that is the turn's.
    log.apply(user("three"));
    log.apply(Event::Started);
    log.apply(Event::Todos { phases: a_list() });
    assert_eq!(log.todos_from, log.run_start());
}

#[test]
fn a_list_of_a_turn_that_a_cut_took_away_goes_with_it_and_one_of_a_turn_that_is_left_stays() {
    let mut log = told(vec![user("one"), said("a"), ends(How::Fine), user("two"), Event::Started, Event::Todos { phases: a_list() }, said("b")]);
    assert_eq!(log.todos_from, 3);
    log.apply(Event::Truncated { keep: 5 });
    assert_eq!(log.todos.len(), 1, "the turn that told the list is left, with its message and what it said");
    log.apply(Event::Truncated { keep: 3 });
    assert!(log.todos.is_empty(), "the turn that told the list is gone: {:?}", log.items);
}
