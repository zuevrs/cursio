//! How long a Thread waits for an agent to answer `initialize` on a computer that is busy. The usual wait is 30 s (`START_WITHIN`); on a computer whose load is more than one and a half
//! for each core a start is the machine's work before it is the agent's (a Node program that needs 0.3 s of processor time took 11 s of the clock at a load of 36 to 70, and a Thread
//! that gave up at 30 s ended five starts in eleven), so the wait grows with the load: the options carry a factor (`Options::start_factor`, from `computer_load::start_factor`) that the
//! wait is multiplied by. The engine never reads the load: the factor is in the options, and the clock is the engine's own, stepped by `Talk::later`, so nothing here waits.

use super::*;
use crate::acp::computer_load::{MOST_START_FACTOR, start_factor};

/// A Thread begun with `options` (a program on the disk that no card knows, so its wait is the usual one) whose agent answers `initialize` `secs` seconds in, if the Thread has not given
/// up on it by then. The clock moves a second at a time, as the program's own ticking moves it while a start is counted, and the answer comes at the first tick that is not before `secs`.
fn answered_at(options: Options, secs: u64) -> Talk {
    let mut talk = Talk::new(options);
    talk.ev(Ev::Start);
    while talk.exit.is_none() && talk.now < Duration::from_secs(secs) {
        talk.later(Duration::from_secs(1));
        talk.ev(Ev::Tick);
    }
    if talk.exit.is_none() {
        talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
            "protocolVersion": 1,
            "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
            "agentCapabilities": {},
            "authMethods": [],
        }}));
    }
    talk
}

#[test]
fn an_answer_at_70_seconds_is_taken_with_a_factor_of_3_and_is_too_late_with_a_factor_of_1() {
    let busy = answered_at(Options { start_factor: 3, ..options(true) }, 70);
    assert_eq!(busy.exit, None, "the start was still waited for at 70 s: {}", busy.plain());
    assert_eq!(busy.sent_methods(), ["initialize", "session/new"], "the answer was heard, and the session was asked for");
    // The terminal's own note that a start is going on past 30 s is for a card or a launcher that makes the wait longer; the load adds no words of its own to it.
    assert!(!busy.plain().contains("still starting"), "{}", busy.plain());

    let usual = answered_at(Options { start_factor: 1, ..options(true) }, 70);
    assert_eq!(usual.exit, Some(1), "an agent that says nothing for 30 s is given up on: {}", usual.plain());
    assert_eq!(usual.sent_methods(), ["initialize"], "it was given up on before it answered");
}

#[test]
fn the_wait_is_the_usual_30_seconds_times_the_factor_and_no_more() {
    for factor in [2, 3, 4] {
        let wait = 30 * u64::from(factor);
        let in_time = answered_at(Options { start_factor: factor, ..options(true) }, wait - 2);
        assert_eq!(in_time.exit, None, "factor {factor}: an answer at {} s is in time", wait - 2);
        assert_eq!(in_time.sent_methods(), ["initialize", "session/new"], "factor {factor}");
        let late = answered_at(Options { start_factor: factor, ..options(true) }, wait + 2);
        assert_eq!(late.exit, Some(1), "factor {factor}: an answer at {} s is not: {}", wait + 2, late.plain());
    }
}

#[test]
fn options_that_nothing_set_keep_the_30_seconds_that_a_program_on_the_disk_always_had() {
    assert_eq!(options(true).start_factor, 1, "the default of the options is the usual wait, so no test, replay or recording depends on a machine");
    let early = answered_at(options(true), 29);
    assert_eq!(early.exit, None, "{}", early.plain());
    assert_eq!(early.sent_methods(), ["initialize", "session/new"]);
    let late = answered_at(options(true), 31);
    assert_eq!(late.exit, Some(1), "{}", late.plain());
}

#[test]
fn a_factor_that_is_out_of_range_is_held_between_one_and_the_most() {
    // No factor is no wait at all: a start with none would end in the first tick.
    let none = answered_at(Options { start_factor: 0, ..options(true) }, 29);
    assert_eq!(none.exit, None, "{}", none.plain());
    assert_eq!(answered_at(Options { start_factor: 0, ..options(true) }, 31).exit, Some(1));
    // And a huge one is the most, so that an agent that never answers is still given up on.
    let wait = 30 * u64::from(MOST_START_FACTOR);
    assert_eq!(answered_at(Options { start_factor: 1000, ..options(true) }, wait - 2).exit, None);
    assert_eq!(answered_at(Options { start_factor: 1000, ..options(true) }, wait + 2).exit, Some(1));
}

#[test]
fn the_factor_is_the_load_for_each_core_rounded_up_and_held_at_four() {
    // (load, cores, factor)
    let rows = [
        (0.0, 10, 1),
        (4.7, 10, 1),
        // Exactly one and a half for each core is the edge of an ordinary day, as the line that says the Mac is busy has it.
        (15.0, 10, 1),
        (15.1, 10, 2),
        (20.0, 10, 2),
        (20.1, 10, 3),
        (30.0, 10, 3),
        (30.1, 10, 4),
        (90.0, 10, 4),
        (1.0e9, 10, 4),
        (7.0, 2, 4),
        (3.1, 2, 2),
    ];
    for (load, cores, factor) in rows {
        assert_eq!(start_factor(load, cores), factor, "load {load} on {cores} cores");
    }
    // A load that is not a number and no cores are a machine that said nothing: the usual wait.
    for (load, cores) in [(f64::NAN, 10), (f64::INFINITY, 10), (f64::NEG_INFINITY, 10), (-3.0, 10), (40.0, 0)] {
        assert_eq!(start_factor(load, cores), 1, "load {load} on {cores} cores");
    }
}
