//! The presses of a Stop (`Server::interrupt`: the road of `cursio agent stop` and of `interrupt` on `agent_prompt`). OpenCode only arms on its
//! first Escape and stops on a second 0.4 s later (found with a real OpenCode 1.19.0), so its pane is written an Escape now and another a gap
//! after, each a write of its own and neither of them waited for by the reply; every other agent, a Thread and TSP are written ONE.
//! The panes are the server's test panes (no program, no terminal): what a program would read is what comes out of their channel.

use super::*;

const ESC: &[u8] = b"\x1b";

/// What was written to a pane's program within `wait`, one write after another.
fn writes_within(rx: &mpsc::Receiver<Vec<u8>>, wait: Duration) -> Vec<Vec<u8>> {
    let end = Instant::now() + wait;
    let mut got = Vec::new();
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        match rx.recv_timeout(left) {
            Ok(bytes) => got.push(bytes),
            Err(_) => break,
        }
    }
    got
}

/// Everything that has been written to a pane's program by now, with no waiting.
fn written(rx: &mpsc::Receiver<Vec<u8>>) -> Vec<Vec<u8>> {
    rx.try_iter().collect()
}

#[test]
fn an_opencode_terminal_gets_its_first_escape_at_once_and_its_second_a_gap_later_as_a_write_of_its_own() {
    let server = Server::new_test_server();
    let rx = server.add_test_pane(1, None, "opencode", None);
    let began = Instant::now();
    assert_eq!(server.interrupt(1), Ok(control::InterruptKind::Terminal));
    let returned = began.elapsed();
    assert_eq!(rx.try_recv(), Ok(ESC.to_vec()), "the first Escape is written before interrupt returns");
    assert!(returned < Duration::from_millis(400), "interrupt did not wait for the gap: it took {returned:?}");
    assert_eq!(rx.try_recv(), Err(mpsc::TryRecvError::Empty), "the second Escape is not behind the first in the same breath");
    let second = rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(5))).expect("a second Escape");
    assert_eq!(second, ESC.to_vec(), "a write of its own: two Escape bytes in one write are one Alt+Esc to the program");
    assert!(began.elapsed() >= Duration::from_millis(400), "the second came {:?} after the stop began", began.elapsed());
    assert!(writes_within(&rx, Duration::from_millis(700)).is_empty(), "two presses and no third");
}

#[test]
fn an_opencode_behind_another_program_is_known_by_what_its_hooks_said() {
    let server = Server::new_test_server();
    // The program in front of the terminal is the runtime that runs it, as it is when OpenCode is started by a package runner.
    let rx = server.add_test_pane(1, None, "node", None);
    server.say_test_pane(1, AgentState::Working, Some("opencode"), Some("Running tests"));
    assert_eq!(server.interrupt(1), Ok(control::InterruptKind::Terminal));
    assert_eq!(rx.try_recv(), Ok(ESC.to_vec()));
    assert_eq!(rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(5))), Ok(ESC.to_vec()), "its word was enough to find its card: a second Escape");
    assert!(writes_within(&rx, Duration::from_millis(700)).is_empty());
}

#[test]
fn every_other_agent_gets_one_escape_and_no_more() {
    let server = Server::new_test_server();
    let agents = ["claude", "codex", "omp", "pi", "cursor-agent", "gemini", "grok", "dsh", "zsh"];
    let panes: Vec<_> = agents
        .iter()
        .enumerate()
        .map(|(at, process)| (process, server.add_test_pane(at as u32 + 1, None, process, None)))
        .collect();
    for (at, agent) in agents.iter().enumerate() {
        assert_eq!(server.interrupt(at as u32 + 1), Ok(control::InterruptKind::Terminal), "{agent}");
    }
    std::thread::sleep(Duration::from_millis(800));
    for (process, rx) in &panes {
        assert_eq!(written(rx), vec![ESC.to_vec()], "{process}: one Escape in one write, and nothing after the gap an OpenCode would have had");
    }
}

