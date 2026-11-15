//! What peeks out of the rail's rest (`peek.rs`), as numbers and words: one finish, a burst of them, a muted slot, Cursio in front, an ask with a
//! finish before it or after it, the setting, the pointer on the plate, and what the plate says.

use super::peek::*;
use super::{Agent, Gone, Key, Look, PILL_WIDTH, set_muted, set_parent};

fn agent(pane: u32, look: Look) -> Agent {
    Agent {
        key: (None, pane),
        name: "Claude Code".to_string(),
        seat: None,
        place: Some("cursio".to_string()),
        look,
        message: None,
        task: None,
        activity: None,
        for_secs: 0,
        guessed: false,
        silence: None,
        subagents: Vec::new(),
        mark: crate::mark::Mark::default(),
        outside: None,
        how: None,
        plan: None,
        gone: None,
    }
}

fn key(pane: u32) -> Key {
    (None, pane)
}

/// The agents as they are with the looks `looks` says for the panes 1, 2, 3 ... in this order.
fn row(looks: &[Look]) -> Vec<Agent> {
    looks.iter().enumerate().map(|(at, look)| agent(at as u32 + 1, *look)).collect()
}

/// A moment at which the rail is at rest, Cursio is behind, the setting is on and the pointer is elsewhere.
fn at(time: u64, agents: &[Agent]) -> Moment<'_> {
    Moment { at: time, agents, rest: true, front: false, allowed: true, held: false }
}

/// The same moment with Cursio's own window in front.
fn front(time: u64, agents: &[Agent]) -> Moment<'_> {
    Moment { front: true, ..at(time, agents) }
}

/// The same moment with the pill open: the rail is not at rest.
fn open(time: u64, agents: &[Agent]) -> Moment<'_> {
    Moment { rest: false, ..at(time, agents) }
}

/// The same moment with the setting at Never.
fn never(time: u64, agents: &[Agent]) -> Moment<'_> {
    Moment { allowed: false, ..at(time, agents) }
}

/// The same moment with the pointer on the plate.
fn held(time: u64, agents: &[Agent]) -> Moment<'_> {
    Moment { held: true, ..at(time, agents) }
}

use Look::{Done, Error, Idle, Waiting, Working};

#[test]
fn the_plate_is_150_points_wide_the_column_and_98_for_the_words() {
    assert_eq!((PILL_WIDTH, WORDS, WIDTH), (52.0, 98.0, 150.0));
    assert_eq!((BRIEFLY, MOST, AFTER_HAND), (4_000, 10_000, 1_200));
}

#[test]
fn an_agent_that_finishes_peeks_for_four_seconds_and_goes_back() {
    let mut plan = Plan::default();
    let mut working = row(&[Working]);
    working[0].for_secs = 240;
    assert_eq!(plan.step(at(0, &working)), None, "an agent at work is no news");
    assert!(!plan.is_showing());
    let done = row(&[Done]);
    let peek = plan.step(at(12_000, &done)).expect("a finish peeks");
    assert_eq!((peek.key.clone(), peek.kind, peek.count), (key(1), Kind::Done, 1));
    assert_eq!(peek.took, Some(252), "seen at work for 240 s, and 12 s later it is done: the turn ran 252 s");
    assert!(plan.is_showing());
    assert!(plan.step(at(12_000 + BRIEFLY - 1, &done)).is_some(), "it is there until its four seconds are over");
    assert_eq!(plan.step(at(12_000 + BRIEFLY, &done)), None, "and then it goes back");
    assert!(!plan.is_showing());
    assert_eq!(plan.step(at(12_000 + BRIEFLY + 500, &done)), None, "the same finish does not come twice");
}

