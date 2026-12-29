//! Keys that are held for a busy pane (`cursio keys --when idle`, `Server::held_inputs`) are pressed when the pane is idle again, as the words that are held for it are typed. They are
//! found by the thread of the pane that is told the agent is done, which has the pane's lock in hand, and pressing them asked for that lock a second time: a thread that asks for the lock
//! that it holds does not come back (the lock is not one that a thread can take twice), the pane is held for ever, and so is what a window and every verb want of it.
//!
//! The panes are the server's test panes (no program, no terminal).

use super::*;

/// An agent that holds keys for another, and the agent that is busy (a pane's number is the key of stores that every test of the binary shares, so these are unusual).
const SENDER: u32 = 4310;
const BUSY: u32 = 4311;

#[test]
fn keys_held_for_a_busy_pane_are_pressed_when_it_is_idle_and_the_thread_that_finds_them_comes_back() {
    let server = Server::new_test_server();
    let _sender = server.add_test_pane(SENDER, None, "claude", None);
    let busy = server.add_test_pane(BUSY, None, "codex", None);
    server.say_test_pane(BUSY, AgentState::Working, Some("codex"), None);
    let held = HeldInput::Keys { keys: vec!["enter".to_string()] };
    assert_eq!(server.gate_input(BUSY, Some(SENDER), true, false, held, Instant::now()), InputDecision::HoldUntilIdle);
    assert!(busy.try_recv().is_err(), "nothing is pressed while the pane is busy");

    // The agent is done: what the thread of the pane does with the word, with the pane's lock in hand, includes pressing what waited.
    let (done, came_back) = mpsc::channel();
    let thread_of_the_pane = server.clone();
    std::thread::spawn(move || {
        thread_of_the_pane.say_test_pane(BUSY, AgentState::Done, Some("codex"), None);
        let _ = done.send(());
    });
    assert!(
        came_back.recv_timeout(crate::testkit::slack_for(Duration::from_secs(10))).is_ok(),
        "the thread of the pane asked for the lock that it holds, to press the keys that waited, and has not come back"
    );
    assert_eq!(busy.recv_timeout(crate::testkit::slack_for(Duration::from_secs(5))), Ok(b"\r".to_vec()), "the key that waited is pressed");
    assert!(server.pane(BUSY).is_some_and(|pane| lock(&pane.inner).exited.is_none()), "and the pane is there to be locked by whoever wants it");
    assert!(lock(&server.held_inputs).get(&BUSY).is_none_or(|queue| queue.is_empty()), "none is left waiting");
}
