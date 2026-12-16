//! Where an agent says that it compacts the context by itself (`chat::Limit`), as a Thread keeps it with the reading and reads it against the usage: what it is said as, what it stands against,
//! and what takes it away. Logic only, no window.

use super::*;
use crate::chat::auto_compact::{Room, room};
use crate::chat::{ChatLog, Limit};

const WINDOW: u64 = 270_000;

fn at(tokens: u64) -> Event {
    Event::AutoCompact { limit: Some(Limit::Tokens { at: tokens, window: WINDOW }) }
}

fn none() -> Event {
    Event::AutoCompact { limit: None }
}

fn usage(used: u64, size: u64) -> Usage {
    Usage { used, size, cost: None }
}

fn report(used: u64, size: u64) -> Event {
    Event::Usage { used, size, cost: None }
}

fn hello(who: &str, session: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "~".into(), ready: true, session: Some(session.into()) }
}

/// What the agent says it can be set to: its model and how hard it thinks, each as it is now.
fn settings(model: &str, thought: &str) -> Event {
    let setting = |id: &str, category: &str, current: &str| Setting { id: id.into(), name: id.into(), category: category.into(), current: current.into(), choices: Vec::new(), note: String::new() };
    Event::Settings { items: vec![setting("model", "model", model), setting("effort", "thought_level", thought)] }
}

/// A Thread that was told `events`, in that order.
fn log_of(events: &[Event]) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event.clone());
    }
    log
}

#[test]
fn a_count_of_tokens_is_a_point_of_the_window_it_was_said_for_and_no_other() {
    let limit = Limit::Tokens { at: 237_000, window: WINDOW };
    assert_eq!(limit.tokens(WINDOW), Some(237_000));
    assert_eq!(limit.tokens(1_000_000), None, "the number was said for another window");
    assert_eq!(limit.tokens(0), None, "no window is said");
    for (at, window) in [(0, WINDOW), (WINDOW, WINDOW), (WINDOW + 1, WINDOW)] {
        assert_eq!(Limit::Tokens { at, window }.tokens(window), None, "{at} of {window} is not a point inside the window");
    }
}

#[test]
fn a_share_is_a_point_of_whatever_window_is_said_and_none_of_no_window() {
    let share = Limit::Share { per_mille: 835 };
    assert_eq!(share.tokens(200_000), Some(167_000));
    assert_eq!(share.tokens(1_000_000), Some(835_000));
    assert_eq!(share.tokens(0), None, "a share has nothing to be a share of where no window is said");
    for per_mille in [0, 1000, 1500] {
        assert_eq!(Limit::Share { per_mille }.tokens(200_000), None, "{per_mille} per thousand is nothing, or all of the window, or more");
    }
    assert_eq!(Limit::Share { per_mille: 1 }.tokens(500), None, "a share that rounds to no tokens is none");
}

#[test]
fn the_room_is_said_only_for_a_count_that_was_said_and_never_for_one_that_is_past_the_point() {
    assert_eq!(room(&usage(125_000, WINDOW), 237_000), Room::Left(112_000));
    assert_eq!(room(&usage(236_999, WINDOW), 237_000), Room::Left(1));
    assert_eq!(room(&usage(237_000, WINDOW), 237_000), Room::Past, "at the point there is no room");
    assert_eq!(room(&usage(260_000, WINDOW), 237_000), Room::Past, "past the point there is none either");
    assert_eq!(room(&usage(0, WINDOW), 237_000), Room::Unknown, "a count of nothing is no count (`Usage::counted`), and the whole of the point is not the room of a context that was not counted");
}

#[test]
fn a_point_that_was_said_stands_until_what_it_was_said_under_goes() {
    let mut readout = Readout::default();
    assert_eq!(readout.limit(), None, "before the agent says anything there is none");
    assert!(readout.watch(&at(237_000)));
    assert_eq!(readout.limit(), Some(Limit::Tokens { at: 237_000, window: WINDOW }));
    assert!(!readout.watch(&at(237_000)), "the same again is no news");
    assert!(readout.watch(&at(200_000)), "a point that moved is news");
    assert_eq!(readout.limit(), Some(Limit::Tokens { at: 200_000, window: WINDOW }), "and it is the new one that stands");
    assert!(readout.watch(&none()), "the agent says that there is none: it is off, or what it said could not be read");
    assert_eq!(readout.limit(), None);
    assert!(!readout.watch(&none()), "and saying so again changes nothing");
}

