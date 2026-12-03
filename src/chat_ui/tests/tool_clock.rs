//! The clock of a tool row (fix182 t4, b719): the time that a person takes to say yes to a call is no part of what the call took. A command
//! that ran for one second after the person had been away for half a minute said `30s` in its row, as the clock began when the tool was first
//! seen at work and the card that asks for the yes stands while it is. The tests give the clock the time they want it to read, so none of
//! them waits.

use super::*;
use std::time::{Duration, Instant};

fn call(state: ToolState) -> Item {
    tool("1", "Run `sleep 1`", "execute", state)
}

/// The card that asks to run the call `id`, not answered, or answered with a yes.
fn asked(id: &str, answered: bool) -> Item {
    Item::Ask(Box::new(Ask {
        id: 7,
        what: AskKind::Permission,
        title: "Run `sleep 1`?".into(),
        details: Vec::new(),
        offers: vec!["Allow".into()],
        shape: chat::Shape { call: Some(id.into()), ..Default::default() },
        answer: answered.then(|| chat::Answer { label: Some("Allowed".into()), ok: true }),
    }))
}

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

#[test]
fn the_wait_for_a_yes_is_no_part_of_what_a_call_took() {
    let start = Instant::now();
    let mut took = HashMap::new();
    // The call begins and the agent asks at once; the person is away for half a minute.
    note_times_at(&mut took, &[user("go"), call(ToolState::Running), asked("1", false)], 1, start);
    assert_eq!(took[&1].at_work(start + secs(30)), Duration::ZERO, "while the card waits for a yes the call is not at work");
    // The person allows it, which is a change of the card only; it runs for two seconds and ends.
    note_times_at(&mut took, &[user("go"), call(ToolState::Running), asked("1", true)], 2, start + secs(30));
    assert_eq!(took[&1].at_work(start + secs(31)), secs(1), "the clock goes on from where it stood");
    note_times_at(&mut took, &[user("go"), call(ToolState::Done), asked("1", true)], 1, start + secs(32));
    assert_eq!(took[&1].took, Some(secs(2)), "what it took is what it ran, not what the person took to answer");
}

#[test]
fn a_card_that_comes_after_the_call_stops_the_clock_from_there() {
    let start = Instant::now();
    let mut took = HashMap::new();
    note_times_at(&mut took, &[user("go"), call(ToolState::Running)], 1, start);
    // It has run for three seconds when the agent asks (the card is a new item, the call is not looked at again but by its place).
    note_times_at(&mut took, &[user("go"), call(ToolState::Running), asked("1", false)], 2, start + secs(3));
    assert_eq!(took[&1].at_work(start + secs(60)), secs(3), "what ran before the card is kept and the wait is left out");
    note_times_at(&mut took, &[user("go"), call(ToolState::Running), asked("1", true)], 2, start + secs(60));
    note_times_at(&mut took, &[user("go"), call(ToolState::Done), asked("1", true)], 1, start + secs(64));
    assert_eq!(took[&1].took, Some(secs(7)));
}

#[test]
fn a_call_that_is_not_asked_took_what_the_clock_says() {
    let start = Instant::now();
    let mut took = HashMap::new();
    note_times_at(&mut took, &[user("go"), call(ToolState::Running)], 1, start);
    note_times_at(&mut took, &[user("go"), call(ToolState::Done)], 1, start + secs(7));
    assert_eq!(took[&1].took, Some(secs(7)));
}

#[test]
fn a_call_that_is_stopped_while_it_is_asked_took_none_of_the_wait() {
    let start = Instant::now();
    let mut took = HashMap::new();
    note_times_at(&mut took, &[user("go"), call(ToolState::Running), asked("1", false)], 1, start);
    // The person pressed Stop: the call is stopped and the card is not answered.
    note_times_at(&mut took, &[user("go"), call(ToolState::Stopped), asked("1", false)], 1, start + secs(20));
    assert_eq!(took[&1].took, Some(Duration::ZERO));
}

#[test]
fn the_waits_of_a_call_are_added_and_the_one_that_goes_on_is_counted_to_the_moment() {
    let start = Instant::now();
    let seen = Took { waited: secs(5), asking: Some(start + secs(10)), ..Took::begun(1, start, false) };
    assert_eq!(seen.at_work(start + secs(12)), secs(5), "twelve seconds, less five that were waited and the two that are being waited");
    assert_eq!(seen.at_work(start), Duration::ZERO, "a moment before the call began is no time");
    assert_eq!(Took::begun(1, start, true).at_work(start + secs(9)), Duration::ZERO, "a call that is asked at its first sight has not run");
}

#[test]
fn a_thread_that_asks_for_nothing_keeps_no_waits() {
    let start = Instant::now();
    let mut took = HashMap::new();
    let items = [user("go"), call(ToolState::Running), tool("2", "Read a.rs", "read", ToolState::Running)];
    note_times_at(&mut took, &items, 1, start);
    note_times_at(&mut took, &items, 3, start + secs(5));
    assert!(took.values().all(|seen| seen.asking.is_none() && seen.waited == Duration::ZERO));
}

#[test]
fn a_card_that_is_about_another_call_does_not_stop_this_ones_clock() {
    let start = Instant::now();
    let mut took = HashMap::new();
    let items = [user("go"), call(ToolState::Running), tool("2", "Run `ls`", "execute", ToolState::Running), asked("2", false)];
    note_times_at(&mut took, &items, 1, start);
    assert!(took[&1].asking.is_none(), "the first call is not the one that is asked");
    assert!(took[&2].asking.is_some(), "the second is");
    assert_eq!(took[&1].at_work(start + secs(10)), secs(10));
}
