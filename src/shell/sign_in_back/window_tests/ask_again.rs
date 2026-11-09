//! The card that is asked again over the agents of a test runs no program and starts no thread (b336).
//!
//! `a_sign_in_comes_back_once_and_two_that_end_come_back_as_one_card` failed once in a group of 512 tests, and in the logs of two rounds
//! before it, with "Detected activity on thread None ... Your test is not deterministic". The card that is showing when a sign-in ends is
//! asked again (`WelcomeView::ask_again`), the look at the programs started threads of its own, and the one that ended last told the card
//! "done" from there: that woke a task of the test's window from another thread, which GPUI's test scheduler refuses (it keeps the
//! refusal and ends the test with it). Whether a run was caught depended on which came first, the window's own look at what the card
//! had asked or the thread's answer, and that is the machine's load. Here the order is made: the stand-in of the agent takes a while to
//! answer, so that the window has long parked on the card when the answer would come.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use std::time::{Duration, Instant};

/// A program for `agent` that notes in `ran` that it was run and then takes its time to say its version: what a card that asks the
/// programs would start. (It is a stand-in of the test's own: no agent of this Mac is run.)
#[cfg(unix)]
fn slow_agent(agent: Agent, dir: &std::path::Path) -> Row {
    let ran = dir.join("ran");
    let program =
        crate::testkit::stage::executable(&dir.join("agent"), format!("#!/bin/sh\necho run >> '{}'\nsleep 0.3\necho 1.0\n", ran.display()));
    Row { program: Some(program), ..signed_out(agent) }
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_card_that_is_asked_again_runs_no_program_and_no_thread_of_it_tells_the_window(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join(format!("cursio-sign-in-asked-again-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let o = opened(cx);
    // The agents of the card that opens next: Codex has a program that is slow to answer.
    crate::welcome_ui::stand_in_agents(vec![slow_agent(Agent::Codex, &dir), signed_out(Agent::Claude)]);
    open_card(cx, &o);
    let (_, terminal) = press_sign_in(cx, &o, Agent::Codex);
    // The person opened the card again while the sign-in went on, and the sign-in ends: the card that is showing is asked again.
    open_card(cx, &o);
    in_front(cx, &terminal, "zsh");
    in_front(cx, &terminal, "codex");
    in_front(cx, &terminal, "zsh");
    assert_eq!(waited_for(cx, &o), 0, "the sign-in is over");
    assert!(card(cx, &o).is_some(), "and its card is showing");

    // The window has parked on the card by now. A look that has threads would be running the program, and telling the card what it said
    // from a thread of its own when it has answered: the wait lets it, and the scheduler of the test says what it thinks of that.
    let began = Instant::now();
    while !dir.join("ran").exists() && began.elapsed() < Duration::from_millis(1200) {
        std::thread::sleep(Duration::from_millis(50));
    }
    if dir.join("ran").exists() {
        std::thread::sleep(Duration::from_millis(800));
    }
    cx.run_until_parked();
    assert!(!dir.join("ran").exists(), "a card of a test runs no program of an agent, not even a stand-in");
    // And the look ended all the same: a card that asked again says how the agents stand, not that it is still looking.
    assert!(!said(cx, &o).contains("looking"), "{}", said(cx, &o));
    let _ = std::fs::remove_dir_all(&dir);
}