#[test]
fn another_session_a_clear_a_reset_and_another_agent_take_the_point_away() {
    let held = || {
        let mut readout = Readout::default();
        readout.watch(&hello("Claude Code", "one"));
        readout.watch(&report(30_000, WINDOW));
        readout.watch(&at(237_000));
        assert!(readout.limit().is_some());
        readout
    };
    let mut same = held();
    same.watch(&hello("Claude Code", "one"));
    assert!(same.limit().is_some(), "the same session told again is the same");

    let mut other_session = held();
    other_session.watch(&hello("Claude Code", "two"));
    assert_eq!(other_session.limit(), None, "another session is another context");

    let mut other_agent = held();
    other_agent.watch(&hello("Codex", "one"));
    assert_eq!(other_agent.limit(), None, "the agent that comes up in its place has said none");

    for word in ["/clear", "/new", "/reset"] {
        let mut cleared = held();
        cleared.watch(&Event::User { text: word.into(), queued: false, files: Vec::new() });
        assert_eq!(cleared.limit(), None, "{word} begins the conversation again");
    }

    let mut reset = held();
    reset.watch(&Event::Reset);
    assert_eq!(reset.limit(), None, "a Thread that is told again from its start has none until it is told it again");
}

#[test]
fn a_change_of_model_takes_the_point_away_and_a_change_of_how_hard_it_thinks_does_not() {
    let mut readout = Readout::default();
    readout.watch(&settings("sonnet", "low"));
    readout.watch(&at(237_000));
    readout.watch(&settings("sonnet", "high"));
    assert!(readout.limit().is_some(), "how hard the model thinks is not the window: {:?}", readout.limit());
    readout.watch(&settings("opus", "high"));
    assert_eq!(readout.limit(), None, "the point of one model is not another's");
    readout.watch(&at(150_000));
    readout.watch(&settings("opus", "high"));
    assert!(readout.limit().is_some(), "the same settings told again are the same");
}

#[test]
fn what_a_window_that_comes_later_is_told_is_the_point_that_stands_and_it_reads_it_alike() {
    let events = [hello("Claude Code", "one"), settings("sonnet", "low"), report(30_000, WINDOW), at(237_000)];
    let mut readout = Readout::default();
    for event in &events {
        readout.watch(event);
    }
    let told = readout.told_limit().expect("the point stands");
    let mut later = Readout::default();
    for event in [&events[0], &events[1], &events[2], &told] {
        later.watch(event);
    }
    assert_eq!(later.limit(), readout.limit());
    later.watch(&settings("opus", "low"));
    assert_eq!(later.limit(), None, "and goes as it goes in the window that was there");
    assert_eq!(Readout::default().told_limit(), None, "nothing is told of what was not said");
}

#[test]
fn the_thread_reads_the_point_against_the_window_it_has_and_against_no_other() {
    let mut log = log_of(&[hello("Claude Code", "one"), settings("sonnet", "low"), at(237_000)]);
    assert_eq!(log.compacts_at(), None, "no usage is said yet: the window is not known, and the number is not read against a guess");
    log.apply(report(30_000, WINDOW));
    assert_eq!(log.compacts_at(), Some(237_000));
    log.apply(report(0, WINDOW));
    assert_eq!(log.compacts_at(), Some(237_000), "a request that begins and is not counted yet does not take the point away");
    log.apply(report(31_000, 1_000_000));
    assert_eq!(log.compacts_at(), Some(237_000), "a window that another report says is held until a second says it (`hold`)");
    log.apply(report(31_500, 1_000_000));
    assert_eq!(log.compacts_at(), None, "once the window is another one, the number said for the first is no point of it");
}

#[test]
fn a_share_is_read_against_the_window_of_the_moment_and_follows_it() {
    let mut log = log_of(&[hello("agent", "one"), Event::AutoCompact { limit: Some(Limit::Share { per_mille: 800 }) }]);
    assert_eq!(log.compacts_at(), None, "no denominator");
    log.apply(report(10_000, 200_000));
    assert_eq!(log.compacts_at(), Some(160_000));
    log.apply(report(20_000, 1_000_000));
    log.apply(report(25_000, 1_000_000));
    assert_eq!(log.compacts_at(), Some(800_000), "a share goes with the window");
}