#[test]
fn how_long_a_turn_ran_is_told_by_the_clock_and_not_by_a_number_that_the_window_did_not_refresh() {
    let mut plan = Plan::default();
    // The window looks when something happens, not every second: the agent was said to have worked for 0 s when it began, and says it still
    // at the next look, a minute and a half later, and when it ends.
    assert_eq!(plan.step(at(0, &row(&[Working]))), None);
    assert_eq!(plan.step(at(90_000, &row(&[Working]))), None);
    let peek = plan.step(at(100_000, &row(&[Done]))).expect("a finish peeks");
    assert_eq!(peek.took, Some(100));
    // A turn with an ask in it is one turn: it began before the ask.
    let mut plan = Plan::default();
    assert_eq!(plan.step(at(0, &row(&[Working]))), None);
    assert!(plan.step(at(30_000, &row(&[Waiting]))).is_some());
    assert_eq!(plan.step(at(50_000, &row(&[Working]))), None);
    let peek = plan.step(at(80_000, &row(&[Done]))).expect("a finish peeks");
    assert_eq!(peek.took, Some(80));
    // An agent that was first seen done was not seen at work: no length is told.
    let mut plan = Plan::default();
    let mut fresh = row(&[Done]);
    fresh[0].for_secs = FRESH;
    assert_eq!(plan.step(at(0, &fresh)).map(|peek| peek.took), Some(None));
}

#[test]
fn a_burst_of_finishes_is_one_peek_with_a_count() {
    let mut plan = Plan::default();
    assert_eq!(plan.step(at(0, &row(&[Working, Working, Working]))), None);
    let first = plan.step(at(1_000, &row(&[Done, Working, Working]))).expect("the first");
    assert_eq!((first.key.clone(), first.count), (key(1), 1));
    let second = plan.step(at(1_500, &row(&[Done, Done, Working]))).expect("the second joins it");
    assert_eq!((second.key.clone(), second.kind, second.count), (key(2), Kind::Done, 2), "the newest is the face");
    let third = plan.step(at(2_200, &row(&[Done, Done, Done]))).expect("the third joins it");
    assert_eq!((third.key.clone(), third.count), (key(3), 3), "one peek that says three");
    // Each finish gives it four seconds more, counted from itself.
    assert!(plan.step(at(2_200 + BRIEFLY - 1, &row(&[Done, Done, Done]))).is_some());
    assert_eq!(plan.step(at(2_200 + BRIEFLY, &row(&[Done, Done, Done]))), None);
}

#[test]
fn finishes_that_keep_coming_do_not_keep_one_plate_up_for_ever() {
    let mut plan = Plan::default();
    let mut looks = vec![Working; 8];
    assert_eq!(plan.step(at(0, &row(&looks))), None);
    // A finish every three seconds: the plate is the same peek and its count grows.
    for n in 1..=4usize {
        looks[n - 1] = Done;
        let peek = plan.step(at(3_000 * n as u64, &row(&looks))).expect("each finish keeps the plate");
        assert_eq!(peek.count, n);
    }
    // The first came at 3 000 ms: ten seconds after it the plate is down, whatever came since.
    assert_eq!(plan.step(at(3_000 + MOST - 1, &row(&looks))).map(|peek| peek.count), Some(4));
    assert_eq!(plan.step(at(3_000 + MOST, &row(&looks))), None);
    // A finish after that is not lost: it begins a peek of its own.
    looks[4] = Done;
    let next = plan.step(at(15_000, &row(&looks))).expect("a finish after the plate went down");
    assert_eq!((next.key, next.count), (key(5), 1));
}

#[test]
fn a_muted_slot_never_peeks() {
    let mut plan = Plan::default();
    set_muted(&key(1), true);
    assert_eq!(plan.step(at(0, &row(&[Working, Working]))), None);
    assert_eq!(plan.step(at(1_000, &row(&[Done, Working]))), None, "its finish is not told");
    assert_eq!(plan.step(at(2_000, &row(&[Done, Working]))), None);
    let asks = plan.step(at(3_000, &row(&[Waiting, Working])));
    assert_eq!(asks, None, "nor is its ask: a muted slot is quiet");
    // The other one is not muted: it peeks.
    let other = plan.step(at(4_000, &row(&[Waiting, Done]))).expect("the slot that is not muted peeks");
    assert_eq!(other.key, key(2));
    // And a slot that is muted while its peek is up takes it away.
    set_muted(&key(2), true);
    assert_eq!(plan.step(at(4_500, &row(&[Waiting, Done]))), None);
}

