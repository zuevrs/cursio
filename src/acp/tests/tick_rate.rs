//! How often the program ticks the engine (`engine::ticks`): quickly while the engine counts something, once for each beat while the Thread waits for
//! its person, and told only when that changes. Every other test that ticks an engine at rest also holds it to telling nothing but the beat.

use super::*;
use crate::acp::engine::CHANGE_WITHIN;
use crate::acp::engine::ticks::{Pacer, Rate, keep_ticking};
#[cfg(unix)]
use crate::acp::engine::ticks::keep_looking;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

fn say(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: Vec::new() });
}

/// The turn that was last begun ends, with the agent's word.
fn ends_turn(talk: &mut Talk) {
    let id = last_prompt(talk);
    talk.update(said("hello"));
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
}

/// A Thread that is up and has had one turn: nothing at work, nothing queued, nothing that the clock ends.
fn waiting_thread() -> Talk {
    let mut talk = Talk::new(chatty());
    talk.up();
    say(&mut talk, "hi");
    ends_turn(&mut talk);
    talk
}

#[test]
fn a_thread_that_waits_for_its_person_is_ticked_once_for_each_beat_and_one_at_work_quickly() {
    for interactive in [true, false] {
        assert!(Rate::Resting.every(interactive) > Rate::Quick.every(interactive), "interactive {interactive}");
        assert!(Rate::Resting.every(interactive) <= Duration::from_secs(1), "a window that comes later hears a beat each second");
    }
    let mut starting = Talk::new(chatty());
    starting.ev(Ev::Start);
    assert_eq!(starting.engine.tick_rate(), Rate::Quick, "the program is starting, and its answers are waited for");
    let mut talk = Talk::new(chatty());
    talk.up();
    assert_eq!(talk.engine.tick_rate(), Rate::Resting, "up, and nothing asked of it");
    say(&mut talk, "hi");
    assert_eq!(talk.engine.tick_rate(), Rate::Quick, "a turn is at work");
    ends_turn(&mut talk);
    assert_eq!(talk.engine.tick_rate(), Rate::Resting, "and it is over");
}

#[test]
fn a_tick_of_a_thread_at_rest_tells_nothing_but_the_beat_and_each_beat_comes() {
    let mut talk = waiting_thread();
    talk.heard();
    for _ in 0..3 {
        talk.later(Duration::from_secs(1));
        talk.ev(Ev::Tick);
        assert_eq!(talk.heard(), [chat::Event::Beat]);
    }
    assert_eq!(talk.engine.tick_rate(), Rate::Resting);
}

#[test]
fn a_change_that_the_agent_has_not_answered_keeps_the_quick_rate_until_it_is_taken_back() {
    let mut talk = Talk::new(chatty());
    talk.up_saying(json!({
        "modes": {"currentModeId": "ask", "availableModes": [{"id": "ask", "name": "Ask"}, {"id": "code", "name": "Code"}]},
    }));
    talk.heard();
    assert_eq!(talk.engine.tick_rate(), Rate::Resting);
    talk.says(chat::Input::Set { id: "mode".into(), value: "code".into() });
    assert_eq!(talk.engine.tick_rate(), Rate::Quick, "the answer is waited for, and its time is counted");
    talk.later(CHANGE_WITHIN + Duration::from_secs(1));
    talk.ev(Ev::Tick);
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. })), "taken back, in the words of a refused one: {told:?}");
    assert_eq!(talk.engine.tick_rate(), Rate::Resting, "taken back: nothing more is counted for it");
}

#[test]
fn the_pacer_says_the_rate_when_it_changes_and_not_before() {
    let (tell, told) = mpsc::channel();
    let (tell_looker, told_looker) = mpsc::channel();
    let mut pacer = Pacer::new(vec![tell, tell_looker]);
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    pacer.follow(&talk.engine);
    assert!(told.try_recv().is_err(), "the thread begins quick, and the engine, starting, is quick");
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "fake"}, "agentCapabilities": {}, "authMethods": []}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    pacer.follow(&talk.engine);
    pacer.follow(&talk.engine);
    assert_eq!(told.try_recv(), Ok(Rate::Resting));
    assert!(told.try_recv().is_err(), "once for the change");
    say(&mut talk, "hi");
    pacer.follow(&talk.engine);
    assert_eq!(told.try_recv(), Ok(Rate::Quick));
    ends_turn(&mut talk);
    pacer.follow(&talk.engine);
    assert_eq!(told.try_recv(), Ok(Rate::Resting));
    let heard_by_looker: Vec<Rate> = told_looker.try_iter().collect();
    assert_eq!(heard_by_looker, [Rate::Resting, Rate::Quick, Rate::Resting], "the thread that looks at the commands is told what the one that ticks is");
}

