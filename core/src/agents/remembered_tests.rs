//! A pane that is being started never waits for the ask of a slow shell once there is an answer to give (`Remembered`, `codex_has_no_daemon`). The ask here is a stand-in that answers when the
//! test lets it, so that what is waited for, and what is not, is told by the test and by no clock.

use super::remembered::Remembered;
use crate::testkit::{slack_below, slack_for};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::time::{Duration, Instant};

/// The answer is as good as new for an hour, or is old at once.
const KEPT: Duration = Duration::from_secs(3600);
const OLD: Duration = Duration::ZERO;
/// The most that a caller waits for a first answer.
const WAIT: Duration = Duration::from_secs(30);

/// A stand-in for the slow ask: it counts how often it was asked, and does not answer until the test lets it.
struct Gate {
    asked: AtomicUsize,
    open: AtomicBool,
    yes: AtomicBool,
}

impl Gate {
    const fn shut() -> Gate {
        Gate { asked: AtomicUsize::new(0), open: AtomicBool::new(false), yes: AtomicBool::new(false) }
    }

    fn answer(&self) -> bool {
        self.asked.fetch_add(1, SeqCst);
        let gives_up = Instant::now() + slack_for(Duration::from_secs(30));
        while !self.open.load(SeqCst) && Instant::now() < gives_up {
            std::thread::sleep(Duration::from_millis(5));
        }
        self.yes.load(SeqCst)
    }

    fn asked(&self) -> usize {
        self.asked.load(SeqCst)
    }
}

/// Waits until `done` is true, for as long as a slow computer needs.
fn until(done: impl Fn() -> bool) {
    let began = Instant::now();
    let deadline = slack_for(Duration::from_secs(20));
    while !done() {
        assert!(began.elapsed() < deadline, "it did not come");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_first_answer_is_waited_for_by_everyone_who_needs_it_and_is_asked_for_once() {
    static GATE: Gate = Gate::shut();
    static MEMORY: Remembered = Remembered::new();
    fn ask() -> bool {
        GATE.answer()
    }
    GATE.yes.store(true, SeqCst);
    let callers: Vec<_> = (0..3).map(|_| std::thread::spawn(|| MEMORY.get(KEPT, WAIT, ask))).collect();
    until(|| GATE.asked() == 1);
    // While the ask is out there is nothing to give, so none of them is done.
    std::thread::sleep(Duration::from_millis(100));
    assert!(callers.iter().all(|caller| !caller.is_finished()), "they wait for the first answer");
    GATE.open.store(true, SeqCst);
    for caller in callers {
        assert!(caller.join().unwrap(), "each is given the answer that was found");
    }
    assert_eq!(GATE.asked(), 1, "one ask for the three who wanted it");
    // And an answer that is still good is given with no ask at all.
    assert!(MEMORY.get(KEPT, WAIT, ask));
    assert_eq!(GATE.asked(), 1);
}

#[test]
fn an_old_answer_is_given_at_once_while_the_next_is_asked_for_by_a_thread_of_its_own() {
    static GATE: Gate = Gate::shut();
    static MEMORY: Remembered = Remembered::new();
    fn ask() -> bool {
        GATE.answer()
    }
    GATE.yes.store(true, SeqCst);
    GATE.open.store(true, SeqCst);
    assert!(MEMORY.get(OLD, WAIT, ask), "the first answer is waited for");
    // The shell is slow now and would say no: the answer that is old is given at once, with the ask still out.
    GATE.open.store(false, SeqCst);
    GATE.yes.store(false, SeqCst);
    assert!(MEMORY.get(OLD, WAIT, ask), "the old answer is given and the ask is not waited for");
    until(|| GATE.asked() == 2);
    // Whoever comes meanwhile is given the old answer too, and no third ask is begun while one is out.
    assert!(MEMORY.get(OLD, WAIT, ask));
    assert_eq!(GATE.asked(), 2);
    // When the ask ends, its answer is the last one.
    GATE.open.store(true, SeqCst);
    until(|| !MEMORY.get(OLD, WAIT, ask));
}

#[test]
fn an_ask_that_fell_leaves_no_answer_and_nobody_waits_the_whole_time_for_it() {
    static ASKED: AtomicUsize = AtomicUsize::new(0);
    static MEMORY: Remembered = Remembered::new();
    fn ask() -> bool {
        ASKED.fetch_add(1, SeqCst);
        panic!("the stand-in fell");
    }
    let began = Instant::now();
    assert!(!MEMORY.get(KEPT, WAIT, ask), "with nothing known the answer is no");
    assert!(began.elapsed() < slack_below(Duration::from_secs(20), WAIT), "it was told that the ask was over");
    // Nothing was remembered of the fall: the next that wants an answer asks again.
    assert!(!MEMORY.get(KEPT, WAIT, ask));
    assert_eq!(ASKED.load(SeqCst), 2);
}

#[test]
fn a_probe_finishing_after_a_shell_switch_cannot_supply_the_new_programs_flag() {
    use super::copies::say;
    use std::path::Path;
    static MEMORY: Remembered = Remembered::new();
    static GATE: Gate = Gate::shut();
    let first = say(&[("codex", Path::new("/first/bin/codex"))]);
    GATE.yes.store(true, SeqCst);
    assert!(!MEMORY.get(KEPT, OLD, || GATE.answer()));
    until(|| GATE.asked() == 1);
    drop(first);
    let _next = say(&[("codex", Path::new("/next/bin/codex"))]);
    assert!(!MEMORY.get(KEPT, OLD, || false));
    GATE.open.store(true, SeqCst);
    static RETRIES: AtomicUsize = AtomicUsize::new(0);
    until(|| {
        let answer = MEMORY.get(KEPT, OLD, || {
            RETRIES.fetch_add(1, SeqCst);
            false
        });
        assert!(!answer);
        RETRIES.load(SeqCst) == 1
    });
    assert!(!MEMORY.get(KEPT, WAIT, || true));
    assert_eq!(RETRIES.load(SeqCst), 1);
    let _another = say(&[("codex", Path::new("/third/bin/codex"))]);
    assert!(MEMORY.get(KEPT, WAIT, || true));
    assert!(MEMORY.get(KEPT, WAIT, || false));
}