#[test]
fn nothing_peeks_while_cursio_is_in_front_and_what_came_then_is_not_told_afterwards() {
    let mut plan = Plan::default();
    assert_eq!(plan.step(front(0, &row(&[Working, Working]))), None);
    assert_eq!(plan.step(front(1_000, &row(&[Done, Working]))), None, "the window says it with the dot of the tab");
    assert_eq!(plan.step(front(2_000, &row(&[Done, Waiting]))), None);
    assert_eq!(plan.step(at(3_000, &row(&[Done, Waiting]))), None, "the window went behind: it was seen, and is not told again");
    // News that comes with the window behind is told.
    let news = plan.step(at(4_000, &row(&[Done, Done]))).expect("a finish while the window is behind");
    assert_eq!(news.key, key(2));
    // And a peek that is up when the window comes to the front is put away.
    assert_eq!(plan.step(front(4_500, &row(&[Done, Done]))), None);
}

#[test]
fn nothing_peeks_while_the_pill_is_open_and_what_came_then_is_not_told_afterwards() {
    let mut plan = Plan::default();
    assert_eq!(plan.step(open(0, &row(&[Working]))), None);
    assert_eq!(plan.step(open(1_000, &row(&[Done]))), None, "the pill shows the tile that turned green");
    assert_eq!(plan.step(at(2_000, &row(&[Done]))), None, "the pill went back to its rest: what it showed is not told again");
}

#[test]
fn the_setting_never_lets_nothing_peek_and_keeps_nothing_for_later() {
    let mut plan = Plan::default();
    assert_eq!(plan.step(never(0, &row(&[Working]))), None);
    assert_eq!(plan.step(never(1_000, &row(&[Done]))), None);
    assert_eq!(plan.step(at(2_000, &row(&[Done]))), None, "turned on again, it does not tell what finished while it was off");
    assert_eq!(plan.step(at(3_000, &row(&[Working]))), None);
    assert!(plan.step(at(4_000, &row(&[Done]))).is_some(), "and what finishes now is told");
}

#[test]
fn an_ask_and_a_finish_each_get_the_plate_and_the_ask_goes_first() {
    // The ask first, the finish while it is up: the ask keeps the plate and the finish waits for its turn.
    let mut plan = Plan::default();
    assert_eq!(plan.step(at(0, &row(&[Working, Working]))), None);
    let ask = plan.step(at(1_000, &row(&[Waiting, Working]))).expect("an ask peeks");
    assert_eq!((ask.key.clone(), ask.kind, ask.count), (key(1), Kind::Asks, 1));
    let still = plan.step(at(2_000, &row(&[Waiting, Done]))).expect("the ask still holds the plate");
    assert_eq!((still.key, still.kind), (key(1), Kind::Asks));
    let then = plan.step(at(1_000 + BRIEFLY, &row(&[Waiting, Done]))).expect("then the finish has its turn");
    assert_eq!((then.key.clone(), then.kind, then.count), (key(2), Kind::Done, 1));
    assert!(plan.step(at(1_000 + 2 * BRIEFLY - 1, &row(&[Waiting, Done]))).is_some(), "with four seconds of its own");
    assert_eq!(plan.step(at(1_000 + 2 * BRIEFLY, &row(&[Waiting, Done]))), None);
}

#[test]
fn an_ask_that_comes_while_a_finish_is_up_takes_the_plate_and_the_finish_follows_it() {
    let mut plan = Plan::default();
    assert_eq!(plan.step(at(0, &row(&[Working, Working]))), None);
    let done = plan.step(at(1_000, &row(&[Working, Done]))).expect("a finish peeks");
    assert_eq!((done.key, done.kind), (key(2), Kind::Done));
    let ask = plan.step(at(1_600, &row(&[Waiting, Done]))).expect("an ask takes the plate at once");
    assert_eq!((ask.key.clone(), ask.kind), (key(1), Kind::Asks));
    let then = plan.step(at(1_600 + BRIEFLY, &row(&[Waiting, Done]))).expect("and the finish that was cut short follows");
    assert_eq!((then.key, then.kind), (key(2), Kind::Done));
    assert_eq!(plan.step(at(1_600 + 2 * BRIEFLY, &row(&[Waiting, Done]))), None);
}