#[test]
fn a_thread_is_written_one_cancel_frame_even_when_its_agent_is_opencode() {
    let server = Server::new_test_server();
    let rx = server.add_test_pane(1, None, "cursio", Some("opencode"));
    server.say_test_pane(1, AgentState::Working, Some("opencode"), Some("Running tests"));
    assert_eq!(server.interrupt(1), Ok(control::InterruptKind::Thread));
    let cancel = crate::chat::input_command(&crate::chat::Input::Cancel).into_bytes();
    std::thread::sleep(Duration::from_millis(800));
    assert_eq!(written(&rx), vec![cancel], "a Thread's Stop is its own frame, once: its agent's keys are not typed into it");
}

#[test]
fn a_pane_that_draws_with_tsp_is_written_its_one_cancel_even_when_its_agent_is_opencode() {
    let server = Server::new_test_server();
    let rx = server.add_test_pane(1, None, "opencode", None);
    {
        let pane = server.pane(1).expect("the pane");
        let mut inner = lock(&pane.inner);
        let size = inner.size;
        inner.tsp = Some(Box::new(Tsp::new(size, true)));
    }
    assert_eq!(server.interrupt(1), Ok(control::InterruptKind::Tsp));
    std::thread::sleep(Duration::from_millis(800));
    assert_eq!(written(&rx), vec![control::InterruptKind::Tsp.bytes()], "a TSP pane's Stop is its own command, once: its agent's keys are not typed into it");
}

#[test]
fn a_pane_whose_program_ended_between_the_presses_gets_no_second_one() {
    let server = Server::new_test_server();
    let rx = server.add_test_pane(1, None, "opencode", None);
    assert_eq!(server.interrupt(1), Ok(control::InterruptKind::Terminal));
    assert_eq!(rx.try_recv(), Ok(ESC.to_vec()));
    lock(&server.pane(1).expect("the pane").inner).exited = Some(0);
    assert!(writes_within(&rx, Duration::from_millis(900)).is_empty(), "nothing is written into a program that has ended");
    assert_eq!(server.interrupt(1), Err("the program in that pane has ended".to_string()), "and a Stop of it is refused, as it was");
}

#[test]
fn a_pane_that_was_closed_between_the_presses_gets_no_second_one_and_nothing_breaks() {
    let server = Server::new_test_server();
    let rx = server.add_test_pane(1, None, "opencode", None);
    let other = server.add_test_pane(2, None, "opencode", None);
    assert_eq!(server.interrupt(1), Ok(control::InterruptKind::Terminal));
    assert_eq!(rx.try_recv(), Ok(ESC.to_vec()));
    lock(&server.panes).remove(&1);
    assert!(writes_within(&rx, Duration::from_millis(900)).is_empty(), "a pane that is gone is not written to");
    // The server goes on: another pane is stopped as before.
    assert_eq!(server.interrupt(2), Ok(control::InterruptKind::Terminal));
    assert_eq!(other.try_recv(), Ok(ESC.to_vec()));
    assert_eq!(other.recv_timeout(crate::testkit::slack_for(Duration::from_secs(5))), Ok(ESC.to_vec()));
}

#[test]
fn two_stops_of_one_opencode_are_two_pairs_of_presses_each_a_gap_apart() {
    let server = Server::new_test_server();
    let rx = server.add_test_pane(1, None, "opencode", None);
    assert_eq!(server.interrupt(1), Ok(control::InterruptKind::Terminal));
    assert_eq!(rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(5))), Ok(ESC.to_vec()));
    assert_eq!(rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(5))), Ok(ESC.to_vec()));
    assert_eq!(server.interrupt(1), Ok(control::InterruptKind::Terminal));
    assert_eq!(rx.try_recv(), Ok(ESC.to_vec()), "a second Stop begins again with its first press at once");
    assert_eq!(rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(5))), Ok(ESC.to_vec()));
    assert!(writes_within(&rx, Duration::from_millis(700)).is_empty());
}