/// A look that tells a channel each time it is made, for a test to wait on it without a clock of its own.
#[cfg(unix)]
fn look_that_counts() -> (impl Fn() + Send + 'static, mpsc::Receiver<()>) {
    let (made, looks) = mpsc::channel();
    (move || { let _ = made.send(()); }, looks)
}

#[test]
#[cfg(unix)]
fn the_commands_are_looked_at_once_as_the_thread_begins_to_wait_and_not_again_while_it_waits() {
    let (look, looks) = look_that_counts();
    let (rates, told) = mpsc::channel();
    // A wait of a year: nothing is looked at by the clock here, only when the engine says that the Thread waits for its person.
    let thread = std::thread::spawn(move || keep_looking(&told, Duration::from_secs(365 * 24 * 3600), look));
    rates.send(Rate::Resting).unwrap();
    looks.recv_timeout(crate::testkit::slack_for(Duration::from_secs(10))).expect("one look as the Thread begins to wait");
    // The engine's loop is over, and so is the thread: what it did is all it did.
    drop(rates);
    thread.join().unwrap();
    assert!(looks.try_recv().is_err(), "none while it waits");
}

#[test]
#[cfg(unix)]
fn the_commands_are_looked_at_by_the_clock_while_the_thread_counts_time_again_after_a_rest() {
    let (look, looks) = look_that_counts();
    let (rates, told) = mpsc::channel();
    let thread = std::thread::spawn(move || keep_looking(&told, Duration::from_millis(1), look));
    let patience = crate::testkit::slack_for(Duration::from_secs(10));
    for _ in 0..3 {
        looks.recv_timeout(patience).expect("a look for each time of the clock");
    }
    rates.send(Rate::Resting).unwrap();
    rates.send(Rate::Quick).unwrap();
    for _ in 0..3 {
        looks.recv_timeout(patience).expect("and again when the Thread counts time again");
    }
    drop(rates);
    thread.join().unwrap();
}

/// The next change of width that the ticker told, past the ticks that come between.
fn next_width(heard: &mpsc::Receiver<Ev>) -> usize {
    loop {
        match heard.recv() {
            Ok(Ev::Resize(width)) => return width,
            Ok(Ev::Tick) => {}
            other => panic!("a tick or a width, not {other:?}"),
        }
    }
}

#[test]
fn the_ticker_tells_a_change_of_width_when_the_rate_changes_and_ends_with_the_engine() {
    let width = AtomicUsize::new(80);
    let reads = AtomicUsize::new(0);
    let (to, heard) = mpsc::channel();
    let (rates, told) = mpsc::channel();
    let (reads_of, width_of, to_ref) = (&reads, &width, &to);
    std::thread::scope(|scope| {
        scope.spawn(move || {
            keep_ticking(to_ref, &told, true, || {
                reads_of.fetch_add(1, Ordering::SeqCst);
                width_of.load(Ordering::SeqCst)
            })
        });
        // The ticker has the width that the terminal began with before the terminal changes.
        while reads.load(Ordering::SeqCst) == 0 {
            std::thread::yield_now();
        }
        width.store(100, Ordering::SeqCst);
        rates.send(Rate::Resting).unwrap();
        assert_eq!(next_width(&heard), 100);
        width.store(60, Ordering::SeqCst);
        rates.send(Rate::Quick).unwrap();
        assert_eq!(next_width(&heard), 60);
        // Nobody to tell the rate any more: the engine's loop is over, and so is the ticker (the scope waits for it).
        drop(rates);
    });
}