#[test]
fn a_failure_peeks_like_an_ask_and_the_newest_ask_is_the_one_the_plate_says() {
    let mut plan = Plan::default();
    assert_eq!(plan.step(at(0, &row(&[Working, Working, Working]))), None);
    let failed = plan.step(at(1_000, &row(&[Error, Working, Working]))).expect("a failure peeks");
    assert_eq!((failed.key, failed.kind), (key(1), Kind::Failed));
    let ask = plan.step(at(1_500, &row(&[Error, Waiting, Working]))).expect("an ask that comes after it");
    assert_eq!((ask.key.clone(), ask.kind, ask.count), (key(2), Kind::Asks, 1), "the newest ask is the face, and there is no count of asks");
    let still = plan.step(at(2_000, &row(&[Error, Waiting, Done]))).expect("a finish waits behind the asks");
    assert_eq!((still.key, still.kind), (key(2), Kind::Asks));
}

#[test]
fn a_peek_goes_when_what_it_says_is_no_longer_so() {
    let mut plan = Plan::default();
    assert_eq!(plan.step(at(0, &row(&[Working, Working]))), None);
    assert!(plan.step(at(1_000, &row(&[Waiting, Working]))).is_some());
    assert_eq!(plan.step(at(1_500, &row(&[Working, Working]))), None, "answered at the card, or in the window: nothing asks");
    assert!(plan.step(at(2_000, &row(&[Working, Done]))).is_some());
    assert_eq!(plan.step(at(2_500, &row(&[Working, Working]))), None, "it went on to the next thing");
    assert!(plan.step(at(3_000, &row(&[Working, Done]))).is_some(), "and a finish after that is news again");
}

#[test]
fn the_pointer_on_the_plate_keeps_it_and_it_goes_a_moment_after_the_pointer_has_left() {
    let mut plan = Plan::default();
    assert_eq!(plan.step(at(0, &row(&[Working]))), None);
    let done = row(&[Done]);
    assert!(plan.step(at(1_000, &done)).is_some());
    assert!(plan.step(held(3_000, &done)).is_some());
    assert_eq!(plan.wake_in(3_000), None, "nothing is waited for while the hand keeps it");
    assert!(plan.step(held(30_000, &done)).is_some(), "it stays as long as the hand does");
    assert!(plan.step(at(31_000, &done)).is_some(), "the hand has gone: a moment more");
    assert_eq!(plan.wake_in(31_000), Some(AFTER_HAND));
    assert_eq!(plan.step(at(31_000 + AFTER_HAND - 1, &done)).map(|peek| peek.key), Some(key(1)));
    assert_eq!(plan.step(at(31_000 + AFTER_HAND, &done)), None);
}

#[test]
fn when_the_plate_changes_by_itself_is_what_the_host_waits_for() {
    let mut plan = Plan::default();
    assert_eq!(plan.wake_in(0), None, "nothing shows, nothing is waited for");
    assert_eq!(plan.step(at(0, &row(&[Working]))), None);
    assert!(plan.step(at(1_000, &row(&[Done]))).is_some());
    assert_eq!(plan.wake_in(1_000), Some(BRIEFLY));
    assert_eq!(plan.wake_in(3_000), Some(BRIEFLY - 2_000));
    assert_eq!(plan.wake_in(1_000 + BRIEFLY + 50), Some(0), "late is now");
}

#[test]
fn an_agent_seen_for_the_first_time_is_news_only_if_it_stood_so_a_moment() {
    let mut plan = Plan::default();
    let mut old = row(&[Done, Waiting]);
    old[0].for_secs = 600;
    old[1].for_secs = 3_600;
    assert_eq!(plan.step(at(0, &old)), None, "a window that opens finds what finished long ago and says nothing of it");
    let mut new = row(&[Done, Waiting, Done]);
    new[0].for_secs = 600;
    new[1].for_secs = 3_600;
    new[2].for_secs = FRESH;
    let peek = plan.step(at(1_000, &new)).expect("an agent that appears, finished ten seconds ago");
    assert_eq!(peek.key, key(3));
    let mut late = row(&[Done, Waiting, Done, Waiting]);
    late[3].for_secs = FRESH + 1;
    assert_eq!(plan.step(at(1_500, &late)).map(|peek| peek.key), Some(key(3)), "one that has stood so for eleven seconds is not news");
}

#[test]
fn an_agent_that_has_said_nothing_is_no_news() {
    let mut plan = Plan::default();
    assert_eq!(plan.step(at(0, &row(&[Working]))), None);
    assert_eq!(plan.step(at(1_000, &row(&[Idle]))), None);
    assert_eq!(plan.step(at(2_000, &row(&[Working]))), None);
}

#[test]
fn a_helper_that_finishes_is_no_news_and_a_helper_that_asks_is() {
    let mut plan = Plan::default();
    set_parent(&key(2), Some(key(1)));
    assert_eq!(plan.step(at(0, &row(&[Working, Working]))), None);
    assert_eq!(plan.step(at(1_000, &row(&[Working, Done]))), None, "a pane that another one began ends all the time");
    let ask = plan.step(at(2_000, &row(&[Working, Waiting]))).expect("but what it asks is for the person");
    assert_eq!((ask.key, ask.kind), (key(2), Kind::Asks));
}

#[test]
fn the_entry_of_a_computer_that_cannot_be_reached_and_the_runs_of_the_schedules_are_no_agent() {
    let mut plan = Plan::default();
    let mut gone = agent(super::UNREACHABLE, Waiting);
    gone.gone = Some(Gone { last_seen_secs: None, agents: 2, waiting: 1, why: None, stuck: false });
    let runs = agent(crate::runs_inbox::ENTRY, Done);
    let before = [agent(super::UNREACHABLE, Working), agent(crate::runs_inbox::ENTRY, Working)];
    assert_eq!(plan.step(at(0, &before)), None);
    assert_eq!(plan.step(at(1_000, &[gone, runs])), None);
}

#[test]
fn what_the_plate_says_of_one_finish_is_the_name_and_how_it_stands_where_and_for_how_long() {
    let done = agent(1, Done);
    let peek = Peek { key: key(1), kind: Kind::Done, count: 1, took: Some(252) };
    assert_eq!(words(&peek, &done), Words { first: "Claude Code".to_string(), second: "Done \u{b7} cursio \u{b7} 4m".to_string() });
    let quick = Peek { took: None, ..peek.clone() };
    assert_eq!(words(&quick, &done).second, "Done \u{b7} cursio", "no time is told that was not seen");
    let nowhere = Agent { place: None, ..done.clone() };
    assert_eq!(words(&peek, &nowhere).second, "Done \u{b7} 4m");
    let home = Agent { place: Some("~".to_string()), ..done.clone() };
    assert_eq!(words(&peek, &home).second, "Done \u{b7} Home \u{b7} 4m", "the home folder is Home, as everywhere on the rail");
    let seat = Agent { seat: Some("builder".to_string()), ..done };
    assert_eq!(words(&peek, &seat).first, "builder", "what the agent is for tells it from the others of its kind");
}

#[test]
fn what_the_plate_says_of_a_burst_is_how_many_and_who_was_last() {
    let done = agent(3, Done);
    let burst = Peek { key: key(3), kind: Kind::Done, count: 3, took: Some(30) };
    assert_eq!(words(&burst, &done), Words { first: "3 finished".to_string(), second: "Claude Code and 2 more".to_string() });
    let two = Peek { count: 2, ..burst };
    assert_eq!(words(&two, &done).second, "Claude Code and 1 more");
}

#[test]
fn what_the_plate_says_of_an_ask_or_a_failure_is_what_the_card_says() {
    let mut asks = agent(1, Waiting);
    asks.message = Some("Allow Bash(git push)?".to_string());
    let peek = Peek { key: key(1), kind: Kind::Asks, count: 1, took: None };
    assert_eq!(words(&peek, &asks), Words { first: "Claude Code".to_string(), second: "Needs you: Allow Bash(git push)?".to_string() });
    asks.message = None;
    assert_eq!(words(&peek, &asks).second, "Needs you");
    let mut failed = agent(1, Error);
    failed.message = Some("cargo test failed (exit 101)".to_string());
    let peek = Peek { kind: Kind::Failed, ..peek };
    assert_eq!(words(&peek, &failed).second, "Failed: cargo test failed (exit 101)");
}
